#!/bin/bash
# kfk's web pages in a real browser, used as a person uses them: the page script (crates/kfk-web/src/assets/app.js)
# has no other test. Three passes in headless Chrome, each on a throwaway data home and a spare port:
#   a11y   an accessibility pass over every page (names, headings, tables, contrast, the keyboard)
#   pages  the goals tree, the drawer, pause and resume, the board, the grid, a ticket's page (small data home)
#   scale  the tree and the grid with 5,000 tickets
#   tests/browser.sh [a11y|pages|scale ...]        (all three when none is named)
# Needs a built kfk (KFK_BIN, or target/debug/kfk), python3, sqlite3 and Chrome (KFK_CHROME, or the usual places).
# Without Chrome it says so and passes; with KFK_BROWSER_REQUIRED=1 (CI) that is a failure. KFK_BROWSER_TIMED=1
# also fails the run on what takes too long, which says as much about the machine as about kfk.
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd); B=$ROOT/tests/browser
K=${KFK_BIN:-$ROOT/target/debug/kfk}
[ -x "$K" ] || { echo "browser.sh: no kfk at $K (cargo build, or set KFK_BIN)" >&2; exit 2; }
CHROME=${KFK_CHROME:-}
for c in "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" "/Applications/Chromium.app/Contents/MacOS/Chromium" /usr/bin/google-chrome /usr/bin/chromium /usr/bin/chromium-browser; do
  [ -n "$CHROME" ] || { [ -x "$c" ] && CHROME=$c; }
done
if [ -z "$CHROME" ] || ! command -v python3 >/dev/null; then
  [ "${KFK_BROWSER_REQUIRED:-}" = 1 ] && { echo "browser.sh: Chrome and python3 are required here, and one is missing" >&2; exit 1; }
  echo "skip the browser checks: no Chrome (set KFK_CHROME) or no python3"; exit 0
fi
PASSES=${*:-a11y pages scale}
T=$(mktemp -d "${KFK_E2E_TMP:-/tmp}/kfk-browser.XXXXXX")   # a short path: a unix socket lives under it
export KFK_BIN=$K KFK_CHROME=$CHROME KFK_TOKEN_FILE=$T/tok.json KFK_CLAUDE=$ROOT/tests/fake-claude KFK_TMUX_SOCKET=kfk-browser-$$ KFK_DEMO_RUNNER=$$
unset KFK_SEAT KFK_SLOT KFK_TASK
echo '{}' > "$KFK_TOKEN_FILE"
port() { python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'; }
stop() { [ -d "${KFK_HOME:-}" ] && { $K web stop >/dev/null 2>&1; [ -s "$KFK_HOME/agent.pid" ] && kill "$(cat "$KFK_HOME/agent.pid")" 2>/dev/null; }; return 0; }
cleanup() { stop; tmux -L "$KFK_TMUX_SOCKET" kill-server 2>/dev/null; [ "${KEEP:-}" = 1 ] && echo "kept: $T" || rm -rf "$T"; }
trap cleanup EXIT
up() { for i in $(seq 100); do curl -sf -o /dev/null "$1/" && return 0; sleep 0.2; done; echo "browser.sh: the web view did not come up at $1" >&2; return 1; }
fails=0
pass() { # pass <name> <script> : run one check against the data home that is being served
  echo "== $1"
  if python3 "$B/$2" "$W" "$T/out-$1" > "$T/$1.out" 2>&1; then tail -n 2 "$T/$1.out"; else fails=$((fails+1)); cat "$T/$1.out"; echo "FAILED: $1"; fi
}
demo() { stop; export KFK_HOME=$T/demo; W=http://127.0.0.1:$(port); bash "$B/seed-demo.sh" "${W#http://}" > "$T/seed-demo.out" 2>&1 && up "$W" || { cat "$T/seed-demo.out"; fails=$((fails+1)); return 1; }; }
for p in $PASSES; do
  case $p in
    a11y) demo && pass a11y a11y.py ;;
    pages) demo && pass pages pages.py ;;   # on fresh data: it pauses, resumes and renames
    scale)
      stop; export KFK_HOME=$T/scale; W=http://127.0.0.1:$(port); mkdir -p "$KFK_HOME"
      $K config web_addr "${W#http://}" >/dev/null && python3 "$B/seed-scale.py" 5000 2> "$T/seed-scale.out" | sqlite3 "$KFK_HOME/kfk.db" && $K web start >/dev/null && up "$W" && pass scale scale.py || { cat "$T/seed-scale.out"; fails=$((fails+1)); } ;;
    *) echo "browser.sh: no such pass: $p (a11y, pages, scale)" >&2; exit 2 ;;
  esac
done
[ $fails = 0 ] && echo "BROWSER CHECKS PASSED" || { echo "$fails BROWSER PASS(ES) FAILED"; exit 1; }
