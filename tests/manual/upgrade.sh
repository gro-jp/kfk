#!/bin/bash
# An upgrade, rehearsed: work that the installed kfk started goes on while its binary is replaced by a newer one
# the way install.sh replaces it (by rename), and the two versions then work side by side, as they do on a fleet
# that is not stopped for an upgrade. A stand-in for the agent, so it costs nothing. A data home, a repository and a
# tmux server of its own under /tmp; nothing here touches a live fleet (the old binary is copied, not run in place).
# An exec loop of v0.0.28 or later goes on as the new kfk once it has nothing at work, as the same process; one
# of before stays the kfk it was started as. The checks say which of the two they saw. The same build can be given
# as both, to rehearse the first.
set -u
OLD=${1:?the kfk that is installed now, for example ~/.local/bin/kfk (a copy of it is run)}
NEW=${2:?the kfk to upgrade to}
U=/tmp/kfk-upgrade; rm -rf $U; mkdir -p $U/bin $U/repo
unset KFK_CLAUDE KFK_SEAT KFK_SLOT KFK_TASK KFK_BIN
export KFK_HOME=$U/h KFK_TOKEN_FILE=$U/tok.json KFK_TMUX_SOCKET=kfk-upgrade KFK_CLAUDE=$U/claude KFK_UPGRADE=$U
cp "$OLD" $U/bin/kfk; K=$U/bin/kfk
DB=$KFK_HOME/kfk.db
fails=0
ok() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; fails=$((fails+1)); fi; }
q() { sqlite3 -cmd ".timeout 5000" "$DB" "$1"; }
wait_for() { for i in $(seq ${2:-240}); do eval "$1" && return 0; sleep 0.25; done; return 1; }
status_of() { q "select status from tasks where label='$1'"; }
gone() { ! kill -0 "$1" 2>/dev/null; }
# the stand-in: an agent whose task says WAIT:<name> writes its process id to agent.<name> and works on when
# go.<name> is there; without -p it is a node that stays up
cat > $U/claude <<'EOF'
#!/bin/bash
case " $* " in
  *" -p "*)
    p=$(cat)
    w=$(echo "$p" | sed -n 's/.*WAIT:\([a-z0-9]*\).*/\1/p' | head -1)
    if [ -n "$w" ]; then echo $$ > "$KFK_UPGRADE/agent.$w"; while [ ! -e "$KFK_UPGRADE/go.$w" ]; do sleep 0.2; done; fi
    echo good > out.txt
    git add -A >/dev/null 2>&1; git -c user.email=t@t -c user.name=t commit -qm agent >/dev/null 2>&1
    echo '{"type":"result","is_error":false,"num_turns":1,"total_cost_usd":0.01,"result":"did it","usage":{"input_tokens":10,"output_tokens":5}}' ;;
  *) echo "stand-in node: $KFK_SEAT"; sleep 100000 ;;
esac
EOF
chmod +x $U/claude
# what this home has at work, and only that: its exec loops and runners (by the binary's path), then the rest
cleanup() {
  for p in $(pgrep -f "^$K _" 2>/dev/null); do kill "$p" 2>/dev/null; done
  for p in $(sqlite3 "$DB" "select pid from runs where status='running' and pid is not null" 2>/dev/null); do kill -- "-$p" 2>/dev/null; kill "$p" 2>/dev/null; done
  $K diwan stop >/dev/null 2>&1; tmux -L "$KFK_TMUX_SOCKET" kill-server 2>/dev/null
  [ -n "${EXEC:-}" ] && kill "$EXEC" 2>/dev/null
}
trap cleanup EXIT

(cd $U/repo && git init -q && git -c user.email=t@t -c user.name=t commit -q --allow-empty -m init)
echo '{"0":"tok-a","1":"tok-b"}' > "$KFK_TOKEN_FILE"
$K config diwan_every 1 >/dev/null; $K config project_dir $U/repo >/dev/null
q "insert into accounts(slot,label,minted) values(0,'a@x','2026-11-22'),(1,'b@x','2026-11-22')"
# (asked the question that only a kfk of v0.0.28 or later knows, the old kfk tells whether its loops go on as a
# kfk that is installed later)
RENEWS=no; $K _exec 1 0 --fits > /dev/null 2>&1 && RENEWS=yes
renewed() { q "select count(*) from events where kind='exec-renewed'"; }
# (a branch has its release's number until it is merged: the two are told apart by what is in them)
sum() { shasum -a 256 "$1" | cut -c1-8; }
OLDV="$($K --version) ($(sum $K))"; NEWV="$("$NEW" --version) ($(sum "$NEW"))"
echo "from: $OLDV | to: $NEWV | data home: $KFK_HOME"
$K up --dir $U/repo >/dev/null
ok "the old kfk has a node and a keeper up" '$K status | grep -qE "^cos +up" && $K diwan | grep -q running'
add() { $K task add "$@" --repo $U/repo; }
add "the upgrade" --kind milestone --spec s --dod d --check true >/dev/null
add "in flight during the upgrade" --parent M-1 --class mech --spec "WAIT:one then write good" --dod d --check 'grep -q good out.txt' >/dev/null
add "started after the upgrade" --parent M-1 --class mech --spec "write good" --dod d --check 'grep -q good out.txt' --dep T-1 >/dev/null
add "its runner is killed after the upgrade" --parent M-1 --class mech --spec "WAIT:three then write good" --dod d --check 'grep -q good out.txt' --dep T-2 >/dev/null
$K exec M-1 > $U/exec.out 2>&1 &
EXEC=$!
ok "an agent of the old kfk is at work" 'wait_for "[ -s $U/agent.one ]"'
A1=$(cat $U/agent.one); R1=$(q "select runner from tasks where label='T-1'"); RUN1=$(q "select id from runs where status='running'")
LOOP=$(pgrep -f "^$K _exec " | head -1)
echo "before: kfk exec $EXEC, exec loop $LOOP, runner $R1, attempt on record $(q "select pid from runs where id=$RUN1"), agent $A1"

# the upgrade, as install.sh and the owner do it: the binary by rename, then the keeper again
WAS=$(stat -f %i $K)
cp "$NEW" $U/bin/kfk.new && mv $U/bin/kfk.new $U/bin/kfk
$K diwan stop >/dev/null 2>&1; $K diwan start >/dev/null 2>&1
ok "the binary is the new one, another file than before, and its keeper is up" 'cmp -s $K "$NEW" && [ "$(stat -f %i $K)" != "$WAS" ] && wait_for "$K diwan | grep -q running" 40'
sleep 3 # the new keeper has looked at the home a few times by now
ok "what the old kfk had at work is untouched, and its loop is the old kfk while its runner is at work" 'kill -0 $EXEC && kill -0 $LOOP && kill -0 $R1 && kill -0 $A1 && [ "$(q "select count(*)||status from runs")" = 1running ] && [ "$(q "select status||runner from tasks where label=\"T-1\"")" = "running$R1" ] && [ "$(renewed)" = 0 ]'
ok "the node of the old kfk is still up" '$K status | grep -qE "^cos +up"'
# (the last task is held back for a while: a loop goes on as the kfk that is installed in a round in which it has
# nothing at work, and with one task ready as soon as the one before it is done it would have no such round)
$K task pause T-3 >/dev/null
touch $U/go.one
ok "work in flight ends under the runner that began it, and counts once" 'wait_for "[ \"\$(status_of T-1)\" = done ]" && [ "$(q "select count(*)||status from runs where task=(select id from tasks where label=\"T-1\")")" = 1pass ]'
ok "what the exec loop starts next, after the upgrade, is run to its end" 'wait_for "[ \"\$(status_of T-2)\" = done ]" && [ "$(q "select count(*) from runs where status=\"pass\" and task=(select id from tasks where label=\"T-2\")")" = 1 ]'
if [ $RENEWS = yes ]; then
  ok "the loop itself went on as the new kfk once it had nothing at work: the same process on the same record, and its ticket says so once" 'wait_for "[ \"\$(renewed)\" = 1 ]" 120 && sleep 4 && [ "$(renewed)" = 1 ] && kill -0 $LOOP && [ "$(q "select pid from loops")" = "$LOOP" ] && [ "$(q "select count(*) from events where kind=\"exec-not-renewed\"")" = 0 ]'
  IS=new
else
  ok "a loop of before v0.0.28 stays the kfk it was started as, with nothing at work too" 'sleep 5 && [ "$(renewed)" = 0 ] && kill -0 $LOOP'
  IS=old
fi
$K task resume T-3 >/dev/null

# An attempt of the new kfk loses its runner, and only the exec loop that the old kfk started is there to notice
# (the keeper is stopped for this). With a loop of before v0.0.28 these are the two versions against each other;
# a later one is the new kfk itself by now.
ok "an agent of the new kfk is at work, under an attempt of its own" 'wait_for "[ -s $U/agent.three ]" && wait_for "[ -n \"\$(q \"select pid from runs where status=\\\"running\\\" and pid is not null\")\" ]"'
$K diwan stop >/dev/null 2>&1
A3=$(cat $U/agent.three); R3=$(q "select runner from tasks where label='T-3'"); RUN3=$(q "select id from runs where status='running'"); P3=$(q "select pid from runs where id=$RUN3")
echo "after:  exec loop $LOOP ($IS), runner $R3, attempt on record $P3 ($(ps -o command= -p $P3 | sed "s|^$K ||")), agent $A3"
kill -9 $R3
ok "the exec loop that the old kfk started ends the new kfk's attempt: its process and its agent are gone, and the attempt is lost" 'wait_for "gone $A3 && gone $P3 && [ \"\$(q \"select status from runs where id=$RUN3\")\" = lost ]" 120'
touch $U/go.three
ok "the task is run again and the milestone ends done, under the exec loop the old kfk started" 'wait_for "[ \"\$(status_of T-3)\" = done ]" && wait $EXEC && grep -q "^M-1: 3/3 done" $U/exec.out'
# The new kfk keeps the settings file elsewhere, as its installer does, and a kfk of before goes on reading and
# writing it through the link (a second copy of the old binary: the one in use is the new kfk by now).
cp "$OLD" $U/bin/kfk.old
ok "the old kfk reads and writes the settings through the link that the new one made" '$K config --move-to $U/conf/settings.json >/dev/null && $K config timeout_s 77 >/dev/null && [ "$($U/bin/kfk.old config timeout_s)" = 77 ] && $U/bin/kfk.old config timeout_s 78 >/dev/null && [ "$($K config timeout_s)" = 78 ] && [ -L $KFK_HOME/settings.json ] && grep -q "\"timeout_s\": 78" $U/conf/settings.json'
echo "--- attempts"
q "select 'run '||r.id||' '||t.label||' '||r.status||' | '||r.note from runs r join tasks t on t.id=r.task order by r.id"
[ $fails = 0 ] && echo "UPGRADE REHEARSAL PASSED ($OLDV -> $NEWV; the exec loop ended as the $IS kfk)" || { echo "$fails FAILED"; exit 1; }
