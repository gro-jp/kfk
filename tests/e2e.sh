#!/bin/bash
# end to end, against the built binary: a fake claude, a private tmux server, a file vault and a throwaway home
set -u
K=${KFK_BIN:-$(cd "$(dirname "$0")/.." && pwd)/target/debug/kfk}
# (pgrep and pkill read the command line of every process on the machine, and give up on one that is not text in
# this locale, "illegal byte sequence": as bytes, every command line can be read)
pgrep() { LC_ALL=C command pgrep "$@"; }
pkill() { LC_ALL=C command pkill "$@"; }
T=$(mktemp -d "${KFK_E2E_TMP:-/tmp}/kfk-e2e.XXXXXX"); mkdir -p "$T/repo" "$T/claude"
# PostgreSQL for the log archive checks: $KFK_PG_BIN, else whatever is on PATH; without it those checks are skipped
PGBIN=${KFK_PG_BIN:-$(dirname "$(command -v initdb 2>/dev/null)" 2>/dev/null)}; [ -x "$PGBIN/initdb" ] || PGBIN=
HERE=$(cd "$(dirname "$0")" && pwd)
export KFK_HOME=$T/h KFK_TOKEN_FILE=$T/tok.json KFK_CLAUDE=$HERE/fake-claude KFK_TMUX_SOCKET=kfk-e2e-$$
# What the fake claude answers when kfk asks an account how it stands, and what a node shows (tests/fake-claude):
# while this file is not there it answers as it always did. Named from the start, so that every process of the
# fleet has it in its environment (the nodes have the environment the tmux server was started with).
export KFK_FAKE_ANSWERS=$T/answers
fails=0
# (what a check says last decides, as with any list of commands: conditions that stand before a `;` count for nothing,
# so a wait in the middle of them goes in braces: a && { for ...; do ...; done; b; } && c)
ok() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; fails=$((fails+1)); fi; }
# what the settings file of the data home names: its keys, or what it gives one of them, as JSON (null: not named)
named() { python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); print(" ".join(sorted(m)) if len(sys.argv) < 3 else json.dumps(m.get(sys.argv[2])))' "$KFK_HOME/settings.json" "$@" 2>/dev/null; }
# a settings file that says $1 stops the kfk that starts, which says which file it is and what is wrong in it ($2)
bad() { printf '%s\n' "$1" > "$KFK_HOME/settings.json"; ! $K status > "$T/bad.out" 2>&1 && grep -qF "kfk: $KFK_HOME/settings.json: $2" "$T/bad.out" && grep -q "Put it right, or move it away to start from the defaults$" "$T/bad.out"; }
# the directory the node of cos, or of the seat that is named, stands in: the one it was started in
node_dir() { tmux -L "$KFK_TMUX_SOCKET" display-message -p -t "=kfk:=${1:-cos}" "#{pane_current_path}"; }
# what the window of cos shows, a line that is longer than the window in one piece
pane() { tmux -L "$KFK_TMUX_SOCKET" capture-pane -p -J -t "=kfk:=cos" 2>/dev/null; }
# `kfk up` waits up to ten seconds for the first screen of cos, and the fake claude draws none. Where a check is
# about what `kfk up` says and where it starts, and not about that wait, the command is put in the background and
# this draws what kfk looks for (the "ctx" of the status line) into the window of cos until the command has ended.
# $1 is the command's process; its exit status is this one's. (Were kfk to look for something else one day, these
# checks would say the same, ten seconds later each.)
drawn() { local n; for n in $(seq 150); do kill -0 "$1" 2>/dev/null || break; tmux -L "$KFK_TMUX_SOCKET" send-keys -l -t "=kfk:=cos" "ctx 1k " 2>/dev/null; sleep 0.2; done; wait "$1"; }
# what a failed check may leave at work: an exec loop and its runner, if they are still this test's
ours() { [ -n "${1:-}" ] && ps -o command= -p "$1" 2>/dev/null | grep -q -e "^$K _" -e "^$T/own/kfk _"; }
# (while the settings file is broken on purpose under a fleet that is running, $RIGHT is the good one: it is put
# back first, because a kfk that finds the broken one stops nothing)
cleanup() { [ -n "${RIGHT:-}" ] && cp "$RIGHT" "$KFK_HOME/settings.json"; for p in "${LOOP:-}" "${RUNNER:-}" "${RLOOP:-}"; do ours "$p" && kill "$p" 2>/dev/null; done; $K web stop >/dev/null 2>&1; $K logs stop >/dev/null 2>&1; $K diwan stop >/dev/null 2>&1; tmux -L "$KFK_TMUX_SOCKET" kill-server 2>/dev/null; [ "${KEEP:-}" ] || rm -rf "$T"; }
trap cleanup EXIT
cd "$T/repo" && git init -q && git -c user.email=t@t -c user.name=t commit -q --allow-empty -m init
# kfk says a directory that is there by its real path, and on a Mac /tmp is /private/tmp: what is compared with
# what kfk says is named under $TP
TP=$(cd "$T" && pwd -P); REPO=$TP/repo

echo '{"0":"tok-a","1":"tok-b"}' > "$KFK_TOKEN_FILE"
sqlite3 "$KFK_HOME/kfk.db" 'select 1' >/dev/null 2>&1; $K config diwan_every 1 >/dev/null
[ "$PGBIN" ] && $K config pg_bin "$PGBIN" >/dev/null
PORT=$((20000 + $$ % 20000)); $K config web_addr 127.0.0.1:$PORT >/dev/null
sqlite3 "$KFK_HOME/kfk.db" "insert into accounts(slot,label,minted) values(0,'a@x','2026-11-22'),(1,'b@x','2026-11-22')"
ok "accounts lists both slots" '[ "$($K accounts | grep -c "@x")" = 2 ]'
ok "--version prints the release number" '$K --version | grep -qE "^kfk [0-9]{1,2}\.[0-9]{1,2}\.[0-9]{1,2}$"'

# The command line: every option has a letter beside its long form, the version is -V, and every command has a help.
# No fleet is started for these. What needs a store gets a data home of its own, so that the tickets and settings made
# here shift no label and no file that the checks below count on; and nothing here has a standard input, because a
# -h that kfk did not take would run the command itself (kfk up would ask, and fail).
cl() { KFK_HOME="$T/cli" "$K" "$@" < /dev/null; }
ok "-V prints the version as --version does, and -v is refused as a command line kfk does not accept" '[ "$($K -V)" = "$($K --version)" ] && $K -V | grep -qE "^kfk [0-9]+\.[0-9]+\.[0-9]+$" && { $K -v > "$T/v.out" 2>&1; [ $? = 2 ]; } && grep -q "^error: unexpected argument .-v. found" "$T/v.out"'
ok "kfk alone prints its help on standard error, as kfk -h prints it, and exits with 2" '$K > "$T/alone.out" 2> "$T/alone.err"; [ $? = 2 ] && [ ! -s "$T/alone.out" ] && $K -h | cmp -s - "$T/alone.err" && grep -qx "Usage: kfk <COMMAND>" "$T/alone.err"'
# Every command that people see, however deep, as the help of the one above lists it (a hidden one is in no list):
# a line for each, and one for each help of it that does not exit 0 with its own usage. The tree is walked from the
# help itself, so a command that is added is checked too (and counts one more), and one that drops out of the lists
# is missed by the count, which is exact.
helps() {
  local f c
  echo "kfk${*:+ $*}"
  for f in -h --help; do
    cl "$@" $f > "$T/help.out" 2>&1 && grep -qE "^Usage: kfk${*:+ $*}( |$)" "$T/help.out" || echo "NOT kfk${*:+ $*} $f"
  done
  for c in $(cl "$@" -h 2>/dev/null | sed -n '/^Commands:$/,/^$/p' | awk '/^  [a-z]/ && $1 != "help" { print $1 }'); do helps "$@" "$c"; done
}
helps > "$T/helps.out"
ok "-h and --help of every command that people see, however deep, exit 0 and give its usage" '! grep "^NOT " "$T/helps.out" && [ "$(grep -c "^kfk" "$T/helps.out")" = 51 ] && grep -qx "kfk task add" "$T/helps.out" && grep -qx "kfk orch start" "$T/helps.out" && grep -qx "kfk seat set" "$T/helps.out" && grep -qx "kfk seat auto" "$T/helps.out"'
# (the paragraph under an option is in the long help only: two short ones, or two that are empty, are not the same)
ok "kfk help task add says what kfk task add --help says" '$K help task add > "$T/help-add.out" && $K task add --help | cmp -s - "$T/help-add.out" && grep -q "Exit status 75 says not yet" "$T/help-add.out"'
# A ticket that is added with the letters is the one that is added with the long forms: kfk task show --json says the
# same of the two, but for what tells two tickets apart. A letter that went to another option would make them differ,
# and one that went nowhere would add nothing; that they are the same by being empty is ruled out by their values.
shown() { cl task show "$1" --json | python3 -c 'import json, sys; t = json.load(sys.stdin); [t.pop(k) for k in ("id", "label", "num", "key", "created", "updated")]; print(json.dumps(t, sort_keys=True))' 2>/dev/null; }
given() { cl task show "$1" --json | python3 -c 'import json, sys; t = json.load(sys.stdin); sys.exit(any(t[k] != v for k, v in json.loads(sys.argv[1]).items()))' "$2" 2>/dev/null; }
said() { cl task show "$1" --json | python3 -c 'import json, sys; print(json.load(sys.stdin)[sys.argv[1]])' "$2" 2>/dev/null; }
cl task add "the milestone" -k milestone > /dev/null; cl task add "done first" -p M-1 > /dev/null
SHORT=$(cl task add "both ways" -p M-1 -k task -o o1 -s "the spec" -d "the dod" -c "make test" -t "the cases" -E "the criteria" -r "$T/repo" -b HEAD -C hard -m opus -e high -T 600 -a 2 -D T-1)
LONG=$(cl task add "both ways" --parent M-1 --kind task --owner o1 --spec "the spec" --dod "the dod" --check "make test" --tests "the cases" --eval "the criteria" --repo "$T/repo" --base HEAD --class hard --model opus --effort high --timeout 600 --max-attempts 2 --dep T-1)
ok "a ticket added with the letters is the same as one added with the long forms" '[ -n "$SHORT" ] && [ -n "$LONG" ] && [ "$SHORT" != "$LONG" ] && [ "$(shown "$SHORT")" = "$(shown "$LONG")" ] && given "$SHORT" "{\"parent\": \"M-1\", \"kind\": \"task\", \"owner\": \"o1\", \"spec\": \"the spec\", \"dod\": \"the dod\", \"chk\": \"make test\", \"tests\": \"the cases\", \"eval\": \"the criteria\", \"repo\": \"$REPO\", \"base\": \"HEAD\", \"class\": \"hard\", \"model\": \"opus\", \"effort\": \"high\", \"timeout_s\": 600, \"max_attempts\": 2, \"deps\": \"T-1\"}"'
# The value of an option that begins with a dash is joined to it: with = to the long form, and at once to the letter.
DLONG=$(cl task add "a dash, long" --spec=-x --dod=-y | cut -d" " -f1); DSHORT=$(cl task add "a dash, short" -s-x -d-y | cut -d" " -f1)
ok "a value that begins with a dash is taken when it is joined to its option, the long form or the letter" '[ "$(said "$DLONG" spec) $(said "$DLONG" dod) $(said "$DSHORT" spec) $(said "$DSHORT" dod)" = "-x -y -x -y" ]'
# Letters may be written together, and a value may follow its letter at once. Six tickets are open by now, and one more
# is not: what both forms say is five of the open ones, as JSON, and a form that lost one of its parts would say more
# of them (6 6), one that is not open (5 4), or no JSON.
cl task cancel "$(cl task add "not open" | cut -d" " -f1)" > /dev/null
counted() { python3 -c 'import json, sys; v = json.load(open(sys.argv[1])); print(len(v), sum(t["status"] in ("todo", "running", "blocked") for t in v))' "$1" 2>/dev/null; }
ok "letters written together, with a value joined to the last, mean what the long forms mean (kfk task ls -Ojn5)" 'cl task ls -Ojn5 > "$T/ls-short.out" && cl task ls --open --json --limit 5 | cmp -s - "$T/ls-short.out" && [ "$(counted "$T/ls-short.out")" = "5 5" ]'
ok "kfk status -j says what kfk status --json says" 'cl status -j > "$T/status-short.out" && cl status --json | cmp -s - "$T/status-short.out" && grep -q "^{.*\"fleet_up\":false" "$T/status-short.out"'
# What waits for the owner is what a node, or the owner, said does: kfk status names each such ticket with what it
# asks. Of the rest that is blocked it says how much, by who owns it: a task that its check set aside (69) is its
# orchestrator's first, and so is one on which kfk once wrote "needs owner" on a check's word.
NEEDS=$(cl task add "which region" -p M-1 -o o1 | cut -d" " -f1); cl task block "$NEEDS" -r "needs owner: which region?" > /dev/null
for why in "set aside: its check says what it needs is not there (exit 69): REVIEW SAYS CHANGES" "needs owner: its check says what it needs is not there (exit 69): no licence"; do cl task block "$(cl task add "set aside by its check" -p M-1 -o o2 | cut -d" " -f1)" -r "$why" > /dev/null; done
cl task block "$(cl task add "stuck" -p M-1 | cut -d" " -f1)" -r "no account has headroom" > /dev/null
ok "kfk status names what waits for the owner, and counts what else is blocked by who owns it" 'cl status > "$T/status-needs.out" && [ "$(grep -c "^needs you: " "$T/status-needs.out")" = 1 ] && grep -qx "needs you: $NEEDS (o1): needs owner: which region?" "$T/status-needs.out" && grep -qx "blocked otherwise: 3 (o2 2, - 1): theirs to mend or to ask about (kfk task ls --status blocked)" "$T/status-needs.out" && ! grep -q "^blocked T-" "$T/status-needs.out"'
ok "and says of each blocked ticket whether it waits for the owner, as JSON" '[ "$(cl status --json | python3 -c "import json, sys; print(sorted(t[\"asks_owner\"] for t in json.load(sys.stdin)[\"blocked\"]))")" = "[False, False, False, True]" ] && [ "$(cl task show "$NEEDS" --json | python3 -c "import json, sys; print(json.load(sys.stdin)[\"asks_owner\"])")" = True ]'
# What a ticket asked the owner is over once it is reopened: it is taken off the ticket and stays in its notes.
ok "a ticket that is reopened has the question it asked no more, and its notes have it" 'cl task reopen "$NEEDS" > /dev/null && [ "$(cl task show "$NEEDS" --json | python3 -c "import json, sys; d = json.load(sys.stdin); print(d[\"status\"], repr(d[\"result\"]), d[\"asks_owner\"])")" = "todo '"''"' False" ] && cl task show "$NEEDS" | grep -q "it had asked: needs owner: which region?" && ! cl status | grep -q "^needs you: "'
# A result is put right by hand (kfk task set): what the ticket said before stays in its notes, and a question that
# is taken off that way leaves a ticket that is still blocked, which the command says. A timeout is a number: text
# written there would be a ticket that no command reads again.
ok "a result set by hand keeps what the ticket said as a note, and a question taken off a blocked ticket is said" 'cl task block "$NEEDS" -r "needs owner: which zone?" > /dev/null && cl task set "$NEEDS" result= 2> "$T/set-result.err" | grep -qx "$NEEDS updated" && grep -qx "kfk: note: $NEEDS: it no longer asks its owner, and it is still blocked: kfk task reopen $NEEDS lets it run; kfk task block $NEEDS -r \"needs owner: ...\" asks again" "$T/set-result.err" && cl task show "$NEEDS" | grep -q "its result was set by hand; it had said: needs owner: which zone?" && [ "$(cl task show "$NEEDS" --json | python3 -c "import json, sys; d = json.load(sys.stdin); print(d[\"status\"], repr(d[\"result\"]))")" = "blocked '"''"'" ] && cl task reopen "$NEEDS" > /dev/null'
ok "a timeout that is no number is refused, and the ticket is read as before" '! cl task set "$NEEDS" timeout=20m > /dev/null 2> "$T/set-timeout.err" && grep -qx "kfk: timeout is a whole number, or nothing (timeout=) to go by the setting again: not \"20m\"" "$T/set-timeout.err" && cl task set "$NEEDS" timeout=1200 | grep -qx "$NEEDS updated" && cl task set "$NEEDS" timeout= | grep -qx "$NEEDS updated" && cl task show "$NEEDS" > /dev/null && cl task ls > /dev/null'
ok "kfk config <key> -u does what --unset does" 'cl config max_agents 5 > /dev/null && cl config max_agents -u > "$T/unset-short.out" && [ "$(KFK_HOME="$T/cli" named max_agents)" = null ] && cl config max_agents 5 > /dev/null && [ "$(KFK_HOME="$T/cli" named max_agents)" = 5 ] && cl config max_agents --unset | cmp -s - "$T/unset-short.out" && [ "$(KFK_HOME="$T/cli" named max_agents)" = null ] && grep -qx "max_agents = [0-9]* (the default)" "$T/unset-short.out"'

# Settings are a file in the data home, settings.json. It names what was set and nothing else: every other key is
# at the default of the kfk that reads it, so a default that a later kfk changes reaches a home that never set it.
ok "the settings file names what was set, and nothing else" '[ "$(named)" = "diwan_every${PGBIN:+ pg_bin} web_addr" ] && [ "$(named diwan_every)" = 1 ] && [ "$(named web_addr)" = "\"127.0.0.1:$PORT\"" ]'
ok "kfk config lists every key with its value, and says last where the file is" '$K config > "$T/config.out" && grep -qE "^diwan_every +1 +\(default [0-9]+\)$" "$T/config.out" && grep -qE "^max_agents +[0-9]+$" "$T/config.out" && [ "$(tail -1 "$T/config.out")" = "settings file: $KFK_HOME/settings.json (it names what was set; everything else is at its default)" ]'
WAS=$($K config max_agents)
# A key that the file names at its default stays at that number: a later kfk with another default does not move it.
# The list says so beside it, and no longer once the key is taken out of the file.
ok "beside a key that the file names at its default, the list says that it is set" '$K config max_agents "$WAS" > /dev/null && $K config | grep -qE "^max_agents +$WAS +\(set; the default too\)$" && $K config max_agents --unset > /dev/null && $K config | grep -qE "^max_agents +$WAS$"'
ok "a setting that is set is named in the file, a number as a number, and --unset takes it out again" '$K config max_agents $((WAS + 1)) | grep -qx "max_agents = $((WAS + 1))" && [ "$(named max_agents)" = $((WAS + 1)) ] && $K config max_agents --unset | grep -qx "max_agents = $WAS (the default)" && [ "$(named max_agents)" = null ] && [ "$($K config max_agents)" = "$WAS" ]'
ok "the directory to start in is kept as a path from the root, however it is named" '$K config project_dir . | grep -qxF "project_dir = $REPO" && [ "$(named project_dir)" = "\"$REPO\"" ] && (cd "$T/claude" && $K config project_dir ../repo/ | grep -qxF "project_dir = $REPO") && $K config project_dir --unset >/dev/null && [ "$(named project_dir)" = null ]'
# It is kept as well when it is no directory (the owner may make it afterwards), and not without a word.
ok "a directory to start in that is not there is kept, and kfk says that it is none" '$K config project_dir "$TP/not-made" > "$T/notdir.out" && [ "$(sed -n 1p "$T/notdir.out")" = "project_dir = $TP/not-made" ] && [ "$(sed -n 2p "$T/notdir.out")" = "kfk: note - $TP/not-made is not a directory now; kfk up will ask where to start until it is" ] && [ "$(wc -l < "$T/notdir.out" | tr -d " ")" = 2 ] && [ "$(named project_dir)" = "\"$TP/not-made\"" ] && [ "$($K config project_dir "$REPO" | wc -l | tr -d " ")" = 1 ]'
# Beside a key that is set the list says its default, and of a default that is no text at all it says so in words:
# "(default )" reads as if something were missing.
ok "beside a key that is set, a default that is empty is said in words" '$K config project_dir "$REPO" >/dev/null && $K config > "$T/config-empty.out" && [ "$(grep "^project_dir " "$T/config-empty.out" | tr -s " ")" = "project_dir $REPO (empty by default)" ] && ! grep -qF "(default )" "$T/config-empty.out" && grep -qE "^diwan_every +1 +\(default [0-9]+\)\$" "$T/config-empty.out"'
$K config project_dir --unset >/dev/null
# A number has one spelling, however it was set: what kfk config answers is what every later reading gives and what
# the file says, without an exponent, without a point that nothing follows, and without a sign before a zero. A
# whole number above 2^53 is the nearest one kfk can hold, in digits. (The last of these has more digits than the
# reading of JSON gives back for certain: what is checked of it is that kfk reads it as it was set.)
ok "a number has one spelling, however it is set" '$K config timeout_s 1e3 | grep -qx "timeout_s = 1000" && [ "$($K config timeout_s)" = 1000 ] && grep -qE "^  \"timeout_s\": 1000,?\$" "$KFK_HOME/settings.json" && $K config agent_max_util 92.50 | grep -qx "agent_max_util = 92.5" && [ "$(named agent_max_util)" = 92.5 ] && $K config capacity_wait_s -- -0 | grep -qx "capacity_wait_s = 0" && [ "$(named capacity_wait_s)" = 0 ] && $K config check_wait_s 18446744073709551615 | grep -qx "check_wait_s = 18446744073709552000" && [ "$($K config check_wait_s)" = 18446744073709552000 ] && [ "$(named check_wait_s)" = 18446744073709552000 ] && $K config agent_compact 0.9590883267870819 | grep -qx "agent_compact = 0.9590883267870819" && [ "$($K config agent_compact)" = 0.9590883267870819 ]'
ok "what is no number that can be held is refused, and the setting stays as it was" '! $K config timeout_s 1e999 2>"$T/kind.err" && grep -qxF "kfk: timeout_s must be a number, and \"1e999\" is not" "$T/kind.err" && ! $K config timeout_s inf 2>/dev/null && [ "$($K config timeout_s)" = 1000 ]'
for k in timeout_s agent_max_util capacity_wait_s check_wait_s agent_compact; do $K config $k --unset >/dev/null; done
cp "$KFK_HOME/settings.json" "$T/settings.good"
ok "a value that does not fit its setting is refused, and the file is left as it is" '! $K config max_agents four 2>"$T/kind.err" && grep -qF "max_agents must be a number, and \"four\" is not" "$T/kind.err" && ! $K config web_shell perhaps 2>"$T/kind.err" && grep -qF "web_shell must be \"on\" or \"off\", and \"perhaps\" is not" "$T/kind.err" && ! $K config no_such_key 1 2>"$T/kind.err" && grep -qF "unknown setting \"no_such_key\"" "$T/kind.err" && cmp -s "$KFK_HOME/settings.json" "$T/settings.good"'
# A key that is no setting has no value to show either: reading it is refused as setting it is (a script that asks
# for a key it has misspelt is told so, and is not given an empty line). A name that a setting had before is no
# setting on the command line; kfk says what it is called now.
ok "a key that is no setting is refused when it is read as well" '$K config no_such_key > "$T/read.out" 2> "$T/read.err"; [ $? = 1 ] && [ ! -s "$T/read.out" ] && [ "$(cat "$T/read.err")" = "kfk: unknown setting \"no_such_key\" (kfk config lists them)" ]'
ok "and one that was the name of a setting before is answered with the name of now" '$K config mizan_every > "$T/read.out" 2> "$T/read.err"; [ $? = 1 ] && [ ! -s "$T/read.out" ] && [ "$(cat "$T/read.err")" = "kfk: unknown setting \"mizan_every\": it is called diwan_every now" ] && ! $K config mizan_every 5 2>"$T/read.err" && grep -qxF "kfk: unknown setting \"mizan_every\": it is called diwan_every now" "$T/read.err" && ! $K config mizan_every --unset 2>/dev/null && cmp -s "$KFK_HOME/settings.json" "$T/settings.good"'
# The file is the owner's to write by hand as well, and the next kfk reads it. In it a switch may be true or false
# as well as "on" or "off", and a number may stand in quotes. However a number is written there, kfk reads it in
# its one spelling (the file says 7200.0 here).
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m.update(max_agents=int(sys.argv[2]), web_actions=False, timeout_s="90", check_wait_s=7200.0); json.dump(m, open(sys.argv[1], "w"))' "$KFK_HOME/settings.json" $((WAS + 2))
ok "a file that is written by hand is read by the next kfk" '[ "$($K config max_agents)" = $((WAS + 2)) ] && [ "$($K config web_actions)" = off ] && [ "$($K config timeout_s)" = 90 ] && grep -qF "\"check_wait_s\": 7200.0" "$KFK_HOME/settings.json" && [ "$($K config check_wait_s)" = 7200 ] && $K config | grep -qE "^max_agents +$((WAS + 2)) +\(default $WAS\)$"'
# A file that kfk does not understand is never taken for one that sets nothing: the flags that sessions are started
# with are settings, and a kfk that fell back to the defaults would start them with rights their owner had taken away.
# Every kfk that starts then stops, one that a running fleet starts for itself among them, and says which file it
# is and what is wrong in it; and nothing writes over the file. (No fleet is up yet: nothing here reads it meanwhile.)
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m["no_such_key"] = 1; json.dump(m, open(sys.argv[1], "w"))' "$KFK_HOME/settings.json"
cp "$KFK_HOME/settings.json" "$T/settings.bad"
ok "a settings file with a key that is no setting stops kfk, which names the file and the key" '! $K status > "$T/bad.out" 2>&1 && grep -qxF "kfk: $KFK_HOME/settings.json: unknown setting \"no_such_key\" (kfk config lists them). Put it right, or move it away to start from the defaults" "$T/bad.out" && ! $K _attempt 999999 2>"$T/bad-attempt.err" && grep -qF "$KFK_HOME/settings.json: unknown setting \"no_such_key\"" "$T/bad-attempt.err"'
ok "and kfk config writes nothing into such a file" '! $K config max_agents 3 > "$T/bad-set.out" 2>&1 && grep -qF "$KFK_HOME/settings.json: unknown setting \"no_such_key\"" "$T/bad-set.out" && cmp -s "$KFK_HOME/settings.json" "$T/settings.bad"'
ok "the same for a file that is not JSON, that is not one object, and for a value of the wrong kind" 'bad "{" "it is not JSON" && bad "[1]" "it must be one JSON object" && bad "{\"max_agents\": \"four\"}" "max_agents must be a number, and \"four\" is not" && bad "{\"web_actions\": 1}" "web_actions must be \"on\" or \"off\", and 1 is not" && bad "{\"agent_flags\": false}" "agent_flags must be text in quotes, and false is not"'
# A file with nothing in it is such a file too, and not one that sets nothing: it is what an editor that writes in
# place, or a full disk, leaves for a moment. What sets nothing is {}, or no file at all.
: > "$KFK_HOME/settings.json"
ok "a settings file with nothing in it stops kfk, which says what a file that sets nothing is, and the file stays as it is" '! $K status > "$T/bad.out" 2>&1 && [ "$(cat "$T/bad.out")" = "kfk: $KFK_HOME/settings.json: it has nothing in it (a file that sets nothing is {}). Put it right, or move it away to start from the defaults" ] && ! $K config max_agents 3 > "$T/bad-set.out" 2>&1 && grep -qF "$KFK_HOME/settings.json: it has nothing in it" "$T/bad-set.out" && [ -f "$KFK_HOME/settings.json" ] && [ ! -s "$KFK_HOME/settings.json" ] && bad " " "it has nothing in it (a file that sets nothing is {})"'
ok "a file that says {} sets nothing, and neither does a home without the file" 'echo "{}" > "$KFK_HOME/settings.json" && [ "$($K config max_agents)" = "$WAS" ] && [ "$($K config diwan_every)" != 1 ] && rm "$KFK_HOME/settings.json" && [ "$($K config max_agents)" = "$WAS" ] && [ "$($K config diwan_every)" != 1 ] && $K status | grep -q "^fleet: down"'
cp "$T/settings.good" "$KFK_HOME/settings.json"
ok "put right, it is read again" '$K status | grep -q "^fleet: down" && [ "$($K config max_agents)" = "$WAS" ] && [ "$(named)" = "diwan_every${PGBIN:+ pg_bin} web_addr" ]'
# A setting that a later kfk calls by another name (diwan_every was mizan_every in the first release): a file that
# names it as it was called before is read under the name it has now, and the next kfk that writes the file names
# it so. Named under both, what the name of now says stands. A value under the old name must fit all the same, and
# what is said of it gives both names.
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m["mizan_every"] = m.pop("diwan_every"); json.dump(m, open(sys.argv[1], "w"))' "$KFK_HOME/settings.json"
ok "a settings file that names a setting as it was called before is read under the name it has now, and is written so" '[ "$(named)" = "mizan_every${PGBIN:+ pg_bin} web_addr" ] && [ "$($K config diwan_every)" = 1 ] && $K config | grep -qE "^diwan_every +1 +\(default [0-9]+\)\$" && [ "$(named mizan_every)" = 1 ] && $K config max_agents $((WAS + 1)) >/dev/null && [ "$(named)" = "diwan_every max_agents${PGBIN:+ pg_bin} web_addr" ] && [ "$(named diwan_every)" = 1 ]'
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m["mizan_every"] = 5; json.dump(m, open(sys.argv[1], "w"))' "$KFK_HOME/settings.json"
ok "named under both, the name of now stands, and a value under the old name must fit" '[ "$(named mizan_every)$(named diwan_every)" = 51 ] && [ "$($K config diwan_every)" = 1 ] && $K config max_agents --unset >/dev/null && cmp -s "$KFK_HOME/settings.json" "$T/settings.good" && bad "{\"mizan_every\": \"often\"}" "diwan_every must be a number, and \"often\" is not (mizan_every is called diwan_every now)"'
cp "$T/settings.good" "$KFK_HOME/settings.json"
# The settings file can be kept where its owner's other configuration is, as the installer keeps it in the config
# directory: the data home then has a link to it, and every kfk reads and writes the file through that.
mkdir -p "$T/config"; CONF="$T/config/kfk/settings.json"; REALCONF="$(cd "$T/config" && pwd -P)/kfk/settings.json"
ok "kfk config --move-to keeps the settings file elsewhere, with a link to it in the data home" '$K config --move-to "$CONF" > "$T/move.out" && [ "$(cat "$T/move.out")" = "settings file: $CONF (moved there; $KFK_HOME/settings.json is a link to it)" ] && [ -L "$KFK_HOME/settings.json" ] && cmp -s "$CONF" "$T/settings.good" && [ "$($K config diwan_every)" = 1 ]'
ok "what is set then is written there, the link stays, and kfk config says where the file is" '$K config timeout_s 77 > /dev/null && grep -q "\"timeout_s\": 77" "$CONF" && [ -L "$KFK_HOME/settings.json" ] && [ "$($K config | tail -1)" = "settings file: $REALCONF, through the link $KFK_HOME/settings.json (it names what was set; everything else is at its default)" ] && $K config timeout_s --unset > /dev/null && cmp -s "$CONF" "$T/settings.good"'
ok "asked again there is nothing to do, by a path from here and from the user's home too" '$K config -m "$CONF" | grep -q "(it is kept there already)\$" && (cd "$T" && $K config -m config/kfk/settings.json) | grep -q "(it is kept there already)\$" && HOME="$T" $K config -m "~/config/kfk/settings.json" | grep -q "(it is kept there already)\$"'
ok "a key with it is refused, and with the data home own file for it the file comes back" '! $K config -m "$CONF" max_agents 2> "$T/move.err" && grep -qxF "kfk: --move-to takes a file and no key: kfk config --move-to <file>" "$T/move.err" && $K config -m "$KFK_HOME/settings.json" > "$T/home.out" && grep -qF "$KFK_HOME/settings.json (in the data home again; $REALCONF is left as it is, and no longer read)" "$T/home.out" && [ ! -L "$KFK_HOME/settings.json" ] && cmp -s "$KFK_HOME/settings.json" "$T/settings.good" && [ "$($K config diwan_every)" = 1 ]'
# The installer keeps the settings file of the data home it installs for in the config directory. It is run here
# from a copy of its tree, with the binary of this test for the one it would build (a cargo that builds nothing),
# under a home of its own, so that nothing of the machine's is read or written.
I="$T/inst"; mkdir -p "$I/tree/target/release" "$I/bin" "$I/owner"; cp "$(dirname "$KFK_CLAUDE")/../install.sh" "$I/tree/"; cp "$K" "$I/tree/target/release/kfk"
printf '#!/bin/sh\nexit 0\n' > "$I/bin/cargo"; chmod +x "$I/bin/cargo"
# (XDG=<dir> before it names a config directory, PG=<dir> a directory of PostgreSQL's tools; neither is taken from
# whoever runs this test)
unset XDG PG
inst() { (unset XDG_CONFIG_HOME; [ -z "${XDG:-}" ] || export XDG_CONFIG_HOME=$XDG; HOME="$I/owner" PATH="$I/bin:$PATH" bash "$I/tree/install.sh" --yes --prefix "$I/prefix" --pg-bin "${PG:-}" --home "$1" < /dev/null > "$I/out" 2>&1); }
ik() { KFK_HOME="$1" "$I/prefix/bin/kfk" config "${@:2}"; }
ICONF="$I/owner/.config/kfk/settings.json"; IREAL="$(cd "$I" && pwd -P)/owner/.config/kfk/settings.json"
ok "the installer keeps the settings file in the config directory, with a link to it in the data home" 'inst "$I/home" && [ -x "$I/prefix/bin/kfk" ] && [ "$(cat "$I/owner/.config/kfk/home")" = "$I/home" ] && [ "$(readlink "$I/home/settings.json")" = "$ICONF" ] && [ "$(cat "$ICONF")" = "{}" ] && grep -qxF "settings:  $ICONF (moved there; $I/home/settings.json is a link to it)" "$I/out" && ik "$I/home" max_agents 3 > /dev/null && grep -q "\"max_agents\": 3" "$ICONF"'
ok "installed again, the file is where it is kept, and says what was set" 'inst "$I/home" && grep -qxF "settings:  $IREAL (it is kept there already)" "$I/out" && [ -L "$I/home/settings.json" ] && [ "$(ik "$I/home" max_agents)" = 3 ]'
# An install of before had its file in the data home: it is moved, with what it says. (The record names no other
# data home that reads the file in the config directory: that one was taken away.)
rm -rf "$I/home" "$ICONF"; KFK_HOME="$I/old" $K config max_agents 5 > /dev/null
ok "the file of an install that was there is moved with what it says" '[ ! -L "$I/old/settings.json" ] && inst "$I/old" && grep -qxF "settings:  $ICONF (moved there; $I/old/settings.json is a link to it)" "$I/out" && [ "$(readlink "$I/old/settings.json")" = "$ICONF" ] && [ "$(ik "$I/old" max_agents)" = 5 ] && grep -q "\"max_agents\": 5" "$ICONF"'
ok "the installer for another data home leaves the file to the one that reads it" 'inst "$I/second" && grep -qxF "settings:  $I/second/settings.json (not moved: $ICONF holds the settings of the data home $I/old, which reads it still. kfk config --move-to <file> keeps the settings of this one where you say)" "$I/out" && [ ! -L "$I/second/settings.json" ] && [ "$(ik "$I/second" max_agents)" != 5 ] && [ "$(ik "$I/old" max_agents)" = 5 ] && [ "$(cat "$I/owner/.config/kfk/home")" = "$I/second" ]'
# It is left at every later run too, when the record names the second data home itself: a data home that was there
# before the run does not take a file in the config directory that it does not go by.
LEFT="(not moved: $ICONF is there already, and this data home does not go by it. If no other data home does, kfk config --move-to $ICONF takes it for this one, where this one has set nothing or the same"
LEFTPG="$LEFT. This run has set pg_bin in this one: where nothing else is set in it, kfk config pg_bin --unset takes that out first)"; LEFT="$LEFT)"
ok "run again for the other data home, the installer still leaves the file to the first" 'inst "$I/second" && grep -qxF "settings:  $I/second/settings.json $LEFT" "$I/out" && [ ! -L "$I/second/settings.json" ] && [ "$(ik "$I/second" max_agents)" != 5 ] && [ "$(ik "$I/old" max_agents)" = 5 ]'
# Starting over is not undone by the next install: with its link moved away a data home goes by the defaults, and
# the file in the config directory stays where it is, unread.
mv "$I/old/settings.json" "$I/old/link.away"
ok "a data home whose link was moved away is left at its defaults by the next install" 'inst "$I/old" && grep -qxF "settings:  $I/old/settings.json $LEFT" "$I/out" && [ ! -L "$I/old/settings.json" ] && [ "$(ik "$I/old" max_agents)" != 5 ] && grep -q "\"max_agents\": 5" "$ICONF"'
# At a first install, with no data home on record, a data home that no kfk has used takes the file that is in the
# config directory: that is how a new machine comes by what its owner had set. The PostgreSQL directory that the
# installer found is set after that, through the link: set before, it would be a setting that the file does not
# say, and the file would not be taken.
rm -rf "$I/old" "$I/second" "$I/owner/.config/kfk/home"
ok "a first install takes the file that is in the config directory, and sets the PostgreSQL directory in it" 'PG="$I/bin" inst "$I/new" && grep -qxF "settings:  $ICONF (it was there already, and is what this data home goes by now; $I/new/settings.json is a link to it)" "$I/out" && [ "$(ik "$I/new" max_agents)" = 5 ] && grep -qF "\"pg_bin\": \"$I/bin\"" "$ICONF"'
# The record does not say which data home goes by the file. So with one on record, there still or gone, the file is
# left: a second data home that was removed and is installed for again does not come to the first one's file.
inst "$I/two"; rm -rf "$I/two"
ok "a data home that is installed for again after it was removed leaves the file to the one that reads it" '[ "$(cat "$I/owner/.config/kfk/home")" = "$I/two" ] && inst "$I/two" && grep -qxF "settings:  $I/two/settings.json $LEFT" "$I/out" && [ ! -L "$I/two/settings.json" ] && [ "$(ik "$I/two" max_agents)" != 5 ] && [ "$(ik "$I/new" max_agents)" = 5 ]'
# (nor does another new one, installed for when the one on record is gone)
rm -rf "$I/two"
ok "a new data home leaves the file too when the one on record is gone" 'inst "$I/three" && grep -qxF "settings:  $I/three/settings.json $LEFT" "$I/out" && [ ! -L "$I/three/settings.json" ] && [ "$(ik "$I/three" max_agents)" != 5 ] && [ "$(ik "$I/new" max_agents)" = 5 ]'
# Starting over holds when the data home is moved as well: the record names a place that is gone, and a data home
# that a kfk has used does not take the file that it left behind. The same with no record at all.
mv "$I/new/settings.json" "$I/new/link.away"; mv "$I/new" "$I/moved"; rm -rf "$I/three"
ok "a data home that started over and was moved stays at its defaults, whatever the record says" 'inst "$I/moved" && grep -qxF "settings:  $I/moved/settings.json $LEFT" "$I/out" && [ "$(ik "$I/moved" max_agents)" != 5 ] && rm "$I/owner/.config/kfk/home" && inst "$I/moved" && grep -qxF "settings:  $I/moved/settings.json $LEFT" "$I/out" && [ ! -L "$I/moved/settings.json" ] && [ "$(ik "$I/moved" max_agents)" != 5 ] && grep -q "\"max_agents\": 5" "$ICONF"'
# What the installer sets itself, the PostgreSQL directory, is set in the data home's own file where the file in the
# config directory was left, and the installer says so: with that setting the data home does not take the file,
# and without it the command that the installer names does. (The file names the directory since the first install.)
ok "where the installer set the PostgreSQL directory it says what comes first, and the command then takes the file" 'PG="$I/bin" inst "$I/moved" && grep -qxF "settings:  $I/moved/settings.json $LEFTPG" "$I/out" && [ "$(ik "$I/moved" pg_bin)" = "$I/bin" ] && ! ik "$I/moved" -m "$ICONF" > /dev/null 2> "$I/pg.err" && grep -qF "does not say what $I/moved/settings.json says" "$I/pg.err" && [ ! -L "$I/moved/settings.json" ] && ik "$I/moved" pg_bin --unset > /dev/null && ik "$I/moved" -m "$ICONF" | grep -qxF "settings file: $ICONF (it was there already, and is what this data home goes by now; $I/moved/settings.json is a link to it)" && [ "$(ik "$I/moved" max_agents)" = 5 ] && [ "$(ik "$I/moved" pg_bin)" = "$I/bin" ]'
# Where something else is set too, that step is not the way. A data home that brought its file home says what the
# file left behind says, the PostgreSQL directory included, and takes that file as it stands.
ok "a data home that brought its file home takes the file left behind as it stands" 'ik "$I/moved" -m "$I/moved/settings.json" > /dev/null && [ ! -L "$I/moved/settings.json" ] && PG="$I/bin" inst "$I/moved" && grep -qxF "settings:  $I/moved/settings.json $LEFTPG" "$I/out" && ik "$I/moved" -m "$ICONF" | grep -qxF "settings file: $ICONF (it was there already, and is what this data home goes by now; $I/moved/settings.json is a link to it)" && [ "$(ik "$I/moved" max_agents)" = 5 ] && [ "$(ik "$I/moved" pg_bin)" = "$I/bin" ]'
# A first install whose data home was given a settings file by hand that says something else keeps that file.
rm -rf "$I/moved" "$I/owner/.config/kfk/home"; mkdir -p "$I/other"; echo "{\"max_agents\": 7}" > "$I/other/settings.json"
ok "and one that has set something else keeps its own file, which the installer says" 'inst "$I/other" && grep -qxF "settings:  $I/other/settings.json (not moved to $ICONF: $ICONF is there already, and does not say what $I/other/settings.json says: kfk does not choose between them. Move one of them away, or make them the same)" "$I/out" && [ ! -L "$I/other/settings.json" ] && [ "$(ik "$I/other" max_agents)" = 7 ] && grep -q "\"max_agents\": 5" "$ICONF"'
# A link in the config directory that leads to the data home's own file shows the file there: that is how its
# owner keeps the file in the data home. The installer leaves both as they are. Asked to keep the file at that
# link, kfk refuses: the file would become a link to itself, and the settings would be gone.
rm -f "$ICONF"; ln -s "$I/other/settings.json" "$ICONF"
ok "a link in the config directory to the data home's file is left, and the file is never made a link to itself" 'inst "$I/other" && grep -qxF "settings:  $I/other/settings.json (kept in the data home; $ICONF is a link to it, which is left as it is)" "$I/out" && ! ik "$I/other" --move-to "$ICONF" > /dev/null 2> "$I/back.err" && grep -qF "kfk: $ICONF leads to $I/other/settings.json, the data home" "$I/back.err" && [ ! -L "$I/other/settings.json" ] && [ -L "$ICONF" ] && [ "$(ik "$I/other" max_agents)" = 7 ]'
# The owner of that data home starts over: the file is moved away, and the link in the config directory leads
# nowhere. Both are left, and the installer says why nothing is there; the next setting makes the file, the
# installer's own too (the PostgreSQL directory), and it then says what is there. The link is written here as a
# path from the config directory. A link that leads nowhere else, in the data home or beside it, is named with
# where it leads, and is not taken away for its owner.
mv "$I/other/settings.json" "$I/other/settings.away"; ln -sf ../../../other/settings.json "$ICONF"
ok "a link in the config directory that leads to a file that is not there yet is left, and said" 'inst "$I/other" && grep -qxF "settings:  $I/other/settings.json (it is not there, since nothing is set; $ICONF is a link to it, which is left as it is, and the next setting makes the file)" "$I/out" && [ -L "$ICONF" ] && [ ! -e "$I/other/settings.json" ] && PG="$I/bin" inst "$I/other" && grep -qxF "settings:  $I/other/settings.json (kept in the data home; $ICONF is a link to it, which is left as it is)" "$I/out" && [ "$(ik "$I/other" pg_bin)" = "$I/bin" ] && ik "$I/other" max_agents 7 > /dev/null && [ ! -L "$I/other/settings.json" ] && [ "$ICONF" -ef "$I/other/settings.json" ]'
NOWHERE="which leads nowhere. Take the link away, and the next install keeps the settings there)"
ln -sf "$I/other/gone.json" "$ICONF"
ok "and one that leads nowhere else is named with where it leads, and stays" 'inst "$I/other" && grep -qxF "settings:  $I/other/settings.json (not moved: $ICONF is a link to $I/other/gone.json, $NOWHERE" "$I/out" && [ "$(readlink "$ICONF")" = "$I/other/gone.json" ] && ln -sf "$I/gone/settings.json" "$ICONF" && inst "$I/other" && grep -qxF "settings:  $I/other/settings.json (not moved: $ICONF is a link to $I/gone/settings.json, $NOWHERE" "$I/out" && [ ! -e "$I/gone" ] && ! ik "$I/other" -m "$ICONF" > /dev/null 2> "$I/nowhere.err" && grep -qxF "kfk: $ICONF is a link to $I/gone/settings.json that leads nowhere: take it away, or name another file" "$I/nowhere.err" && [ "$(ik "$I/other" max_agents)" = 7 ]'
# A link in the data home that leads to another file is its owner's: neither the installer nor kfk moves the file,
# and both say so. kfk says it as an error, so that what follows it in a script does not take the file to be there.
# (The link is written as a path from the data home, as a tool that links dotfiles writes it: the installer names
# the place itself.)
rm -f "$ICONF"; mkdir -p "$I/dot"; mv "$I/other/settings.json" "$I/dot/kfk.json"; ln -s ../dot/kfk.json "$I/other/settings.json"; IDOT="$(cd "$I/dot" && pwd -P)"
ok "a link in the data home that leads to another file is left as it is, by the installer and by kfk" 'inst "$I/other" && grep -qxF "settings:  $IDOT/kfk.json (kept there by the link $I/other/settings.json, which is left as it is)" "$I/out" && [ ! -e "$ICONF" ] && ! ik "$I/other" -m "$I/third.json" > /dev/null 2> "$I/else.err" && grep -qF "kfk: the settings file is not moved: $I/other/settings.json is a link to " "$I/else.err" && grep -qF "bring it home first: kfk config --move-to $I/other/settings.json" "$I/else.err" && [ ! -e "$I/third.json" ] && [ "$(readlink "$I/other/settings.json")" = "../dot/kfk.json" ] && [ "$(ik "$I/other" max_agents)" = 7 ]'
ok "a directory is not taken for the file, and no file of its name is made" '! ik "$I/other" -m "$I/dot/" > /dev/null 2> "$I/dir.err" && grep -qxF "kfk: $I/dot names a directory: name the file, as in $I/dot/settings.json" "$I/dir.err" && ! ik "$I/other" -m "$I/nodir/" > /dev/null 2> "$I/dir.err" && grep -qxF "kfk: $I/nodir names a directory: name the file, as in $I/nodir/settings.json" "$I/dir.err" && [ ! -e "$I/nodir" ] && ! ik "$I/other" -m "" > /dev/null 2> "$I/dir.err" && grep -qxF "kfk: no file was named: kfk config --move-to <file>" "$I/dir.err"'
# A data home that is the config directory itself has its file where the installer would keep it: kfk is asked for
# nothing, and a link that its owner made there stays.
rm -rf "$I/owner/.config/kfk"; mkdir -p "$I/owner/.config/kfk"; echo "{\"max_agents\": 4}" > "$I/dot/own.json"; ln -s "$I/dot/own.json" "$ICONF"
ok "a data home that is the config directory keeps the link its owner made there" 'inst "$I/owner/.config/kfk" && grep -qxF "settings:  $ICONF (the data home is the config directory itself: the file stays where it is)" "$I/out" && [ "$(readlink "$ICONF")" = "$I/dot/own.json" ] && [ "$(ik "$I/owner/.config/kfk" max_agents)" = 4 ]'
# The config directory is $XDG_CONFIG_HOME where that is set, and what the installer sets afterwards is written
# through the link. One that is no full path is refused before anything is made: it would be a directory under
# the checkout, and the settings would go with the next clean-up of the tree.
ok "with XDG_CONFIG_HOME set the file is kept there, and what the installer sets then is written through the link" 'XDG="$I/xdg" PG="$I/bin" inst "$I/x" && [ "$(cat "$I/xdg/kfk/home")" = "$I/x" ] && [ "$(readlink "$I/x/settings.json")" = "$I/xdg/kfk/settings.json" ] && grep -q "\"pg_bin\": \"$I/bin\"" "$I/xdg/kfk/settings.json" && grep -qxF "settings:  $I/xdg/kfk/settings.json (moved there; $I/x/settings.json is a link to it)" "$I/out"'
ok "a config directory that is no full path is refused before anything is written" '! XDG=conf inst "$I/rel" && grep -qxF "install.sh: XDG_CONFIG_HOME must be an absolute path (got conf); unset it to use ~/.config" "$I/out" && [ ! -e "$I/rel" ] && [ ! -e "$I/tree/conf" ]'
# The data home of an earlier kfk kept its settings in the database. The first kfk that opens it carries what was
# set there into the file, once: flags that were taken away stay away, what is no setting of this kfk is left
# behind and said, and a setting that is taken out of the file afterwards does not come back from the database.
# A row without a value (NULL), or with one that is no text, set nothing: the kfk of before read it as the default.
# It is left behind too, and there is nothing to say of it. (An empty text is a value: flags that were taken away.)
mkdir "$T/before" && sqlite3 "$T/before/kfk.db" "create table config(k text primary key, v text); insert into config values('max_agents','$((WAS + 3))'),('agent_flags',''),('orch_effort',NULL),('cos_effort',x'6c6f77'),('no_such_key','x')"
ok "what an earlier kfk kept in its database is carried into the file, once" '( KFK_HOME="$T/before"; [ "$($K config max_agents)" = $((WAS + 3)) ] && [ "$(named)" = "agent_flags max_agents" ] && [ "$(named max_agents)" = $((WAS + 3)) ] && [ "$(named agent_flags)" = "\"\"" ] && [ -z "$($K config agent_flags)" ] && sqlite3 "$KFK_HOME/kfk.db" "select data from events where kind=\"settings\"" | grep -qF "not carried over from the database: unknown setting \"no_such_key\"" && $K config max_agents --unset >/dev/null && [ "$($K config max_agents)" = "$WAS" ] )'
ok "a row of it that has no value, or one that is no text, is left behind without a word, and its setting is at the default" '[ "$(KFK_HOME="$T/before" $K config orch_effort)" = "$($K config orch_effort)" ] && [ -n "$($K config orch_effort)" ] && [ "$(KFK_HOME="$T/before" $K config cos_effort)" = "$($K config cos_effort)" ] && [ "$(KFK_HOME="$T/before" named orch_effort)$(KFK_HOME="$T/before" named cos_effort)" = nullnull ] && [ "$(sqlite3 "$T/before/kfk.db" "select count(*) from events where kind=\"settings\"")" = 1 ]'

# The first start. No directory to start in is saved yet, and kfk asks for one: it never answers for the owner.
# With nothing to read an answer from, it starts nothing and says how to name the directory.
$K up > "$T/up-first.out" 2>&1 < /dev/null; FIRST=$?
ok "the first up asks where to start, and offers the directory it is called in" '[ $FIRST != 0 ] && grep -q "^kfk: no directory to start in is set yet" "$T/up-first.out" && grep -qxF "  1  start here: $REPO" "$T/up-first.out" && [ "$(grep -c "^  [0-9]  " "$T/up-first.out")" = 1 ] && grep -qx "a number, or the path of another directory: " "$T/up-first.out"'
ok "without an answer it starts nothing, and says how to name the directory" 'grep -qxF "kfk: no answer: there is nothing to read one from. Say where to start: kfk up --dir <path>" "$T/up-first.out" && ! tmux -L $KFK_TMUX_SOCKET has-session -t "=kfk" 2>/dev/null && $K status | grep -q "^fleet: down | diwan: off | project:  | " && [ "$(named project_dir)" = null ]'
echo 1 | $K up > "$T/up-answered.out" 2>&1
ok "answered, it starts there, and the directory is the default from now on" 'grep -qF "kfk: $REPO is the default directory from now on ($KFK_HOME/settings.json)" "$T/up-answered.out" && [ "$(named project_dir)" = "\"$REPO\"" ] && [ "$(node_dir)" = "$REPO" ]'
ok "up starts cos and diwan" '$K status | grep -qE "^cos +up" && $K diwan | grep -q running'
O=$($K orch start --model sonnet --effort medium)
ok "orch start names o1" '[ "$O" = o1 ]'
sleep 1
# a node was given the label of its account when it started: another label for the account says which nodes
# have the old one (slot 0 is a@x and slot 1 is b@x; cos is on one of them)
CS=$($K status --json | python3 -c "import json,sys; print([s['slot'] for s in json.load(sys.stdin)['seats'] if s['seat'] == 'cos'][0])")
ok "label names the nodes that run on the account" '$K label $CS t@x | grep -q "cos runs on this account and was given the old label when it started" && $K label $CS $([ "$CS" = 0 ] && echo a@x || echo b@x) | grep -q "was t@x"'
ok "cos and o1 are on different accounts" '[ "$($K status --json | python3 -c "import json,sys; print(len({s[\"slot\"] for s in json.load(sys.stdin)[\"seats\"]}))")" = 2 ]'
# An orchestrator is started with a short list of skills and without workflows; cos with all its owner has.
ok "an orchestrator starts with less than cos, as the settings say" 'got=; for i in $(seq 40); do tmux -L $KFK_TMUX_SOCKET capture-pane -p -J -S - -t "=kfk:=o1" | tr -d "\n" | grep -q "fake node: o1 slot=[01] token=set start=CLAUDE_CODE_DISABLE_WORKFLOWS=1,SLASH_COMMAND_TOOL_CHAR_BUDGET=1000, args: " && tmux -L $KFK_TMUX_SOCKET capture-pane -p -J -S - -t "=kfk:=cos" | tr -d "\n" | grep -q "fake node: cos slot=[01] token=set start= args: " && { got=1; break; }; sleep 0.25; done; [ "$got" ] && ! $K config orch_workflows perhaps 2>/dev/null && ! $K config orch_skills_list short 2>/dev/null && [ "$($K config orch_workflows) $($K config orch_skills_list)" = "off 1000" ]'
ok "node got its token and role" 'got=; for i in $(seq 40); do tmux -L $KFK_TMUX_SOCKET capture-pane -p -S - -t "=kfk:=o1" | grep -q "fake node: o1 slot=[01] token=set" && { got=1; break; }; sleep 0.25; done; [ "$got" ]'
# A node that is up is not moved: it stays in the directory it was started in. `kfk up` says so of every node that
# stands in another directory than the one this start is in, also when the default was changed with `kfk config`
# before (it is put back at once: new tasks take it as their repository).
mkdir "$T/other"; $K config project_dir "$TP/other" >/dev/null
($K up > "$T/up-stay.out" 2>&1 < /dev/null) & drawn $!
ok "up names the nodes that are up and stay in the directory they were started in" 'grep -qxF "kfk: note - cos, o1 are up and stay in the directory they were started in; a node starts in $TP/other when it is next started (cos: kfk down, then kfk up)" "$T/up-stay.out" && ! grep -q "from now on" "$T/up-stay.out" && grep -qxF "project dir: $TP/other" "$T/up-stay.out" && [ "$(node_dir)" = "$REPO" ] && [ "$(node_dir o1)" = "$REPO" ] && [ "$(named project_dir)" = "\"$TP/other\"" ]'
$K config project_dir "$REPO" >/dev/null

# four levels: a goal, a milestone under it, tasks under that, and later sub tasks under a task
ok "a goal, a milestone and a task are labelled by kind" '[ "$($K task add "ship it" --kind goal)" = G-1 ] && [ "$($K task add "milestone one" --parent G-1 --owner o1 --spec s --dod d --check true)" = M-1 ] && [ "$($K task add "easy" --parent M-1 --class mech --spec "write good" --dod "out.txt is good" --check "grep -q good out.txt")" = T-1 ]'
$K task add "FLAKY one" --parent M-1 --spec FLAKY --dod "out.txt is good" --check 'grep -q good out.txt' --dep T-1 >/dev/null
$K task add "no check" --parent M-1 --spec x --dod y >/dev/null
sqlite3 "$KFK_HOME/kfk.db" "delete from limits"   # (what the accounts said when kfk up asked them: from here on it is the agents)
ok "exec refuses a task without a check" '! $K exec M-1 2>/dev/null'
$K task cancel T-3 >/dev/null
ok "an agent is not run on a milestone" '! $K run M-1 2>/dev/null'
# An agent does one task and ends: it is started with what a task needs, and not with all that its owner's Claude
# Code is set up with (no MCP server, the built-in tools a task is done with, a short list of skills, nothing that
# wakes it again after it has answered).
export KFK_FAKE_SEEN=$T/seen-agent
ok "exec runs the milestone to done" '$K exec M-1 | grep -q "^M-1: 2/2 done"'
ok "of every attempt it is on record what kind of account it ran on, and that its session had no key of its own" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select group_concat(distinct coalesce(kind, 0)||\" \"||coalesce(src, 0)) from runs where status=\"pass\"")" = "sub none" ]'
ok "an agent is started with what a task needs" 'head -1 "$T/seen-agent" | grep -q -- "--verbose --dangerously-skip-permissions --strict-mcp-config --tools Bash,Read,Edit,Write,WebFetch,WebSearch,Skill$" && [ "$(sed 1d "$T/seen-agent" | tr "\n" " ")" = "CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1 CLAUDE_CODE_DISABLE_CRON=1 CLAUDE_CODE_DISABLE_WORKFLOWS=1 SLASH_COMMAND_TOOL_CHAR_BUDGET=1000 " ] && ! $K config agent_mcp perhaps 2>/dev/null && ! $K config agent_skills_list short 2>/dev/null && [ "$($K config agent_mcp) $($K config agent_skills_list) $($K config agent_tools)" = "off 1000 Bash,Read,Edit,Write,WebFetch,WebSearch,Skill" ]'
unset KFK_FAKE_SEEN
ok "flaky task escalated sonnet -> opus" '$K task show T-2 | grep -q "try 2: PASS | opus/high"'
ok "kfk task show says at which commit the task's branch began, and --json gives it" '$K task show T-1 | grep -qE "^WORKTREE: .*/wt/T1 \(made on branch kfk/T1, which began at [0-9a-f]{7}\)$" && [ "$($K task show T-1 --json | python3 -c "import json,sys; d=json.load(sys.stdin)[\"starts\"]; print(len(d), d[0][\"branch\"], len(d[0][\"commit\"]), d[0][\"git_dir\"].endswith(\"/repo/.git\"))")" = "1 kfk/T1 40 True" ]'
ok "agents ran on pool accounts, not the login" '[ "$($K task show T-1 --json | python3 -c "import json,sys; d=json.load(sys.stdin); print(d[\"id\"], d[\"parent\"], d[\"runs\"][0][\"task\"], d[\"runs\"][0][\"slot\"] != -1)")" = "T-1 M-1 T-1 True" ]'
ok "a label is accepted however it is typed" '$K task show t2 | grep -q "^T-2 " && $K task show 2 | grep -q "^T-2 " && $K task ls --kind milestone | grep -q "^M-1 "'
ok "worktree branch exists" 'git -C "$T/repo" rev-parse -q --verify kfk/T1 >/dev/null'
ok "task done runs the check" '$K task done M-1 --result "branch x" | grep -q "check passed"'
ok "report counts three runs" '$K report | grep -q "tasks passed: 2 (1 of them at the first try) in 3 agent runs"'
ok "how full the limits of the accounts were, as the agents were told, is kept with the hour" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select distinct win, high, last, resets from limits")" = "seven_day|20.0|20.0|1999999999.0" ]'
ok "report says how the sessions of the nodes went, and how many agent runs were compacted" '$K report > "$T/report.out" && grep -qE "^node +sessions +compacted in a turn +between turns +starts with +reads before its first step$" "$T/report.out" && awk "/^node +sessions /{seen=1; next} seen && /^cos +[0-9]+ +0 +0 /{found=1} END{exit !found}" "$T/report.out" && grep -qx "agent runs that were compacted: 0 of 3 (0 compactions)" "$T/report.out"'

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
ok "a dead runner's task goes back to the queue and its agent is stopped" '! $K wait T-6 > "$T/wait.out" 2>&1; WAITED=$?; for i in $(seq 100); do [ "$(sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "select status from runs order by id desc limit 1" 2>/dev/null)" = lost ] && break; sleep 0.2; done; [ $WAITED = 0 ] && grep -q "^T-6 TODO" "$T/wait.out" && ! kill -0 $AGENT 2>/dev/null && ! kill -0 $CLAUDE 2>/dev/null && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||attempts||coalesce(runner,\"-\") from tasks where label=\"T-6\"")" = todo0- ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status from runs order by id desc limit 1")" = lost ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select data from events where kind=\"requeued\" order by id desc limit 1")" = "runner died" ]'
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
# (what was killed is gone a moment after the signal, and only the session itself is this shell's to wait for)
for i in $(seq 100); do { for p in $WAITING; do kill -0 $p 2>/dev/null && echo there; done; } | grep -q there || break; sleep 0.1; done
ok "the session and the command that waited are gone; the loop, its runner and the agent are not" '! { for p in $WAITING $SESSION; do kill -0 $p 2>/dev/null && echo there; done; } | grep -q there && kill -0 $LOOP && kill -0 $RUNNER && kill -0 $AGENT && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status from tasks where label=\"T-7\"")" = running ]'
# a second `kfk exec` on the ticket joins the work that is going on: it does not end, and does not say how
# things stand, while an agent is at it
$K exec M-2 > "$T/exec-joined.out" 2>&1 &
JOINED=$!; sleep 3
ok "a second kfk exec on the ticket waits for the work that is going on" 'kill -0 $JOINED && ! grep -q "^M-2:" "$T/exec-joined.out" && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select count(*) from runs where status=\"running\"")" = 1 ]'
$K task pause T-7 --stop >/dev/null; $K task cancel T-7 >/dev/null
ok "and both loops end by themselves when nothing is left for them" 'wait $JOINED; grep -q "^M-2: 1/1 done" "$T/exec-joined.out" && { for i in $(seq 50); do kill -0 $LOOP 2>/dev/null || break; sleep 0.2; done; ! kill -0 $LOOP 2>/dev/null; } && ! kill -0 $AGENT 2>/dev/null'
# a ticket closed by hand with work left open under it: exec does not run that work, and does not count it; and
# the ticket above can then be closed
$K task add "in parts, closed early" --parent M-2 --spec x --dod y --check true >/dev/null
for part in a b; do $K task add "part $part" --parent T-8 --class mech --spec "write good" --dod d --check "grep -q good out.txt" >/dev/null; done
$K task add "the rest" --parent M-2 --class mech --spec "write good" --dod d --check "grep -q good out.txt" >/dev/null
ok "what is left open under a closed ticket is neither run nor counted" '$K task done T-8 --force | grep -q "^T-8 done" && $K exec M-2 > "$T/exec-closed.out" && grep -q "^M-2: 2/2 done, 0 failed, 0 blocked, 2 under a closed ticket and not counted" "$T/exec-closed.out" && grep -qE "^T-8.1 +todo, closed above" "$T/exec-closed.out" && grep -q "all of it done" "$T/exec-closed.out" && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select group_concat(status) from tasks where label in (\"T-8.1\",\"T-8.2\",\"T-9\")")" = todo,todo,done ]'
# M-2 is in a git repository: the branch it was integrated on goes on record, at the commit it is at
ok "the summary of a milestone in a git repository names the command that puts its branch on record" 'grep -qF "all of it done: integrate, then kfk task branch M-2 <branch> --repo $REPO and kfk task done M-2" "$T/exec-closed.out"'
git -C "$REPO" branch feat/m2
ok "kfk task branch puts the branch of a milestone on record, and names the tasks whose commits it does not hold" '$K task branch M-2 feat/m2 > "$T/branch.out" 2> "$T/branch.err" && grep -qxF "M-2: feat/m2 at $(git -C "$REPO" rev-parse feat/m2 | cut -c1-7) in $REPO is on record" "$T/branch.out" && grep -qF "kfk: note: feat/m2 does not hold every commit of T-" "$T/branch.err"'
git -C "$REPO" branch -f feat/m2 "$(git -C "$REPO" -c user.email=t@t -c user.name=t commit-tree -p feat/m2 -m later "feat/m2^{tree}")"
ok "kfk task show says the branch, and that it has moved since; --json gives it" '$K task show M-2 | grep -qE "^BRANCH: feat/m2 at [0-9a-f]{7} in $REPO; it is at [0-9a-f]{7} now \(kfk task branch M-2 feat/m2 --repo $REPO puts that on record\)" && [ "$($K task show M-2 --json | python3 -c "import json, sys; b, = json.load(sys.stdin)[\"branches\"]; print(b[\"branch\"], b[\"repo\"])")" = "feat/m2 $REPO" ]'
ok "kfk land lists the milestone with what it waits for, and sends nothing" '$K land | grep -qE "^  not yet    M-2  feat/m2 at [0-9a-f]{7} \| " && git clone -q --bare "$REPO" "$T/origin.git" && git -C "$REPO" remote add origin "$T/origin.git" && git -C "$REPO" fetch -q origin && git -C "$T/origin.git" for-each-ref > "$T/refs.1" && $K land M-2 > "$T/land.out" && grep -qF "its own check has not passed: kfk task done M-2" "$T/land.out" && $K land --json | python3 -c "import json, sys; r, = json.load(sys.stdin)[\"repos\"]; print(r[\"rows\"][0][\"state\"])" | grep -qx "not-yet" && ! $K land T-5 2>/dev/null && git -C "$T/origin.git" for-each-ref | cmp - "$T/refs.1" && git -C "$REPO" remote remove origin'
ok "a branch that is not there is refused, and one on record is taken off with an empty name" '! $K task branch M-2 "feat/m2~0" 2> "$T/branch.err" && grep -qF "has no branch feat/m2~0" "$T/branch.err" && $K task branch M-2 "" | grep -qxF "M-2: feat/m2 in $REPO is on record no longer" && ! $K task show M-2 | grep -q "^BRANCH"'
ok "and the ticket above it closes without being forced" '$K task done M-2 | grep -q "^M-2 done"'
# GitHub is asked through gh: this one knows one login, and has acme/app without the branch
printf '#!/bin/bash\necho "$*" >> %s/gh.args\ncase "$*" in\n  "auth token --user me "*) echo tok-of-me;;\n  *" user") echo "{\\"login\\":\\"me\\"}";;\n  *" repos/acme/app") echo "{\\"full_name\\":\\"acme/app\\",\\"default_branch\\":\\"main\\",\\"private\\":true,\\"permissions\\":{\\"push\\":true}}";;\n  *"/pulls?"*) echo "[]";;\n  *"/heads/feat/m2") echo "gh: Not Found (HTTP 404)" >&2; exit 1;;\n  *) echo "{\\"object\\":{\\"sha\\":\\"0123456\\"}}";;\nesac\n' "$T" > "$T/gh"; chmod +x "$T/gh"
mine() { env -u KFK_SEAT -u KFK_TASK -u CLAUDECODE -u CLAUDE_CODE_CHILD_SESSION -u KFK_IN_SESSION KFK_GH="$T/gh" "$K" "$@"; }
git -C "$REPO" remote add origin "$T/origin.git"; git -C "$REPO" fetch -q origin; git -C "$REPO" remote set-url origin https://github.com/acme/app.git; $K task branch M-2 feat/m2 > /dev/null 2>&1
ok "GitHub is asked as a login that is named for it, which a session cannot do" '! mine land --github 2> "$T/gh.err" && grep -qF "kfk config land_as" "$T/gh.err" && ! CLAUDECODE=1 $K config land_as acme=me 2> "$T/gh.err" && grep -qF "in a terminal of their own" "$T/gh.err" && ! mine config land_as acne=me 2> /dev/null && [ -z "$($K config land_as)" ] && mine config land_as acme=me | grep -qxF "  acme/app  sent as me"'
ok "kfk land says as whom, and what GitHub has of it only with --github" '$K land | grep -qF -- "$REPO -> acme/app" && [ ! -e "$T/gh.args" ] && mine land --github > "$T/land.out" && grep -qF ", sent as me" "$T/land.out" && grep -qxF "             GitHub: the branch is not there yet" "$T/land.out" && ! grep -v "^auth token --user me \|--method GET " "$T/gh.args"'
ok "a repository is kept out by a session too, and is not asked about then" 'mv "$T/gh.args" "$T/gh.asked" && CLAUDECODE=1 $K config land_as acme/app=no | grep -qxF "  acme/app  stays out" && mine land --github | grep -qF ", stays out" && [ ! -e "$T/gh.args" ] && $K config land_as --unset > /dev/null'
$K task branch M-2 "" > /dev/null; git -C "$REPO" remote remove origin

# rotation: o1's account reaches its limit -> diwan moves it to another account, session kept. What is on record
# says it is at 99%, and so does the account when diwan asks it (on o1's model): a node is moved on what its
# account answers, and what is on record alone is not enough (the account of a slot is tok-a, tok-b, tok-c)
tok() { echo "tok-$(echo abc | cut -c$(( $1 + 1 )))"; }
S=$(sqlite3 "$KFK_HOME/kfk.db" "select slot from seats where seat='o1'"); SID=$(sqlite3 "$KFK_HOME/kfk.db" "select sid from seats where seat='o1'")
echo "$(tok $S) sonnet full" > "$KFK_FAKE_ANSWERS"
sqlite3 "$KFK_HOME/kfk.db" "update accounts set windows='{\"seven_day\":{\"util\":99.0,\"reset\":1999999999,\"status\":null}}', probed='{}' where slot=$S; insert into accounts(slot,label) values(2,'c@x')"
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
ok "and the account it left was asked, and said that it is full" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select json_extract(probed, \"\$.sonnet.state\") from accounts where slot=$S")" = full ]'
rm "$KFK_FAKE_ANSWERS"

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
ok "in which the task is run, and what there was is kept" '$K task reopen $BROKEN >/dev/null && $K run $BROKEN >/dev/null 2>&1 && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||\" \"||result from tasks where label=\"$BROKEN\"" | cut -d, -f1)" = "done branch kfk/$SLUG-2" ] && git -C "$KFK_HOME/wt/$SLUG-2" status >/dev/null && $K task show $BROKEN | grep -qE "^WORKTREE: $KFK_HOME/wt/$SLUG-2 \(made on branch kfk/$SLUG-2, which began at [0-9a-f]{7}\)$" && ! $K task new-worktree $BROKEN 2>/dev/null && [ "$(ls "$KFK_HOME/wt/$SLUG")$(cat "$KFK_HOME/wt/$SLUG/mine.txt")" = mine.txtkept ]'
$K task done $MS >/dev/null

# a check that says "not yet" is run again without an agent; a doubtful check is said, not refused
$K config check_retry_s 1 >/dev/null
$K task add "lands later" --kind milestone --owner o1 --spec s --dod d --check true >/dev/null
MS=$(sqlite3 "$KFK_HOME/kfk.db" "select label from tasks order by id desc limit 1")
LATER=$($K task add "waits for CI" --parent $MS --class mech --spec "write good" --dod d --check "[ -e $T/settled ] || { touch $T/settled; exit 75; }" | cut -d' ' -f1)
ok "a check that says not yet is run again, without the agent" '$K run $LATER >/dev/null 2>&1 && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select count(*)||status from runs where task=(select id from tasks where label=\"$LATER\")")" = 1pass ]'
ok "a doubtful check is said on stderr, and the task is added" 'out=$($K task add "always fails" --parent $MS --class mech --spec s --dod d --check false 2>"$T/doubt.err") && echo "$out" | grep -qx "T-[0-9.]*" && grep -q "always fails: every attempt would climb the ladder" "$T/doubt.err"'
# A review says what it reads (--reviews). kfk counts the rounds of review of that work by the verdicts its reviews
# have given, whichever task gave them, and says where the work stands once that matters. It refuses nothing: what
# happens after a third "changes asked" is decided by cos or the owner.
PIECE=$($K task add "the importer" --parent $MS --class mech --spec s --dod d --check true | cut -d' ' -f1)
rev() { $K task add "review $1" --parent $MS --class mech --spec "read it" --dod d --check "$2" --reviews $PIECE 2> "$T/review-$1.err" | cut -d' ' -f1; }
CHANGES='echo "CHANGES: two findings" >&2; exit 69'
REV1=$(rev 1 "$CHANGES"); REV2=$(rev 2 "$CHANGES"); REV3=$(rev 3 true)
ok "the first two reviews of a piece of work are full ones; a third is told that it only checks the findings before it" '[ -n "$REV1" ] && [ ! -s "$T/review-1.err" ] && [ ! -s "$T/review-2.err" ] && grep -qx "kfk: note: $REV3: $PIECE has its 2 full reviews: this one only checks that the findings before it were mended (its spec names them)" "$T/review-3.err"'
$K run $REV1 > /dev/null 2>&1
ok "a review whose check says 69 asks for changes: it is set aside at once, uncounted, and waits for nobody but its orchestrator" '[ "$($K task show $REV1 --json | python3 -c "import json, sys; t = json.load(sys.stdin); print(t[\"status\"], t[\"attempts\"], t[\"asks_owner\"], t[\"reviews\"], t[\"result\"][:46])")" = "blocked 0 False $PIECE changes asked (exit 69): CHANGES: two findings" ]'
# (opened again after the mend, it asks again: one more round, as a new review would be)
$K task reopen $REV1 > /dev/null 2> "$T/reopen-1.err"; $K run $REV1 > /dev/null 2>&1; $K run $REV2 > /dev/null 2>&1
REV4=$(rev 4 true)
ok "once changes were asked three times, a further review is told that there is no further round, and so is one that is opened again" '[ ! -s "$T/reopen-1.err" ] && grep -qx "kfk: note: $REV4: changes were asked 3 times on $PIECE: no further round. What happens next is decided above its orchestrator (M-<m> ask: ...)" "$T/review-4.err" && $K task reopen $REV2 2>&1 >/dev/null | grep -q "^kfk: note: $REV2: changes were asked 3 times on $PIECE: no further round"'
ok "a review says what it reads and how the rounds stand, and what is reviewed says by which tasks" '$K task show $REV2 | grep -qx "REVIEWS: $PIECE | rounds of review so far: 3, changes asked in 3" && $K task show $PIECE | grep -qx "REVIEWED BY: $REV1,$REV2,$REV3,$REV4 | rounds of review so far: 3, changes asked in 3"'
ok "a task is made a review with reviews=<ticket>, and none again with no value; never one of itself" '$K task set $LATER reviews=$PIECE 2> "$T/review-set.err" | grep -qx "$LATER updated" && grep -q "^kfk: note: $LATER: changes were asked 3 times on $PIECE" "$T/review-set.err" && $K task show $LATER | grep -q "^REVIEWS: $PIECE " && $K task set $LATER reviews= > /dev/null && ! $K task show $LATER | grep -q "^REVIEWS" && ! $K task set $PIECE reviews=$PIECE 2> /dev/null'
ok "kfk report says what the reviews took, and which piece of work was sent back three times" '$K report | grep -q "^reviews (tasks added with --reviews): 3 runs, .* of 1 piece(s) of work | most rounds: $PIECE (3) | changes asked 3 times or more: $PIECE\$"'
# A review that passes is an agent run, and no task that passed.
$K run $REV3 > /dev/null 2>&1; WORK=$(sqlite3 "$KFK_HOME/kfk.db" "select count(distinct r.task) from runs r join tasks t on t.id=r.task where r.status='pass' and t.reviews is null")
ok "kfk report and kfk status count tasks, not the reviews that passed" '[ "$($K task show $REV3 --json | python3 -c "import json, sys; print(json.load(sys.stdin)[\"status\"])")" = done ] && [ "$WORK" -gt 0 ] && $K report | grep -q "^tasks passed: $WORK (" && $K status | grep -q "^last 24h: $WORK tasks passed in "'
ok "the period of kfk report begins with a whole hour" '$K report | head -1 | grep -qE "^since [0-9-]+ [0-9]{2}:(00|15|30|45) \(1 days\)" && $K report -d 90 | head -1 | grep -qE " 00:00 \(13 weeks with this one, from Monday\)"'
$K task cancel $MS >/dev/null; $K config check_retry_s 120 >/dev/null

if [ "$PGBIN" ]; then
# the log archive. The keeper archives too, every round, and would get to a new line before the command that is
# checked here: it is stopped for these checks
$K diwan stop >/dev/null
mkdir -p "$T/claude/p" && printf '{"type":"user","timestamp":"2026-11-22T09:00:00.000Z"}\nnot json\n{"partial":' > "$T/claude/p/sess-1.jsonl"
$K config claude_projects "$T/claude" >/dev/null
ok "logs init" '$K logs init | grep -q "log archive ready"'
ok "logs sync archives sessions and agent streams" '$K logs sync | grep -qE "archived [1-9][0-9] new lines" && $K logs status | grep -q "oldest line 2026-11-22"'
printf '"x"}\n' >> "$T/claude/p/sess-1.jsonl"
ok "logs sync is incremental" '$K logs sync | grep -q "archived 1 new lines .* from 1 of"'
ok "an archived file reads back after it is gone from disk" 'rm "$T/claude/p/sess-1.jsonl" && $K logs cat "$T/claude/p/sess-1.jsonl" | grep -q "\"partial\": *\"x\"" && ! $K logs cat /no/such/file 2>/dev/null'
$K diwan start >/dev/null
else echo "skip the log archive checks: no PostgreSQL (set KFK_PG_BIN)"; fi
# A change of the settings file reaches a kfk that is already running: a runner reads the ladder again for every
# attempt. Here the check of a task writes another ladder between its first attempt and its second. (The file is
# put in place whole, as kfk does it: the keeper reads it every round, and must never find half of one.)
cp "$KFK_HOME/settings.json" "$T/settings.before"
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m["ladder_mech"] = "haiku:low opus:max"; json.dump(m, open(sys.argv[2], "w"))' "$KFK_HOME/settings.json" "$T/settings.ladder"
$K task add "its settings change" --kind milestone --owner o1 --spec s --dod d --check true >/dev/null
MS=$(sqlite3 "$KFK_HOME/kfk.db" "select label from tasks order by id desc limit 1")
SEEN=$($K task add "climbs the ladder that is written meanwhile" --parent $MS --class mech --spec "FLAKY write good" --dod d --check "grep -q good out.txt || { cp $T/settings.ladder $KFK_HOME/settings.json.e2e && mv $KFK_HOME/settings.json.e2e $KFK_HOME/settings.json; exit 1; }" | cut -d' ' -f1)
ok "a change of the settings file reaches a runner that is at work" '$K run $SEEN >/dev/null 2>&1 && $K task show $SEEN | grep -q "try 1: FAIL | haiku/low" && $K task show $SEEN | grep -q "try 2: PASS | opus/max" && [ "$(named ladder_mech)" = "\"haiku:low opus:max\"" ]'
ok "and --unset leaves the file as it was before" '$K config ladder_mech --unset >/dev/null && cmp -s "$KFK_HOME/settings.json" "$T/settings.before"'
$K task done $MS >/dev/null
# A file that is broken under a fleet that is running. A kfk that starts then stops, and the process of an attempt
# is such a kfk, as is the runner of a task: so while the file cannot be read a runner begins no attempt, and an exec
# loop starts no runner. The runner waits, its task says what it waits for, and it goes on by itself when the file
# is right: a file that is broken for a moment (an editor that writes in place, a slip of the hand) leaves no task
# set aside for the owner to find. (It waits as well when the file breaks just after it has looked and the
# attempt's own kfk stops on it; only a file that is right again by the time the runner sees that sets the task
# aside, its try not counted. The unit tests of the runner have both.) The runner's own process goes on with the
# settings as it last read them, and says so once. Here the check of a task breaks the file when the first attempt
# has failed (it is put in place whole, as above), and `kfk run` waits for that task in the background.
# The keeper is stopped for this: every round of it would fail, after which it waits a minute; and one that was in
# the middle of a round at that moment would say what the runner says, a second time.
# From here until the good file is back it is $RIGHT, for cleanup; and the runner is $RUNNER.
cp "$KFK_HOME/settings.json" "$T/settings.right"; RIGHT=$T/settings.right
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m["nope"] = 1; json.dump(m, open(sys.argv[2], "w"))' "$KFK_HOME/settings.json" "$T/settings.nope"
BREAK="cp $T/settings.nope $KFK_HOME/settings.json.e2e && mv $KFK_HOME/settings.json.e2e $KFK_HOME/settings.json"
NOPE="$KFK_HOME/settings.json: unknown setting \"nope\" (kfk config lists them). Put it right, or move it away to start from the defaults"
RUNG1=$($K config ladder_mech | cut -d' ' -f1 | tr : /); RUNG2=$($K config ladder_mech | cut -d' ' -f2 | tr : /)   # as a run names them
$K diwan stop >/dev/null
$K task add "its settings file is broken" --kind milestone --owner o1 --spec s --dod d --check true >/dev/null
MS=$(sqlite3 "$KFK_HOME/kfk.db" "select label from tasks order by id desc limit 1")
WAITS=$($K task add "its check breaks the settings file" --parent $MS --class mech --spec "FLAKY write good" --dod d --check "grep -q good out.txt || { $BREAK; exit 1; }" | cut -d' ' -f1)
$K run $WAITS > "$T/waits.out" 2>&1 &
RUN=$!
# (until the task says that it waits; a kfk run that ends first, as one of before did that set the task aside, ends this)
for i in $(seq 240); do [ "$(sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "select substr(result, 1, 9) from tasks where label=\"$WAITS\"" 2>/dev/null)" = "waiting: " ] && break; kill -0 $RUN 2>/dev/null || break; sleep 0.25; done
RUNNER=$(sqlite3 "$KFK_HOME/kfk.db" "select runner from tasks where label=\"$WAITS\"")
# Caught here: a runner that begins the attempt all the same (its process stops on the file, and each one it begins
# is ended as an error that is not counted), and a wait that does not say what it is for.
ok "a runner that cannot begin an attempt because the settings file is broken waits, and its task names the file and what is wrong in it" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||\" \"||result from tasks where label=\"$WAITS\"")" = "running waiting: $NOPE" ] && kill -0 $RUN && kill -0 $RUNNER'
# Caught here: a second attempt begun or counted before the file is right, and a runner that says more than once
# (or never) that it goes on with the settings it read last. (Before the file is broken again below: a waiting
# runner says it again of every new state of the file.)
ok "the failed attempt is counted and no second one is begun, and the runner has said once that it goes on with the settings as it last read them" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select attempts from tasks where label=\"$WAITS\"")" = 1 ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select group_concat(attempt||status) from runs where task=(select id from tasks where label=\"$WAITS\")")" = 1fail ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select count(*) from events where kind=\"settings\"")" = 1 ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select data from events where kind=\"settings\"")" = "$NOPE; until then the settings are as they were last read" ]'
# A node whose session ends meanwhile cannot put that on record: it is a kfk too. It does not end over it: its
# window would go with it, and with the last window the tmux session, in which the keeper restarts nothing. It says
# so in its window, once, and tries again every five seconds. (The file is broken once more, whole: the check stands
# by itself.)
eval "$BREAK"; ENDED=$(sqlite3 "$KFK_HOME/kfk.db" "select pid from seats where seat='cos'"); kill "$ENDED"
for i in $(seq 80); do pane | grep -q "That cannot be put on record yet" && break; sleep 0.25; done
pane | grep -F "[kfk] node cos exited (" > "$T/exit-said.out"; AT=$(sed -n 's/.*) at \([0-9:]*\)\. That cannot be put on record yet: .*/\1/p' "$T/exit-said.out")
ok "a node whose session ends while the settings file is broken keeps its window, and says there why that is not on record yet" 'tmux -L $KFK_TMUX_SOCKET list-windows -t "=kfk" -F "#{window_name}" | grep -qx cos && [ "$(wc -l < "$T/exit-said.out" | tr -d " ")" = 1 ] && [ -n "$AT" ] && grep -qF " at $AT. That cannot be put on record yet: $NOPE. kfk tries again every 5s, and this window stays." "$T/exit-said.out" && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select pid from seats where seat=\"cos\"")" = "$ENDED" ] && ! $K status >/dev/null 2>&1'
cp "$RIGHT" "$KFK_HOME/settings.json.e2e" && mv "$KFK_HOME/settings.json.e2e" "$KFK_HOME/settings.json" && RIGHT=
# With the file put right, nobody runs the task again: the runner looks again within a second and a half, and the
# same `kfk run` goes on to the second attempt, on the second rung of the ladder, which passes. Caught here: a task
# that is left blocked for the owner, and a try or a rung spent on the wait. That nothing of the wait is left in the
# task's result is what the owner sees, but it catches nothing: an attempt takes the wait off as it begins, and a pass
# writes its own result. A runner that does not take its wait off is caught by the unit test whose task is paused
# while its runner waits (no attempt begins there when the file is right).
for i in $(seq 240); do kill -0 $RUN 2>/dev/null || break; sleep 0.25; done
ok "with the file put right, the same kfk run goes on by itself, and passes at try 2 on the second rung of the ladder" '! kill -0 $RUN 2>/dev/null && wait $RUN && grep -q "try 1: FAIL | $RUNG1 " "$T/waits.out" && grep -q "try 2: PASS | $RUNG2 " "$T/waits.out" && ! grep -q "try 3" "$T/waits.out" && grep -q "^$WAITS DONE | " "$T/waits.out"'
ok "and the task is done, with nothing of the wait left in its result" '$K task ls --parent $MS | grep -qE "^$WAITS +$MS +done +[^ ]+ +mech +2/3 " && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select count(*) from runs where task=(select id from tasks where label=\"$WAITS\")")" = 2 ] && ! sqlite3 "$KFK_HOME/kfk.db" "select result from tasks where label=\"$WAITS\"" | grep -q waiting'
$K task done $MS >/dev/null
for i in $(seq 120); do pane | grep -qF " at $AT. diwan restarts it" && break; sleep 0.25; done
ok "and the node puts its exit on record, and says in its window what it always says" 'pane | grep -F "[kfk] node cos exited (" | grep -qF " at $AT. diwan restarts it; by hand: kfk up" && [ -z "$(sqlite3 "$KFK_HOME/kfk.db" "select pid from seats where seat=\"cos\"")" ] && $K status | grep -qE "^cos +dead"'
ok "kfk status --json says of that node that it is to run, and that it is dead, as the table does" '$K status | grep -qE "^cos +dead" && [ "$($K status --json | python3 -c "import json,sys; print(*[(s[\"state\"], s[\"node\"]) for s in json.load(sys.stdin)[\"seats\"] if s[\"seat\"] == \"cos\"][0])")" = "up dead" ]'
# An exec loop starts no runner while the file cannot be read: the runner would stop on the file at once, and the
# loop would take it for dead, start it again, and after three deaths set its task aside (within about a second).
# The second task of a ticket depends on the first, whose agent is at work (SLOW) when the file is broken; that agent
# is then let finish (its sleep is ended: no kfk command can end it while the file is broken), so that the second is
# ready while the file is broken. The keeper is still stopped; the loop is $LOOP for cleanup.
cp "$KFK_HOME/settings.json" "$T/settings.right"; RIGHT=$T/settings.right
$K task add "exec meets a broken settings file" --kind milestone --owner o1 --spec s --dod d --check true >/dev/null
MS=$(sqlite3 "$KFK_HOME/kfk.db" "select label from tasks order by id desc limit 1")
AT_WORK=$($K task add "at work when the file breaks" --parent $MS --class mech --spec "SLOW write good" --dod d --check "grep -q good out.txt" | cut -d' ' -f1)
READY=$($K task add "ready while the file is broken" --parent $MS --class mech --spec "write good" --dod d --check "grep -q good out.txt" --dep $AT_WORK | cut -d' ' -f1)
$K exec $MS > "$T/exec-broken.out" 2>&1 &
EXEC=$!
for i in $(seq 120); do AGENT=$(sqlite3 "$KFK_HOME/kfk.db" "select pid from runs where status=\"running\" and pid is not null"); [ -n "$AGENT" ] && break; sleep 0.5; done
SLEEP=; for i in $(seq 600); do CLAUDE=$(pgrep -P $AGENT | head -1); [ -n "$CLAUDE" ] && SLEEP=$(pgrep -P $CLAUDE -x sleep); [ -n "$SLEEP" ] && break; sleep 0.1; done
LOOP=$(ps -o ppid= -p "$(sqlite3 "$KFK_HOME/kfk.db" "select runner from tasks where label=\"$AT_WORK\"")" | tr -d " ")
eval "$BREAK"; kill $SLEEP
for i in $(seq 240); do [ "$(sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "select status from tasks where label=\"$AT_WORK\"" 2>/dev/null)" = done ] && break; sleep 0.25; done; sleep 3
# Caught here: a runner started for the task that is ready (it dies, a death is counted, the task goes back to
# todo and is started again, and after three it is blocked and the loop ends).
ok "while the settings file is broken, kfk exec starts no runner for a task that is ready, and counts no death against it" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select status from tasks where label=\"$AT_WORK\"")" = done ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||deaths||coalesce(runner,\"-\") from tasks where label=\"$READY\"")" = todo0- ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select count(*) from runs where task=(select id from tasks where label=\"$READY\")")" = 0 ] && kill -0 $LOOP && kill -0 $EXEC'
cp "$RIGHT" "$KFK_HOME/settings.json.e2e" && mv "$KFK_HOME/settings.json.e2e" "$KFK_HOME/settings.json" && RIGHT=
for i in $(seq 240); do kill -0 $EXEC 2>/dev/null || break; sleep 0.25; done
# Caught here: a loop that ends while the task waits, or does not start it once the file is right.
ok "with the file put right, the same kfk exec starts it, and the ticket is done" '! kill -0 $EXEC 2>/dev/null && wait $EXEC && grep -q "^$MS: 2/2 done, 0 failed, 0 blocked" "$T/exec-broken.out" && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select status||deaths from tasks where label=\"$READY\"")" = done0 ]'
$K task done $MS >/dev/null
# The keeper restarts cos, whose exit is on record (above), at its next round. It is not running here, and after a
# round that failed it would wait a minute: the node is started by hand, which starts the keeper again as well.
($K up > "$T/up-again.out" 2>&1 < /dev/null) & drawn $!
ok "kfk up starts the node again in the window it kept, and the keeper" '$K status | grep -qE "^cos +up" && [ "$(tmux -L $KFK_TMUX_SOCKET list-windows -t "=kfk" -F "#{window_name}" | grep -cx cos)" = 1 ] && grep -q "^diwan started" "$T/up-again.out" && $K diwan | grep -q running && ! grep -q "a number, or" "$T/up-again.out"'
$K diwan once >/dev/null; $K status >/dev/null; $K status --json >/dev/null; $K report >/dev/null; $K seat ls >/dev/null; $K task ls >/dev/null; $K config >/dev/null
ok "web starts and serves the overview" '$K web start | grep -qE "web (started|already running)" && sleep 1 && curl -sf http://127.0.0.1:$PORT/ | grep -q "Needs you" && curl -sf http://127.0.0.1:$PORT/goals | grep -q "ship it" && curl -sf "http://127.0.0.1:$PORT/goals?open=*" | grep -q "milestone one" && curl -sf http://127.0.0.1:$PORT/node/cos | grep -q "data-term=\"cos\""'
ok "a page says which kfk serves it, by the number kfk --version prints" 'curl -sf http://127.0.0.1:$PORT/ | grep -qF "<p class=\"release\">v$($K --version | cut -d" " -f2)</p>"'
ok "a web terminal types into the node, both ways" '[ "$("$(dirname "$KFK_CLAUDE")/ws-type" $PORT cos "cos.settings.json" typed-in-the-web)" = typed ] && tmux -L $KFK_TMUX_SOCKET capture-pane -p -t "=kfk:=cos" | grep -q typed-in-the-web'
# Another window comes to cos's place in the fleet's session, as tmux's window menu can have it: a session keeps to a
# window by its place, so tmux itself would go on, with the other window under the name of cos.
SWAP="tmux -L $KFK_TMUX_SOCKET swap-window -d -s =kfk:=cos -t =kfk:=beside"
tmux -L "$KFK_TMUX_SOCKET" new-window -d -t "=kfk:" -n beside "echo not-of-cos; exec sleep 60"
ok "a web terminal ends when another window takes its node's place, and is sent nothing of it" '[ "$("$(dirname "$KFK_CLAUDE")/ws-type" $PORT cos typed-in-the-web typed-before-the-swap "$SWAP" not-of-cos)" = closed ] && tmux -L $KFK_TMUX_SOCKET capture-pane -p -t "=kfk:=beside" | grep -qx not-of-cos && grep -q "terminal \"cos\": tmux showed another window" "$KFK_HOME/log/web.log"'
$SWAP; tmux -L "$KFK_TMUX_SOCKET" kill-window -t "=kfk:=beside"
ok "the terminal leaves the fleet as it found it" 'sleep 1; [ "$(tmux -L $KFK_TMUX_SOCKET list-sessions -F "#{session_name}" | grep -c .)" = 1 ] && $K status | grep -qE "^cos +up" && [ "$(tmux -L $KFK_TMUX_SOCKET show-options -t "=kfk" -v mouse 2>/dev/null)" != on ]'
ok "a terminal is refused to another site and when switched off" '[ "$(curl -s -o /dev/null -w "%{http_code}" -H "Origin: https://evil.example" http://127.0.0.1:$PORT/ws/node/cos)" = 403 ] && $K config web_shell off >/dev/null && curl -s http://127.0.0.1:$PORT/ws/node/cos | grep -q "turned off" && $K config web_shell on >/dev/null'
ok "web serves a run with its transcript" 'curl -sf http://127.0.0.1:$PORT/run/1 | grep -q "did it"'
W=http://127.0.0.1:$PORT
ICON="/assets/kfk.svg?v=$($K --version | awk '{print $2}')"
ok "a page names the icon of its tab at an address that carries the release, and it is the drawing that stands beside the name" 'curl -sf $W/ | grep -qF "<link rel=\"icon\" type=\"image/svg+xml\" sizes=\"any\" href=\"$ICON\">" && [ "$(curl -s -o /dev/null -w "%{http_code} %{content_type}" "$W$ICON")" = "200 image/svg+xml" ] && curl -sf $W/ | grep -qF "$(curl -sf "$W$ICON")"'
ok "goals, board, grid and agents each have a page" 'curl -sf $W/goals | grep -q "id=\"n-G-1\"" && curl -sf "$W/board?levels=4" | grep -q "part two" && curl -sf $W/grid | grep -q "data-label=\"T-4.2\"" && curl -sf $W/agents | grep -q "agent slots in use" && curl -sf $W/part/item/T-4.1 | grep -q "it says good"'
ok "the Analytics page counts what the fleet did, by the period in its address" 'curl -sf "$W/analytics?days=1" | grep -q "id=\"days-1\" href=\"/analytics?days=1\" aria-current=\"true\"" && curl -sf $W/part/analytics | tr "\n" " " | grep -q "id=\"values-tasks\".*<tr data-at=\"[0-9]*\">.*id=\"values-tokens\"" && curl -sf $W/assets/analytics.js | grep -q ch-tip'
ok "the goals tree sends what is open, and the rest when it is asked for" '! curl -sf $W/goals | grep -q "milestone one" && curl -sf $W/goals | grep -q "href=\"/goals?open=G-1#n-G-1\"" && curl -sf "$W/goals?open=G-1" | grep -q "milestone one" && curl -sf "$W/part/kids/G-1" | grep -q "id=\"n-M-1\"" && [ "$(curl -s -o /dev/null -w "%{http_code}" $W/part/kids/T-999)" = 404 ]'
ok "the grid is filtered, sorted and cut by the server" '[ "$(curl -sf "$W/grid?q=part+two" | grep -o "<tr data-label=\"[^\"]*\"" | tr "\n" " ")" = "<tr data-label=\"T-4\" <tr data-label=\"T-4.2\" " ] && [ "$(curl -sf "$W/grid" | grep -o "<tr data-label=" | wc -l | tr -d " ")" -gt 5 ] && curl -sf "$W/grid?sort=0&dir=desc&n=1" | grep -q "The first 1 of" && curl -sf "$W/grid?sort=0&n=1" | grep -q "<tr data-label=\"G-1\">" && curl -sfI "$W/part/grid?q=part+two&sort=0" | grep -qi "^x-kfk-address: /grid?q=part%20two&sort=0"'
ok "a ticket is paused and resumed from a page" 'curl -sf -X POST -H "Origin: $W" -H "HX-Request: true" $W/item/M-1/pause | grep -q "M-1 paused" && $K task show M-1 | grep -q "paused" && curl -sf -X POST -H "Origin: $W" -H "HX-Request: true" $W/item/M-1/resume | grep -q "M-1 resumed" && ! $K task show M-1 | grep -q "paused"'
ok "and from nowhere else" '[ "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "HX-Request: true" $W/item/M-1/pause)" = 403 ] && [ "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "Origin: https://evil.example" -H "HX-Request: true" $W/item/M-1/pause)" = 403 ] && $K config web_actions off >/dev/null && [ "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "Origin: $W" -H "HX-Request: true" $W/item/M-1/pause)" = 403 ] && $K config web_actions on >/dev/null && ! $K task show M-1 | grep -q "paused"'
# a number setting from the Settings page: only with its own switch on, only within what a page may set, and on record
SET=(-X POST -H "Origin: $W" -H "HX-Request: true")
ok "the Settings page changes no setting as kfk is installed, and says which command lets it" '[ "$($K config web_settings)" = off ] && [ "$(curl -s -o "$T/set.off" -w "%{http_code}" "${SET[@]}" --data value=4 $W/setting/max_attempts/set)" = 403 ] && grep -qF "(kfk config web_settings on)" "$T/set.off" && [ "$($K config max_attempts)" = 3 ] && ! curl -sf $W/settings | grep -q "<input"'
ok "with the switch on a number is set from the page, and given its default again" '$K config web_settings on >/dev/null && [ "$(curl -sf $W/settings | grep -o "<input" | wc -l | tr -d " ")" = 27 ] && curl -sf "${SET[@]}" --data value=4 $W/setting/max_attempts/set | grep -qF "max_attempts is now 4 (it was 3)." && [ "$($K config max_attempts)" = 4 ] && grep -q "\"max_attempts\": 4" "$KFK_HOME/settings.json" && curl -sf "${SET[@]}" $W/setting/max_attempts/unset | grep -qF "max_attempts is at its default again, 3 (the file said 4)." && [ "$($K config max_attempts)" = 3 ] && ! grep -q max_attempts "$KFK_HOME/settings.json"'
ok "each change from the page is on record, and kfk diwan status lists it" '$K diwan status > "$T/set.events" && grep -qE "^  [0-9-]+ [0-9:]+ config max_attempts 4, set in the web view \(it was 3\)$" "$T/set.events" && grep -qE "^  [0-9-]+ [0-9:]+ config max_attempts at its default again \(3\), in the web view \(the file said 4\)$" "$T/set.events"'
ok "and from nowhere else, no number outside what a page may set, and no setting that is none of the numbers" '[ "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "HX-Request: true" --data value=4 $W/setting/max_attempts/set)" = 403 ] && [ "$(curl -s -o /dev/null -w "%{http_code}" -X POST -H "Origin: https://evil.example" -H "HX-Request: true" --data value=4 $W/setting/max_attempts/set)" = 403 ] && [ "$(curl -s -o /dev/null -w "%{http_code}" "${SET[@]}" --data value=1 $W/setting/max_attempts/set)" = 422 ] && [ "$(curl -s -o /dev/null -w "%{http_code}" "${SET[@]}" --data value=off $W/setting/web_shell/set)" = 404 ] && $K config web_settings --unset >/dev/null && [ "$(curl -s -o /dev/null -w "%{http_code}" "${SET[@]}" --data value=4 $W/setting/max_attempts/set)" = 403 ] && [ "$($K config max_attempts)" = 3 ] && ! grep -q "max_attempts\|web_settings" "$KFK_HOME/settings.json"'
ok "web stops" '$K web stop | grep -q "web stopped" && sleep 1 && ! curl -sf -m 2 http://127.0.0.1:$PORT/healthz >/dev/null'
# A node's session is replaced by a new one before it grows old, and the new one picks the work up from the store
# (docs/sessions.md). The fake claude runs no hooks: what Claude Code tells kfk at the end of a turn and after a
# compaction is told here by hand, as the node would (`hook <seat> <event>`, with what Claude Code says on standard
# input). The keeper is running, a round a second, and it is the keeper that starts the new session.
sid() { sqlite3 "$KFK_HOME/kfk.db" "select sid from seats where seat=\"$1\""; }
hook() { KFK_SEAT=$1 $K _hook "$2"; }
win() { tmux -L "$KFK_TMUX_SOCKET" capture-pane -p -J -S - -t "=kfk:=$1" | tr -d "\n"; }
# waits until the seat is on another session than $2, which is then there to be asked about. That is the keeper's
# doing, at the keeper's pace: a round takes longer on a slow machine and under coverage, and after a round that
# failed the keeper waits a minute. So the wait is a minute and a half, and where that was not enough, the end of
# the keeper's log says what it was doing, for whoever reads the check that fails next.
moved() { local n s; for n in $(seq 360); do s=$(sid "$1"); [ -n "$s" ] && [ "$s" != "$2" ] && return 0; sleep 0.25; done; echo "moved: $1 is on no new session after a minute and a half. The keeper's log ends:"; tail -n 12 "$KFK_HOME/log/diwan.log"; return 1; }
ok "a node is started with the hooks that tell kfk of its turns and its compactions" 'python3 -c "import json, sys; h = json.load(open(sys.argv[1]))[\"hooks\"]; sys.exit(sorted(h) != [\"PostToolUse\", \"PreCompact\", \"SessionStart\", \"Stop\", \"StopFailure\", \"UserPromptSubmit\"] or not h[\"Stop\"][0][\"hooks\"][0][\"command\"].endswith(\" _hook stop\") or h[\"SessionStart\"][0][\"matcher\"] != \"compact\")" "$KFK_HOME/nodes/cos.settings.json"'
N=$($K orch start); IDLE=$($K orch start)
MS=$($K task add "sessions" --kind milestone --owner "$N" --spec s --dod d --check true)
SLOW=$($K task add "slow one" --parent "$MS" --class mech --spec "SLOW write good" --dod d --check 'grep -q good out.txt')
sleep 1; S1=$(sid "$N")
ok "the end of a turn of a session that has not grown is let go, and what the node said is kept" '[ -n "$S1" ] && [ -z "$(echo "{\"last_assistant_message\":\"waiting for $MS\"}" | hook $N stop)" ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select said from seats where seat=\"$N\"")" = "waiting for $MS" ]'
ok "a hand-off that a node writes in a small session is kept, and the session goes on" 'KFK_SEAT=$N $K handoff "nothing in flight" | grep -q "^$N: hand-off kept (17 characters). This session goes on" && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select renew from seats where seat=\"$N\"")" = 0 ]'
# In the middle of a long turn no end of a turn comes: a session that has grown by then is told after a tool call.
sqlite3 "$KFK_HOME/kfk.db" "update seats set ctx=440000 where seat=\"$IDLE\""
ok "a session that is still below what a new one is given for is told nothing" '[ -z "$(echo "{\"tool_name\":\"Bash\"}" | hook $IDLE tool)" ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select renew from seats where seat=\"$IDLE\"")" = 0 ]'
sqlite3 "$KFK_HOME/kfk.db" "update seats set ctx=460000 where seat=\"$IDLE\""
ok "a node whose session grows in the middle of a turn is told once, and not for a tool call of an agent it started" '[ -z "$(echo "{\"agent_id\":\"a1\"}" | hook $IDLE tool)" ] && echo "{\"tool_name\":\"Bash\"}" | hook $IDLE tool | grep -q "this session is replaced by a new one when this turn ends (its context had reached 460k)" && [ -z "$(echo "{}" | hook $IDLE tool)" ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select renew from seats where seat=\"$IDLE\"")" = 1 ]'
# A model that takes less than kfk asks for compacts where it ends: its session is replaced with room to spare below
# that, whatever the setting says. The status line of the node says what its model takes.
# What a session has grown by is measured from its first step on the work: what it read to pick the work up (50k to
# 110k here) is not growth, and it is not replaced for that.
sqlite3 "$KFK_HOME/kfk.db" "update seats set ctx=null, renew=0, renew_why=null where seat=\"$IDLE\""
said() { echo '{"model":{"id":"claude-sonnet-5-6","display_name":"Sonnet"},"context_window":{"context_window_size":'$1',"current_usage":{"input_tokens":'$2'}}}'; }
said 200000 50000 | KFK_SEAT=$IDLE $K _statusline > /dev/null; said 200000 125000 | KFK_SEAT=$IDLE $K _statusline > /dev/null
ok "a session that has only read, on a model that takes 200k, is not replaced for what it read" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select window || \" \" || ctx || \" \" || ctx0 from seats where seat=\"$IDLE\"")" = "200000 125000 50000" ] && [ -z "$(echo "{\"tool_name\":\"Bash\"}" | hook $IDLE tool)" ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select renew from seats where seat=\"$IDLE\"")" = 0 ]'
KFK_SEAT=$IDLE $K task note "$MS" "read it: the slow one is not mine" > /dev/null; said 200000 144000 | KFK_SEAT=$IDLE $K _statusline > /dev/null
ok "nor before it has grown by 20k since its first step on the work" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select acted_ctx from seats where seat=\"$IDLE\"")" = 125000 ] && [ -z "$(echo "{\"tool_name\":\"Bash\"}" | hook $IDLE tool)" ]'
said 200000 146000 | KFK_SEAT=$IDLE $K _statusline > /dev/null
ok "a session on a model that takes 200k is replaced at 120k then, whatever node_fresh says" 'echo "{\"tool_name\":\"Bash\"}" | hook $IDLE tool | grep -q "(its context had reached 146k)"'
# A setting that is changed reaches a node at its next start. A node says with its status line what its Claude Code
# was started to compact at, and its session is replaced by that, whatever the setting and its model would allow.
sqlite3 "$KFK_HOME/kfk.db" "update seats set ctx=null, ctx0=null, acted_ctx=null, window=null, renew=0, renew_why=null where seat=\"$IDLE\""
said 1000000 50000 | KFK_SEAT=$IDLE CLAUDE_CODE_AUTO_COMPACT_WINDOW=200000 $K _statusline > /dev/null; KFK_SEAT=$IDLE $K task note "$MS" "still not mine" > /dev/null
said 1000000 125000 | KFK_SEAT=$IDLE CLAUDE_CODE_AUTO_COMPACT_WINDOW=200000 $K _statusline > /dev/null
ok "a node that was started to compact at 200k is replaced at 120k, whatever the setting is by now" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select cap || \" \" || window from seats where seat=\"$IDLE\"")" = "200000 1000000" ] && $K config orch_compact | grep -q 650000 && echo "{\"tool_name\":\"Bash\"}" | hook $IDLE tool | grep -q "(its context had reached 125k)"'
sqlite3 "$KFK_HOME/kfk.db" "update seats set ctx=null, ctx0=null, acted_ctx=null, cap=null, window=null, renew=0, renew_why=null where seat=\"$IDLE\""
# Claude Code compacts a long conversation that was left alone: between two turns the session goes on from the
# summary, which is asked to be short, and nothing is counted against it.
ok "a compaction between two turns leaves the session be, and asks for a summary to go on from" '[ -z "$(echo "{}" | hook $IDLE stop)" ] && echo "{}" | hook $IDLE precompact | grep -q "^kfk: this session goes on from this summary" && echo "{}" | hook $IDLE compact | grep -q "^kfk: this session was compacted while nothing ran in it, and goes on from the summary" && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select s.compactions || \" \" || s.renew || \" \" || x.idle_compactions from seats s join sessions x on x.sid=s.sid where s.seat=\"$IDLE\"")" = "0 0 1" ] && [ -z "$(echo "{}" | hook $IDLE stop)" ] && $K diwan | grep -q "compact $IDLE: between turns"'
ok "kfk fresh asks for a new session, which comes as the turn ends" '$K fresh $N | grep -q "^$N: asked for its hand-off as its turn ends" && $K fresh $N | grep -q "^$N: a new session is on its way already" && [ "$(sid $N)" = "$S1" ] && ! $K fresh o9 2>/dev/null'
ok "at the end of its turn the node is asked for its hand-off, with what its session still has running" 'echo "{\"background_tasks\":[{\"id\":\"b1\"}]}" | hook $N stop > "$T/ask.out" && python3 -c "import json, sys; d = json.load(open(sys.argv[1])); r = d[\"reason\"]; sys.exit(d[\"decision\"] != \"block\" or \"(asked for with kfk fresh)\" not in r or \"kfk handoff\" not in r or \"1 background command\" not in r)" "$T/ask.out"'
ok "a hand-off that is too long is refused, and one that fits is kept and ends the session with the turn" '! KFK_SEAT=$N $K handoff "$(printf "x%.0s" $(seq 6001))" 2> "$T/long.err" && grep -q "the hand-off has 6001 characters, and may have 6000" "$T/long.err" && echo "$MS: the slow one runs; merge its branch when it passes" | KFK_SEAT=$N $K handoff - | grep -q "^$N: hand-off kept (55 characters). This session ends with this turn" && $K handoff -s $N | grep -qx "$MS: the slow one runs; merge its branch when it passes" && [ "$(sid $N)" = "$S1" ]'
: | hook "$N" stop > "$T/go.out"; moved "$N" "$S1"
ok "when its turn ends again it is let go, and the keeper starts it with a new session that is told to pick its work up" '[ ! -s "$T/go.out" ] && [ "$(sid $N)" != "$S1" ] && { for i in $(seq 40); do win $N | grep -q -- "--session-id $(sid $N) kfk: you start with a new session. The one before yours was replaced (asked for with kfk fresh)" && break; sleep 0.25; done; win $N | grep -q -- "--session-id $(sid $N) kfk: you start with a new session. The one before yours was replaced (asked for with kfk fresh)"; } && ! win $N | grep -q -- "--resume" && $K diwan | grep -q "renew $N: new session (asked for with kfk fresh)"'
echo '{"prompt":"cos: the slow one first"}' | hook "$N" prompt
ok "kfk brief shows the new session what the one before left, and where its work stands" '$K brief $N > "$T/brief.out" && grep -q "^the last thing it was told, .* ago, which it had not answered: cos: the slow one first$" "$T/brief.out" && grep -q "^left for you by the session before, " "$T/brief.out" && grep -qx "$MS: the slow one runs; merge its branch when it passes" "$T/brief.out" && grep -qx "$MS todo | 1 below: 1 todo | sessions" "$T/brief.out" && KFK_SEAT=$N $K brief | grep -q "^kfk brief for $N (orchestrator), " && $K brief cos | grep -q "^open goals and their open milestones" && ! $K brief 2> "$T/brief.err" && grep -q "^kfk: name the seat" "$T/brief.err"'
S2=$(sid "$N")
ok "the first step a node takes on its work in a session is put on record, and reading is none" '[ -z "$(sqlite3 "$KFK_HOME/kfk.db" "select acted from sessions where sid=\"$S2\"")" ] && KFK_SEAT=$N $K task show $MS > /dev/null && [ -z "$(sqlite3 "$KFK_HOME/kfk.db" "select acted from sessions where sid=\"$S2\"")" ] && KFK_SEAT=$N $K task note $MS "the slow one first, as cos said" > /dev/null && [ -n "$(sqlite3 "$KFK_HOME/kfk.db" "select acted from sessions where sid=\"$S2\"")" ]'
ok "a compaction in the middle of a turn is counted, its summary is asked to be short, and the node is told that its session ends with the turn" 'echo "{}" | hook $N compact | grep -q "^kfk: this session was compacted (once by now)" && echo "{}" | hook $N precompact | grep -q "^kfk: what this node has done is on record in kfk" && echo "{}" | hook $N stop | grep -q "(it had been compacted once)" && [ -z "$(echo "{}" | hook $N prompt)" ] && [ "$(sid $N)" = "$S2" ]'
# (the compaction before that turn ended is not counted against the one that began: two more in it are not three)
echo '{}' | hook "$N" compact > /dev/null; echo '{}' | hook "$N" compact > /dev/null; $K diwan once > /dev/null
ok "compactions of an earlier turn do not count for replacing a session in the middle of a turn" '[ "$(sid $N)" = "$S2" ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select compactions || \" \" || compactions_seen from seats where seat=\"$N\"")" = "3 1" ]'
echo '{}' | hook "$N" compact > /dev/null; moved "$N" "$S2"
ok "a session that was compacted three times in one turn is replaced without waiting for the end of that turn" '[ "$(sid $N)" != "$S2" ] && $K diwan | grep -q "renew $N: new session (it had been compacted 3 times in one turn, which had not ended)"'
S3=$(sid "$N")
ok "kfk fresh --now starts the node with a new session at once" '$K fresh $N --now | grep -q "^$N: started again with a new session" && moved $N "$S3"'
# tmux can refuse to start a window (a machine with no terminal left to give). This one refuses it to the seat that is
# named in $T/refusing/seat.
mkdir -p "$T/refusing"; echo none > "$T/refusing/seat"
printf '#!/bin/bash\nw=$(cat %q)\ncase " $* " in *" respawn-window "*":=$w "*|*" -n $w "*) echo "fork failed: no terminal" >&2; exit 1;; esac\nexec %q "$@"\n' "$T/refusing/seat" "$(command -v tmux)" > "$T/refusing/tmux"; chmod +x "$T/refusing/tmux"
seat_db() { sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "$1"; }
restarts() { seat_db "select json_array_length(restarts) from seats where seat='cos'"; }
refusing() { echo "$1" > "$T/refusing/seat"; shift; PATH="$T/refusing:$PATH" "$@"; local rc=$?; echo none > "$T/refusing/seat"; return $rc; }
$K diwan stop > /dev/null; S3=$(sid "$N"); SC=$(sid cos); seat_db "update seats set restarts='[]' where seat='cos'; update seats set ctx=460000 where seat='$N'"; R=$(restarts)
at_work() { seat_db "select seat, pid, sid from seats where state='up' order by seat"; }; P=$(at_work)
PATH=/usr/bin:/bin $K up > "$T/no-tmux.out" 2>&1; RC=$?; PATH=/usr/bin:/bin $K fresh "$N" > "$T/no-tmux-fresh.out" 2>&1; RF=$?
PATH=/usr/bin:/bin $K down --nodes > "$T/no-tmux-down.out" 2>&1; RD=$?; PATH=/usr/bin:/bin $K orch stop "$IDLE" > "$T/no-tmux-stop.out" 2>&1; RI=$?
ok "nor does kfk down or kfk orch stop put a node on record as stopped then" '[ "$RD$RI" = 11 ] && grep -q "tmux could not be run: .*: no node can be stopped\. Nothing was changed$" "$T/no-tmux-down.out" && grep -q "tmux could not stop $IDLE: tmux could not be run: " "$T/no-tmux-stop.out" && [ -n "$P" ] && [ "$(at_work)" = "$P" ]'
ok "where tmux cannot be run kfk up and kfk fresh say so, and the nodes at work stay on record as they are, one that has grown too" '[ "$RC$RF" = 11 ] && grep -q "tmux could not be run: .*, so which nodes are up is not known\. Nothing was changed: " "$T/no-tmux.out" && grep -q "^kfk: tmux could not be run: .*: $N keeps its session$" "$T/no-tmux-fresh.out" && [ -n "$P" ] && [ "$(at_work)" = "$P" ]'
seat_db "update seats set ctx=null where seat='$N'"
for n in cos "$N"; do echo '{"prompt":"go on"}' | hook "$n" prompt > /dev/null; for i in 1 2 3; do echo '{}' | hook "$n" compact > /dev/null; done; done
refusing cos $K diwan once > "$T/refused.out" 2>&1
ok "a node that tmux does not start is said, and keeps no other node waiting for its own" 'grep -q "^cos: tmux could not start cos: fork failed: no terminal$" "$T/refused.out" && moved $N "$S3" && [ -z "$(sid cos)" ]'
seat_db "update seats set since=0 where seat='cos'"; refusing cos $K diwan once > "$T/refused.out" 2>&1
ok "a later round tries it again, and a start that tmux refused is not counted as a restart" 'grep -q "^cos: tmux could not start cos: fork failed: no terminal$" "$T/refused.out" && [ "$(restarts)" = "$R" ]'
seat_db "update seats set since=0 where seat='cos'"; $K diwan once > "$T/again.out" 2>&1
ok "once tmux takes it the node starts with its new session, and what that is for is on record" 'moved cos "$SC" && grep -q "^restarted cos (dead), with a new session (it had been compacted 3 times in one turn, which had not ended)" "$T/again.out" && [ "$(seat_db "select count(*) from events where kind=\"renew\" and data like \"cos: new session (it had been compacted 3 times%\"")" = 1 ] && [ "$(restarts)" = $((R + 1)) ]'
$K diwan start > /dev/null; $K down --nodes > /dev/null
refusing cos $K up > "$T/up-refused.out" 2>&1 < /dev/null; RC=$?
ok "kfk up starts the other nodes where tmux refuses one, and leaves that one to diwan" '[ "$RC" = 1 ] && grep -q "^kfk: tmux could not start cos: fork failed: no terminal; diwan tries it again$" "$T/up-refused.out" && $K status | grep -qE "^$N +up" && { for i in $(seq 180); do $K status | grep -qE "^cos +up" && break; sleep 0.5; done; $K status | grep -qE "^cos +up"; }'
# A tmux that shows nothing of a node that is at work (another server than the one the fleet is on, or one that takes no
# question at this moment) does not make it a node that is gone: started a second time, two would work on one session.
# This one shows no window, and no session either while $T/blind/all is there; what it is told to do is put down.
mkdir -p "$T/blind"; touch "$T/blind/all" "$T/blind/acts"
printf '#!/bin/bash\ncd %q\ncase " $* " in *" has-session "*) [ -e all ] || exit 0;; *" new-"*|*" respawn-"*|*" kill-"*) echo "$*" >> acts;; esac\necho "no server running" >&2; exit 1\n' "$T/blind" > "$T/blind/tmux"; chmod +x "$T/blind/tmux"
blind() { PATH="$T/blind:$PATH" "$@"; }
$K diwan stop > /dev/null; P=$(at_work); BOTH="tmux shows no window of cos (process [0-9]*), $N (process [0-9]*), whose processes are alive"
blind $K up > "$T/blind-up.out" 2>&1; RC=$?; blind $K down > "$T/blind-down.out" 2>&1; RD=$?; blind $K swap "$N" > "$T/blind-swap.out" 2>&1; RS=$?; blind $K status > "$T/blind-status.out" 2>&1
ok "where tmux shows nothing of the nodes at work kfk up, down and swap change nothing, and name their processes" '[ "$RC$RD$RS" = 111 ] && grep -q "$BOTH.*\. Nothing was changed$" "$T/blind-up.out" && grep -q "$BOTH.*\. Nothing was changed$" "$T/blind-down.out" && grep -q "tmux shows no window of $N (process [0-9]*), whose process is alive.*: nothing was changed$" "$T/blind-swap.out" && grep -qE "^cos +unknown" "$T/blind-status.out" && grep -qE "^$N +unknown" "$T/blind-status.out" && [ ! -s "$T/blind/acts" ] && [ "$(at_work)" = "$P" ] && ! $K status | grep -q "^held since"'
mv "$T/blind/all" "$T/blind/none"; seat_db "update seats set since=0 where state='up'"
blind $K diwan once > "$T/blind-1.out" 2>&1; blind $K diwan once > "$T/blind-2.out" 2>&1; NOTE=$(seat_db "select note from seats where seat='$N'"); blind $K up > "$T/blind-up.out" 2>&1; RC=$?
ok "diwan leaves such a node as it is, says so once and notes it on its seat, and kfk up starts it no second time" 'grep -q "^tmux shows no window of $N (process [0-9]*), whose process is alive.*: left as it is$" "$T/blind-1.out" && ! grep -q "left as it is" "$T/blind-2.out" && [ "$NOTE" = "tmux shows no window of it, but its process is alive" ] && [ "$RC" = 1 ] && grep -q "$BOTH.*\. Not started a second time$" "$T/blind-up.out" && [ ! -s "$T/blind/acts" ] && [ "$(at_work)" = "$P" ]'
$K diwan stop > /dev/null; $K diwan once > /dev/null; $K diwan start > /dev/null
ok "once tmux shows its window again the node is up as before, and the note is gone" '[ "$(at_work)" = "$P" ] && [ -z "$(seat_db "select note from seats where seat=\"$N\"")" ] && $K status | grep -qE "^$N +up"'
# A Claude Code that does not end with its window is in no window anywhere: what ran it there is gone. It is ended, and
# so nothing of a node is left beside the one that is started after it.
$K diwan stop > /dev/null; touch "$KFK_HOME/deaf"; D=$($K orch start); pid_of() { seat_db "select pid from seats where seat='$1'"; }
for i in $(seq 40); do [ -n "$(pid_of "$D")" ] && ps -o comm= -p "$(pid_of "$D")" | grep -q sleep && break; sleep 0.25; done; P=$(pid_of "$D")
tmux -L "$KFK_TMUX_SOCKET" kill-window -t "=kfk:=$D"; sleep 1; seat_db "update seats set since=0 where seat='$D'"
for i in 1 2 3; do $K diwan once > "$T/deaf-$i.out" 2>&1; done
ok "diwan ends the Claude Code that a closed window left behind, and then starts the node again" 'grep -q "^tmux shows no window of $D (process $P), .*: left as it is$" "$T/deaf-1.out" && grep -q "^$D: its window was closed, and its Claude Code (process $P) had not ended with it: ended$" "$T/deaf-2.out" && ! kill -0 "$P" 2>/dev/null && grep -q "^restarted $D (down)" "$T/deaf-3.out"'
for i in $(seq 40); do [ -n "$(pid_of "$D")" ] && ps -o comm= -p "$(pid_of "$D")" | grep -q sleep && break; sleep 0.25; done; P=$(pid_of "$D")
$K orch stop "$D" > "$T/deaf-stop.out" 2>&1; RC=$?; rm -f "$KFK_HOME/deaf"
ok "a node that kfk stops has ended before it is on record as stopped" '[ "$RC" = 0 ] && [ -n "$P" ] && ! kill -0 "$P" 2>/dev/null && $K status | grep -qE "^$D +stopped"'
$K diwan start > /dev/null
# A tmux whose server hangs gives no answer at all, and is not waited for: that is neither a fleet that is down nor a
# node that is gone. (While $T/silent/late is there it answers questions, and hangs once it was told to open a window.)
$K diwan stop > /dev/null; mkdir -p "$T/silent"; P=$(at_work); BEGAN=$(date +%s); SILENT=()
printf '#!/bin/bash\nif [ -e %q ]; then case " $* " in *" new-window "*) %q "$@" & ;; *) exec %q "$@";; esac; fi\nexec sleep 600\n' "$T/silent/late" "$(command -v tmux)" "$(command -v tmux)" > "$T/silent/tmux"; chmod +x "$T/silent/tmux"
silent() { local out=$1; shift; PATH="$T/silent:$PATH" "$@" > "$T/silent/$out" 2>&1 < /dev/null; echo "exit $?" >> "$T/silent/$out"; }
silent status $K status & SILENT+=($!); silent json $K status -j & SILENT+=($!); silent up $K up & SILENT+=($!); silent down $K down & SILENT+=($!); silent attach $K attach & SILENT+=($!)
silent start $K orch start & SILENT+=($!); silent stop $K down --nodes & SILENT+=($!); silent swap $K swap "$N" & SILENT+=($!); silent fresh $K fresh "$N" --now & SILENT+=($!); silent once $K diwan once & SILENT+=($!)
wait "${SILENT[@]}"; TOOK=$(( $(date +%s) - BEGAN ))
ok "a tmux that does not answer is given 10 seconds, once, by whoever asks it" '[ "$TOOK" -ge 10 ] && [ "$TOOK" -lt 40 ] && grep -q "^fleet: unknown " "$T/silent/status" && grep -q "^tmux did not answer within 10s: whether the nodes are up is not known$" "$T/silent/status" && grep -qE "^cos +unknown" "$T/silent/status" && grep -q "\"fleet_up\":null" "$T/silent/json" && grep -q "\"node\":\"unknown\"" "$T/silent/json" && ! grep -qE "\"node\":\"(up|dead|down)\"" "$T/silent/json" && [ "$(cat "$T/silent/status" "$T/silent/json" "$T/silent/once" | grep -c "^exit 0$")" = 3 ]'
ok "nothing is started, stopped, moved or changed then, and each command says why" '[ "$(cat "$T"/silent/{up,down,attach,start,stop,swap,fresh} | grep -c "^exit 1$")" = 7 ] && [ "$(at_work)" = "$P" ] && ! $K status | grep -q "^held since" && [ "$(grep -l "tmux did not answer within 10s" "$T"/silent/{up,down,attach,start,stop,swap,fresh} | wc -l | tr -d " ")" = 7 ] && ! grep -q "tmux shows no window" "$T"/silent/{swap,fresh} && grep -q "^tmux did not answer within 10s: the nodes were not looked at$" "$T/silent/once" && ! grep -q "restarted\|renew\|rotated" "$T/silent/once"'
touch "$T/silent/late"; D=$(PATH="$T/silent:$PATH" $K orch start 2> "$T/silent/ordered"); RC=$?
ok "a tmux that hangs over a window it was told to open is not told again: the node counts as one that starts" '[ "$RC" = 0 ] && [ -n "$D" ] && grep -q "^kfk: tmux did not answer within 30s: $D starts once it does$" "$T/silent/ordered" && $K status | grep -qE "^$D +up" && [ "$(tmux -L $KFK_TMUX_SOCKET list-windows -t "=kfk" -F "#{window_name}" | grep -cx "$D")" = 1 ]'
# The order to close a window is carried out late as well: an orchestrator that was to be stopped as idle works on until
# then, with its process on record, and is not started again once its window is closed.
for i in $(seq 40); do [ -n "$(pid_of "$D")" ] && break; sleep 0.25; done; P=$(pid_of "$D")
printf '#!/bin/bash\ncase " $* " in *" kill-window "*) ;; *) exec %q "$@";; esac\nexec sleep 600\n' "$(command -v tmux)" > "$T/silent/tmux"
seat_db "update seats set since=1, idle_since=1 where seat='$D'"; PATH="$T/silent:$PATH" $K diwan once > "$T/silent/idle" 2>&1; PS=$(pid_of "$D")
tmux -L "$KFK_TMUX_SOCKET" kill-window -t "=kfk:=$D"; for i in $(seq 40); do kill -0 "$P" 2>/dev/null || break; sleep 0.25; done; $K diwan once > "$T/silent/closed" 2>&1
ok "an idle orchestrator whose window tmux closed late is on record as stopped, and is not started again" '[ -n "$P" ] && [ "$PS" = "$P" ] && grep -q "tmux could not stop $D: tmux did not answer within 30s" "$T/silent/idle" && grep -q "^stopped $D (no open task for " "$T/silent/closed" && ! grep -q "restarted $D" "$T/silent/closed" && $K status | grep -qE "^$D +stopped"'
$K diwan start > /dev/null
# One loop runs the work under a ticket: a second `kfk exec` on it (of the session that came after the one that
# started the first, say) joins that loop, and starts none of its own.
MSID=$(sqlite3 "$KFK_HOME/kfk.db" "select id from tasks where label=\"$MS\""); $K exec "$MS" --detach > /dev/null; sleep 1; $K exec "$MS" --detach > /dev/null; sleep 1
ok "a second kfk exec on a ticket joins the loop that runs it" '[ "$(pgrep -f "$K _exec $MSID " | wc -l | tr -d " ")" = 1 ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select count(*) from loops where task=$MSID")" = 1 ]'
# `kfk down --nodes` stops every node and nothing else, and `kfk up` starts again the orchestrators it stopped that own
# open work: each takes its session up again while that is small, and starts a new one where it has grown. One that
# owned nothing stays stopped. The agent of the slow task works on through both.
S4=$(sid "$N"); $K down --nodes > /dev/null
($K up > "$T/up-orch.out" 2>&1 < /dev/null) & drawn $!
ok "kfk up starts the orchestrator that owned open work again, on the session it had, and no other" 'sleep 1; $K status | grep -qE "^$N +up" && $K status | grep -qE "^$IDLE +stopped" && [ "$(sid $N)" = "$S4" ] && win $N | grep -q -- "--resume $S4 kfk: this node was restarted (kfk up, after kfk down); your session is kept" && ! grep -q "new session" "$T/up-orch.out" && ! grep -q "the hold is lifted" "$T/up-orch.out"'
$K down --nodes > /dev/null; sqlite3 "$KFK_HOME/kfk.db" "update seats set ctx=460000 where seat=\"$N\""
($K up > "$T/up-grown.out" 2>&1 < /dev/null) & drawn $!
ok "a session that has grown is not taken up again: the node starts a new one and picks its work up" 'moved $N "$S4" && grep -qxF "kfk: $N starts with a new session (its context had reached 460k); it picks its work up from kfk brief" "$T/up-grown.out" && { for i in $(seq 40); do win $N | grep -q "The one before yours was replaced (its context had reached 460k)" && break; sleep 0.25; done; win $N | grep -q "The one before yours was replaced (its context had reached 460k)"; } && win cos | grep -q -- "--resume"'
# A session is taken up only where it fits what the seat's model takes on the account the node starts on, which a
# node that ran there has said with its status line. Where none has, the least a model takes is assumed: a session
# of 300k, below what a new one is given for, is then not taken up.
S6=$(sid "$N"); $K down --nodes > /dev/null; sqlite3 "$KFK_HOME/kfk.db" "update seats set ctx=300000 where seat=\"$N\""
($K up > "$T/up-unknown.out" 2>&1 < /dev/null) & drawn $!
ok "a session is not taken up where what its model takes on the account is not known yet, and kfk says so" 'moved $N "$S6" && ! grep -q "$N starts with a new session" "$T/up-unknown.out" && $K diwan | grep -q "renew $N: new session (its context had reached 300k, and what .* takes on its account is not known yet)" && { for i in $(seq 40); do win $N | grep -q "The one before yours was replaced (its context had reached 300k, and what" && break; sleep 0.25; done; win $N | grep -q "The one before yours was replaced (its context had reached 300k, and what"; }'
S7=$(sid "$N"); $K down --nodes > /dev/null; sqlite3 "$KFK_HOME/kfk.db" "update seats set ctx=300000 where seat=\"$N\""
NMODEL=$(sqlite3 "$KFK_HOME/kfk.db" "select model from seats where seat=\"$N\"")
for slot in $(sqlite3 "$KFK_HOME/kfk.db" "select slot from accounts union select slot from seats where slot is not null"); do said 1000000 300000 | KFK_SEAT=$N KFK_SLOT=$slot KFK_MODEL=$NMODEL $K _statusline > /dev/null; done
($K up > "$T/up-known.out" 2>&1 < /dev/null) & drawn $!
ok "and is taken up once a node has said that its model takes a million there" 'sleep 1; [ "$(sid $N)" = "$S7" ] && { for i in $(seq 40); do win $N | grep -q -- "--resume $S7 kfk: this node was restarted" && break; sleep 0.25; done; win $N | grep -q -- "--resume $S7 kfk: this node was restarted"; } && ! $K diwan | grep -q "renew $N: new session (its context of 300k"'
# Taking the fleet down so that `kfk up` goes on with the work (docs/shutdown.md). The agent of the slow task is at
# work under the loop of its milestone, and the orchestrator is in the middle of a turn, by what its hooks say.
db() { sqlite3 "$KFK_HOME/kfk.db" "$1"; }
at_work() { db "select count(*) from runs where status=\"running\" and task=(select id from tasks where label=\"$1\")"; }
# whether a process on record under this query is still there (of this fleet: other fleets may run beside it)
any_alive() { local p; for p in $(db "$1"); do kill -0 "$p" 2>/dev/null && return 0; done; return 1; }
AGENT=$(db "select pid from runs where status=\"running\""); MSLOOP=$(db "select pid from loops where task=$MSID"); SLOWRUNNER=$(db "select runner from tasks where label=\"$SLOW\"")
ok "with an agent at work kfk down names it, asks how, and changes nothing" '! $K down > "$T/down.out" 2>&1 && grep -q "^  $SLOW run " "$T/down.out" && grep -q "^kfk: 1 attempt(s) are running" "$T/down.out" && grep -q -- "kfk down --stop ends them now" "$T/down.out" && grep -q -- "kfk down --finish lets them finish first" "$T/down.out" && grep -q "Nothing was changed.$" "$T/down.out" && [ "$(db "select count(*) from hold")" = 0 ] && $K status | grep -qE "^$N +up" && kill -0 $AGENT'
ok "a node is refused: it would stop itself halfway" '! KFK_SEAT=$N $K down --stop > "$T/down-node.out" 2>&1 && grep -q "^kfk: kfk down is the owner.s to run" "$T/down-node.out" && [ "$(db "select count(*) from hold")" = 0 ]'
$K config down_wait_s 30 > /dev/null; echo '{"prompt":"cos: how far is it?"}' | hook "$N" prompt
$K down --stop > "$T/down-stop.out" 2>&1 & DOWN=$!
for i in $(seq 80); do grep -q "waiting for $N" "$T/down-stop.out" && break; sleep 0.25; done
ok "kfk down --stop holds the fleet, stops the nodes that are in no turn, and waits for the one that is in one" 'grep -qx "kfk: the fleet is held: nothing new starts until kfk up" "$T/down-stop.out" && grep -qx "kfk: 1 attempt(s) are running: they are ended once the nodes are down" "$T/down-stop.out" && grep -qx "kfk: waiting for $N to end its turn (up to 30s)" "$T/down-stop.out" && kill -0 $DOWN && kill -0 $AGENT && $K status > "$T/status-held.out" && grep -q "^held since .* (kfk down): no agent starts and no attempt begins; kfk up lifts the hold" "$T/status-held.out" && grep -qE "^cos +stopped" "$T/status-held.out" && grep -qE "^$N +up" "$T/status-held.out" && $K status --json | python3 -c "import json, sys; sys.exit(not json.load(sys.stdin)[\"held_since\"])"'
ok "the node is told of it once, as its next tool call ends, and nothing can be started meanwhile" 'echo "{\"tool_name\":\"Bash\"}" | hook $N tool | grep -q "kfk: the fleet is being taken down by its owner" && [ -z "$(echo "{\"tool_name\":\"Bash\"}" | hook $N tool)" ] && ! $K exec "$MS" > "$T/held.out" 2>&1 && ! $K run "$SLOW" >> "$T/held.out" 2>&1 && [ "$(grep -c "^kfk: the fleet is held since .* (kfk down): nothing is started until kfk up" "$T/held.out")" = 2 ] && kill -0 $DOWN'
ok "a node is refused kfk up while the fleet is held: it would stop itself before the hold is lifted" '! KFK_SEAT=$N $K up > "$T/up-node.out" 2>&1 < /dev/null && grep -q "^kfk: the fleet is held (kfk down), and bringing it up again is the owner.s to do" "$T/up-node.out" && grep -q "Nothing was changed.$" "$T/up-node.out" && [ "$(db "select count(*) from hold")" = 1 ] && $K status | grep -qE "^$N +up" && kill -0 $DOWN'
echo '{"last_assistant_message":"Stopping here: the fleet is going down."}' | hook "$N" stop > "$T/down-turn.out"; wait $DOWN; DOWNRC=$?
ok "when its turn has ended the node is stopped; then the agent is ended, and its attempt is not counted" '[ $DOWNRC = 0 ] && [ ! -s "$T/down-turn.out" ] && ! grep -q "in the middle of a turn" "$T/down-stop.out" && grep -qx "kfk: 1 agent(s) stopped; their attempts are not counted, and their tasks are back in the queue" "$T/down-stop.out" && ! kill -0 $AGENT 2>/dev/null && [ "$(db "select status || attempts || deaths from tasks where label=\"$SLOW\"")" = todo00 ] && [ "$(db "select status || \":\" || note from runs where pid=$AGENT")" = "paused:stopped: the fleet was taken down" ] && [ "$(db "select group_concat(state) from seats where seat in (\"cos\", \"$N\")")" = "down,down" ] && ! tmux -L $KFK_TMUX_SOCKET has-session -t "=kfk" 2>/dev/null'
ok "the loop is ended, and stays on record for kfk up" 'grep -qx "down: nodes stopped; 1 loop of kfk exec ended, and is started again by kfk up; tasks, accounts and history are untouched. kfk up goes on with the work." "$T/down-stop.out" && ! kill -0 $MSLOOP 2>/dev/null && [ -n "$SLOWRUNNER" ] && ! kill -0 $SLOWRUNNER 2>/dev/null && [ "$(db "select count(*) from loops where task=$MSID")" = 1 ] && $K diwan status | grep -qx "diwan: not running"'
ok "a task that waits for a fleet that is held says so" '$K wait "$SLOW" > "$T/wait-held.out"; [ $? = 3 ] && grep -q "^$SLOW TODO " "$T/wait-held.out" && grep -qx "kfk: the fleet is held (kfk down): $SLOW waits in the queue until kfk up" "$T/wait-held.out"'
S5=$(sid "$N"); ($K up > "$T/up-held.out" 2>&1 < /dev/null) & drawn $!
for i in $(seq 120); do [ "$(at_work "$SLOW")" = 1 ] && break; sleep 0.25; done
ok "kfk up lifts the hold and starts the loop again, which runs the task again; the node takes its session up" 'grep -q "^kfk: the fleet was held since .* (kfk down); the hold is lifted$" "$T/up-held.out" && grep -qx "kfk: the work under $MS goes on: its loop was started again" "$T/up-held.out" && [ "$(db "select count(*) from hold")" = 0 ] && [ "$(at_work "$SLOW")" = 1 ] && [ "$(pgrep -f "$K _exec $MSID " | wc -l | tr -d " ")" = 1 ] && [ "$(db "select count(*) from loops where task=$MSID")" = 1 ] && [ "$(sid $N)" = "$S5" ] && win $N | grep -q -- "--resume $S5 kfk: this node was restarted (kfk up, after kfk down); your session is kept" && ! $K status | grep -q "^held since"'
# A `kfk down` that is ended while it waits for a node (Ctrl-C) leaves the fleet held, and that node up: told, in the
# middle of its turn, that the fleet is being taken down. `kfk up` lifts the hold and starts that node again, so
# that it is told that the fleet is up. What was at work all along is left at work.
echo '{"prompt":"cos: and now?"}' | hook "$N" prompt
$K down --stop > "$T/down-cut.out" 2>&1 & DOWN=$!
for i in $(seq 80); do grep -q "waiting for $N" "$T/down-cut.out" && break; sleep 0.25; done
echo '{"tool_name":"Bash"}' | hook "$N" tool > "$T/down-cut-told.out"; kill $DOWN; wait $DOWN 2>/dev/null; NODE=$(db "select pid from seats where seat=\"$N\"")
ok "a kfk down that is interrupted leaves the fleet held, the node it waited for up and the agent at work" 'grep -q "the fleet is being taken down" "$T/down-cut-told.out" && [ "$(db "select count(*) from hold")" = 1 ] && $K status | grep -qE "^$N +up" && [ "$(at_work "$SLOW")" = 1 ] && [ "$(pgrep -f "$K _exec $MSID " | wc -l | tr -d " ")" = 1 ]'
# (while no account holds a token, that node would not come back: it is left as it is)
cp "$KFK_TOKEN_FILE" "$T/tok.cut"; echo '{}' > "$KFK_TOKEN_FILE"; ($K up > "$T/up-cut-bare.out" 2>&1 < /dev/null) & drawn $!
cp "$T/tok.cut" "$KFK_TOKEN_FILE"
ok "kfk up leaves that node at work while no account holds a token: the fleet stays held" 'grep -q "^kfk: no account that is on holds a token (.*), so no agent is started: the fleet stays held, " "$T/up-cut-bare.out" && [ "$(db "select count(*) from hold")" = 1 ] && [ "$(db "select pid from seats where seat=\"$N\"")" = "$NODE" ] && kill -0 "$NODE"'
($K up > "$T/up-cut.out" 2>&1 < /dev/null) & drawn $!
ok "kfk up lifts the hold and starts the node that was told again, on its session; the agent works on" 'grep -q "(kfk down); the hold is lifted$" "$T/up-cut.out" && ! grep -q "goes on: " "$T/up-cut.out" && [ "$(db "select count(*) from hold")" = 0 ] && $K diwan | grep -q "node-stop $N: kfk up, after a kfk down that was interrupted$" && { for i in $(seq 40); do [ "$(db "select pid from seats where seat=\"$N\"")" != "$NODE" ] && $K status | grep -qE "^$N +up" && break; sleep 0.25; done; [ "$(db "select pid from seats where seat=\"$N\"")" != "$NODE" ]; } && $K status | grep -qE "^$N +up" && [ "$(sid $N)" = "$S5" ] && [ "$(at_work "$SLOW")" = 1 ] && [ "$(pgrep -f "$K _exec $MSID " | wc -l | tr -d " ")" = 1 ]'
# --finish: the attempt in flight runs to its end, and nothing new begins. The task that waits for it is not started:
# the loop that kfk up starts again runs it. (The slow one is paused first: it would be waited for, ten minutes.)
$K task pause "$SLOW" --stop > /dev/null 2>&1
FIN=$($K task add "finishing" --kind milestone --owner "$N" --spec s --dod d --check true); FINID=$(db "select id from tasks where label=\"$FIN\"")
F1=$($K task add "in flight" --parent "$FIN" --class mech --spec "write good" --dod d --check "while [ ! -e '$T/let-go' ]; do sleep 0.2; done; grep -q good out.txt")
F2=$($K task add "after it" --parent "$FIN" --class mech --spec "write good" --dod d --check 'grep -q good out.txt' --dep "$F1")
$K exec "$FIN" --detach > /dev/null; for i in $(seq 120); do [ "$(at_work "$F1")" = 1 ] && break; sleep 0.25; done
$K down --finish > "$T/down-finish.out" 2>&1 & DOWN=$!
for i in $(seq 120); do grep -q "waiting for 1 attempt" "$T/down-finish.out" && break; sleep 0.25; done
ok "kfk down --finish stops the nodes and waits for the attempt in flight" 'kill -0 $DOWN && grep -qx "kfk: waiting for 1 attempt(s) to finish (interrupt, and kfk down --stop ends them now):" "$T/down-finish.out" && grep -q "^  $F1 run " "$T/down-finish.out" && ! tmux -L $KFK_TMUX_SOCKET has-session -t "=kfk" 2>/dev/null && [ "$(at_work "$F1")" = 1 ]'
# A `kfk up` that is run while that `kfk down` still waits lifts the hold. The fleet is up again from there, and the
# `kfk down` that waited takes nothing more down: no task is let go of, no loop is ended.
($K up > "$T/up-meanwhile.out" 2>&1 < /dev/null) & drawn $!
wait $DOWN; LEFTRC=$?
ok "a kfk down that waits ends when kfk up lifts the hold, and takes nothing more down" '[ $LEFTRC = 1 ] && grep -qx "kfk: the hold was lifted while this waited (kfk up): the fleet is up again, and nothing more is taken down" "$T/down-finish.out" && ! grep -q "^down: " "$T/down-finish.out" && [ "$(db "select count(*) from hold")" = 0 ] && [ "$(at_work "$F1")" = 1 ] && any_alive "select pid from loops where task=$FINID" && $K status | grep -qE "^cos +up" && $K status | grep -qE "^$N +up"'
$K down --finish > "$T/down-finish.out" 2>&1 & DOWN=$!
for i in $(seq 120); do grep -q "waiting for 1 attempt" "$T/down-finish.out" && break; sleep 0.25; done
touch "$T/let-go"; wait $DOWN; DOWNRC=$?
ok "the task of that attempt is done, the one after it is not begun, and both loops are ended and on record" '[ $DOWNRC = 0 ] && grep -q "^down: nodes stopped; 2 loops of kfk exec ended, and are started again by kfk up; " "$T/down-finish.out" && [ "$(db "select group_concat(status) from tasks where label in (\"$F1\", \"$F2\")")" = "done,todo" ] && [ "$(db "select count(*) from runs where task=(select id from tasks where label=\"$F2\")")" = 0 ] && [ "$(db "select count(*) from loops")" = 2 ] && ! any_alive "select pid from loops" && ! any_alive "select runner from tasks where runner is not null"'
($K up > "$T/up-finish.out" 2>&1 < /dev/null) & drawn $!
for i in $(seq 160); do [ "$(db "select status from tasks where label=\"$F2\"")" = done ] && [ "$(db "select count(*) from loops where task=$FINID")" = 0 ] && break; sleep 0.25; done
ok "kfk up starts both loops again, and the task that waited is run to its end" 'grep -qx "kfk: the work under $MS, $FIN goes on: their loops were started again" "$T/up-finish.out" && [ "$(db "select status from tasks where label=\"$F2\"")" = done ] && [ "$(db "select count(*) from loops where task=$FINID")" = 0 ] && [ "$(pgrep -f "$K _exec $MSID " | wc -l | tr -d " ")" = 1 ]'
# A loop that is gone though neither `kfk down` nor a restart of the machine ended it (it is killed by hand here)
# is not started again by `kfk up`: nobody asked for it back. One whose process started before the machine did
# went with the machine, and is started again.
MSLOOP=$(db "select pid from loops where task=$MSID"); kill -9 "$MSLOOP"; for i in $(seq 40); do kill -0 "$MSLOOP" 2>/dev/null || break; sleep 0.1; done
($K up > "$T/up-killed.out" 2>&1 < /dev/null) & drawn $!
ok "kfk up does not start again a loop that was killed by hand, says so, and takes its record off" 'grep -qx "kfk: the loop of kfk exec under $MS had ended, and neither kfk down nor a restart of the machine ended it (it was killed, or it crashed): it is not started again. kfk exec $MS starts it." "$T/up-killed.out" && ! grep -q "goes on: " "$T/up-killed.out" && [ "$(db "select count(*) from loops where task=$MSID")" = 0 ] && ! pgrep -f "$K _exec $MSID " > /dev/null'
db "insert into loops(task,pid,born,jobs) values($MSID, $MSLOOP, 1, 0)"
($K up > "$T/up-boot.out" 2>&1 < /dev/null) & drawn $!
for i in $(seq 40); do [ "$(db "select count(*) from loops where task=$MSID and pid != $MSLOOP")" = 1 ] && break; sleep 0.25; done
ok "a loop whose process started before the machine did went with it, and is started again" 'grep -qx "kfk: the work under $MS goes on: its loop was started again" "$T/up-boot.out" && ! grep -q "had ended" "$T/up-boot.out" && [ "$(pgrep -f "$K _exec $MSID " | wc -l | tr -d " ")" = 1 ] && [ "$(db "select count(*) from loops where task=$MSID and pid != $MSLOOP and down is null")" = 1 ]'
# A task that cannot run yet (it has no spec, no definition of done and no check) does not end the loop that meets
# it: it is passed over, and run once it is whole.
STUB=$($K task add "to be filled in" --parent "$MS" --class mech | awk '{print $1}'); sleep 2
ok "a loop passes over a task that cannot run yet, and goes on" '[ "$(pgrep -f "$K _exec $MSID " | wc -l | tr -d " ")" = 1 ] && [ "$(db "select status || \":\" || coalesce(runner, \"nobody\") from tasks where label=\"$STUB\"")" = "todo:nobody" ] && [ "$(db "select count(*) from loops where task=$MSID")" = 1 ]'
$K task set "$STUB" spec="write good" dod=d check=true > /dev/null
for i in $(seq 160); do [ "$(db "select status from tasks where label=\"$STUB\"")" = done ] && break; sleep 0.25; done
ok "and runs it once it is whole" '[ "$(db "select status from tasks where label=\"$STUB\"")" = done ] && [ "$(pgrep -f "$K _exec $MSID " | wc -l | tr -d " ")" = 1 ]'
# (left as it was found: the milestones closed or dropped, the two orchestrators stopped)
$K task done "$FIN" > /dev/null; $K task cancel "$MS" > /dev/null; for i in $(seq 40); do pgrep -f "$K _exec $MSID " > /dev/null || break; sleep 0.25; done
ok "the loop ends when nothing is left for it, and is on record no longer" '! pgrep -f "$K _exec $MSID " > /dev/null && [ "$(db "select count(*) from loops where task=$MSID")" = 0 ]'
$K orch stop "$N" > /dev/null; $K orch stop "$IDLE" > /dev/null
# What ended a loop is known in two more ways. Where nothing took the fleet down and nothing of it is left (nodes
# are on record as up and none is, the keeper is gone, no loop runs), it went with the whole fleet: a logout ends
# everything, and is no restart of the machine. And a kfk down of before v0.0.22 marked no loop that it ended,
# which its hold says. In both, every loop that is gone is started again: kfk up marks each as kfk down marks its
# own, and the mark stays over a kfk up that could not start it.
# (the ticket stays open, and no attempt runs under it: its one task cannot run yet)
LM=$($K task add "loops that went with the fleet" --kind milestone --spec s --dod d --check true); LMID=$(db "select id from tasks where label=\"$LM\""); $K task add "not whole yet" --parent "$LM" --class mech > /dev/null
no_loop() { local n; for n in $(seq 40); do pgrep -f "$K _exec $LMID " > /dev/null || break; sleep 0.25; done; }
gone_loop() { no_loop; db "insert or replace into loops(task,pid,born,jobs) values($LMID, $MSLOOP, $(date +%s)000000, 0)"; }
# (as a logout leaves it: the keeper and every window gone, and nothing on record about it)
logged_out() { $K diwan stop > /dev/null; tmux -L "$KFK_TMUX_SOCKET" kill-server; }
logged_out; gone_loop
($K up > "$T/up-all-gone.out" 2>&1 < /dev/null) & drawn $!
ok "a loop that went with the whole fleet is started again" 'grep -qx "kfk: the work under $LM goes on: its loop was started again" "$T/up-all-gone.out" && ! grep -q "had ended" "$T/up-all-gone.out" && ! grep -q "the hold is lifted" "$T/up-all-gone.out" && $K status | grep -qE "^cos +up"'
# Not where a command stopped the nodes: the loops go on then, and one that is gone ended by itself.
$K down --nodes > /dev/null; gone_loop
($K up > "$T/up-nodes-only.out" 2>&1 < /dev/null) & drawn $!
ok "a loop that ended by itself while only the nodes were stopped is not" 'grep -q "^kfk: the loop of kfk exec under $LM had ended, and neither kfk down nor a restart of the machine ended it" "$T/up-nodes-only.out" && ! grep -q "goes on: " "$T/up-nodes-only.out" && [ "$(db "select count(*) from loops where task=$LMID")" = 0 ]'
$K down > /dev/null; gone_loop; db "update hold set marks=null, pid=null, born=null"
($K up > "$T/up-old-hold.out" 2>&1 < /dev/null) & drawn $!
ok "every loop that a kfk down of before, which marked none, had ended is started again" 'grep -q "the hold is lifted$" "$T/up-old-hold.out" && grep -qx "kfk: the work under $LM goes on: its loop was started again" "$T/up-old-hold.out" && ! grep -q "had ended" "$T/up-old-hold.out"'
# (a kfk down of now marks the loops it ends: one that was gone before it is not among them)
$K down > /dev/null; gone_loop; HOLDSAYS=$(db "select marks || \":\" || (pid > 0) || \":\" || (born > 0) from hold")
($K up > "$T/up-new-hold.out" 2>&1 < /dev/null) & drawn $!
ok "a loop that was gone before a kfk down of now is not started again: its hold says that it marks the loops it ends, and who set it" '[ "$HOLDSAYS" = "1:1:1" ] && grep -q "the hold is lifted$" "$T/up-new-hold.out" && grep -q "^kfk: the loop of kfk exec under $LM had ended, and neither kfk down nor a restart of the machine ended it" "$T/up-new-hold.out" && ! grep -q "goes on: " "$T/up-new-hold.out" && ! grep -q "was stopped by the kfk down" "$T/up-new-hold.out"'
# A fleet that is found gone as a whole and is then taken down: kfk down marks the loops that went with it.
logged_out; gone_loop; $K down > "$T/down-gone.out" 2>&1
($K up > "$T/up-down-gone.out" 2>&1 < /dev/null) & drawn $!
ok "kfk down on a fleet that is gone as a whole keeps its loops for kfk up" 'grep -q "^down: nodes stopped; " "$T/down-gone.out" && grep -q "the hold is lifted$" "$T/up-down-gone.out" && grep -qx "kfk: the work under $LM goes on: its loop was started again" "$T/up-down-gone.out" && ! grep -q "had ended" "$T/up-down-gone.out"'
$K task cancel "$LM" > /dev/null; no_loop
# A loop goes on as the kfk that is installed. The loop of a ticket runs for as long as the ticket has work, which
# can be weeks, and an installer puts another file where the binary is. Whenever no runner of its own is at work
# the loop asks a file that has stood there for a moment whether it takes the loop over (kfk _exec <ticket> <jobs>
# --fits, which a kfk answers in one line), and that file is then put in the place of the loop's process: the same
# process, on the same record. Here the loop is started from a copy of the kfk under test, in a place of its own,
# so that another file can be put there as an installer does: written beside it, and moved over it.
mkdir -p "$T/own"; OWN="$T/own/kfk"; cp "$K" "$OWN"
put_there() { chmod +x "$OWN.new" && mv "$OWN.new" "$OWN"; }
RM=$($K task add "work that outlives the kfk that began it" --kind milestone --spec s --dod d --check true | awk '{print $1}'); RMID=$(db "select id from tasks where label=\"$RM\"")
RT=$($K task add "waits to be resumed" --parent "$RM" --class mech --spec "write good" --dod d --check true | awk '{print $1}'); $K task pause "$RT" > /dev/null
said() { db "select count(*) from events where task=$RMID and kind=\"$1\""; }
on_record() { db "select pid || \":\" || born || \":\" || coalesce(down, 0) from loops where task=$RMID"; }
own_loop() { ps -o command= -p "$RLOOP" 2>/dev/null | grep -q "/own/kfk _exec $RMID 0$"; }
"$OWN" exec "$RM" --detach > /dev/null
for i in $(seq 40); do RLOOP=$(db "select pid from loops where task=$RMID"); [ -n "$RLOOP" ] && break; sleep 0.25; done
RWAS=$(on_record); RLOG="$KFK_HOME/log/exec-$(echo "$RM" | tr -d -).log"
# (a file that runs and ends well, and is no kfk: whatever it is asked, it says nothing. An empty file is one.)
printf '#!/bin/sh\nexit 0\n' > "$OWN.new"; put_there
for i in $(seq 80); do [ "$(said exec-not-renewed)" -ge 1 ] && break; sleep 0.25; done; sleep 4
ok "a loop does not go on as a file that does not say that it takes it over, though it ends well: it says so on its ticket, once, and stays the kfk it was" '[ "$(said exec-not-renewed)" = 1 ] && [ "$(said exec-renewed)" = 0 ] && db "select data from events where task=$RMID and kind=\"exec-not-renewed\"" | grep -qxE "its loop stays kfk [0-9.]+: the kfk that is installed now did not say that it takes the loop over \(kfk _exec $RMID 0 --fits asks it; what it did is in this loop.s log\)" && grep -qE "^kfk: asked whether it takes this loop over \(kfk _exec $RMID 0 --fits\), the kfk at .*/own/kfk said \"\"$" "$RLOG" && own_loop && [ "$(on_record)" = "$RWAS" ]'
cp "$K" "$OWN.new"; put_there
for i in $(seq 80); do [ "$(said exec-renewed)" -ge 1 ] && break; sleep 0.25; done
ok "it goes on as the kfk that is put there next: the same process on the same record, which says on the ticket which kfk it is now" '[ "$(said exec-renewed)" = 1 ] && [ "$(said exec-not-renewed)" = 1 ] && db "select data from events where task=$RMID and kind=\"exec-renewed\"" | grep -qxE "its loop goes on as kfk [0-9.]+, the one that is installed now" && own_loop && [ "$(on_record)" = "$RWAS" ] && grep -qE "^kfk: this loop goes on as the kfk that is installed now \(.*/own/kfk\); it was kfk [0-9.]+$" "$RLOG"'
# (the kfk that it is now was told which file it is: it looks, and does not go on as itself again and again)
sleep 4
$K task resume "$RT" > /dev/null
for i in $(seq 160); do [ "$(db "select status from tasks where label=\"$RT\"")" = done ] && [ -z "$(on_record)" ] && ! own_loop && break; sleep 0.25; done
ok "and runs what waited under the ticket, and ends when nothing is left, as any loop does" '[ "$(said exec-renewed)" = 1 ] && [ "$(db "select status from tasks where label=\"$RT\"")" = done ] && [ -z "$(on_record)" ] && ! own_loop && [ "$(said exec-settled)" = 1 ]'
ok "asked whether it takes a loop over, a kfk says in one line that it does, and starts no loop" '$K _exec "$RMID" 0 --fits > "$T/fits.out" 2>&1 && grep -qxE "kfk [0-9]+\.[0-9]+\.[0-9]+ takes the loop over" "$T/fits.out" && [ "$(wc -l < "$T/fits.out" | tr -d " ")" = 1 ] && [ -z "$(on_record)" ] && [ "$(said exec-settled)" = 1 ]'
own_loop && kill "$RLOOP" 2>/dev/null; $K task done "$RM" > /dev/null
# Notices: a line to a Slack webhook when the fleet as a whole is in trouble. They are off until their owner turns
# them on. The webhook is read from standard input, kept with the tokens and in no file of the data home, and given
# to curl on its standard input: what curl is started with does not name it.
export KFK_CURL="$T/curl"; printf '#!/bin/bash\necho "$*" > %s/curl.args\ncat > %s/curl.stdin\n' "$T" "$T" > "$KFK_CURL"; chmod +x "$KFK_CURL"
HOOK=https://hooks.slack.com/services/T0/B0/secret123
ok "notices are off until they are turned on, and only a webhook of Slack is taken" '$K notify | grep -qx "notices: off (kfk notify slack turns them on)" && ! echo https://example.com/x | $K notify slack 2> "$T/notify-bad.err" && grep -q "^kfk: that is not a Slack webhook" "$T/notify-bad.err" && [ "$($K config notify)" = off ] && ! $K notify test 2> /dev/null'
ok "kfk notify slack reads the webhook from standard input, keeps it with the tokens and sends a line to try it" 'echo $HOOK | $K notify slack > "$T/notify.out" && grep -qx "a test line was sent" "$T/notify.out" && [ "$($K config notify)" = on ] && grep -q "$HOOK" "$KFK_TOKEN_FILE" && [ "$(cat "$T/curl.args")" = "--config -" ] && grep -qxF "url = \"$HOOK\"" "$T/curl.stdin" && grep -q "kfk: notices are on" "$T/curl.stdin" && ! grep -rq secret123 "$KFK_HOME"'
# kfk as runs a command on an account of the pool, and on nothing else that is kept beside the tokens: the webhook
# has a number of its own there, and no command is handed it as if it were an account's token.
ok "kfk as hands a command the token of an account of the pool, and its slot" '[ "$($K as 0 sh -c "echo \$KFK_SLOT \$CLAUDE_CODE_OAUTH_TOKEN")" = "0 $(python3 -c "import json, sys; print(json.load(open(sys.argv[1]))[\"0\"])" "$KFK_TOKEN_FILE")" ]'
ok "kfk as refuses a number that is no account of the pool, and runs nothing" '! $K as 9000000 sh -c "env > $T/as-hook.env" > "$T/as-hook.out" 2>&1 && grep -qx "kfk: slot 9000000 holds no account (kfk accounts)" "$T/as-hook.out" && [ ! -e "$T/as-hook.env" ] && ! grep -q "hooks.slack.com" "$T/as-hook.out" && ! $K as -- -1 sh -c "env > $T/as-hook.env" 2> "$T/as-login.out" && grep -qx "kfk: slot -1 holds no account (kfk accounts)" "$T/as-login.out" && [ ! -e "$T/as-hook.env" ]'
# (A data home of its own, with no pool: the tokens kept beside it are another data home's, and its one seat is put
# where each check wants it.)
ah() { KFK_HOME="$T/as" "$K" "$@" < /dev/null; }; ah accounts > /dev/null; sqlite3 "$T/as/kfk.db" "insert into seats(seat,role) values('o1','orch')"
ok "a seat on the saved login still runs its command, and is given no token" '[ "$(ah as o1 sh -c "echo \$KFK_SLOT \${CLAUDE_CODE_OAUTH_TOKEN-none}")" = "-1 none" ]'
ok "a token kept under a number is handed to no command where that number holds no account" '! ah as 0 sh -c "env > $T/as-other.env" > "$T/as-other.out" 2>&1 && grep -qx "kfk: slot 0 holds no account (kfk accounts)" "$T/as-other.out" && [ ! -e "$T/as-other.env" ]'
sqlite3 "$T/as/kfk.db" "update seats set slot=9000000 where seat='o1'"
ok "and a seat that is on such a number is refused as the number is" '! ah as o1 sh -c "env > $T/as-seat.env" > "$T/as-seat.out" 2>&1 && grep -qx "kfk: slot 9000000 holds no account (kfk accounts)" "$T/as-seat.out" && [ ! -e "$T/as-seat.env" ]'
ok "nor is a seat put on a number that holds no account, by kfk seat set or by kfk swap" '! ah seat set o1 0 > "$T/seat-other.out" 2>&1 && grep -qx "kfk: slot 0 holds no account (kfk accounts)" "$T/seat-other.out" && ! ah swap o1 9000000 -n > "$T/seat-hook.out" 2>&1 && grep -qx "kfk: slot 9000000 holds no account (kfk accounts)" "$T/seat-hook.out" && [ "$(sqlite3 "$T/as/kfk.db" "select slot, pinned from seats")" = "9000000|0" ]'
# (diwan is stopped and the tmux session killed while cos is to run: the fleet is gone, and nobody took it down;
# only then is a trouble due at once, so that no round of the diwan that is being stopped says it first)
logged_out; rm -f "$T/curl.stdin"; $K config notice_after_s 0 > /dev/null
ok "a fleet whose tmux session is gone is said at the webhook once, by its seats" '$K diwan once | grep -q "^said to the owner: kfk: the fleet is down: its tmux session is gone, and its nodes with it (cos" && grep -q "kfk: the fleet is down" "$T/curl.stdin" && rm "$T/curl.stdin" && ! $K diwan once | grep -q "to the owner" && [ ! -e "$T/curl.stdin" ] && $K notify | grep -q "kfk: the fleet is down" && $K diwan status | grep -q " notice kfk: the fleet is down" && ! grep -rq secret123 "$KFK_HOME"'
chmod 400 "$KFK_TOKEN_FILE"
ok "a webhook that may still be kept is said to be" '! $K notify off > "$T/notify-kept.out" 2>&1 && grep -q "^kfk: notices are off, but the webhook may still be kept: .*kfk notify off tries it again$" "$T/notify-kept.out" && [ "$($K config notify)" = off ]'
chmod 600 "$KFK_TOKEN_FILE"
ok "kfk notify off forgets the webhook" '$K notify off | grep -qx "notices are off, and the webhook is forgotten" && ! grep -q "$HOOK" "$KFK_TOKEN_FILE" && [ "$($K config notify)" = off ] && ! $K notify test 2> /dev/null'
$K config notice_after_s --unset > /dev/null; unset KFK_CURL
# kfk tidy: the worktrees of closed tasks are removed, by git and never forced, and their branches stay. Without
# --yes it only says what is due. With the setting tidy on, diwan starts one a day, as a process of its own. (diwan
# is stopped here, so the round below is the one that starts it; the tasks were closed a moment ago, so 0 days.)
$K task add "tidied" --kind milestone --owner o1 --spec s --dod d --check true >/dev/null
MS=$(sqlite3 "$KFK_HOME/kfk.db" "select label from tasks order by id desc limit 1")
TC=$($K task add "clean" --parent $MS --class mech --spec "write good" --dod d --check "grep -q good out.txt" | cut -d' ' -f1)
TD=$($K task add "with notes" --parent $MS --class mech --spec "write good" --dod d --check "grep -q good out.txt" | cut -d' ' -f1)
$K exec $MS > "$T/exec-tidied.out" 2>&1
WC=$KFK_HOME/wt/$(echo $TC | tr -d -); WD=$KFK_HOME/wt/$(echo $TD | tr -d -); echo "not committed" > "$WD/notes.txt"
ok "kfk tidy says what is due and why the rest stays, and removes nothing" '$K tidy --days 0 > "$T/tidy.out" && grep -qE "^[0-9]+ worktrees under $KFK_HOME/wt$" "$T/tidy.out" && grep -qE "^[0-9]+ are due: their tasks were closed \(done or cancelled\) 0 days ago or longer$" "$T/tidy.out" && grep -q "^kfk tidy --yes asks git to remove what is due" "$T/tidy.out" && grep -qE "^[0-9]+ of those stay until somebody sees to them:$" "$T/tidy.out" && grep -qx "  $(basename "$WD"): it holds changes or files that were not committed (0 changed, 1 new)" "$T/tidy.out" && ! grep -q "^  $(basename "$WC"): " "$T/tidy.out" && grep -q "^git -C $KFK_HOME/wt/<name> status -unormal shows what was not committed" "$T/tidy.out" && $K tidy | grep -qE "^[0-9]+ stay: its task was closed less than 3 days ago$" && [ -f "$WC/out.txt" ] && [ -d "$WD" ] && [ ! -e "$KFK_HOME/log/tidy.log" ]'
$K config tidy on > /dev/null; $K config tidy_after_days 0 > /dev/null
ok "with the setting tidy on, a round of diwan starts the tidy of the day, once, and it removes what is clean" '$K diwan once | grep -q "^started the day.s tidy (pid [0-9]*; its log is $KFK_HOME/log/tidy.log)" && { for i in $(seq 480); do grep -q "^removed [0-9]* worktree(s) of closed tasks; " "$KFK_HOME/log/tidy.log" 2>/dev/null && break; sleep 0.25; done; [ ! -e "$WC" ]; } && grep -qx "$(basename "$WC") removed" "$KFK_HOME/log/tidy.log" && grep -qx "$(basename "$WD") stays: it holds changes or files that were not committed (0 changed, 1 new)" "$KFK_HOME/log/tidy.log" && [ "$(cat "$WD/notes.txt")" = "not committed" ] && [ ! -e "$KFK_HOME/tidy.pid" ] && ! $K diwan once | grep -q tidy'
$K config tidy --unset > /dev/null; $K config tidy_after_days --unset > /dev/null
TE=$($K task add "clean too" --parent $MS --class mech --spec "write good" --dod d --check "grep -q good out.txt" | cut -d' ' -f1); $K run $TE > /dev/null 2>&1; WE=$KFK_HOME/wt/$(echo $TE | tr -d -)
ok "kfk tidy --yes removes the worktree of a closed task and leaves its branch, and what was committed on it" '[ -f "$WE/out.txt" ] && $K tidy --yes --days 0 > "$T/tidied.out" && grep -qx "$(basename "$WE") removed" "$T/tidied.out" && grep -qE "^removed 1 worktree\(s\) of closed tasks; [0-9]+ stay, [0-9]+ of them due and not removed" "$T/tidied.out" && [ ! -e "$WE" ] && [ -f "$WD/notes.txt" ] && [ "$(git -C "$REPO" show "kfk/$(basename "$WE"):out.txt")" = good ] && $K diwan status | grep -q "tidy  *removed 1 worktree"'
# Where the open work stands: kfk status says how many orchestrators are up, where each open milestone stands, and
# why what is to do beneath them has not begun; kfk report says which milestones, and how many agents worked at once.
ok "kfk status says how many orchestrators are up, and that the milestone whose tasks are all done is not closed" '$K status > "$T/stand.out" && grep -qE "^orchestrators up: [0-9]+ of at most [0-9]+ \(max_orchestrators\)$" "$T/stand.out" && grep -qE "^open milestones: [0-9]+ \|.* [0-9]+ finished beneath and not closed" "$T/stand.out" && grep -qE "^tasks to do beneath them: [0-9]+" "$T/stand.out"'
$K task add "stands" --kind milestone --owner o1 --spec s --dod d --check true >/dev/null
MT=$(sqlite3 "$KFK_HOME/kfk.db" "select label from tasks order by id desc limit 1")
$K task add "can start" --parent $MT --class mech --spec "write good" --dod d --check "grep -q good out.txt" >/dev/null
ok "a task that can start under a milestone that no loop runs is counted so, and kfk report names the milestone" '$K status | grep -qE "^tasks to do beneath them: .*[0-9]+ can start, and no loop runs them" && $K report > "$T/stand-report.out" && grep -qx "where the open work stands now:" "$T/stand-report.out" && grep -qE "^open milestones +how many +still the longest +by owner" "$T/stand-report.out" && grep -qE "^with a task that can start +[0-9]+ +" "$T/stand-report.out" && grep -qE "^what can start and has no loop is under: (.*, )?$MT( |,)" "$T/stand-report.out" && grep -qE "^agents at work at once: [0-9.]+ on average and [0-9]+ at the most, of [0-9]+ allowed" "$T/stand-report.out"'
$K task pause $MT > /dev/null
ok "paused, the milestone stands so and its task is counted as paused" '$K status > "$T/stand-paused.out" && grep -qE "^open milestones: .* [0-9]+ paused( \||$)" "$T/stand-paused.out" && grep -qE "^tasks to do beneath them: .* [0-9]+ paused( \||$)" "$T/stand-paused.out" && ! $K report | grep -qE "^what can start and has no loop is under: (.*, )?$MT( |,)"'
$K task cancel $MT > /dev/null
$K task done $MS > /dev/null
($K up > "$T/up-noticed.out" 2>&1 < /dev/null) & drawn $!
# Nothing is at work now: `kfk down` needs no word about agents. With --all the web view and the PostgreSQL of the
# archive are stopped too. A fleet that is down already is taken down again without harm, and stays held since when
# it first was.
ok "down, with the web view and the archive" '$K down --all > "$T/down-all.out" && grep -qx "kfk: the fleet is held: nothing new starts until kfk up" "$T/down-all.out" && grep -qx "web stopped" "$T/down-all.out" && grep -qE "^PostgreSQL (stopped|was not running)$" "$T/down-all.out" && grep -q "^down: nodes stopped; tasks, accounts and history are untouched. kfk up goes on with the work.$" "$T/down-all.out" && ! tmux -L $KFK_TMUX_SOCKET has-session -t "=kfk" 2>/dev/null && sleep 1 && ! curl -sf -m 2 http://127.0.0.1:$PORT/healthz >/dev/null'
HELD=$(db "select since from hold")
ok "down again changes nothing, and the fleet stays held since when it was" '[ -n "$HELD" ] && $K down | grep -q "^down: nodes stopped; " && [ "$(db "select since from hold")" = "$HELD" ]'
# Where the fleet starts: with --dir in the directory that is named, which is the default from then on; without
# it in the default. Where that cannot be (it is not there, or is no directory), kfk asks, and what it offers
# depends on what there is. What it asks is checked without an answer: it then starts nothing, which is fast.
# The default is the repository, since the first start.
mkdir -p "$T/side/app" "$T/two"; : > "$T/afile"
ok "up --dir with a directory that is not there offers the default, the directory it is called in, and to make it" '! (cd "$T/side" && $K up --dir "$TP/gone" > "$T/up-gone.out" 2>&1 < /dev/null) && grep -qxF "kfk: $TP/gone is not there." "$T/up-gone.out" && grep -qxF "  1  start in the default: $REPO" "$T/up-gone.out" && grep -qxF "  2  start here: $TP/side" "$T/up-gone.out" && grep -qxF "  3  make $TP/gone and start there" "$T/up-gone.out" && grep -q "^kfk: no answer: " "$T/up-gone.out" && [ ! -e "$T/gone" ]'
ok "a file is said to be no directory, and making it is not offered" '! (cd "$T/side" && $K up --dir "$TP/afile" > "$T/up-file.out" 2>&1 < /dev/null) && grep -qxF "kfk: $TP/afile is not a directory." "$T/up-file.out" && grep -qxF "  1  start in the default: $REPO" "$T/up-file.out" && grep -qxF "  2  start here: $TP/side" "$T/up-file.out" && [ "$(grep -c "^  [0-9]  " "$T/up-file.out")" = 2 ] && ! grep -q "make" "$T/up-file.out"'
ok "the default is offered once where kfk is called in it, and a path from here is read from here" '! $K up --dir ../gone > "$T/up-here.out" 2>&1 < /dev/null && grep -qxF "  1  start in the default, which is here: $REPO" "$T/up-here.out" && grep -qxF "  2  make $TP/gone and start there" "$T/up-here.out" && ! grep -q "start here" "$T/up-here.out"'
# An answer is a number or a path. No shell reads the path, so kfk reads it as one would: ~ is the home directory,
# quotes and a backslash keep a space. None of these paths is there, so kfk asks on, and gives up after five answers.
ok "at the question Enter asks again, a number that is not offered is said, and a path is read as a shell would" '! (cd "$T/side" && printf "%s\n" "" 7 "~/not-made" "\"$TP/a b\"" "$TP/c\\ d" | HOME="$TP/owner" $K up --dir "$TP/gone" > "$T/up-typed.out" 2>&1) && grep -qF "kfk: there is no 7 to choose" "$T/up-typed.out" && grep -qxF "  3  make $TP/owner/not-made and start there" "$T/up-typed.out" && grep -qxF "  3  make $TP/a b and start there" "$T/up-typed.out" && grep -qxF "  3  make $TP/c d and start there" "$T/up-typed.out" && [ "$(grep -o "a number, or the path of another directory: " "$T/up-typed.out" | wc -l | tr -d " ")" = 5 ] && grep -qxF "kfk: no directory was named in 5 answers. Say where to start: kfk up --dir <path>" "$T/up-typed.out" && [ ! -e "$T/owner" ]'
# To make the directory is offered where one can be made: the nearest thing that is there, at the path or above
# it, has to be a directory. Under a file nothing can be made, nor at or under a link that leads nowhere; such a
# link is there, and is no directory (also when it is named with a / at its end).
ln -s "$TP/nowhere" "$T/dangling"
asked() { (cd "$T/side" && $K up --dir "$1" > "$T/up-asked.out" 2>&1 < /dev/null); [ $? = 1 ] && [ "$(sed -n 1p "$T/up-asked.out")" = "kfk: $2" ] && grep -q "^kfk: no answer: " "$T/up-asked.out"; }   # what kfk up --dir $1 says first, asked without an answer
offered() { grep "^  [0-9]  " "$T/up-asked.out" | tr "\n" "|"; }   # and what it offers
ok "making it is not offered under a file" 'asked "$TP/afile/x/y" "$TP/afile/x/y is not there." && [ "$(offered)" = "  1  start in the default: $REPO|  2  start here: $TP/side|" ]'
ok "nor at a link that leads nowhere, which is said to be no directory, nor under one" 'asked "$TP/dangling" "$TP/dangling is not a directory." && [ "$(offered)" = "  1  start in the default: $REPO|  2  start here: $TP/side|" ] && asked "$TP/dangling/" "$TP/dangling is not a directory." && [ "$(offered)" = "  1  start in the default: $REPO|  2  start here: $TP/side|" ] && asked "$TP/dangling/x" "$TP/dangling/x is not there." && [ "$(offered)" = "  1  start in the default: $REPO|  2  start here: $TP/side|" ] && [ -L "$T/dangling" ] && [ ! -e "$T/nowhere" ]'
ok "and it is offered where a directory is the nearest thing above, however far" 'asked "$TP/side/new/deep" "$TP/side/new/deep is not there." && [ "$(offered)" = "  1  start in the default: $REPO|  2  start here: $TP/side|  3  make $TP/side/new/deep and start there|" ] && [ ! -e "$T/side/new" ]'
# A default that is a link to the directory kfk is called in leads here: it is offered once, as the default that is
# here (the system names here by its real path, the default is named as it was written).
ln -s "$TP/side" "$T/side-link"; $K config project_dir "$TP/side-link" >/dev/null
ok "a default that leads here by a link is offered once, as the default, which is here" 'asked "$TP/side/nope" "$TP/side/nope is not there." && [ "$(offered)" = "  1  start in the default, which is here: $TP/side-link|  2  make $TP/side/nope and start there|" ]'
$K config project_dir "$REPO" >/dev/null
# kfk may be called in a directory that has been removed since (the shell is still in it). Which directory that was
# cannot be told then, so a path that counts from it is refused: read from the root instead, "." would start the
# fleet in / and save that. A path from the root, or from the home directory, is taken as anywhere else.
CANNOT='is a path from the current directory, which cannot be told (it was removed, or a directory above it cannot be read). Give a full path (/... or ~/...)'
mkdir "$T/removed"; (cd "$T/removed" && rmdir "$T/removed" && $K up --dir . > "$T/up-removed.out" 2>&1 < /dev/null); REMOVED=$?
ok "called in a directory that is gone, up refuses a path from there, and saves and starts nothing" '[ $REMOVED = 1 ] && [ "$(cat "$T/up-removed.out")" = "kfk: \".\" $CANNOT" ] && [ "$(named project_dir)" = "\"$REPO\"" ] && ! tmux -L $KFK_TMUX_SOCKET has-session -t "=kfk" 2>/dev/null && $K status | grep -q "^fleet: down "'
# An empty --dir names no directory. Read as a path from here, it was the directory kfk was called in, where the
# fleet started without a question, and which was saved as the default.
(cd "$T/side" && $K up --dir "" > "$T/up-empty.out" 2>&1 < /dev/null); EMPTY=$?
ok "an empty --dir is refused, and up saves and starts nothing" '[ $EMPTY = 1 ] && [ "$(cat "$T/up-empty.out")" = "kfk: no directory was named (the path is empty)" ] && [ "$(named project_dir)" = "\"$REPO\"" ] && ! tmux -L $KFK_TMUX_SOCKET has-session -t "=kfk" 2>/dev/null'
mkdir "$T/removed"; (cd "$T/removed" && rmdir "$T/removed" && { $K config project_dir ./app > "$T/cfg-removed.out" 2>&1; echo $? > "$T/cfg-removed.code"; $K config project_dir "$TP/two" > "$T/cfg-removed-full.out" 2>&1; HOME="$TP/side" $K config project_dir "~/app" > "$T/cfg-removed-home.out" 2>&1; })
ok "so does kfk config project_dir, which takes a path from the root or from the home directory there" '[ "$(cat "$T/cfg-removed.code")" = 1 ] && [ "$(cat "$T/cfg-removed.out")" = "kfk: \"./app\" $CANNOT" ] && [ "$(cat "$T/cfg-removed-full.out")" = "project_dir = $TP/two" ] && [ "$(cat "$T/cfg-removed-home.out")" = "project_dir = $TP/side/app" ] && [ "$(named project_dir)" = "\"$TP/side/app\"" ]'
$K config project_dir "$REPO" >/dev/null
# At the question such a path is said and asked for again, and to start here is not offered: there is no here.
mkdir "$T/removed"; (cd "$T/removed" && rmdir "$T/removed" && printf "%s\n" ./x "~/not-made" | HOME="$TP/owner" $K up --dir "$TP/gone" > "$T/up-removed-typed.out" 2>&1); TYPED=$?
ok "at the question a path from there is said and asked for again, and to start here is not offered" '[ $TYPED = 1 ] && grep -qxF "kfk: $TP/gone is not there." "$T/up-removed-typed.out" && grep -qF "kfk: \"./x\" $CANNOT" "$T/up-removed-typed.out" && grep -qF "kfk: $TP/owner/not-made is not there." "$T/up-removed-typed.out" && [ "$(grep "^  [0-9]  " "$T/up-removed-typed.out" | tr "\n" "|")" = "  1  start in the default: $REPO|  2  make $TP/gone and start there|  1  start in the default: $REPO|  2  make $TP/owner/not-made and start there|" ] && [ "$(grep -o "a number, or the path of another directory: " "$T/up-removed-typed.out" | wc -l | tr -d " ")" = 3 ] && grep -q "^kfk: no answer: " "$T/up-removed-typed.out" && [ ! -e "$T/gone" ] && [ ! -e "$T/owner" ] && [ "$(named project_dir)" = "\"$REPO\"" ]'
# The default is written by hand as ~/...: nodes are started in it as it is written, where ~ is no directory, so
# kfk up writes it out in full (HOME is the directory above the repository for this call).
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m["project_dir"] = "~/repo"; json.dump(m, open(sys.argv[1], "w"))' "$KFK_HOME/settings.json"
LAST=$(sqlite3 "$KFK_HOME/kfk.db" "select max(id) from events")
(cd "$T/side" && HOME="$TP" $K up > "$T/up-default.out" 2>&1 < /dev/null); sleep 3
ok "a default written by hand as ~/... is taken, and written out in full" 'grep -qxF "kfk: $REPO is the default directory from now on ($KFK_HOME/settings.json)" "$T/up-default.out" && [ "$(named project_dir)" = "\"$REPO\"" ]'
ok "up after down resumes the conversation of cos" 'tmux -L $KFK_TMUX_SOCKET capture-pane -p -J -t "=kfk:=cos" | tr -d "\n" | grep -q -- "--resume"'
ok "and starts it once, not twice" '[ "$(sqlite3 "$KFK_HOME/kfk.db" "select count(*) from events where kind=\"node-start\" and id > $LAST")" = 1 ]'
ok "up takes the default without a question, wherever it is called" '! grep -q "a number, or" "$T/up-default.out" && grep -qxF "project dir: $REPO" "$T/up-default.out" && [ "$(node_dir)" = "$REPO" ] && [ "$(named project_dir)" = "\"$REPO\"" ]'
$K down >/dev/null; (cd "$T/two" && $K up --fresh --dir . > "$T/up-dot.out" 2>&1 < /dev/null); sleep 2
ok "up --fresh gives cos a new conversation" '! tmux -L $KFK_TMUX_SOCKET capture-pane -p -J -t "=kfk:=cos" | tr -d "\n" | grep -q -- "--resume"'
ok "up --dir takes a path from here, and the directory is the default from then on" 'grep -qxF "kfk: $TP/two is the default directory from now on ($KFK_HOME/settings.json)" "$T/up-dot.out" && [ "$(named project_dir)" = "\"$TP/two\"" ] && [ "$(node_dir)" = "$TP/two" ]'
# The default is written when it leads to another directory than the one this start is in: a link to that directory
# is left as the owner wrote it. And a node that is up is said to stay only when it stands somewhere else than this
# start is in: cos stands where the link leads.
ln -s "$TP/two" "$T/two-link"; $K config project_dir "$TP/two-link" >/dev/null
(cd "$T/side" && $K up --dir "$TP/two-link" > "$T/up-link.out" 2>&1 < /dev/null) & drawn $!
ok "a default that is a link to the directory of this start is left as it was written, and nothing is said of cos" '! grep -q "from now on" "$T/up-link.out" && ! grep -q "note - " "$T/up-link.out" && grep -qxF "project dir: $TP/two" "$T/up-link.out" && [ "$(named project_dir)" = "\"$TP/two-link\"" ] && [ "$(node_dir)" = "$TP/two" ]'
# With another directory, that one is the default from now on. cos is up and is not moved there: kfk says so, and
# says when a node starts there.
(cd "$T/side" && $K up --dir "$REPO" > "$T/up-moved.out" 2>&1 < /dev/null) & drawn $!
ok "up --dir with another directory while cos is up says that cos stays where it was started, and it does" 'grep -qxF "kfk: $REPO is the default directory from now on ($KFK_HOME/settings.json)" "$T/up-moved.out" && grep -qxF "kfk: note - cos is up and stays in the directory it was started in; a node starts in $REPO when it is next started (cos: kfk down, then kfk up)" "$T/up-moved.out" && [ "$(node_dir)" = "$TP/two" ] && [ "$(named project_dir)" = "\"$REPO\"" ]'
# After `kfk down`, `kfk up` starts cos there. It is called in a directory that is gone here: the default is a path
# from the root, so the fleet starts, and in that directory (kfk goes there first: a tmux server that is started
# in a directory that is not there puts every window there).
$K down >/dev/null
mkdir "$T/removed"; (cd "$T/removed" && rmdir "$T/removed" && $K up > "$T/up-next.out" 2>&1 < /dev/null) & drawn $!; NEXT=$?
ok "after down, up starts cos in the new default, also where it is called in a directory that is gone" '[ $NEXT = 0 ] && [ "$(node_dir)" = "$REPO" ] && grep -qxF "project dir: $REPO" "$T/up-next.out" && ! grep -q "note - " "$T/up-next.out" && ! grep -q "from now on" "$T/up-next.out" && ! grep -q "a number, or" "$T/up-next.out" && [ "$(named project_dir)" = "\"$REPO\"" ]'
$K down >/dev/null
# asked about a directory that is not there, the owner types another instead: a path from where kfk was called
(cd "$T/side" && echo ./app | $K up --dir "$TP/gone" > "$T/up-other.out" 2>&1)
ok "a path that is typed at the question is where it starts, and is the default from then on" 'grep -qF "kfk: $TP/side/app is the default directory from now on" "$T/up-other.out" && [ "$(named project_dir)" = "\"$TP/side/app\"" ] && [ "$(node_dir)" = "$TP/side/app" ] && [ ! -e "$T/gone" ]'
$K down >/dev/null
# the default has been removed since: kfk says so, and makes it again when that is what is chosen
rm -rf "$T/side/app"
(cd "$T/side" && echo 2 | $K up > "$T/up-made.out" 2>&1)
ok "a default that is not there any more is said, and is made again when that is chosen" 'grep -qxF "kfk: the default directory $TP/side/app is not there any more." "$T/up-made.out" && grep -qxF "  1  start here: $TP/side" "$T/up-made.out" && grep -qxF "  2  make $TP/side/app and start there" "$T/up-made.out" && ! grep -q "start in the default" "$T/up-made.out" && [ -d "$T/side/app" ] && [ "$(node_dir)" = "$TP/side/app" ] && [ "$(named project_dir)" = "\"$TP/side/app\"" ]'
$K down >/dev/null

# Before a node starts, kfk asks every account about the node's model with one small call: its answer has the
# window of the model's own family, which no status line shows. What the fake claude answers is written into
# $KFK_FAKE_ANSWERS here. What earlier questions found is forgotten before each start, so that each one asks anew.
forget() { sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "update accounts set probed='{}'"; }
answers() { printf '%s\n' "$@" > "$KFK_FAKE_ANSWERS"; }
seat_slot() { sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "select slot||(case pinned when 1 then ' pinned' else '' end) from seats where seat='cos'" 2>/dev/null; }
RESET='until [A-Z][a-z]{2} [0-9]{2}:[0-9]{2}'
CS=$(sqlite3 "$KFK_HOME/kfk.db" "select slot from seats where seat='cos'")
forget; answers "$(tok $CS) fable full" "* * room"
($K up > "$T/up-full.out" 2>&1 < /dev/null) & drawn $!
NS=$(seat_slot)
ok "kfk up asks every account about the model of cos, which leaves the one that is full for it, and says so" 'grep -qxF "kfk: asked 3 accounts about fable: 2 have room, 1 is full" "$T/up-full.out" && [ -n "$NS" ] && [ "$NS" != "$CS" ] && grep -qE "^kfk: cos goes to slot $NS \(wk 20%, wk fable 5%\); it was on slot $CS, which is full for fable $RESET\$" "$T/up-full.out" && $K status | grep -qE "^cos +up +$NS "'
# A slot that is named pins the seat: it stays there while that account has room, though another has more
answers "$(tok $CS) fable room 60 70" "* * room"
$K swap cos $CS > "$T/swap-pin.out" 2>&1
$K down >/dev/null; forget
($K up > "$T/up-pinned.out" 2>&1 < /dev/null) & drawn $!
ok "a slot that is named pins the seat, which stays there while the account has room" 'grep -qxF "cos: slot $NS -> $CS, pinned (kfk seat auto cos lets kfk choose again) | restarted, session kept" "$T/swap-pin.out" && grep -qxF "kfk: asked 3 accounts about fable: 3 have room" "$T/up-pinned.out" && ! grep -q "^kfk: cos " "$T/up-pinned.out" && [ "$(seat_slot)" = "$CS pinned" ] && $K seat ls | grep -qE "^cos +up +$CS pinned +"'
answers "$(tok $CS) fable full" "* * room"
$K down >/dev/null; forget
($K up > "$T/up-unpinned.out" 2>&1 < /dev/null) & drawn $!
NS=$(seat_slot)
ok "and leaves it when the account is full, and is pinned no longer" '[ -n "$NS" ] && [ "$NS" != "$CS" ] && [ "${NS% pinned}" = "$NS" ] && grep -qE "^kfk: cos goes to slot $NS \(wk 20%, wk fable 5%\); it was on slot $CS, which is full for fable $RESET; it was pinned there, and is not any more\$" "$T/up-unpinned.out"'
# When no account answers (an older Claude Code that does not know the options of the call), nothing is moved and
# no pin is taken off; kfk says why. Here cos is put back on the account that was full, and pinned there. One
# account does not answer for ten minutes: kfk up waits for it no longer than the 30 seconds a question has (what
# it does after that takes a few seconds more, or more on a busy machine; 120 is far below ten minutes).
answers "$(tok 2) * slow" "* * unknown"
$K seat set cos $CS > /dev/null; $K down >/dev/null; forget
UP_AT=$SECONDS
($K up > "$T/up-unanswered.out" 2>&1 < /dev/null) & drawn $!
UP_TOOK=$((SECONDS - UP_AT))
ok "a seat is not moved when no account answers, and kfk says why, after no more than the time a question has" 'grep -qxF "kfk: asked 3 accounts about fable: 3 gave no answer (error: unknown option '"'--tools'"')" "$T/up-unanswered.out" && grep -qxF "kfk: no account answered about fable (error: unknown option '"'--tools'"'); cos stays on slot $CS; it is pinned there" "$T/up-unanswered.out" && [ "$(seat_slot)" = "$CS pinned" ] && $K status | grep -qE "^cos +up +$CS pinned " && [ "$UP_TOOK" -lt 120 ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select json_extract(probed, \"\$.fable.state\") from accounts where slot=2")" = failed ]'
ok "kfk seat auto takes the pin off, and kfk chooses the account of cos again from its next start" '$K seat auto cos > "$T/auto.out" && grep -qxF "cos: not pinned any more; kfk chooses its account from its next start (it is on slot $CS now)" "$T/auto.out" && grep -qE "^cos +up +$CS +" "$T/auto.out" && [ "$(seat_slot)" = "$CS" ] && $K seat auto cos | grep -qxF "cos: was not pinned; kfk chooses its account from its next start (it is on slot $CS now)" && ! $K seat auto o9 2>/dev/null'
# The screen of a node says that its account hit fable's limit (as Claude Code 2.1.337 draws it), and the account,
# asked, says that it has room: the node is not moved. (An answer is what counts.)
answers "$(tok $CS) fable screen-limit" "* * room"
$K down >/dev/null; forget
# (the restarts that diwan made of cos so far this hour are not what this is about: their count starts again here)
sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "update seats set restarts='[]' where seat='cos'"
($K up > "$T/up-screen.out" 2>&1 < /dev/null) & drawn $!
ROTATED=$(sqlite3 "$KFK_HOME/kfk.db" "select count(*) from events where kind='rotate'")
for i in $(seq 120); do $K status 2>/dev/null | grep -qxF "cos: its account hit a usage limit" && break; sleep 0.5; done; sleep 5
ok "the screen alone does not move a node when its account answers that it has room" 'grep -qxF "cos: its account hit a usage limit" "$T/up-screen.out" && $K status | grep -qxF "cos: its account hit a usage limit" && [ "$(seat_slot)" = "$CS" ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select count(*) from events where kind=\"rotate\"")" = "$ROTATED" ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select json_extract(probed, \"\$.fable.state\") from accounts where slot=$CS")" = ok ]'
# While diwan may not restart a node (it did 3 times in the last hour), a limit that comes on its screen is noted in
# words that say so; once it may again, it takes the limit for one that is new on the screen, and asks the account
# at once, whatever that said a moment before. (The three restarts are put on record by hand, and the note is taken
# away, which stands for a limit that comes meanwhile.)
NOW=$(date +%s); sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "update seats set note='', restarts='[$NOW,$NOW,$NOW]' where seat='cos'"
HELD="cos: its account hit a usage limit; diwan restarted it 3 times in the last hour, and does not move it before "
for i in $(seq 120); do $K status 2>/dev/null | grep -qF "$HELD" && break; sleep 0.5; done
$K status > "$T/status-held.out"; LOGN=$(wc -l < "$KFK_HOME/log/diwan.log")
sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "update seats set restarts='[]' where seat='cos'"
ASKED_AGAIN="asked 1 account about fable: 1 has room (for cos, whose screen shows a usage limit)"
for i in $(seq 120); do tail -n +$((LOGN + 1)) "$KFK_HOME/log/diwan.log" | grep -qF "$ASKED_AGAIN" && break; sleep 0.5; done
ok "a limit that comes while diwan may not move a node is noted so, and its account is asked as soon as diwan may" 'grep -qF "$HELD" "$T/status-held.out" && tail -n +$((LOGN + 1)) "$KFK_HOME/log/diwan.log" | grep -qF "$ASKED_AGAIN" && $K status | grep -qxF "cos: its account hit a usage limit" && [ "$(seat_slot)" = "$CS" ]'
# The account gives no answer when the limit is new on the screen: cos leaves it, and nothing on record would keep other
# work off it. So what the screen says does: until the reset it names or, where that is long past as here, for a
# quarter of an hour. An answer of the account takes that off.
answers "$(tok $CS) fable unknown" "* * room"; LOGN=$(wc -l < "$KFK_HOME/log/diwan.log")
sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "update seats set note='', restarts='[]' where seat='cos'"
for i in $(seq 240); do NS=$(seat_slot); [ -n "$NS" ] && [ "$NS" != "$CS" ] && tail -n +$((LOGN + 1)) "$KFK_HOME/log/diwan.log" | grep -qF "is left alone" && break; sleep 0.5; done
$K accounts > "$T/accounts-marked.out"
ok "an account that gives no answer is left alone for what the screen of its node says" '[ "$NS" != "$CS" ] && tail -n +$((LOGN + 1)) "$KFK_HOME/log/diwan.log" | grep -qE " slot $CS is left alone for fable until [A-Z][a-z]{2} [0-9:]{5}: cos is at a limit there, and the account gave no answer\$" && grep -E "^$CS " "$T/accounts-marked.out" | grep -qF "blocked@fable FULL" && ! grep -vE "^$CS " "$T/accounts-marked.out" | grep -qF "blocked@"'
answers "* * room"; $K check -m fable "$CS" >/dev/null; $K accounts > "$T/accounts-answered.out"
ok "an answer of that account about the model takes the mark off" '! grep -qF "blocked@" "$T/accounts-answered.out"'
CS=$NS; sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "update seats set restarts='[]' where seat='cos'"
# Its account becomes full for fable while it runs. diwan asks the account under a node again once its answer is
# older than probe_fresh_s (a few seconds here), and moves the node, with its session kept. cos is started again
# first, with a screen that shows no limit: so that what moves it is diwan's question (the sweep, which says so in
# diwan's log before the move), and not the words on its screen.
answers "* * room"
$K down >/dev/null; forget
($K up > /dev/null 2>&1 < /dev/null) & drawn $!
ROTATED=$(sqlite3 "$KFK_HOME/kfk.db" "select count(*) from events where kind='rotate'"); LOGN=$(wc -l < "$KFK_HOME/log/diwan.log")
SID=$(sqlite3 "$KFK_HOME/kfk.db" "select sid from seats where seat='cos'")
answers "$(tok $CS) fable full" "* * room"
$K config probe_fresh_s 3 >/dev/null
logged() { tail -n +$((LOGN + 1)) "$KFK_HOME/log/diwan.log" | grep -nE "$1" | head -1 | cut -d: -f1; }
# (a move is in the store before it is in diwan's log, which a round writes when it ends: both are waited for)
for i in $(seq 240); do NS=$(seat_slot); [ -n "$NS" ] && [ "$NS" != "$CS" ] && [ "$(sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "select count(*) from events where kind=\"rotate\"" 2>/dev/null)" -gt "$ROTATED" ] && [ -n "$(logged " rotated cos goes to slot ")" ] && break; sleep 0.5; done
SWEPT=$(logged " asked [0-9]+ accounts? about fable: ([a-z0-9 ,]*, )?1 is full(;|\$)"); MOVED=$(logged " rotated cos goes to slot ")
WAS_FAILS=$fails
ok "diwan moves a running node whose account became full for its family, with its session kept" '[ "$NS" != "$CS" ] && [ -n "$SWEPT" ] && [ -n "$MOVED" ] && [ "$SWEPT" -lt "$MOVED" ] && ! pane | grep -q "hit your" && $K diwan | grep -qE "rotate cos goes to slot $NS \(wk 20%, wk fable 5%\); it was on slot $CS, which is full for fable $RESET \| restarted, session kept \(its account reached 100% of a usage window for fable\)" && { for i in $(seq 60); do pane | tr -d "\n" | grep -q -- "--resume $SID" && break; sleep 0.5; done; pane | tr -d "\n" | grep -q -- "--resume $SID"; }'
[ "$fails" = "$WAS_FAILS" ] || { echo "cos was on slot $CS and is on $NS; in the new lines of diwan's log the question is line ${SWEPT:-(none)} and the move line ${MOVED:-(none)}. They are:"; tail -n +$((LOGN + 1)) "$KFK_HOME/log/diwan.log"; }
$K config probe_fresh_s --unset >/dev/null
# kfk check -m asks on a model, as kfk asks before it places a node; its plain call stays as it was (on haiku)
answers "tok-a fable room 30 40" "tok-b fable full" "tok-c * refused"
$K check -m fable 0,1,2 > "$T/check-m.out"; CHECKED=$?
ok "kfk check -m asks every slot on the model, says how each stands, and exits 1 when one is not ok" '[ $CHECKED = 1 ] && [ "$(sed -n 1p "$T/check-m.out")" = "slot 0: ok | wk 30%, wk fable 40%" ] && sed -n 2p "$T/check-m.out" | grep -qE "^slot 1: full for fable $RESET\$" && [ "$(sed -n 3p "$T/check-m.out")" = "slot 2: REJECTED (mint again: kfk auth 2)" ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select json_extract(probed, \"\$.fable.state\") from accounts where slot=1")" = full ] && $K check --model fable 0 | grep -qxF "slot 0: ok | wk 30%, wk fable 40%" && $K check 0,2 | grep -qxF "slot 2: ok"'
# (a data home with no pool: the one account is the login Claude Code has, which is handed no token)
answers "- * signed-out" "* * signed-out"
ok "a login that is not signed in is REJECTED, in the words of Claude Code, which name what to do" '! ah check -m fable > "$T/check-login.out" 2>&1 && grep -qx "slot login: REJECTED (Not logged in · Please run /login)" "$T/check-login.out"'
ok "the same words from a session that was handed a token say nothing of the account: the token was not read" '! $K check -m fable 0 > "$T/check-unread.out" 2>&1 && grep -qx "slot 0: call failed (Claude Code sent no request: it did not read the token it was given (Not logged in · Please run /login))" "$T/check-unread.out"'
ok "kfk check with no model says the same of both" '! ah check > "$T/check-login2.out" 2>&1 && grep -qx "slot login: REJECTED (Not logged in · Please run /login)" "$T/check-login2.out" && ! $K check 0 > "$T/check-unread2.out" 2>&1 && grep -qx "slot 0: call failed (Claude Code sent no request: it did not read the token it was given (Not logged in · Please run /login))" "$T/check-unread2.out"'
ok "kfk check asks no other login for an account whose token is not there or cannot be read" 'ah check 5 > "$T/check-none.out" 2>&1; grep -qx "slot 5: not asked: it holds no token (kfk auth 5)" "$T/check-none.out" && echo "not json" > "$T/bad-store.json" && ! KFK_TOKEN_FILE="$T/bad-store.json" ah check 5 > "$T/check-store.out" 2>&1 && grep -q "^slot 5: not asked: the token store cannot be read (" "$T/check-store.out"'
# (an API key where a token belongs, put there by hand; built here, so that nothing in this file looks like one)
TOK2="sk-ant-oat01-$(printf 't%.0s' $(seq 95))"; AKEY="sk-ant-api03-$(printf 'k%.0s' $(seq 95))"; printf '{"5":"%s"}' "$AKEY" > "$T/key-store.json"; with_key() { KFK_TOKEN_FILE="$T/key-store.json" ah "$@"; }
sqlite3 -cmd ".timeout 5000" "$T/as/kfk.db" "insert into accounts(slot,label) values(5,'key@x')"
ok "an API key where a token belongs is handed to nothing: the account counts as one without a token" 'with_key accounts | grep -qE "^5 +key@x +- +NO TOKEN" && ! with_key check 5 > "$T/check-key.out" 2>&1 && grep -qx "slot 5: not asked: it holds no token (kfk auth 5)" "$T/check-key.out" && ! with_key as 5 touch "$T/ran-on-a-key" > "$T/as-key.out" 2>&1 && grep -q "slot 5 has no token (kfk auth 5)" "$T/as-key.out" && [ ! -e "$T/ran-on-a-key" ]'
# An account on an API key that is off, as each is until its owner turns it on: kfk starts nothing on it, asks it
# nothing, and hands the key to nothing. (In the data home without a pool: with that account alone, all work runs on
# the saved login.)
sqlite3 -cmd ".timeout 5000" "$T/as/kfk.db" "update accounts set kind='key', off=1 where slot=5; update seats set slot=-1"
ok "an account on an API key is off, and kfk accounts says that no agent runs on it, and where work runs instead" 'with_key accounts > "$T/key-ls.out" && grep -qE "^5 +key@x +- +off +key " "$T/key-ls.out" && grep -qE "^login +saved-login +- +ok +- " "$T/key-ls.out" && grep -qx "slot 5 holds an API key: off, no agent runs on it" "$T/key-ls.out" && grep -qx "no account in the pool is on: new work runs on the login that Claude Code has saved" "$T/key-ls.out"'
keyed() { "$@" > "$T/keyed.out" 2>&1; }
ok "it is not handed to a command, given a seat or signed in to" '! keyed with_key as 5 touch "$T/ran-on-a-key" && grep -qx "kfk: slot 5 holds an API key, which kfk hands to no command" "$T/keyed.out" && [ ! -e "$T/ran-on-a-key" ] && ! keyed with_key seat set o1 5 && grep -qx "kfk: slot 5 holds an API key, and kfk runs no node on one" "$T/keyed.out" && ! keyed with_key swap o1 5 -n && grep -qx "kfk: slot 5 holds an API key, and kfk runs no node on one" "$T/keyed.out" && ! keyed with_key auth 5 --paste -l x@x && grep -qx "kfk: slot 5 holds an API key, and a slot does not change its kind: name another slot, or none for the next free one (kfk auth)" "$T/keyed.out" && [ "$(sqlite3 "$T/as/kfk.db" "select off, kind, label from accounts where slot=5")" = "1|key|key@x" ]'
KEYSAYS="slot 5: not asked: an API key is paid by use, and is asked only by itself (kfk check 5)"
ok "kfk check does not ask it on a model or beside others, and asks no other login in its place" '! keyed with_key check 5 -m fable && [ "$(cat "$T/keyed.out")" = "$KEYSAYS" ] && ! keyed with_key check 5,9 && [ "$(cat "$T/keyed.out")" = "$(printf "%s\n" "$KEYSAYS" "slot 9: not asked: it holds no token (kfk auth 9)")" ]'
ok "kfk check of the pool leaves it out and says so; with nothing else in the pool the saved login is asked" 'KFK_FAKE_ANSWERS= keyed with_key check && [ "$(sed -n 1p "$T/keyed.out")" = "$KEYSAYS" ] && [ "$(sed -n 2p "$T/keyed.out")" = "slot login: ok" ] && [ "$(wc -l < "$T/keyed.out")" -eq 2 ]'
# (a store that does not let the entry go: the file can be read and not written, and then not even read)
for mode in 400 000; do
  chmod $mode "$T/key-store.json"
  ok "a key that may still be kept after kfk rm keeps its account, and kfk says so ($mode)" '! keyed with_key rm 5 -y && grep -q "The key itself stays valid until it is revoked in the Claude Console" "$T/keyed.out" && grep -q "^kfk: the key of slot 5 is still kept, or the token store cannot be asked" "$T/keyed.out" && [ "$(sqlite3 "$T/as/kfk.db" "select count(*) from accounts where slot=5")" = 1 ]'
done
chmod 600 "$T/key-store.json"
sqlite3 -cmd ".timeout 5000" "$T/as/kfk.db" "insert into accounts(slot,label) values(6,'last@x')"
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m["6"] = "tok-last"; json.dump(m, open(sys.argv[1], "w"))' "$T/key-store.json"
ok "beside an account that answers, it does not make kfk check a failure" 'KFK_FAKE_ANSWERS= keyed with_key check && [ "$(cat "$T/keyed.out")" = "$(printf "%s\n" "$KEYSAYS" "slot 6: ok")" ] && KFK_FAKE_ANSWERS= keyed with_key check all'
ok "kfk off of the last account that is on, and kfk rm of it, say that new work runs on the saved login" 'keyed with_key off 6 && grep -qx "kfk: note - no account in the pool is on: new work runs on the login that Claude Code has saved" "$T/keyed.out" && with_key on 6 > /dev/null && keyed with_key rm 6 -y && grep -qx "kfk: note - no account in the pool is on: new work runs on the login that Claude Code has saved" "$T/keyed.out"'
sqlite3 -cmd ".timeout 5000" "$T/as/kfk.db" "insert into accounts(slot,label) values(7,'stays@x')"
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m["7"] = "tok-stays"; json.dump(m, open(sys.argv[1], "w"))' "$T/key-store.json"; chmod 400 "$T/key-store.json"
ok "a token that may still be kept after kfk rm is said to be, and its account is gone" '! keyed with_key rm 7 -y && grep -qx "slot 7 removed" "$T/keyed.out" && grep -q "^kfk: the token of slot 7 may still be kept: .* cannot be written: .*: security delete-generic-password -s kfk -a slot7$" "$T/keyed.out" && [ "$(sqlite3 "$T/as/kfk.db" "select count(*) from accounts where slot=7")" = 0 ]'
chmod 600 "$T/key-store.json"
ok "a key that is let go goes with its account" 'mv "$T/key-store.json" "$T/key-store.aside" && echo "{}" > "$T/key-store.json" && with_key label 5 key2@x | grep -qx "kfk: note - no key is kept for slot 5, so only the pool has the label (kfk auth --api-key 5 takes one)" && mv "$T/key-store.aside" "$T/key-store.json" && keyed with_key rm 5 -y && grep -qx "slot 5 removed" "$T/keyed.out" && ! grep -q api03 "$T/key-store.json" && [ "$(sqlite3 "$T/as/kfk.db" "select count(*) from accounts where slot>=0")" = 0 ]'
# An API key is entered by its owner, tried with one small call, and kept. (kfk is run here under a path that a shell
# has to be given in quotes, and without what a session sets: this script may itself run in one.)
mkdir "$T/it's here"; OWN="$T/it's here/kfk"; ln -s "$K" "$OWN"; echo "{}" > "$T/key-store.json"; BKEY="sk-ant-api03-$(printf 'b%.0s' $(seq 95))"
own_in() { local set=$1; shift; env -u KFK_SEAT -u KFK_TASK -u CLAUDECODE -u CLAUDE_CODE_CHILD_SESSION -u KFK_IN_SESSION -u ANTHROPIC_BASE_URL "$set" KFK_HOME="$T/as" KFK_TOKEN_FILE="$T/key-store.json" "$@"; }
own() { own_in NOTHING=1 "$OWN" "$@"; }
in_a() { local set=$1; shift; own_in "$set" "$OWN" "$@"; }
at_a_terminal() { local types=$1; shift; own_in NOTHING=1 python3 "$HERE/at-a-terminal.py" "$T/tty.out" "$types" "$OWN" "$@"; }
gives() { local key=$1; shift; printf '%s\n' "$key" | "$@" > "$T/keyed.out" 2>&1; }   # what kfk is given at its question
says() { grep -qxF -- "$1" "$T/keyed.out"; }
kept_for() { python3 -c 'import json, sys; print(json.load(open(sys.argv[1])).get(sys.argv[2], "nothing"))' "$T/key-store.json" "$1"; }
answers "$AKEY * room" "$BKEY * refused" "* * signed-out"
ok "kfk auth --api-key says who pays, tries the key, and keeps it in the next free slot, where it is off" 'gives "$AKEY" own auth --api-key && says "kfk: slot 0 is the next free one" && grep -q "^kfk: an API key is billed by use, to the organization in the Claude Console" "$T/keyed.out" && says "slot 0 = api-key, an API key, verified ok. It is off: no agent runs on it until you turn it on (kfk on 0 --usd 20)" && says "kfk: note - no account in the pool is on: new work runs on the login that Claude Code has saved" && [ "$(kept_for 0)" = "$AKEY" ] && [ "$(sqlite3 "$T/as/kfk.db" "select kind, off, label from accounts where slot=0")" = "key|1|api-key" ] && own accounts | grep -qE "^0 +api-key +[0-9-]+ +off +key "'
ok "no part of the key is in what kfk prints, in its data home, or in a label" '! grep -qF kkkkkkkk "$T/keyed.out" && ! grep -rqF kkkkkkkk "$T/as" && ! grep -qF kkkkkkkk "$T/key-store.json.labels"'
ok "a key that is refused, one that cannot be tried, and one that is not whole are not stored, and the one that is kept stays" '! gives "$BKEY" own auth -K 0 && says "kfk: the server refused this key (Invalid API key · Fix external API key); nothing stored" && ! gives "$BKEY" in_a KFK_CLAUDE=/nonexistent/claude auth -K 0 && grep -q "^kfk: the call that tries the key failed (cannot start /nonexistent/claude: .*nothing stored" "$T/keyed.out" && ! gives "${BKEY:0:57}" own auth -K 0 && says "kfk: that is not a whole API key (57 characters); nothing stored" && ! gives "$TOK2" own auth -K 0 && says "kfk: that is the token of a subscription (kfk auth --paste takes one); nothing stored" && ! gives "" own auth -K 0 && says "kfk: no key was given; nothing stored" && [ "$(kept_for 0)" = "$AKEY" ] && [ "$(sqlite3 "$T/as/kfk.db" "select count(*) from accounts where slot>=0")" = 1 ]'
ok "one key goes into one slot" '! gives "$AKEY" own auth -K && says "kfk: this key is in slot 0 already; nothing stored" && ! gives "$AKEY" own auth -K 7,8 && grep -q "^kfk: an API key goes into one slot" "$T/keyed.out"'
answers "$BKEY * room" "* * signed-out"
ok "another key takes the place of the one in its slot, with its label or a new one" 'gives "$BKEY" own auth -K 0 && says "kfk: slot 0 (api-key) is an account on an API key: this key takes its place once it has been tried, and until then nothing changes" && says "kfk: note - a key that was there before stays valid until it is revoked in the Claude Console" && says "slot 0 = api-key, an API key, verified ok. It is off: no agent runs on it until you turn it on (kfk on 0 --usd 20)" && [ "$(kept_for 0)" = "$BKEY" ] && gives "$BKEY" own auth -K 0 -l work@x && says "slot 0 = work@x, an API key, verified ok. It is off: no agent runs on it until you turn it on (kfk on 0 --usd 20)" && [ "$(sqlite3 "$T/as/kfk.db" "select kind, off, label from accounts where slot=0")" = "key|1|work@x" ]'
# What an attempt on a key cost is said apart from the rest, and that it ran on one. (Put there by hand.)
sqlite3 -cmd ".timeout 5000" "$T/as/kfk.db" "insert into tasks(id,title,kind,label,num,status,class,runner,created,updated) values(901,'on a key','task','T-901',901,'running','impl',$$,strftime('%s','now'),strftime('%s','now')); insert into runs(task,attempt,slot,model,effort,status,started,cost,runner,pid) values(901,1,0,'m','e','running',strftime('%s','now'),0.25,$$,$$); insert into runs(task,attempt,slot,model,effort,status,started,ended,cost) values(901,1,0,'m','e','lost',strftime('%s','now'),strftime('%s','now'),1.5),(901,1,1,'m','e','fail',strftime('%s','now'),strftime('%s','now'),2.5)"
own status > "$T/ran-on.1"; own task show T-901 >> "$T/ran-on.1"; own report >> "$T/ran-on.1"
sqlite3 -cmd ".timeout 5000" "$T/as/kfk.db" "update runs set kind='key' where slot=0 and task=901"
own status > "$T/ran-on.2"; own task show T-901 >> "$T/ran-on.2"; own report >> "$T/ran-on.2"
ok "kfk status, task show and report say which attempts ran on an API key, and what these cost" '! grep -q "API key)\|on an API key:" "$T/ran-on.1" && [ "$(grep -c "| m/e slot 0 (API key) |" "$T/ran-on.2")" = 3 ] && grep -q "| m/e slot 1 |" "$T/ran-on.2" && grep -qxF "on an API key: 1 of the agent runs, \$1.50 by Claude Code'"'"'s estimate at list price (a run at work is not in it yet, and what one that was cut short has used may be missing); what is billed for them stands in the Claude Console" "$T/ran-on.2" && grep -q "(API-equivalent) \$4.00" "$T/ran-on.2"'
sqlite3 -cmd ".timeout 5000" "$T/as/kfk.db" "delete from runs where task=901; delete from tasks where id=901"
# Slot 1 holds an account that was signed in; o1 still runs on slot 2 and an agent on slot 3; and slot 4 keeps a token
# and slot 6 a key that no account here uses.
answers "$AKEY * room" "$BKEY * room" "* * signed-out"
sqlite3 -cmd ".timeout 5000" "$T/as/kfk.db" "insert into accounts(slot,label) values(1,'a@x'); update seats set slot=2, state='up'; insert into runs(task,attempt,slot,model,effort,status,started) values(1,1,3,'m','e','running',0)"
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m.update({"1": "tok-1", "4": "kept", "6": sys.argv[2]}); json.dump(m, open(sys.argv[1], "w"))' "$T/key-store.json" "$AKEY"
refused() { local why=$1; shift; ! gives "$@" && grep -q "^kfk: $why" "$T/keyed.out" && ! grep -q "kfk rm" "$T/keyed.out"; }
STRAY="slot 6: not asked: it holds no account here, and what is kept for it is an API key"; ELSE="or none for the next free one (kfk auth --api-key)\$"   # (the end of a refusal that comes before the key is asked for)
ok "a slot keeps its kind, and neither a key nor a token is written over a key that another may use" 'refused "slot 1 holds an account that was signed in, and a slot does not change its kind: name another slot, $ELSE" "$AKEY" own auth -K 1 && refused "slot 0 holds an API key, and a slot does not change its kind: name another slot" "$TOK2" own auth 0 --paste -l x@x && refused "a token is kept for slot 4 that no account here uses, .*$ELSE" "$AKEY" own auth -K 4 && refused "an API key is kept for slot 6 that no account here uses" "$TOK2" own auth 6 --paste -l x@x && ! gives "" own check 6 && says "$STRAY" && ! gives "" own check 6 -m fable && says "$STRAY" && [ "$(kept_for 0) $(kept_for 1) $(kept_for 4) $(kept_for 6)" = "$BKEY tok-1 kept $AKEY" ]'
ok "nor is a key put where a node or an agent still runs, which kfk says" 'refused "o1 still runs on slot 2: name another slot, $ELSE" "$AKEY" own auth -K 2 && refused "an agent still runs on slot 3: name another slot, $ELSE" "$AKEY" own auth -K 3 && refused "no key was given; nothing stored" "" own auth -K && says "kfk: passed over slot 2: o1 still runs on it" && says "kfk: passed over slot 3: an agent still runs on it" && says "kfk: passed over slot(s) 4: something is kept there that no account here uses" && says "kfk: slot 5 is the next free one"'
ok "a key that cannot be kept leaves no account behind, and one is not entered while nobody can tell what is kept" 'chmod 400 "$T/key-store.json"; refused ".*; nothing stored$" "$AKEY" own auth -K 5 && [ "$(sqlite3 "$T/as/kfk.db" "select count(*) from accounts where slot=5")" = 0 ]; WROTE=$?; chmod 600 "$T/key-store.json"; mv "$T/key-store.json" "$T/key-store.aside"; echo "not json" > "$T/key-store.json"; refused "the token store cannot be read (.*so nobody can tell whether slot 0 is free$" "$AKEY" own_in NOTHING=1 KFK_HOME="$T/as-none" "$OWN" auth -K && refused "the token store cannot be read (.*so nobody can tell whether slot 5 is free$" "$AKEY" own auth -K 5 && [ "$(cat "$T/key-store.json")" = "not json" ]; READ=$?; mv "$T/key-store.aside" "$T/key-store.json"; [ $WROTE = 0 ] && [ $READ = 0 ]'
SESSIONS="slot 0: not asked: a question to an API key is paid by use, and is for its owner to ask, in a terminal of their own"
ok "kfk as in a session does not make its command the owner's, and in a terminal of the owner it stays theirs" '! gives "" in_a CLAUDECODE=1 as 1 "$OWN" check 0 && says "$SESSIONS" && ! gives "" in_a KFK_SEAT=o1 as 1 "$OWN" as 1 "$OWN" check 0 && says "$SESSIONS" && ! gives "" in_a CLAUDECODE=1 as 1 "$OWN" _key 0 && says "kfk: an API key is given to Claude Code, not to a command that its session runs" && gives "" own as 1 "$OWN" check 0 && says "slot 0: ok"'
sqlite3 -cmd ".timeout 5000" "$T/as/kfk.db" "delete from accounts where slot=1; delete from runs; update seats set slot=-1, state='stopped'"
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m.pop("1"); json.dump(m, open(sys.argv[1], "w"))' "$T/key-store.json"
wordless() { ! own "$@" < /dev/null > "$T/keyed.out" 2>&1 && grep -q "^kfk: a key or a token is no word of a command" "$T/keyed.out" && ! grep -qF kkkkkkkk "$T/keyed.out"; }
ok "a key that is typed as a word of a command is taken by none, and not repeated" 'wordless auth "$AKEY" && wordless auth 3 "$AKEY" && wordless auth --api-key "$AKEY" && wordless auth --api-key="$AKEY" && wordless auth -K -l "$AKEY" && wordless check "$AKEY" && wordless label 0 "$AKEY" && wordless on "$AKEY" && wordless off "$AKEY" && wordless rm "$AKEY" && wordless _key "$AKEY"'
ok "a node, an agent and a session of Claude Code can neither enter a key nor have one asked" 'for v in KFK_SEAT=cos KFK_TASK=T-1 CLAUDECODE=1 CLAUDE_CODE_CHILD_SESSION=1; do ! gives "$AKEY" in_a $v auth -K && grep -q "^kfk: an API key is entered by its owner, in a terminal of their own" "$T/keyed.out" && ! gives "" in_a $v check 0 && says "$SESSIONS" || break; done; [ $v = CLAUDE_CODE_CHILD_SESSION=1 ] && ! gives "" in_a $v check 0 && ! gives "$AKEY" in_a $v auth -K && [ "$(kept_for 0)" = "$BKEY" ]'
# the helper that Claude Code runs for the key (it needs no store and no settings), and one that it is not for
echo "{" > "$T/as/settings.json"
ok "kfk _key prints the key of a slot for Claude Code, and to no command of its session and no terminal" '[ "$(own _key 0)" = "$BKEY" ] && ! own accounts > /dev/null 2>&1 && ! gives "" in_a CLAUDECODE=1 _key 0 && says "kfk: an API key is given to Claude Code, not to a command that its session runs" && ! gives "" in_a CLAUDE_CODE_CHILD_SESSION=1 _key 0 && ! grep -q bbbbbbbb "$T/keyed.out" && ! gives "" own _key 4 && says "kfk: the slot holds no API key" && at_a_terminal "" _key 0 && grep -q "is not shown at a terminal" "$T/tty.out" && ! grep -q bbbbbbbb "$T/tty.out"'
rm "$T/as/settings.json"
printf '#!/bin/bash\necho asked >> "%s"\n{ env; printf "%%s\\n" "$@"; } > "%s"\nexec "%s" "$@"\n' "$T/asked" "$T/ran-with" "$HERE/fake-claude" > "$T/asks"; chmod +x "$T/asks"
ok "kfk check of a key asks it once, through the helper, and keeps nothing of the answer" 'gives "" in_a KFK_CLAUDE="$T/asks" check 0 && [ "$(cat "$T/keyed.out")" = "slot 0: ok" ] && [ "$(wc -l < "$T/asked")" -eq 1 ] && grep -q "_key 0 " "$T/ran-with" && ! grep -q bbbbbbbb "$T/ran-with" && [ "$(sqlite3 "$T/as/kfk.db" "select ifnull(length(windows), 2), ifnull(length(probed), 2), asof is null from accounts where slot=0")" = "2|2|1" ] && gives "" in_a ANTHROPIC_BASE_URL=https://me:hidden@gate.example.com/v1 check 0 && says "kfk: the key is sent to gate.example.com, which ANTHROPIC_BASE_URL names" && ! grep -q hidden "$T/keyed.out"'
answers "$BKEY * refused" "* * signed-out"
ok "and says how to enter another where it is refused, or is not there" '! gives "" own check 0 && says "slot 0: REJECTED (Invalid API key · Fix external API key): kfk auth --api-key 0 takes another key" && mv "$T/key-store.json" "$T/key-store.aside" && echo "{}" > "$T/key-store.json" && ! gives "" own check 0 && says "slot 0: not asked: no API key is kept for it (kfk auth --api-key 0 takes one)" && mv "$T/key-store.aside" "$T/key-store.json"'
answers "$AKEY * room" "* * signed-out"
ok "at a terminal the key does not show, and Ctrl-C at the question gives the terminal back" 'at_a_terminal "$AKEY" auth -K && grep -q "an API key, verified ok" "$T/tty.out" && ! grep -q kkkkkkkk "$T/tty.out" && at_a_terminal ^C auth -K && grep -q "it is not shown" "$T/tty.out" && grep -qE "[ ;]echo( |;)" "$T/tty.out" && ! grep -q "nothing stored" "$T/tty.out"'
own rm 0 -y > /dev/null; own rm 1 -y > /dev/null
# An API key that its owner turns on with an amount: agents go to it when no subscription has room. (A data home and a
# repository of its own: a subscription in slot 0, the key in slot 1, and no node.)
mkdir "$T/pay-repo"; git -C "$T/pay-repo" init -q; git -C "$T/pay-repo" -c user.email=t@t -c user.name=t commit -q --allow-empty -m init
echo '{"0":"tok-sub"}' > "$T/pay.json"; : > "$T/asked"
pay_in() { local set=$1; shift; own_in "$set" KFK_HOME="$T/pay" KFK_TOKEN_FILE="$T/pay.json" "$OWN" "$@"; }
pay() { pay_in NOTHING=1 "$@"; }
paid_sql() { sqlite3 -cmd ".timeout 5000" "$T/pay/kfk.db" "$1"; }
its_task() { paid_sql "select $2 from tasks where label='$1'"; }
runs_of() { paid_sql "select r.slot||' '||r.status||' '||ifnull(r.kind,'-')||' '||r.model from runs r join tasks t on t.id=r.task where t.label='$1' order by r.id" | tr '\n' ','; }
# one task, run to its end
paid_task() { pay task add "$1" --class mech --repo "$T/pay-repo" --spec "write good" --dod d --check 'grep -q good out.txt' > "$T/paid-label" 2>&1; PT=$(cut -d' ' -f1 "$T/paid-label"); pay run "$PT" > "$T/paid-run.out" 2>&1; }
answers "$AKEY * room" "* * room"
pay accounts > /dev/null; paid_sql "insert into accounts(slot,label) values(0,'sub@x')"; gives "$AKEY" pay auth -K; pay config capacity_wait_s 0 > /dev/null
ok "a key is turned on with an amount and a subscription without one, and nothing is asked to find that out" '! keyed pay_in KFK_CLAUDE="$T/asks" on 1 && says "kfk: say up to how much agents may spend on the API key in slot 1 before kfk turns it off, in US dollars: kfk on 1 --usd 20" && ! keyed pay_in KFK_CLAUDE="$T/asks" on 1 --usd 0 && says "kfk: --usd takes an amount in US dollars, of 0.01 at the least" && ! keyed pay_in KFK_CLAUDE="$T/asks" on 1 -u nan && ! keyed pay on 0 --usd 5 && says "kfk: slot 0 holds a subscription, which has no amount: kfk on 0" && [ ! -s "$T/asked" ]'
ok "nor is it asked where its address holds a secret, or agent_flags take the place of its settings" '! KFK_CLAUDE="$T/asks" keyed pay_in ANTHROPIC_BASE_URL=https://me:hid/den@gate.example.com on 1 --usd 20 && grep -q "^kfk: ANTHROPIC_BASE_URL names a user, a password or a query, .*: set one without, then kfk on 1 --usd 20\$" "$T/keyed.out" && ! grep -q "hid" "$T/keyed.out" && pay config agent_flags -- "--settings x.json" > /dev/null && ! keyed pay_in KFK_CLAUDE="$T/asks" on 1 --usd 20 && grep -q "^kfk: agent_flags name --settings, which kfk needs to hand over the key" "$T/keyed.out"; TOLD=$?; pay config agent_flags --unset > /dev/null; [ $TOLD = 0 ] && [ ! -s "$T/asked" ] && [ "$(paid_sql "select paid_usd is null from accounts where slot=1")" = 1 ]'
ok "a node, an agent and a session of Claude Code cannot turn a key on" 'for v in KFK_SEAT=cos KFK_TASK=T-1 CLAUDECODE=1 CLAUDE_CODE_CHILD_SESSION=1; do ! keyed pay_in $v on 1 --usd 20 && says "kfk: slot 1 holds an API key: what runs on it is paid by use, so turning it on is for its owner, in a terminal of their own" || break; done; [ $v = CLAUDE_CODE_CHILD_SESSION=1 ] && ! keyed pay_in $v on 1 --usd 20 && [ "$(paid_sql "select paid_usd is null from accounts where slot=1")" = 1 ]'
answers "$AKEY * refused" "* * room"
ok "kfk on asks the key first, and leaves it as it was where the key is refused or cannot be asked" '! keyed pay on 1 --usd 20 && says "kfk: slot 1 stays as it was: REJECTED (Invalid API key · Fix external API key): kfk auth --api-key 1 takes another key" && ! keyed pay_in KFK_CLAUDE=/nonexistent/claude on 1 --usd 20 && grep -q "^kfk: slot 1 stays as it was: call failed (cannot start" "$T/keyed.out" && [ "$(paid_sql "select paid_usd is null from accounts where slot=1")" = 1 ]'
answers "$AKEY * room" "* * room"
ok "a key that answers is on, up to the amount, and kfk says who pays and what bounds it" 'keyed pay_in KFK_CLAUDE="$T/asks" on 1 --usd 20 && [ "$(wc -l < "$T/asked")" -eq 1 ] && says "slot 1 is ON for agents, up to \$20: they run on its API key when no subscription that is on has room, or can be used (its sign-in is refused, or it holds no token)" && grep -q "^kfk: it is billed by use, .* it ends one agent at \$10 (key_run_usd), .*the spend limit that you set in the Console is the one that holds\.$" "$T/keyed.out" && says "kfk: no node runs on it. kfk off 1 stops new agents" && pay accounts > "$T/keyed.out" && grep -qE "^1 +api-key +[0-9-]+ +on +key " "$T/keyed.out" && says "slot 1 holds an API key: on for agents when no subscription has room; \$0 of \$20 used, by estimate" && pay status > "$T/keyed.out" && says "API key in slot 1: on for agents when no subscription has room; \$0 of \$20 used, by estimate"'
paid_task "with room on the subscription"
ok "while a subscription has room, no agent runs on the key" '[ "$(its_task $PT status)" = done ] && [ "$(runs_of $PT)" = "0 pass sub haiku," ]'
paid_sql "update accounts set windows='{\"seven_day\":{\"util\":99.0,\"reset\":1999999999,\"status\":null}}' where slot=0"
KFK_FAKE_SEEN="$T/paid-seen" paid_task "with none"
ok "with the subscription full a task passes on the key, and task show, status and report say so" '[ "$(its_task $PT status)" = done ] && [ "$(runs_of $PT)" = "1 pass key haiku," ] && pay task show $PT | grep -q "slot 1 (API key) |" && pay status > "$T/keyed.out" && says "API key in slot 1: on for agents when no subscription has room; \$0.01 of \$20 used, by estimate" && pay report | grep -q "^on an API key: 1 of the agent runs, \$0.01 by Claude Code"'
ok "its agent was told where to ask for the key and up to how much it may cost, and was not given the key" 'grep -q "_key 1" "$T/paid-seen" && grep -q -- "--max-budget-usd 10.00 --settings" "$T/paid-seen" && ! grep -qF kkkkkkkk "$T/paid-seen"'
ok "an amount that is given again begins anew" 'keyed pay on 1 --usd 0.01 && says "kfk: slot 1 was on, with \$0.01 of \$20 used, by estimate: the amount begins anew" && grep -q "^slot 1 is ON for agents, up to \$0.01: " "$T/keyed.out" && grep -q "it ends an agent at \$0.01, which is all of the amount, so one runs at a time, and turns the key off at \$0.01\. " "$T/keyed.out"'
KFK_FAKE_SEEN="$T/last-seen" paid_task "the last cent"; SPENT=$(runs_of $PT)
ok "an agent may cost no more than what is left of the amount, and the key goes off as soon as that is used" 'grep -q -- "--max-budget-usd 0.01 --settings" "$T/last-seen" && pay status > "$T/keyed.out" && says "API key in slot 1: kfk turned it off (the \$0.01 that its owner said yes to are used up)" && pay accounts | grep -qE "^1 +api-key +[0-9-]+ +off +key "'
paid_task "past the amount"
ok "and the task that then finds no account says why" '[ "$SPENT" = "1 pass key haiku," ] && [ "$(its_task $PT status)" = blocked ] && [ -z "$(runs_of $PT)" ] && its_task $PT result | grep -qF "the API key in slot 1 was turned off (the \$0.01 that its owner said yes to are used up), which its owner mends"'
pay on 1 --usd 20 > /dev/null; answers "$AKEY * refused" "* * room"; paid_task "refused in the middle"
ok "a key that is refused at work is turned off, its task is blocked and not failed, and nothing more is started on it" '[ "$(its_task $PT status)" = blocked ] && [ "$(runs_of $PT)" = "1 limit key haiku," ] && its_task $PT result | grep -qF "the API key in slot 1 was turned off (Invalid API key · Fix external API key), which its owner mends" && [ "$(paid_sql "select paid_usd is null and paid_to is null from accounts where slot=1")" = 1 ]'
answers "* * room"; pay on 1 --usd 20 > /dev/null
paid_sql "insert into tasks(id,title,kind,label,num,status,class,runner,created,updated) values(901,'at work','task','T-901',901,'running','impl',$$,strftime('%s','now'),strftime('%s','now')); insert into runs(task,attempt,slot,model,effort,status,started,kind,runner,pid) values(901,1,1,'haiku','low','running',strftime('%s','now'),'key',$$,$$)"
ok "what is at work on a key is said where it is turned on again and off, with what is set aside for it" 'pay status > "$T/keyed.out" && says "API key in slot 1: on for agents when no subscription has room; \$0 of \$20 used, by estimate; \$10 set aside for 1 at work" && keyed pay on 1 --usd 20 && says "kfk: 1 at work there began before this: what they cost is not counted in the new amount" && keyed pay_in CLAUDECODE=1 off 1 && says "slot 1 is OFF: no agent is started on its API key; 1 at work there go on to their end, and are paid for (kfk task pause <id> --stop ends one)"'
paid_sql "delete from runs where task=901; delete from tasks where id=901"
paid_task "with the key off"
ok "a key that its owner turned off is off, and no agent runs on it" '[ "$(paid_sql "select paid_usd is null from accounts where slot=1")" = 1 ] && pay accounts > "$T/keyed.out" && says "slot 1 holds an API key: off, no agent runs on it" && [ "$(its_task $PT status)" = blocked ] && [ -z "$(runs_of $PT)" ]'
pay on 1 --usd 20 > /dev/null; cp "$T/pay.json" "$T/pay.aside"; echo '{"0":"tok-sub"}' > "$T/pay.json"; pay accounts > "$T/no-key.out"; cp "$T/pay.aside" "$T/pay.json"
paid_sql "update accounts set windows='{\"blocked@sonnet\":{\"util\":100.0,\"reset\":1999999999,\"status\":\"rejected\"}}' where slot=0; insert into runs(task,attempt,slot,model,effort,status,started,ended,note) values(1,1,0,'sonnet','m','limit',0,strftime('%s','now'),'auth rejected on this account (revoked); moved to another')"
ok "a key that is on and not in the store says NO KEY, and status names a subscription whose sign-in sends work to a key" 'grep -qE "^1 +api-key +[0-9-]+ +NO KEY +key " "$T/no-key.out" && pay status > "$T/keyed.out" && says "slot 0 was refused at sign-in, which its owner mends: until then its work goes elsewhere, also to an API key" && pay off 1 > /dev/null && pay status > "$T/keyed.out" && ! grep -q "refused at sign-in, which" "$T/keyed.out"'
paid_sql "delete from runs where note like 'auth rejected%'; update accounts set windows='{}' where slot=0"
# (what another terminal does while the key is asked: another key in its slot, or the key turned off)
while_asked() { printf '#!/bin/bash\n%s\nexec "%s" "$@"\n' "$1" "$HERE/fake-claude" > "$T/meanwhile"; chmod +x "$T/meanwhile"; }
while_asked "sed 's/kkkk/bbbb/' '$T/pay.json' > '$T/pay.next'; sleep 1; mv '$T/pay.next' '$T/pay.json'"
ok "the yes is for the key that was asked, and not for another that is there by then" '! keyed pay_in KFK_CLAUDE="$T/meanwhile" on 1 --usd 20 && grep -q "^kfk: slot 1 holds another key by now than the one that was asked, or it cannot be read: it stays as it was\. " "$T/keyed.out" && [ "$(paid_sql "select paid_usd is null from accounts where slot=1")" = 1 ]'
cp "$T/pay.aside" "$T/pay.json"; pay on 1 --usd 20 > /dev/null
while_asked "KFK_HOME='$T/pay' KFK_TOKEN_FILE='$T/pay.json' $(printf %q "$OWN") off 1 > /dev/null 2>&1"
ok "nor is a key turned on again that was turned off while it was asked" '! keyed pay_in KFK_CLAUDE="$T/meanwhile" on 1 --usd 20 && says "kfk: slot 1 was turned off while its key was asked, and stays off: kfk on 1 --usd 20 turns it on" && [ "$(paid_sql "select paid_usd is null from accounts where slot=1")" = 1 ]'
pay on 1 --usd 20 > /dev/null; chmod 400 "$T/pay.json"
ok "another key that cannot be kept leaves the slot off, and its owner is told so" '! gives "$AKEY" pay auth -K 1 && grep -q "Slot 1 may hold the old key or the new one, and it is off: kfk auth --api-key 1 enters it again\$" "$T/keyed.out" && [ "$(paid_sql "select paid_usd is null from accounts where slot=1")" = 1 ]'
chmod 600 "$T/pay.json"
ok "another key in its slot starts without a yes" 'pay on 1 --usd 20 > /dev/null && [ "$(paid_sql "select paid_usd from accounts where slot=1")" = 20.0 ] && gives "$AKEY" pay auth -K 1 && [ "$(paid_sql "select paid_usd is null from accounts where slot=1")" = 1 ]'
ok "no part of the key is in the data home, and no address but its host in the events" '! grep -rqF kkkkkkkk "$T/pay" && paid_sql "select data from events where kind=\"on\"" | grep -qx "slot 1, an API key: up to \$20, sent to api.anthropic.com"'
# A kfk that is stopped while it asks (Ctrl-C at the terminal, kfk diwan stop) stops the questions it is asking:
# each leads a process group of its own, which the signal to kfk does not reach. (TERM here: a job in the
# background of a script is not given INT.)
answers "* * slow"
$K check -m fable 0,1 > /dev/null 2>&1 & ASKER=$!
for i in $(seq 200); do [ "$(pgrep -P $ASKER | wc -l)" -ge 2 ] && break; sleep 0.1; done; ASKED=$(pgrep -P $ASKER | tr '\n' ' ')
kill -TERM $ASKER; wait $ASKER; STOPPED=$?; sleep 1
ok "a kfk that is stopped while it asks the accounts stops its questions with it" 'left=0; for p in $ASKED; do kill -0 $p 2>/dev/null && left=1; [ -n "$(pgrep -g $p)" ] && left=1; done; [ $STOPPED = 143 ] && [ "$(echo $ASKED | wc -w | tr -d " ")" = 2 ] && [ $left = 0 ]'
# A token store that cannot be read is not one without tokens: kfk up moves no seat and takes no pin off, and it
# does not start a node that would run without its token (on the saved login)
$K down >/dev/null; $K seat set cos 1 >/dev/null; cp "$KFK_TOKEN_FILE" "$T/tok.aside"; echo "not json" > "$KFK_TOKEN_FILE"
($K up > "$T/up-unreadable.out" 2>&1 < /dev/null) & drawn $!
ok "with a token store that cannot be read, kfk up moves no seat and starts no node without its token, and says so" 'grep -q "^kfk: no account was asked: the token store cannot be read (" "$T/up-unreadable.out" && grep -qE "^kfk: the token store cannot be read \(.+\); cos stays on slot 1\. cos is not started without its token: kfk up again once the store can be read\$" "$T/up-unreadable.out" && [ "$(seat_slot)" = "1 pinned" ] && $K status | grep -qE "^cos +stopped +1 pinned " && ! pane | grep -q "fake node"'
ok "and it starts no agent then: the fleet stays held, and no loop is started, until the store can be read" 'grep -q "^kfk: the token store cannot be read, so no agent is started: the fleet stays held, and no loop of kfk exec is started again. kfk up again once it can be read" "$T/up-unreadable.out" && ! grep -q "the hold is lifted" "$T/up-unreadable.out" && [ "$(db "select count(*) from hold")" = 1 ]'
# The same where the store can be read, and no account that is on has an entry in it
echo '{}' > "$KFK_TOKEN_FILE"; ($K up > "$T/up-no-token.out" 2>&1 < /dev/null) & drawn $!
ok "where no account that is on holds a token, kfk up starts nothing either, and says what to do" 'grep -qE "^kfk: no account that is on holds a token \(kfk auth <slot>: [0-9, ]+\); cos stays on slot 1\. cos is not started without its token: kfk up again once one is signed in\$" "$T/up-no-token.out" && grep -qE "^kfk: no account that is on holds a token \(kfk auth <slot>: [0-9, ]+\), so no agent is started: the fleet stays held, " "$T/up-no-token.out" && [ "$(seat_slot)" = "1 pinned" ] && [ "$(db "select count(*) from hold")" = 1 ] && ! pane | grep -q "fake node"'
# Nor does diwan restart a node that is gone while the store cannot be read, and that uses up none of its three
# restarts an hour; kfk orch start is refused. Once the store can be read, diwan starts the node again.
# (slot 1 is on record as full for fable since kfk check -m above: every account is asked anew, and has room)
cp "$T/tok.aside" "$KFK_TOKEN_FILE"; answers "* * room"; forget
($K up > "$T/up-readable.out" 2>&1 < /dev/null) & drawn $!
ok "kfk up lifts the hold once the store can be read" 'grep -q "(kfk down); the hold is lifted$" "$T/up-readable.out" && [ "$(db "select count(*) from hold")" = 0 ]'
# While cos is up and no account holds a token, what runs stays: no loop is started, no orchestrator, and cos keeps its
# session, also one that is due for a new one, as the new one could not start.
for i in $(seq 240); do $K status 2>/dev/null | grep -qE "^cos +up +1 pinned " && win cos | grep -q "fake node: cos slot=1 token=set" && break; sleep 0.5; done
echo '{}' > "$KFK_TOKEN_FILE"; NODE=$(db "select pid||' '||sid from seats where seat='cos'"); LOGN=$(wc -l < "$KFK_HOME/log/diwan.log"); NONE="no account that is on holds a token (kfk auth <slot>: "
$K up > "$T/up-bare.out" 2>&1 < /dev/null
ok "with cos up and no token, kfk up says that no loop is started, and kfk orch start is refused" 'grep -F "kfk: $NONE" "$T/up-bare.out" | grep -q "), so no agent is started: no loop of kfk exec is started again. kfk up again once one is signed in " && ! $K orch start > "$T/orch-bare.out" 2>&1 && grep -qF "kfk: $NONE" "$T/orch-bare.out"'
ok "kfk fresh --now ends no node for a session that cannot start" '! $K fresh cos --now > "$T/fresh-bare.out" 2>&1 && grep -F "kfk: $NONE" "$T/fresh-bare.out" | grep -q "): cos keeps its session, as a new one cannot start\$"'
sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "update seats set renew=4, renew_why='a test' where seat='cos'"
for i in $(seq 240); do tail -n +$((LOGN + 1)) "$KFK_HOME/log/diwan.log" | grep -q " cos keeps its session for now " && break; sleep 0.5; done
ok "nor does diwan" 'tail -n +$((LOGN + 1)) "$KFK_HOME/log/diwan.log" | grep -F " cos keeps its session for now (a test): a new one cannot start: $NONE" > /dev/null && [ "$(db "select pid||\" \"||sid from seats where seat=\"cos\"")" = "$NODE" ] && kill -0 ${NODE%% *}'
sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "update seats set renew=0, renew_why=null where seat='cos'"; cp "$T/tok.aside" "$KFK_TOKEN_FILE"
# (by now diwan may have restarted cos three times this hour, after which it restarts it no more: that limit is
# not what this is about, so its count starts again here)
sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "update seats set restarts='[]' where seat='cos'"
RESTARTS=$(sqlite3 "$KFK_HOME/kfk.db" "select restarts from seats where seat='cos'"); LOGN=$(wc -l < "$KFK_HOME/log/diwan.log")
echo '{}' > "$KFK_TOKEN_FILE"; kill "$(sqlite3 "$KFK_HOME/kfk.db" "select pid from seats where seat='cos'")"
for i in $(seq 240); do tail -n +$((LOGN + 1)) "$KFK_HOME/log/diwan.log" | grep -q " cos (dead) not restarted: " && break; sleep 0.5; done
ok "diwan does not restart a node while no account holds a token, which uses none of its restarts" 'tail -n +$((LOGN + 1)) "$KFK_HOME/log/diwan.log" | grep -qF " cos (dead) not restarted: $NONE" && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select restarts from seats where seat=\"cos\"")" = "$RESTARTS" ]'
echo "not json" > "$KFK_TOKEN_FILE"; LOGN=$(wc -l < "$KFK_HOME/log/diwan.log")
# (a task whose turn comes meanwhile)
WAITS=$($K task add "waits for its token" --parent $MS --class mech --spec "write good" --dod d --check 'grep -q good out.txt' | cut -d' ' -f1); $K run $WAITS --detach > /dev/null
for i in $(seq 240); do tail -n +$((LOGN + 1)) "$KFK_HOME/log/diwan.log" | grep -q " cos (dead) not restarted: " && break; sleep 0.5; done
ok "diwan does not restart a node while the store cannot be read, which uses none of its restarts, and kfk orch start is refused" 'tail -n +$((LOGN + 1)) "$KFK_HOME/log/diwan.log" | grep -qE " cos \(dead\) not restarted: the token store cannot be read \(.+\); cos stays on slot 1\$" && [ "$(seat_slot)" = "1 pinned" ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select restarts from seats where seat=\"cos\"")" = "$RESTARTS" ] && ! $K orch start > "$T/orch-unreadable.out" 2>&1 && grep -qE "^kfk: the token store cannot be read \(.+\); o[0-9]+ is not started without its token\$" "$T/orch-unreadable.out"'
for i in $(seq 120); do db "select result from tasks where label='$WAITS'" | grep -q "^waiting: the token store" && break; sleep 0.5; done
ok "nor is an agent started without its token: the task waits, says for what, and holds no place" 'db "select status||\" \"||attempts||\" \"||result from tasks where label=\"$WAITS\"" | grep -q "^running 0 waiting: the token store cannot be read (" && [ "$(at_work $WAITS)" = 0 ]'
cp "$T/tok.aside" "$KFK_TOKEN_FILE"
for i in $(seq 180); do [ "$(db "select status from tasks where label='$WAITS'")" = done ] && break; sleep 0.5; done
ok "and it goes on by itself once the store can be read" '[ "$(db "select group_concat(status, \" \") from (select status from runs where task=(select id from tasks where label=\"$WAITS\") order by id)")" = "error pass" ] && [ "$(db "select status||attempts from tasks where label=\"$WAITS\"")" = done1 ]'
# (what the fake node says first is looked for in all its window has shown, not in what is on its screen: it says
# everything it was started with, and that is longer than the screen where the paths are long)
for i in $(seq 240); do $K status 2>/dev/null | grep -qE "^cos +up +1 pinned " && win cos | grep -q "fake node: cos slot=1 token=set" && break; sleep 0.5; done
ok "and starts it again, on its account, once the store can be read" '$K status | grep -qE "^cos +up +1 pinned " && win cos | grep -q "fake node: cos slot=1 token=set"'
$K seat auto cos >/dev/null
rm "$KFK_FAKE_ANSWERS"; $K down >/dev/null

# accounts are added with kfk auth: with no slot named into the next free one (0, 1 and 2 hold accounts by now);
# a slot that is named is written whatever it holds
TOK="sk-ant-oat01-$(printf 'a%.0s' $(seq 95))"
ok "auth without a slot takes the next free one" 'echo "$TOK" | $K auth --paste --label d@x | grep -q "slot(s) 3 = d@x, verified ok" && $K accounts | grep -qE "^3 +d@x +[0-9-]+ +ok"'
ok "with others on, kfk off, kfk on and kfk accounts do not say that none is, and a sign-in says that its account is still off" '$K accounts > "$T/some-on.out" && ! grep -qE "no account in the pool is on|^login " "$T/some-on.out" && $K off 3 > "$T/off3.out" && grep -q "^slot 3 is OFF" "$T/off3.out" && echo "$TOK" | $K auth 3 --paste --label d@x > "$T/auth-off.out" && grep -qx "kfk: note - slot 3 is still off: nothing new goes to it (kfk on 3 puts it back)" "$T/auth-off.out" && $K on 3 > "$T/on3.out" && grep -q "^slot 3 is ON" "$T/on3.out" && ! grep -q "no account in the pool is on" "$T/off3.out" "$T/on3.out" && ! echo "$TOK" | $K auth 3 --paste --label d@x | grep -q "still off"'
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
  $K rm 3 --yes > "$T/rm3.out"; echo "$TOK"; } | $K auth --paste --label k@x > "$T/auth-kept-slot.out" 2>&1
ok "the slot that was said is the one that is taken when it is still free" 'grep -q "slot(s) 8 = k@x, verified ok" "$T/auth-kept-slot.out" && ! grep -q "meanwhile" "$T/auth-kept-slot.out" && ! $K accounts | grep -qE "^3 " && grep -qx "slot 3 removed" "$T/rm3.out" && ! grep -q "no account in the pool is on" "$T/rm3.out"'
# a slot that is named, and is given an API key while kfk waits for the token: the key is not written over, and of
# the slots that were named with it none is written either
sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "insert into accounts(slot,label) values(20,'q@x'),(21,'r@x')"
python3 -c 'import json, sys; m = json.load(open(sys.argv[1])); m["20"] = "old"; m["21"] = "the key"; json.dump(m, open(sys.argv[1], "w"))' "$KFK_TOKEN_FILE"
{ for i in $(seq 200); do grep -q "paste the token" "$T/auth-key-race.out" 2>/dev/null && break; sleep 0.1; done
  sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "update accounts set kind='key' where slot=21"; echo "$TOK"; } | $K auth 20,21 --paste --label s@x > "$T/auth-key-race.out" 2>&1; RACED=$?
ok "an API key that came into a named slot during the sign-in is not written over" '[ $RACED = 1 ] && grep -q "slot 21 holds an API key, .*; nothing stored" "$T/auth-key-race.out" && [ "$(python3 -c "import json, sys; m = json.load(open(sys.argv[1])); print(m[\"20\"], m[\"21\"])" "$KFK_TOKEN_FILE")" = "old the key" ] && [ "$(sqlite3 "$KFK_HOME/kfk.db" "select group_concat(label) from accounts where slot in (20,21)")" = "q@x,r@x" ]'
# (and where the token is in a transcript, that one is kept, and kfk names a command that no slot refuses)
sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "update accounts set kind='sub' where slot=21"; echo "$TOK" > "$T/kept-mint.log"
{ for i in $(seq 200); do grep -q "account label" "$T/auth-key-race2.out" 2>/dev/null && break; sleep 0.1; done
  sqlite3 -cmd ".timeout 5000" "$KFK_HOME/kfk.db" "update accounts set kind='key' where slot=21"; echo s@x; } | $K auth 21 --from-log "$T/kept-mint.log" > "$T/auth-key-race2.out" 2>&1; RACED=$?
ok "and the transcript of that sign-in is kept for another slot" '[ $RACED = 1 ] && grep -qF "; nothing stored. The transcript is kept: kfk auth --from-log $T/kept-mint.log" "$T/auth-key-race2.out" && [ -s "$T/kept-mint.log" ] && grep -q "the key" "$KFK_TOKEN_FILE"'
$K rm 20 -y > /dev/null; $K rm 21 -y > /dev/null
# two accounts that are added at once: each takes a slot of its own (3, which was emptied, and 9)
echo "$TOK" | $K auth --paste --label m@x > "$T/auth-two-a.out" 2>&1 & TWO=$!
echo "$TOK" | $K auth --paste --label n@x > "$T/auth-two-b.out" 2>&1; wait $TWO
ok "two accounts that are added at once take two slots" 'grep -q "= m@x, verified ok" "$T/auth-two-a.out" && grep -q "= n@x, verified ok" "$T/auth-two-b.out" && [ "$($K accounts | grep -cE "^(3|9) +[mn]@x")" = 2 ] && [ "$($K accounts | grep -c "@x")" = 9 ]'
ok "a token that is no token is refused, and the command to repeat names no slot" '! echo short | $K auth --paste --label i@x > "$T/auth-bad.out" 2>&1 && grep -q "nothing stored" "$T/auth-bad.out" && ! $K accounts | grep -q "i@x" && echo nothing > "$T/empty.log" && ! $K auth --from-log "$T/empty.log" --label i@x > "$T/auth-log.out" 2>&1 && grep -q "sign in again: kfk auth$" "$T/auth-log.out"'
ok "an API key that is pasted for a token is refused, not stored, and not repeated" '! echo "$AKEY" | $K auth --paste --label i@x > "$T/auth-key.out" 2>&1 && grep -q "that is an API key, not a setup-token; nothing stored (kfk auth --api-key takes one)" "$T/auth-key.out" && ! grep -q "that is not a whole setup-token (108 characters, expected 108); nothing stored" "$T/auth-key.out" && ! grep -q "sk-ant-api" "$T/auth-key.out" && ! grep -q "sk-ant-api" "$KFK_TOKEN_FILE" && ! $K accounts | grep -q "i@x"'
# the label is asked for: a slot that is signed in again has its own on offer
ok "a slot that is signed in again keeps its label when none is given" 'echo "$TOK" | $K auth 1 --paste > "$T/auth-keep.out" 2>&1 && grep -qF "account label (its email) [e@x]: " "$T/auth-keep.out" && grep -q "slot(s) 1 = e@x, verified ok" "$T/auth-keep.out"'
answers "* * signed-out"
ok "kfk auth says of a token that its call did not try that it is stored untried" 'echo "$TOK" | KFK_HOME="$T/untried" KFK_TOKEN_FILE="$T/untried.json" $K auth --paste --label u@x > "$T/auth-untried.out" 2>&1; grep -qF "the verification call did not try this token: Claude Code sent no request: it did not read the token it was given (Not logged in · Please run /login); storing anyway" "$T/auth-untried.out"'
answers "* * room"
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
