#!/bin/bash
# Do the exec loop, the runner and the agent survive when the session that started `kfk exec` ends?
#   survive.sh <kfk binary> shell|claude
# `claude`: a real Claude Code session runs `kfk exec` and waits; then its window is closed. Claude Code ends every
# process its commands started, found by who started whom, so this is the proof that the loop is nobody's child
# (the end-to-end test only has a stand-in for it). `shell`: the same with a plain shell, for comparison.
# Its own data home, repository and tmux server; the agent is the tests' fake one, which sleeps. Never a live fleet.
# Costs one short real session (a few thousand tokens) with `claude`.
set -u
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
K=${1:?the kfk binary to try}; HOW=${2:?shell or claude}
case $HOW in shell|claude) ;; *) echo "survive.sh: shell or claude, not '$HOW'" >&2; exit 2 ;; esac
X=/tmp/kfk-x-$HOW; rm -rf "$X"; mkdir -p "$X/repo"
E="KFK_HOME=$X/h KFK_TOKEN_FILE=$X/tok.json KFK_CLAUDE=$ROOT/tests/fake-claude KFK_TMUX_SOCKET=kfk-x-inner"
echo '{}' > $X/tok.json
(cd $X/repo && git init -q && git -c user.email=x@example.invalid -c user.name=x commit -q --allow-empty -m init)
k() { env $E "$K" "$@"; }
k task add "a milestone" --kind milestone --spec s --dod d --check true >/dev/null
k task add "slow" --parent M-1 --class mech --repo $X/repo --spec "SLOW write good" --dod d --check 'grep -q good out.txt' >/dev/null
CMD="env $E $K exec M-1"
if [ "$HOW" = shell ]; then
  tmux -L kfk-x new-session -d -s w "$CMD; sleep 600"
else
  tmux -L kfk-x new-session -d -s w "env -u CLAUDECODE -u CLAUDE_CODE_ENTRYPOINT claude -p 'Run exactly this one shell command with the Bash tool, with a timeout of 10 minutes, and wait for it to finish; do nothing else: $CMD' --model haiku --allowedTools Bash > $X/claude.out 2>&1; sleep 600"
fi
for i in $(seq 240); do A=$(sqlite3 $X/h/kfk.db "select pid from runs where status='running' and pid is not null" 2>/dev/null); [ -n "$A" ] && break; sleep 0.5; done
[ -n "${A:-}" ] || { echo "the agent never started"; tmux -L kfk-x kill-server; cat $X/claude.out 2>/dev/null | head -5; exit 1; }
R=$(sqlite3 $X/h/kfk.db "select runner from tasks where status='running'")
L=$(ps -o ppid= -p $R | tr -d ' ')          # the exec loop is the runner's parent
# `kfk exec`, which waits for the loop: looked for among what the window started, never by name on the machine
started() { local c; for c in $(pgrep -P $1); do started $c; echo $c; done; }
PANE=$(tmux -L kfk-x list-panes -t w -F '#{pane_pid}' | head -1)
C=$(for p in $(started $PANE); do ps -o pid=,command= -p $p; done | grep " exec M-1" | awk '{print $1}' | head -1)
echo "the exec loop's parent is process $(ps -o ppid= -p $L | tr -d ' ')"
# the process on record is the attempt's own (`kfk _attempt`); the agent is the one it started
for i in $(seq 100); do G=$(pgrep -P $A | head -1); [ -n "$G" ] && break; sleep 0.1; done
echo "started through a $HOW: kfk exec $C <- exec loop $L <- runner $R <- attempt $A <- agent ${G:-?}"
ps -o pid=,ppid=,pgid=,sess=,command= -p $C,$L,$R,$A${G:+,$G} | cut -c1-110
tmux -L kfk-x kill-session -t w; sleep 4
for p in "kfk exec:$C" "exec loop:$L" "runner:$R" "attempt:$A" "agent:${G:-0}"; do printf "  %-10s %s\n" "${p%%:*}" "$(kill -0 ${p##*:} 2>/dev/null && echo survived || echo GONE)"; done
# end what this started: never process 1, which is what the loop's parent reads as once the loop itself is gone
for p in $C $L $R; do [ "${p:-1}" -gt 1 ] && kill "$p" 2>/dev/null; done
[ "${A:-1}" -gt 1 ] && kill -- "-$A" 2>/dev/null; tmux -L kfk-x kill-server 2>/dev/null; rm -rf "$X"
