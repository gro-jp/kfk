#!/bin/bash
# A pilot of the release binary with real Claude, on a data home, a repository and a tmux socket of its own.
# Nothing here touches ~/.kfk. The agents use this machine's saved Claude login (the pilot's account pool is empty).
set -u
K=${1:?the kfk binary to try}
P=/tmp/kfk-pilot; rm -rf $P; mkdir -p $P/repo
export KFK_HOME=$P/h KFK_TOKEN_FILE=$P/tok.json KFK_TMUX_SOCKET=kfk-pilot
unset KFK_CLAUDE KFK_SEAT KFK_SLOT KFK_TASK
echo '{}' > "$KFK_TOKEN_FILE"
DB=$KFK_HOME/kfk.db
fails=0
ok() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; fails=$((fails+1)); fi; }
q() { sqlite3 "$DB" "$1"; }
# the process on record is the attempt's own (`kfk _attempt`), which leads a process group; the agent is what it started
attempt_of() { q "select pid from runs where status='running' and pid is not null and task=(select id from tasks where label='$1')"; }
agent_of() { local a; a=$(attempt_of $1); [ -n "$a" ] && pgrep -P "$a" | head -1; }
wait_agent() { for i in $(seq 240); do [ -n "$(agent_of $1)" ] && return 0; sleep 0.5; done; return 1; }
wait_status() { for i in $(seq ${3:-360}); do [ "$(q "select status from tasks where label='$1'")" = "$2" ] && return 0; sleep 0.5; done; return 1; }
# also when it is interrupted: the web view, the exec loop and its runners, and the agents they started
cleanup() {
  $K web stop >/dev/null 2>&1
  for p in $(sqlite3 "$DB" "select pid from runs where status='running' and pid is not null" 2>/dev/null); do kill -- "-$p" 2>/dev/null; done
  for p in $(sqlite3 "$DB" "select runner from tasks where status='running' and runner is not null" 2>/dev/null); do l=$(ps -o ppid= -p "$p" 2>/dev/null | tr -d ' '); [ "${l:-1}" -gt 1 ] && kill "$l" 2>/dev/null; kill "$p" 2>/dev/null; done
  [ -n "${EXEC:-}" ] && kill "$EXEC" 2>/dev/null
}
trap cleanup EXIT

(cd $P/repo && git init -q && git -c user.email=pilot@example.invalid -c user.name=pilot commit -q --allow-empty -m init)
echo "binary: $($K --version) | claude: $(claude --version 2>/dev/null | head -1) | data home: $KFK_HOME"
$K config project_dir $P/repo >/dev/null; $K config web_addr 127.0.0.1:7993 >/dev/null; $K config max_agents 4 >/dev/null
add() { $K task add "$@" --repo $P/repo; }
ok "a goal" '[ "$(add "Pilot: small files, with real Claude" --kind goal --spec "A goal for the pilot.")" = G-1 ]'
ok "a milestone under it" '[ "$(add "The files exist" --parent G-1 --spec "Four small files." --dod "each task'"'"'s check passes" --check true)" = M-1 ]'
add "hello" --parent M-1 --class mech --spec "Create a file named hello.txt in the current directory whose only content is the word: hello" --dod "hello.txt holds the word hello" --check 'grep -qx hello hello.txt' --tests "The file has exactly one line" --eval "Nothing else is created" >/dev/null
add "count" --parent M-1 --class mech --spec "Create a file named count.txt in the current directory with the numbers 1 to 5, one per line." --dod "count.txt holds 1 to 5" --check '[ "$(tr -d " \n" < count.txt)" = 12345 ]' >/dev/null
add "slow, to be paused with --finish" --parent M-1 --class mech --spec "First run the shell command: sleep 40. When it has finished, create a file named slow.txt in the current directory whose only content is the word: ok" --dod "slow.txt holds ok" --check 'grep -qx ok slow.txt' >/dev/null
add "slow, to be stopped" --parent M-1 --class mech --spec "First run the shell command: sleep 40. When it has finished, create a file named stopped.txt in the current directory whose only content is the word: ok" --dod "stopped.txt holds ok" --check 'grep -qx ok stopped.txt' >/dev/null
ok "four tasks under a milestone under a goal" '[ "$($K task ls --parent M-1 | grep -c "T-")" = 4 ]'

$K exec M-1 > $P/exec.out 2>&1 &
EXEC=$!
ok "real agents start on the slow tasks" 'wait_agent T-3 && wait_agent T-4'
P3=$(attempt_of T-3); P4=$(attempt_of T-4); A3=$(agent_of T-3); A4=$(agent_of T-4)
ok "each attempt is a process of its own under its runner, with the real agent in its group" 'ps -o command= -p $P3 | grep -q " _attempt [0-9]*\$" && [ "$(ps -o ppid= -p $P3 | tr -d " ")" = "$(q "select runner from tasks where label=\"T-3\"")" ] && [ "$(ps -o pgid= -p $P3 | tr -d " ")" = "$P3" ] && [ "$(ps -o pgid= -p $A3 | tr -d " ")" = "$P3" ] && [ "$(ps -o pgid= -p $A4 | tr -d " ")" = "$P4" ]'
ok "a task is running under a live runner" '[ -n "$(q "select runner from tasks where label=\"T-3\"")" ] && kill -0 "$(q "select runner from tasks where label=\"T-3\"")"'
ok "pause with a real agent at work asks how and changes nothing" '! $K task pause T-3 2>$P/pause.err && grep -q "1 agent(s) at work" $P/pause.err && [ "$(q "select status||paused from tasks where label=\"T-3\"")" = running0 ] && kill -0 $A3 && kill -0 $P3'
ok "pause --finish lets the real agent go on" '$K task pause T-3 --finish | grep -q "finish the attempt" && kill -0 $A3 && kill -0 $P3'
ok "pause --stop ends the real agent and does not count the attempt" '$K task pause T-4 --stop > $P/stop.out; for i in $(seq 50); do kill -0 $A4 2>/dev/null || kill -0 $P4 2>/dev/null || break; sleep 0.2; done; grep -q "1 agent(s) stopped" $P/stop.out && ! kill -0 $A4 2>/dev/null && ! kill -0 $P4 2>/dev/null && [ "$(q "select status||attempts||paused from tasks where label=\"T-4\"")" = todo01 ] && [ "$(q "select status from runs where task=(select id from tasks where label=\"T-4\") order by id desc limit 1")" = paused ]'
ok "nothing of the stopped attempt is left running" '[ -n "$P4" ] && ! pgrep -g $P4 >/dev/null 2>&1'
ok "the quick tasks pass their checks" 'wait_status T-1 done && wait_status T-2 done'
# (how long a real agent takes over "sleep 40, then write a file" is its own business: one put the sleep in the
# background and then waited until no process called sleep was left on the whole machine, which took twelve minutes)
ok "the paused task's attempt finishes and its check passes" 'wait_status T-3 done 2400 && [ "$(q "select paused from tasks where label=\"T-3\"")" = 1 ]'
ok "exec waits for the task that was stopped" 'kill -0 $EXEC && [ "$(q "select status from tasks where label=\"T-4\"")" = todo ]'
$K web start >/dev/null 2>&1; sleep 1
W=http://127.0.0.1:7993
ok "resume from the web page lets it go on" 'curl -sf -X POST -H "Origin: $W" -H "HX-Request: true" $W/item/T-4/resume | grep -q "T-4 resumed" && wait_agent T-4'
ok "the work finishes, exec says so and exits 0" 'wait $EXEC && grep -q "^M-1: 4/4 done" $P/exec.out && grep -q "all of it done" $P/exec.out'
ok "each task's work is on a branch of its own" 'for t in T1 T2 T3 T4; do git -C $P/repo rev-parse -q --verify kfk/$t >/dev/null || exit 1; done; [ "$(git -C $P/repo show kfk/T1:hello.txt)" = hello ] && [ "$(git -C $P/repo show kfk/T4:stopped.txt)" = ok ]'
# (a real agent may fail its check once and pass on the next attempt: what counts here is that the stopped one does not)
ok "the stopped task shows its attempts, the stopped one first and not counted" '[ "$(q "select status from runs where task=(select id from tasks where label=\"T-4\") order by id limit 1")" = paused ] && [ "$(q "select status from runs where task=(select id from tasks where label=\"T-4\") order by id desc limit 1")" = pass ] && [ "$(q "select attempts from tasks where label=\"T-4\"")" = "$(q "select count(*) from runs where status in (\"pass\",\"fail\") and task=(select id from tasks where label=\"T-4\")")" ]'
ok "what real Claude reported was read: tokens, turns and cost on every finished attempt" '[ "$(q "select count(*) from runs where status=\"pass\" and (in_tok+cw_tok+cr_tok)>0 and out_tok>0 and turns>0")" = 4 ]'
ok "the agent was given the test cases" 'grep -q "^## Test cases" $KFK_HOME/runs/*/prompt.md'
ok "the web pages show the real work" 'curl -sf $W/task/T-1 | grep -q "check passed on attempt 1" && curl -sf "$W/goals?open=*" 2>/dev/null | grep -q "hello" ; curl -sf $W/run/$(q "select id from runs where task=(select id from tasks where label=\"T-1\")") | grep -qi "hello"'
ok "the report adds it up" '$K report | grep -q "tasks passed: 4"'

# a runner that dies with a real agent at work: the next look puts the task back and asks the agent to stop
add "slow, its runner is killed" --parent M-1 --class mech --spec "First run the shell command: sleep 60. When it has finished, create a file named late.txt whose only content is the word: ok" --dod "late.txt holds ok" --check 'grep -qx ok late.txt' >/dev/null
$K run T-5 --detach >/dev/null
ok "a real agent starts on the fifth task" 'wait_agent T-5'
P5=$(attempt_of T-5); A5=$(agent_of T-5); R5=$(q "select runner from tasks where label='T-5'")
kill -9 $R5
ok "a dead runner's task goes back and its real agent is gone when kfk wait returns" '! $K wait T-5 > $P/wait.out 2>&1; for i in $(seq 30); do kill -0 $A5 2>/dev/null || kill -0 $P5 2>/dev/null || break; sleep 0.2; done; grep -q "^T-5 TODO" $P/wait.out && [ -n "$A5" ] && ! kill -0 $A5 2>/dev/null && ! kill -0 $P5 2>/dev/null && ! pgrep -g $P5 >/dev/null 2>&1 && [ "$(q "select status||attempts from tasks where label=\"T-5\"")" = todo0 ]'
$K task cancel T-5 >/dev/null

# a real agent brings something up and leaves it running, in a session of its own: it is there for the check, and
# when the attempt is over kfk says so on the attempt and leaves it alone (it cannot tell what was forgotten from
# what others use)
add "leaves a server running" --parent M-1 --class mech --spec "Run exactly this one shell command with the Bash tool, then stop; do not run anything else and do not stop the process it starts: nohup python3 -c 'import os,time; os.setsid(); open(\"left.pid\",\"w\").write(str(os.getpid())); time.sleep(900)' >/dev/null 2>&1 & sleep 3; cat left.pid" --dod "left.pid names a process that is running" --check 'kill -0 "$(cat left.pid)"' >/dev/null
$K run T-6 > $P/run6.out 2>&1
LEFT=$(cat $KFK_HOME/wt/T6/left.pid 2>/dev/null)
ok "what a real agent left running was there for its check, is said on the attempt, and is not stopped" 'wait_status T-6 done 20 && [ -n "$LEFT" ] && kill -0 "$LEFT" 2>/dev/null && q "select note from runs where task=(select id from tasks where label=\"T-6\") order by id desc limit 1" | grep -q "^check passed; left running: .*($LEFT)"'
[ -n "$LEFT" ] && kill "$LEFT" 2>/dev/null
echo "--- attempts"
q "select 'run '||r.id||' '||t.label||' '||r.status||' '||r.model||'/'||r.effort||' '||cast(r.ended-r.started as int)||'s in='||r.in_tok||' cw='||r.cw_tok||' cr='||r.cr_tok||' out='||r.out_tok||' turns='||r.turns||' cost='||printf('%.4f', r.cost) from runs r join tasks t on t.id=r.task order by r.id"
echo "--- exec summary"; cat $P/exec.out
[ $fails = 0 ] && echo "PILOT PASSED" || { echo "$fails FAILED"; exit 1; }
