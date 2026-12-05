#!/bin/bash
# end to end, against the built binary: a fake claude, a private tmux server, a file vault and a throwaway home
set -u
K=${KFK_BIN:-$(cd "$(dirname "$0")/.." && pwd)/target/debug/kfk}
T=$(mktemp -d "${KFK_E2E_TMP:-/tmp}/kfk-e2e.XXXXXX"); mkdir -p "$T/repo" "$T/claude"
# PostgreSQL for the log archive checks: $KFK_PG_BIN, else whatever is on PATH; without it those checks are skipped
PGBIN=${KFK_PG_BIN:-$(dirname "$(command -v initdb 2>/dev/null)" 2>/dev/null)}; [ -x "$PGBIN/initdb" ] || PGBIN=
export KFK_HOME=$T/h KFK_TOKEN_FILE=$T/tok.json KFK_CLAUDE=$(cd "$(dirname "$0")" && pwd)/fake-claude KFK_TMUX_SOCKET=kfk-e2e-$$
fails=0
ok() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; fails=$((fails+1)); fi; }
# what a failed check may leave at work: an exec loop and its runner, if they are still this test's
ours() { [ -n "${1:-}" ] && ps -o command= -p "$1" 2>/dev/null | grep -q "^$K _"; }
cleanup() { for p in "${LOOP:-}" "${RUNNER:-}"; do ours "$p" && kill "$p" 2>/dev/null; done; $K web stop >/dev/null 2>&1; $K logs stop >/dev/null 2>&1; $K diwan stop >/dev/null 2>&1; tmux -L "$KFK_TMUX_SOCKET" kill-server 2>/dev/null; [ "${KEEP:-}" ] || rm -rf "$T"; }
trap cleanup EXIT
cd "$T/repo" && git init -q && git -c user.email=t@t -c user.name=t commit -q --allow-empty -m init

echo '{"0":"tok-a","1":"tok-b"}' > "$KFK_TOKEN_FILE"
sqlite3 "$KFK_HOME/kfk.db" 'select 1' >/dev/null 2>&1; $K config diwan_every 1 >/dev/null
[ "$PGBIN" ] && $K config pg_bin "$PGBIN" >/dev/null
PORT=$((20000 + $$ % 20000)); $K config web_addr 127.0.0.1:$PORT >/dev/null
sqlite3 "$KFK_HOME/kfk.db" "insert into accounts(slot,label,minted) values(0,'a@x','2026-11-22'),(1,'b@x','2026-11-22')"
ok "accounts lists both slots" '[ "$($K accounts | grep -c "@x")" = 2 ]'
ok "--version prints the release number" '$K --version | grep -qE "^kfk [0-9]{1,2}\.[0-9]{1,2}\.[0-9]{1,2}$"'

$K up --dir "$T/repo" >/dev/null
ok "up starts cos and diwan" '$K status | grep -qE "^cos +up" && $K diwan | grep -q running'
O=$($K orch start --model sonnet --effort medium)
ok "orch start names o1" '[ "$O" = o1 ]'
sleep 1
# a node was given the label of its account when it started: another label for the account says which nodes
# have the old one (slot 0 is a@x and slot 1 is b@x; cos is on one of them)
CS=$($K status --json | python3 -c "import json,sys; print([s['slot'] for s in json.load(sys.stdin)['seats'] if s['seat'] == 'cos'][0])")
ok "label names the nodes that run on the account" '$K label $CS t@x | grep -q "cos runs on this account and was given the old label when it started" && $K label $CS $([ "$CS" = 0 ] && echo a@x || echo b@x) | grep -q "was t@x"'
ok "cos and o1 are on different accounts" '[ "$($K status --json | python3 -c "import json,sys; print(len({s[\"slot\"] for s in json.load(sys.stdin)[\"seats\"]}))")" = 2 ]'
ok "node got its token and role" 'got=; for i in $(seq 40); do tmux -L $KFK_TMUX_SOCKET capture-pane -p -S - -t "=kfk:=o1" | grep -q "fake node: o1 slot=[01] token=set" && { got=1; break; }; sleep 0.25; done; [ "$got" ]'

# four levels: a goal, a milestone under it, tasks under that, and later sub tasks under a task
ok "a goal, a milestone and a task are labelled by kind" '[ "$($K task add "ship it" --kind goal)" = G-1 ] && [ "$($K task add "milestone one" --parent G-1 --owner o1 --spec s --dod d --check true)" = M-1 ] && [ "$($K task add "easy" --parent M-1 --class mech --spec "write good" --dod "out.txt is good" --check "grep -q good out.txt")" = T-1 ]'
$K task add "FLAKY one" --parent M-1 --spec FLAKY --dod "out.txt is good" --check 'grep -q good out.txt' --dep T-1 >/dev/null
$K task add "no check" --parent M-1 --spec x --dod y >/dev/null
ok "exec refuses a task without a check" '! $K exec M-1 2>/dev/null'
$K task cancel T-3 >/dev/null
ok "an agent is not run on a milestone" '! $K run M-1 2>/dev/null'
ok "exec runs the milestone to done" '$K exec M-1 | grep -q "^M-1: 2/2 done"'
ok "flaky task escalated sonnet -> opus" '$K task show T-2 | grep -q "try 2: PASS | opus/high"'
ok "agents ran on pool accounts, not the login" '[ "$($K task show T-1 --json | python3 -c "import json,sys; d=json.load(sys.stdin); print(d[\"id\"], d[\"parent\"], d[\"runs\"][0][\"task\"], d[\"runs\"][0][\"slot\"] != -1)")" = "T-1 M-1 T-1 True" ]'
ok "a label is accepted however it is typed" '$K task show t2 | grep -q "^T-2 " && $K task show 2 | grep -q "^T-2 " && $K task ls --kind milestone | grep -q "^M-1 "'
ok "worktree branch exists" 'git -C "$T/repo" rev-parse -q --verify kfk/T1 >/dev/null'
ok "task done runs the check" '$K task done M-1 --result "branch x" | grep -q "check passed"'
ok "report counts three runs" '$K report | grep -q "tasks passed: 2 (1 on the first attempt) of 3 agent runs"'

# a task split into sub tasks: agents run the parts, each on a branch of its own; the task is closed by hand
$K task add "in two parts" --parent M-1 --spec x --dod y --check 'true' >/dev/null
ok "sub tasks are numbered under their task" '[ "$($K task add "part one" --parent T-4 --class mech --spec "write good" --dod d --check "grep -q good out.txt" --tests "it says good" --eval "one word")" = T-4.1 ] && [ "$($K task add "part two" --parent T-4 --class mech --spec "write good" --dod d --check "grep -q good out.txt" --dep T-4.1)" = T-4.2 ]'
ok "a task that holds sub tasks is not run itself" '! $K run T-4 2>/dev/null'
ok "exec on the task runs its sub tasks" '$K exec T-4 | grep -q "^T-4: 2/2 done" && git -C "$T/repo" rev-parse -q --verify kfk/T4.2 >/dev/null'
ok "the agent was given the test cases" 'grep -q "^## Test cases" "$KFK_HOME"/runs/*/prompt.md && grep -q "^## Evaluation criteria" "$KFK_HOME"/runs/*/prompt.md'
ok "the task and the goal are closed by hand" '$K task done T-4 | grep -q "^T-4 done" && $K task done G-1 | grep -q "^G-1 done"'

# pause and resume: nothing under a paused ticket starts; an exec that waits for it goes on when it is resumed
$K task add "to be paused" --kind milestone --owner o1 --spec s --dod d --check true >/dev/null
$K task add "held" --parent M-2 --class mech --spec "write good" --dod d --check 'grep -q good out.txt' >/dev/null
ok "pause holds a ticket and what is beneath it" '$K task pause M-2 | grep -q "^M-2 paused" && ! $K run T-5 2>/dev/null && $K task show T-5 | grep -q "held by M-2" && $K task ls --parent M-2 | grep -q "todo"'
$K exec M-2 > "$T/exec-paused.out" 2>&1 &
EXEC=$!; sleep 3
ok "exec waits for paused work" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select status from tasks where label=\"T-5\"")" = todo ] && kill -0 $EXEC 2>/dev/null'
ok "resume lets it go on" '$K task resume M-2 | grep -q "^M-2 resumed" && wait $EXEC && grep -q "^M-2: 1/1 done" "$T/exec-paused.out"'
# with an agent at work, pause says what is running and asks; --stop ends it and the attempt is not counted
$K task add "slow" --parent M-2 --class mech --spec "SLOW write good" --dod d --check 'grep -q good out.txt' >/dev/null
$K run T-6 --detach >/dev/null
for i in $(seq 120); do [ -n "$(sqlite3 "$KFK_HOME/kfk.db" "select pid from runs where status=\"running\" and pid is not null")" ] && break; sleep 0.5; done
AGENT=$(sqlite3 "$KFK_HOME/kfk.db" "select pid from runs where status=\"running\"")
ok "pause with an agent at work asks how and changes nothing" '! $K task pause T-6 2>"$T/pause.err" && grep -q "1 agent(s) at work" "$T/pause.err" && grep -q -- "--stop" "$T/pause.err" && grep -q -- "--finish" "$T/pause.err" && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||paused from tasks where label=\"T-6\"")" = running0 ] && kill -0 $AGENT'
ok "pause --finish lets the agent go on" '$K task pause T-6 --finish | grep -q "1 agent(s) finish the attempt" && sleep 1 && kill -0 $AGENT && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||paused from tasks where label=\"T-6\"")" = running1 ]'
ok "pause --stop ends the agent and does not count the attempt" '$K task pause T-6 --stop > "$T/stop.out"; cat "$T/stop.out" >&2; for i in $(seq 25); do kill -0 $AGENT 2>/dev/null || break; sleep 0.2; done; grep -q "1 agent(s) stopped" "$T/stop.out" && ! kill -0 $AGENT 2>/dev/null && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||attempts||paused from tasks where label=\"T-6\"")" = todo01 ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status from runs order by id desc limit 1")" = paused ]'
# a runner that dies: the task was running under its name from the moment it was taken, so whoever looks next
# (here `kfk wait`, or the keeper before it) puts the task back in the queue and asks the agent it left to stop
$K task resume T-6 >/dev/null; $K run T-6 --detach >/dev/null
RUNNER=$(sqlite3 "$KFK_HOME/kfk.db" "select runner from tasks where label=\"T-6\"")
ok "a task is running under its runner from the moment it is taken, and the runner is nobody's child" '[ -n "$RUNNER" ] && kill -0 $RUNNER && [ "$(ps -o ppid= -p $RUNNER | tr -d " ")" = 1 ]'
for i in $(seq 120); do [ -n "$(sqlite3 "$KFK_HOME/kfk.db" "select pid from runs where status=\"running\" and pid is not null")" ] && break; sleep 0.5; done
AGENT=$(sqlite3 "$KFK_HOME/kfk.db" "select pid from runs where status=\"running\"")
# The attempt is a process of its own, under its runner: `kfk _attempt`, which is the process on record. It leads
# a process group, and the agent it started is in that group.
for i in $(seq 100); do CLAUDE=$(pgrep -P $AGENT | head -1); [ -n "$CLAUDE" ] && break; sleep 0.1; done
ok "an attempt is a process of its own, and its agent is in its group" 'ps -o command= -p $AGENT | grep -q "^$K _attempt [0-9]*\$" && [ "$(ps -o ppid= -p $AGENT | tr -d " ")" = "$RUNNER" ] && [ "$(ps -o pgid= -p $AGENT | tr -d " ")" = "$AGENT" ] && [ -n "$CLAUDE" ] && [ "$(ps -o pgid= -p $CLAUDE | tr -d " ")" = "$AGENT" ]'
# its runner tells it where the data home is, whatever else the environment says: another home is not opened
ok "an attempt's process opens the data home its runner names" 'H=$KFK_HOME; KFK_HOME="$T/elsewhere" KFK_ATTEMPT_HOME="$H" $K _attempt 999999 && [ ! -e "$T/elsewhere" ]'
kill -9 $RUNNER
# Whoever notices first recovers it: this `kfk wait`, or the keeper. The task goes back at once; its attempt is ended
# when its agent has been stopped, which the keeper may still be doing when `kfk wait` has returned.
ok "a dead runner's task goes back to the queue and its agent is stopped" '! $K wait T-6 > "$T/wait.out" 2>&1; for i in $(seq 100); do [ "$(sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "select status from runs order by id desc limit 1" 2>/dev/null)" = lost ] && break; sleep 0.2; done; grep -q "^T-6 TODO" "$T/wait.out" && ! kill -0 $AGENT 2>/dev/null && ! kill -0 $CLAUDE 2>/dev/null && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||attempts||coalesce(runner,\"-\") from tasks where label=\"T-6\"")" = todo0- ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status from runs order by id desc limit 1")" = lost ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select data from events where kind=\"requeued\" order by id desc limit 1")" = "runner died" ]'
# and `kfk run` in the foreground says so when its runner dies: on a task that has no lost attempt from before,
# and whoever gets to recover it first, this command or the keeper
$K task cancel T-6 >/dev/null
$K task add "slow, run in the foreground" --parent M-2 --class mech --spec "SLOW write good" --dod d --check 'grep -q good out.txt' >/dev/null
$K run T-7 > "$T/run-died.out" 2>&1 &
RUN=$!
for i in $(seq 100); do RUNNER=$(sqlite3 "$KFK_HOME/kfk.db" "select runner from tasks where label=\"T-7\" and status=\"running\""); [ -n "$RUNNER" ] && break; sleep 0.2; done
ok "a runner started by a waiting kfk run is nobody's child either" '[ "$(ps -o ppid= -p $RUNNER | tr -d " ")" = 1 ] && kill -0 $RUN'
kill -9 $RUNNER
ok "kfk run says that its runner died" 'wait $RUN; [ $? = 3 ] && grep -q "the runner of T-7 died without a verdict" "$T/run-died.out" && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||coalesce(runner,\"-\") from tasks where label=\"T-7\"")" = todo- ]'
# the same when someone else got to recover the task first: this command is held while `kfk status` does it, and
# then goes by what is on record (this runner's own attempt lost, or the task put back because its runner died)
$K run T-7 > "$T/run-died-2.out" 2>&1 &
RUN=$!
for i in $(seq 100); do RUNNER=$(sqlite3 "$KFK_HOME/kfk.db" "select runner from tasks where label=\"T-7\" and status=\"running\""); [ -n "$RUNNER" ] && break; sleep 0.2; done
kill -STOP $RUN; kill -9 $RUNNER; $K status >/dev/null
ok "kfk run says so too when someone else recovered the task first" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||coalesce(runner,\"-\") from tasks where label=\"T-7\"")" = todo- ] && kill -CONT $RUN && wait $RUN; [ $? = 3 ] && grep -q "the runner of T-7 died without a verdict" "$T/run-died-2.out"'
# What `kfk exec` starts is nobody's process: the loop, its runners and their agents outlive the command and
# whoever ran it. A session of Claude Code, when it ends, ends every process its commands started, found by who
# started whom; an orchestrator's node that is restarted does that to its `kfk exec`. A shell stands in for it.
bash -c "$K exec M-2 > '$T/exec-outlive.out' 2>&1" &
SESSION=$!
for i in $(seq 120); do AGENT=$(sqlite3 "$KFK_HOME/kfk.db" "select pid from runs where status=\"running\" and pid is not null"); [ -n "$AGENT" ] && break; sleep 0.5; done
RUNNER=$(sqlite3 "$KFK_HOME/kfk.db" "select runner from tasks where label=\"T-7\""); LOOP=$(ps -o ppid= -p $RUNNER | tr -d " ")
started() { local c; for c in $(pgrep -P $1); do started $c; echo $c; done; }   # everything a process started, however far down
WAITING=$(started $SESSION | tr "\n" " ")
ok "the exec loop is nobody's child, and is not found from the session that started it" '[ "$(ps -o ppid= -p $LOOP | tr -d " ")" = 1 ] && ours $LOOP && [ -n "$WAITING" ] && ! echo " $WAITING" | grep -q " $LOOP " && ! echo " $WAITING" | grep -q " $RUNNER "'
kill $WAITING $SESSION 2>/dev/null; wait $SESSION 2>/dev/null
ok "the session and the command that waited are gone; the loop, its runner and the agent are not" '! { for p in $WAITING $SESSION; do kill -0 $p 2>/dev/null && echo there; done; } | grep -q there && kill -0 $LOOP && kill -0 $RUNNER && kill -0 $AGENT && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status from tasks where label=\"T-7\"")" = running ]'
# a second `kfk exec` on the ticket joins the work that is going on: it does not end, and does not say how
# things stand, while an agent is at it
$K exec M-2 > "$T/exec-joined.out" 2>&1 &
JOINED=$!; sleep 3
ok "a second kfk exec on the ticket waits for the work that is going on" 'kill -0 $JOINED && ! grep -q "^M-2:" "$T/exec-joined.out" && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select count(*) from runs where status=\"running\"")" = 1 ]'
$K task pause T-7 --stop >/dev/null; $K task cancel T-7 >/dev/null
ok "and both loops end by themselves when nothing is left for them" 'wait $JOINED; grep -q "^M-2: 1/1 done" "$T/exec-joined.out" && for i in $(seq 50); do kill -0 $LOOP 2>/dev/null || break; sleep 0.2; done; ! kill -0 $LOOP 2>/dev/null && ! kill -0 $AGENT 2>/dev/null'
# a ticket closed by hand with work left open under it: exec does not run that work, and does not count it; and
# the ticket above can then be closed
$K task add "in parts, closed early" --parent M-2 --spec x --dod y --check true >/dev/null
for part in a b; do $K task add "part $part" --parent T-8 --class mech --spec "write good" --dod d --check "grep -q good out.txt" >/dev/null; done
$K task add "the rest" --parent M-2 --class mech --spec "write good" --dod d --check "grep -q good out.txt" >/dev/null
ok "what is left open under a closed ticket is neither run nor counted" '$K task done T-8 --force | grep -q "^T-8 done" && $K exec M-2 > "$T/exec-closed.out" && grep -q "^M-2: 2/2 done, 0 failed, 0 blocked, 2 under a closed ticket and not counted" "$T/exec-closed.out" && grep -qE "^T-8.1 +todo, closed above" "$T/exec-closed.out" && grep -q "all of it done" "$T/exec-closed.out" && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select group_concat(status) from tasks where label in (\"T-8.1\",\"T-8.2\",\"T-9\")")" = todo,todo,done ]'
ok "and the ticket above it closes without being forced" '$K task done M-2 | grep -q "^M-2 done"'

# rotation: o1's account reaches its limit -> diwan moves it to another account, session kept
S=$(sqlite3 "$KFK_HOME/kfk.db" "select slot from seats where seat='o1'"); SID=$(sqlite3 "$KFK_HOME/kfk.db" "select sid from seats where seat='o1'")
sqlite3 "$KFK_HOME/kfk.db" "update accounts set windows='{\"seven_day\":{\"util\":99.0,\"reset\":1999999999,\"status\":null}}' where slot=$S; insert into accounts(slot,label) values(2,'c@x')"
echo '{"0":"tok-a","1":"tok-b","2":"tok-c"}' > "$KFK_TOKEN_FILE"
$K task add "keep o1 busy" --owner o1 >/dev/null # on its own with an owner: a milestone, M-3
# The keeper gets to it within a round or two; on a busy machine that can take a while, so it is waited for: until
# o1 is on another slot and the keeper has said so (it moves the node first, which takes a moment, and writes the
# event after). A read that finds the database busy says nothing, which is not an answer.
for i in $(seq 360); do
  NOW=$(sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "select slot from seats where seat=\"o1\"" 2>/dev/null)
  SAID=$(sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "select count(*) from events where kind=\"rotate\"" 2>/dev/null)
  [ -n "$NOW" ] && [ "$NOW" != "$S" ] && [ "${SAID:-0}" -gt 0 ] && break; sleep 0.5
done
ok "diwan rotated o1 to another account" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select slot from seats where seat=\"o1\"")" != "$S" ] && $K diwan | grep -q rotate'
ok "rotation kept the session id" 'for i in $(seq 60); do tmux -L $KFK_TMUX_SOCKET capture-pane -p -J -t "=kfk:=o1" | tr -d "\n" | grep -q -- "--resume $SID" && break; sleep 0.5; done; tmux -L $KFK_TMUX_SOCKET capture-pane -p -J -t "=kfk:=o1" | tr -d "\n" | grep -q -- "--resume $SID"'

# a dead node is restarted; an idle orchestrator is stopped
kill "$(sqlite3 "$KFK_HOME/kfk.db" "select pid from seats where seat='cos'")"; sleep 24
ok "diwan restarted cos" '$K status | grep -qE "^cos +up" && $K diwan | grep -q "node-start cos"'
$K task cancel M-3 >/dev/null; $K config orch_idle_s 2 >/dev/null; sleep 6
ok "idle orchestrator stopped" '$K status | grep -qE "^o1 +stopped"'

# a task whose worktree is not whole is set aside and says what to do; doing exactly that gives the next attempt a
# whole one, and what stood in its place is kept
$K task add "its worktree is not whole" --kind milestone --owner o1 --spec s --dod d --check true >/dev/null
MS=$(sqlite3 "$KFK_HOME/kfk.db" "select label from tasks order by id desc limit 1")
BROKEN=$($K task add "made again" --parent $MS --class mech --spec "write good" --dod d --check "grep -q good out.txt" | cut -d' ' -f1)
SLUG=$(echo $BROKEN | tr -d -); mkdir -p "$KFK_HOME/wt/$SLUG"; echo kept > "$KFK_HOME/wt/$SLUG/mine.txt"
$K config worktree_wait_s 2 >/dev/null; $K run $BROKEN > "$T/broken.out" 2>&1; $K config worktree_wait_s 600 >/dev/null
ok "a task whose worktree is not whole is set aside, and says what to do" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||attempts from tasks where label=\"$BROKEN\"")" = blocked0 ] && $K task show $BROKEN | grep -q "kfk task new-worktree $BROKEN gives the task another one and leaves this as it is; then kfk task reopen $BROKEN"'
ok "what it says to do gives it another one" '$K task new-worktree $BROKEN | grep -q "^$BROKEN: its next attempt works in $KFK_HOME/wt/$SLUG-2, on a branch of its own, kfk/$SLUG-2: "'
ok "in which the task is run, and what there was is kept" '$K task reopen $BROKEN >/dev/null && $K run $BROKEN >/dev/null 2>&1 && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||\" \"||result from tasks where label=\"$BROKEN\"" | cut -d, -f1)" = "done branch kfk/$SLUG-2" ] && git -C "$KFK_HOME/wt/$SLUG-2" status >/dev/null && $K task show $BROKEN | grep -q "^WORKTREE: $KFK_HOME/wt/$SLUG-2 (made on branch kfk/$SLUG-2)" && ! $K task new-worktree $BROKEN 2>/dev/null && [ "$(ls "$KFK_HOME/wt/$SLUG")$(cat "$KFK_HOME/wt/$SLUG/mine.txt")" = mine.txtkept ]'
$K task done $MS >/dev/null

# a check that says "not yet" is run again without an agent; a doubtful check is said, not refused
$K config check_retry_s 1 >/dev/null
$K task add "lands later" --kind milestone --owner o1 --spec s --dod d --check true >/dev/null
MS=$(sqlite3 "$KFK_HOME/kfk.db" "select label from tasks order by id desc limit 1")
LATER=$($K task add "waits for CI" --parent $MS --class mech --spec "write good" --dod d --check "[ -e $T/settled ] || { touch $T/settled; exit 75; }" | cut -d' ' -f1)
ok "a check that says not yet is run again, without the agent" '$K run $LATER >/dev/null 2>&1 && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select count(*)||status from runs where task=(select id from tasks where label=\"$LATER\")")" = 1pass ]'
ok "a doubtful check is said on stderr, and the task is added" 'out=$($K task add "always fails" --parent $MS --class mech --spec s --dod d --check false 2>"$T/doubt.err") && echo "$out" | grep -qx "T-[0-9.]*" && grep -q "always fails: every attempt would climb the ladder" "$T/doubt.err"'
$K task cancel $MS >/dev/null; $K config check_retry_s 120 >/dev/null

if [ "$PGBIN" ]; then
# the log archive. The keeper archives too, every round, and would get to a new line before the command that is
# checked here: it is stopped for these checks
$K diwan stop >/dev/null
mkdir -p "$T/claude/p" && printf '{"type":"user","timestamp":"2026-11-22T09:00:00.000Z"}\nnot json\n{"partial":' > "$T/claude/p/sess-1.jsonl"
$K config claude_projects "$T/claude" >/dev/null
ok "logs init" '$K logs init | grep -q "log archive ready"'
ok "logs sync archives sessions and agent streams" '$K logs sync | grep -qE "archived [1-3][0-9] new lines" && $K logs status | grep -q "oldest line 2026-11-22"'
printf '"x"}\n' >> "$T/claude/p/sess-1.jsonl"
ok "logs sync is incremental" '$K logs sync | grep -q "archived 1 new lines .* from 1 of"'
ok "an archived file reads back after it is gone from disk" 'rm "$T/claude/p/sess-1.jsonl" && $K logs cat "$T/claude/p/sess-1.jsonl" | grep -q "\"partial\": *\"x\"" && ! $K logs cat /no/such/file 2>/dev/null'
$K diwan start >/dev/null
else echo "skip the log archive checks: no PostgreSQL (set KFK_PG_BIN)"; fi
$K diwan once >/dev/null; $K status >/dev/null; $K status --json >/dev/null; $K report >/dev/null; $K seat ls >/dev/null; $K task ls >/dev/null; $K config >/dev/null
ok "web starts and serves the overview" '$K web start | grep -qE "web (started|already running)" && sleep 1 && curl -sf http://127.0.0.1:$PORT/ | grep -q "Needs you" && curl -sf http://127.0.0.1:$PORT/goals | grep -q "ship it" && curl -sf "http://127.0.0.1:$PORT/goals?open=*" | grep -q "milestone one" && curl -sf http://127.0.0.1:$PORT/node/cos | grep -q "data-term=\"cos\""'
ok "a web terminal types into the node, both ways" '[ "$("$(dirname "$KFK_CLAUDE")/ws-type" $PORT cos "cos.settings.json" typed-in-the-web)" = typed ] && tmux -L $KFK_TMUX_SOCKET capture-pane -p -t "=kfk:=cos" | grep -q typed-in-the-web'
ok "the terminal leaves the fleet as it found it" 'sleep 1; [ "$(tmux -L $KFK_TMUX_SOCKET list-sessions -F "#{session_name}" | grep -c .)" = 1 ] && $K status | grep -qE "^cos +up" && [ "$(tmux -L $KFK_TMUX_SOCKET show-options -t "=kfk" -v mouse 2>/dev/null)" != on ]'
ok "a terminal is refused to another site and when switched off" '[ "$(curl -s -o /dev/null -w "%{http_code}" -H "Origin: https://evil.example" http://127.0.0.1:$PORT/ws/node/cos)" = 403 ] && $K config web_shell off >/dev/null && curl -s http://127.0.0.1:$PORT/ws/node/cos | grep -q "turned off" && $K config web_shell on >/dev/null'
ok "web serves a run with its transcript" 'curl -sf http://127.0.0.1:$PORT/run/1 | grep -q "did it"'
W=http://127.0.0.1:$PORT
ok "goals, board, grid and agents each have a page" 'curl -sf $W/goals | grep -q "id=\"n-G-1\"" && curl -sf "$W/board?levels=4" | grep -q "part two" && curl -sf $W/grid | grep -q "data-label=\"T-4.2\"" && curl -sf $W/agents | grep -q "agents at work" && curl -sf $W/part/item/T-4.1 | grep -q "it says good"'
ok "the goals tree sends what is open, and the rest when it is asked for" '! curl -sf $W/goals | grep -q "milestone one" && curl -sf $W/goals | grep -q "href=\"/goals?open=G-1#n-G-1\"" && curl -sf "$W/goals?open=G-1" | grep -q "milestone one" && curl -sf "$W/part/kids/G-1" | grep -q "id=\"n-M-1\"" && [ "$(curl -s -o /dev/null -w "%{http_code}" $W/part/kids/T-999)" = 404 ]'
ok "the grid is filtered, sorted and cut by the server" '[ "$(curl -sf "$W/grid?q=part+two" | grep -o "<tr data-label=\"[^\"]*\"" | tr "\n" " ")" = "<tr data-label=\"T-4\" <tr data-label=\"T-4.2\" " ] && [ "$(curl -sf "$W/grid" | grep -o "<tr data-label=" | wc -l | tr -d " ")" -gt 5 ] && curl -sf "$W/grid?sort=0&dir=desc&n=1" | grep -q "The first 1 of" && curl -sf "$W/grid?sort=0&n=1" | grep -q "<tr data-label=\"G-1\">" && curl -sfI "$W/part/grid?q=part+two&sort=0" | grep -qi "^x-kfk-address: /grid?q=part%20two&sort=0"'
ok "a ticket is paused and resumed from a page" 'curl -sf -X POST -H "Origin: $W" -H "HX-Request: true" $W/item/M-1/pause | grep -q "M-1 paused" && $K task show M-1 | grep -q "paused" && curl -sf -X POST -H "Origin: $W" -H "HX-Request: true" $W/item/M-1/resume | grep -q "M-1 resumed" && ! $K task show M-1 | grep -q "paused"'
ok "and from nowhere else" '[ "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "HX-Request: true" $W/item/M-1/pause)" = 403 ] && [ "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "Origin: https://evil.example" -H "HX-Request: true" $W/item/M-1/pause)" = 403 ] && $K config web_actions off >/dev/null && [ "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "Origin: $W" -H "HX-Request: true" $W/item/M-1/pause)" = 403 ] && $K config web_actions on >/dev/null && ! $K task show M-1 | grep -q "paused"'
ok "web stops" '$K web stop | grep -q "web stopped" && sleep 1 && ! curl -sf -m 2 http://127.0.0.1:$PORT/healthz >/dev/null'
ok "down" '$K down | grep -q "^down" && ! tmux -L $KFK_TMUX_SOCKET has-session -t "=kfk" 2>/dev/null'
LAST=$(sqlite3 "$KFK_HOME/kfk.db" "select max(id) from events")
$K up >/dev/null; sleep 3
ok "up after down resumes the conversation of cos" 'tmux -L $KFK_TMUX_SOCKET capture-pane -p -J -t "=kfk:=cos" | tr -d "\n" | grep -q -- "--resume"'
ok "and starts it once, not twice" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select count(*) from events where kind=\"node-start\" and id > $LAST")" = 1 ]'
$K down >/dev/null; $K up --fresh >/dev/null; sleep 2
ok "up --fresh gives cos a new conversation" '! tmux -L $KFK_TMUX_SOCKET capture-pane -p -J -t "=kfk:=cos" | tr -d "\n" | grep -q -- "--resume"'
$K down >/dev/null

# accounts are added with kfk auth: with no slot named into the next free one (0, 1 and 2 hold accounts by now);
# a slot that is named is written whatever it holds
TOK="sk-ant-oat01-$(printf 'a%.0s' $(seq 95))"
ok "auth without a slot takes the next free one" 'echo "$TOK" | $K auth --paste --label d@x | grep -q "slot(s) 3 = d@x, verified ok" && $K accounts | grep -qE "^3 +d@x +[0-9-]+ +ok"'
ok "auth with a slot replaces the account there, and adds none" 'echo "$TOK" | $K auth 1 --paste --label e@x | grep -q "slot(s) 1 = e@x, verified ok" && $K accounts | grep -qE "^1 +e@x" && [ "$($K accounts | grep -c "@x")" = 4 ]'
# slot 4 holds a token and no account: another data home's, or what a removed one left behind
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m["4"] = "kept"; json.dump(m, open(sys.argv[1], "w"))' "$KFK_TOKEN_FILE"
ok "a slot that holds a token without an account is passed over, not written over" 'echo "$TOK" | $K auth --paste --label f@x > "$T/auth-kept.out" && grep -q "passed over slot(s) 4" "$T/auth-kept.out" && grep -q "slot(s) 5 = f@x" "$T/auth-kept.out" && grep -q "\"4\": *\"kept\"" "$KFK_TOKEN_FILE"'
# the slot is chosen before the sign-in: when another auth has filled it by the end, the account goes into the next.
# Here slot 6 gets an account while kfk waits for the token to be pasted.
{ for i in $(seq 200); do grep -q "slot 6 is the next free one" "$T/auth-race.out" 2>/dev/null && break; sleep 0.1; done
  sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "insert into accounts(slot,label) values(6,'g@x')"; echo "$TOK"; } | $K auth --paste --label h@x > "$T/auth-race.out" 2>&1
ok "a slot filled during the sign-in is not written over" 'grep -q "slot 6 was filled meanwhile" "$T/auth-race.out" && grep -q "slot(s) 7 = h@x, verified ok" "$T/auth-race.out" && $K accounts | grep -qE "^6 +g@x" && $K accounts | grep -qE "^7 +h@x"'
# and the slot that was said is kept while it is free, whatever else became free meanwhile: here slot 3 is emptied
{ for i in $(seq 200); do grep -q "slot 8 is the next free one" "$T/auth-kept-slot.out" 2>/dev/null && break; sleep 0.1; done
  $K rm 3 --yes >/dev/null; echo "$TOK"; } | $K auth --paste --label k@x > "$T/auth-kept-slot.out" 2>&1
ok "the slot that was said is the one that is taken when it is still free" 'grep -q "slot(s) 8 = k@x, verified ok" "$T/auth-kept-slot.out" && ! grep -q "meanwhile" "$T/auth-kept-slot.out" && ! $K accounts | grep -qE "^3 "'
# two accounts that are added at once: each takes a slot of its own (3, which was emptied, and 9)
echo "$TOK" | $K auth --paste --label m@x > "$T/auth-two-a.out" 2>&1 & TWO=$!
echo "$TOK" | $K auth --paste --label n@x > "$T/auth-two-b.out" 2>&1; wait $TWO
ok "two accounts that are added at once take two slots" 'grep -q "= m@x, verified ok" "$T/auth-two-a.out" && grep -q "= n@x, verified ok" "$T/auth-two-b.out" && [ "$($K accounts | grep -cE "^(3|9) +[mn]@x")" = 2 ] && [ "$($K accounts | grep -c "@x")" = 9 ]'
ok "a token that is no token is refused, and the command to repeat names no slot" '! echo short | $K auth --paste --label i@x > "$T/auth-bad.out" 2>&1 && grep -q "nothing stored" "$T/auth-bad.out" && ! $K accounts | grep -q "i@x" && echo nothing > "$T/empty.log" && ! $K auth --from-log "$T/empty.log" --label i@x > "$T/auth-log.out" 2>&1 && grep -q "sign in again: kfk auth$" "$T/auth-log.out"'
# the label is asked for: a slot that is signed in again has its own on offer
ok "a slot that is signed in again keeps its label when none is given" 'echo "$TOK" | $K auth 1 --paste > "$T/auth-keep.out" 2>&1 && grep -qF "account label (its email) [e@x]: " "$T/auth-keep.out" && grep -q "slot(s) 1 = e@x, verified ok" "$T/auth-keep.out"'
ok "and takes the one that is typed" 'printf "%s\\n%s\\n" "$TOK" j@x | $K auth 1 --paste | grep -q "slot(s) 1 = j@x, verified ok" && $K accounts | grep -qE "^1 +j@x"'
# A new account has none on offer, also when its slot holds an account by the time the label is asked for: here
# slot 10 is given another's while kfk waits for the token. Without a label nothing is stored.
{ for i in $(seq 200); do grep -q "slot 10 is the next free one" "$T/auth-none.out" 2>/dev/null && break; sleep 0.1; done
  sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "insert into accounts(slot,label) values(10,'o@x')"; echo "$TOK"; } | $K auth --paste > "$T/auth-none.out" 2>&1; NONE=$?
ok "a new account has no label on offer, and is not stored without one" '[ $NONE != 0 ] && grep -qF "account label (its email): " "$T/auth-none.out" && ! grep -qF "[o@x]" "$T/auth-none.out" && grep -q "not an email-shaped word; nothing stored" "$T/auth-none.out" && [ "$($K accounts | grep -c "@x")" = 10 ]'
# an account is given another label without a new sign-in (slot 1 is j@x by now): its token, the day it was signed
# in and what is known of its usage stay as they are
cp "$KFK_TOKEN_FILE" "$T/tok-before.json"; ROW=$(sqlite3 "$KFK_HOME/kfk.db" "select minted,off,windows,asof from accounts where slot=1")
vlabel() { python3 -c 'import json,sys; print(json.load(open(sys.argv[1])).get(sys.argv[2], "none"))' "$KFK_TOKEN_FILE.labels" "$1"; }
ok "label gives the account in a slot another label, in the pool and where its token is kept" '[ "$(vlabel 1)" = j@x ] && $K label 1 p@x > "$T/label.out" 2>&1 && grep -qx "slot 1 = p@x, was j@x" "$T/label.out" && $K accounts | grep -qE "^1 +p@x" && ! $K accounts | grep -q "j@x" && [ "$(vlabel 1)" = p@x ]'
ok "and changes nothing else of it: the token and what is known of its usage are as they were" '[ -n "$ROW" ] && cmp -s "$KFK_TOKEN_FILE" "$T/tok-before.json" && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select minted,off,windows,asof from accounts where slot=1")" = "$ROW" ]'
ok "a label that is no label, and a slot without an account, are refused" '! $K label 1 "not a label" > "$T/label-bad.out" 2>&1 && grep -q "not an email-shaped word; nothing changed" "$T/label-bad.out" && ! $K label 50 r@x > "$T/label-none.out" 2>&1 && grep -q "slot 50 holds no account" "$T/label-none.out" && $K accounts | grep -qE "^1 +p@x" && ! $K accounts | grep -q "r@x"'
# where the token is kept comes first: when that does not take the label, the pool is not given it either
mv "$KFK_TOKEN_FILE.labels" "$T/labels.aside"; mkdir "$KFK_TOKEN_FILE.labels"
ok "a label that cannot be written where the token is kept is not written to the pool" '! $K label 1 z@x > "$T/label-refused.out" 2>&1 && grep -q "labels cannot be written: .*\. Nothing was changed in the pool" "$T/label-refused.out" && $K accounts | grep -qE "^1 +p@x" && ! $K accounts | grep -q "z@x"'
rmdir "$KFK_TOKEN_FILE.labels"; mv "$T/labels.aside" "$KFK_TOKEN_FILE.labels"
# slot 6 was given its account above without a token: the pool has the label, and kfk says what is missing
ok "an account without a token is given the label too, and that is said" '$K label 6 s@x > "$T/label-no-token.out" 2>&1 && grep -qx "slot 6 = s@x, was g@x" "$T/label-no-token.out" && grep -q "no token is kept for slot 6 (kfk auth 6 signs it in again)" "$T/label-no-token.out" && $K accounts | grep -qE "^6 +s@x +- +NO TOKEN" && cmp -s "$KFK_TOKEN_FILE" "$T/tok-before.json" && [ "$(vlabel 6)" = none ] && [ "$(vlabel 1)" = p@x ]'
echo; [ $fails = 0 ] && echo "ALL PASSED" || echo "$fails FAILED"; exit $fails
