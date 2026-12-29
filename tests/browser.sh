#!/bin/bash
# kfk's web pages in a real browser, used as a person uses them: the page scripts (app.js, term.js and terms.js in
# crates/kfk-web/src/assets, and analytics.js) have no other test. Five passes in headless Chrome, each on a throwaway data home and a
# spare port:
#   a11y       an accessibility pass over the pages the demo data shows (names, headings, tables, contrast, keyboard)
#   pages      the goals tree, the drawer, pause and resume, the board, the grid, a ticket's page, the fields of the
#              Settings page (small data home)
#   terminals  the size a node's terminal asks for, and what its box does where it has no room for it; then the page
#              of several terminals, on windows of a tmux server of this run's own
#   analytics  the Analytics page with a month of data: its charts, the box beside the pointer, a refresh, the axes
#   scale      the tree and the grid with 5,000 tickets
#   tests/browser.sh [a11y|pages|terminals|analytics|scale ...]        (all five when none is named)
# Needs a built kfk (target/debug/kfk, or KFK_BIN), python3, sqlite3, curl, git, tmux and Chrome (KFK_CHROME, or
# where macOS has it). Without Chrome it says so and passes; with KFK_BROWSER_REQUIRED=1 (CI) that is a failure.
# KFK_BROWSER_TIMED=1 also fails the run on what takes too long, which says as much about the machine as about kfk.
# KEEP=1 keeps the scratch directory (each pass's output; screenshots of the pages pass, and of a failed wait).
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd); B=$ROOT/tests/browser
# Whatever data home this shell is in (a fleet's node has one) is not this run's. Nothing below may read it, stop
# its web view or touch its files: it is forgotten before the first kfk is run.
unset KFK_HOME KFK_SEAT KFK_SLOT KFK_TASK
K=${KFK_BIN:-}
if [ -z "$K" ]; then
  K=$ROOT/target/debug/kfk
  [ -x "$K" ] || { echo "browser.sh: no kfk at $K (cargo build, or set KFK_BIN)" >&2; exit 2; }
  # the page script is compiled into the binary, and so is the mark: one older than its sources would be checking
  # yesterday's pages
  newer=$(find "$ROOT/crates" "$ROOT/docs/images/kfk.svg" -type f \( -path '*/src/*' -o -name kfk.svg \) -newer "$K" -print -quit)
  [ -z "$newer" ] || { echo "browser.sh: $K is older than ${newer#"$ROOT/"}: cargo build first (or name the binary to check with KFK_BIN)" >&2; exit 2; }
fi
[ -x "$K" ] || { echo "browser.sh: no kfk at $K" >&2; exit 2; }
for tool in sqlite3 curl git tmux; do command -v $tool >/dev/null || { echo "browser.sh: needs $tool" >&2; exit 2; }; done
CHROME=${KFK_CHROME:-}
for c in "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" "/Applications/Chromium.app/Contents/MacOS/Chromium"; do
  [ -n "$CHROME" ] || { [ -x "$c" ] && CHROME=$c; }
done
if [ -z "$CHROME" ] || ! command -v python3 >/dev/null; then
  [ "${KFK_BROWSER_REQUIRED:-}" = 1 ] && { echo "browser.sh: Chrome and python3 are required here, and one is missing" >&2; exit 1; }
  echo "skip the browser checks: no Chrome (set KFK_CHROME) or no python3"; exit 0
fi
PASSES=${*:-a11y pages terminals analytics scale}
T=$(mktemp -d "${KFK_E2E_TMP:-/tmp}/kfk-browser.XXXXXX") || { echo "browser.sh: no scratch directory" >&2; exit 2; }   # a short path: a unix socket lives under it
export KFK_BIN=$K KFK_CHROME=$CHROME KFK_BROWSER_TMP=$T KFK_TOKEN_FILE=$T/tok.json KFK_CLAUDE=$ROOT/tests/fake-claude KFK_TMUX_SOCKET=kfk-browser-$$ KFK_DEMO_RUNNER=$$
echo '{}' > "$KFK_TOKEN_FILE"
port() { python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'; }
# stop what serves the data home of the pass before: only ever one of this run's own
stop() {
  case "${KFK_HOME:-}" in "$T"/?*) [ -d "$KFK_HOME" ] && { "$K" web stop >/dev/null 2>&1; [ -s "$KFK_HOME/agent.pid" ] && kill "$(cat "$KFK_HOME/agent.pid")" 2>/dev/null; } ;; esac
  return 0
}
cleanup() { stop; tmux -L "$KFK_TMUX_SOCKET" kill-server 2>/dev/null; rm -f "${TMUX_TMPDIR:-/tmp}/tmux-$(id -u)/$KFK_TMUX_SOCKET"; [ "${KEEP:-}" = 1 ] && echo "kept: $T" || rm -rf "$T"; }
trap cleanup EXIT
up() { for i in $(seq 150); do curl -sf -o /dev/null "$1/" && return 0; sleep 0.2; done; echo "browser.sh: the web view did not come up at $1" >&2; return 1; }
fails=0
pass() { # pass <name> <script> : run one check against the data home that is being served
  echo "== $1"
  if python3 "$B/$2" "$W" "$T/out-$1" > "$T/$1.out" 2>&1; then grep -E '^  .* [0-9]+ ms' "$T/$1.out"; tail -n 2 "$T/$1.out"; else fails=$((fails+1)); cat "$T/$1.out"; echo "FAILED: $1"; fi
}
address() {
  local n
  n=$(port) || { echo "FAILED: cannot allocate a loopback test port"; fails=$((fails+1)); return 1; }
  W=http://127.0.0.1:$n
}
demo() {
  stop; export KFK_HOME=$T/demo; address || return 1
  bash "$B/seed-demo.sh" "${W#http://}" > "$T/seed-demo.out" 2>&1 && up "$W" && return 0
  cat "$T/seed-demo.out"; echo "FAILED: the demo data home could not be made"; fails=$((fails+1)); return 1
}
big() {
  stop; export KFK_HOME=$T/$p; address || return 1; mkdir -p "$KFK_HOME"   # (of its own for each pass that asks)
  "$K" config web_addr "${W#http://}" >/dev/null && python3 "$B/seed-scale.py" 5000 2> "$T/seed-scale.out" > "$T/seed-scale.sql" && sqlite3 "$KFK_HOME/kfk.db" < "$T/seed-scale.sql" && "$K" web start >/dev/null && up "$W" && return 0
  cat "$T/seed-scale.out"; echo "FAILED: the data home with 5,000 tickets could not be made"; fails=$((fails+1)); return 1
}
for p in $PASSES; do
  case $p in
    a11y) demo && pass a11y a11y.py ;;
    pages) demo && pass pages pages.py ;;   # on fresh data: it pauses, resumes and renames
    terminals) demo && { pass terminals terminals.py; pass several several.py; } ;;
    analytics) big && pass analytics analytics.py ;;
    scale) big && pass scale scale.py ;;
    *) echo "browser.sh: no such pass: $p (a11y, pages, terminals, analytics, scale)" >&2; exit 2 ;;
  esac
done
[ $fails = 0 ] && echo "BROWSER CHECKS PASSED" || { echo "$fails BROWSER PASS(ES) FAILED"; exit 1; }
