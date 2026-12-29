#!/bin/bash
# The pictures of the web view that the README shows (docs/images/*.png), taken in headless Chrome from the demo
# data the browser checks use (tests/browser/seed-demo.sh), with three example accounts added and cos up (a tmux
# window of this run's own that shows example text, tests/browser/node-screen, not Claude). Under the picture of the
# Analytics page lie ten weeks of made-up work (tests/browser/seed-month.py).
#   tests/screenshots.sh            writes docs/images/*.png
# Needs a built kfk (target/debug/kfk, or KFK_BIN), python3, sqlite3, curl, git, tmux, Chrome (KFK_CHROME, or
# where macOS has it) and sips (macOS) to make the files smaller.
# The data home is /tmp/kfk-demo/home, always the same, so that the paths the pages show say nothing about the
# machine they were taken on. The script makes /tmp/kfk-demo and removes it at the end. It refuses to start when
# /tmp/kfk-demo is there and is not one of its own.
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd); B=$ROOT/tests/browser; OUT=$ROOT/docs/images
DEMO=/tmp/kfk-demo; MINE=$DEMO/.made-by-tests-screenshots
# whatever data home this shell is in is not this run's: it is forgotten before the first kfk is run
unset KFK_HOME KFK_SEAT KFK_SLOT KFK_TASK
K=${KFK_BIN:-}
if [ -z "$K" ]; then
  K=$ROOT/target/debug/kfk
  [ -x "$K" ] || { echo "screenshots.sh: no kfk at $K (cargo build, or set KFK_BIN)" >&2; exit 2; }
  newer=$(find "$ROOT/crates" "$ROOT/docs/images/kfk.svg" -type f \( -path '*/src/*' -o -name kfk.svg \) -newer "$K" -print -quit)
  [ -z "$newer" ] || { echo "screenshots.sh: $K is older than ${newer#"$ROOT/"}: cargo build first" >&2; exit 2; }
fi
[ -x "$K" ] || { echo "screenshots.sh: no kfk at $K" >&2; exit 2; }
for tool in python3 sqlite3 curl git tmux; do command -v $tool >/dev/null || { echo "screenshots.sh: needs $tool" >&2; exit 2; }; done
CHROME=${KFK_CHROME:-}
for c in "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" "/Applications/Chromium.app/Contents/MacOS/Chromium"; do
  [ -n "$CHROME" ] || { [ -x "$c" ] && CHROME=$c; }
done
[ -n "$CHROME" ] || { echo "screenshots.sh: no Chrome (set KFK_CHROME)" >&2; exit 2; }
if [ -e "$DEMO" ]; then
  [ -f "$MINE" ] || { echo "screenshots.sh: $DEMO is there and was not made by this script: move it away first" >&2; exit 2; }
  rm -rf /tmp/kfk-demo   # one of this script's own, left by a run that was cut short
fi
mkdir -p "$DEMO/home" && touch "$MINE" || { echo "screenshots.sh: cannot make $DEMO" >&2; exit 2; }
export KFK_BIN=$K KFK_CHROME=$CHROME KFK_BROWSER_TMP=$DEMO KFK_HOME=$DEMO/home KFK_TOKEN_FILE=$DEMO/tok.json
export KFK_CLAUDE=$ROOT/tests/fake-claude KFK_TMUX_SOCKET=kfk-screenshots-$$ KFK_DEMO_RUNNER=$$
cleanup() {
  "$K" web stop >/dev/null 2>&1
  [ -s "$KFK_HOME/agent.pid" ] && kill "$(cat "$KFK_HOME/agent.pid")" 2>/dev/null
  tmux -L "$KFK_TMUX_SOCKET" kill-server 2>/dev/null
  [ -f "$MINE" ] && rm -rf /tmp/kfk-demo
}
trap cleanup EXIT
PORT=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
W=http://127.0.0.1:$PORT
bash "$B/seed-demo.sh" "127.0.0.1:$PORT" > "$DEMO/seed.out" 2>&1 || { cat "$DEMO/seed.out"; echo "screenshots.sh: the demo data home could not be made" >&2; exit 1; }
# A fleet that is up: cos in a window of its own on this run's tmux server, showing a fixed text (no shell, whose
# prompt would name the machine), in the data home. Three orchestrators have a window each; kfk hears of them only for
# the picture of their terminals (screenshots.py).
tmux -L "$KFK_TMUX_SOCKET" -f /dev/null new-session -d -s kfk -n cos -c "$KFK_HOME" "exec '$B/node-screen' cos" \
  && COS=$(tmux -L "$KFK_TMUX_SOCKET" display-message -p -t "=kfk:=cos" "#{pane_pid}") \
  || { echo "screenshots.sh: no tmux session for cos" >&2; exit 1; }
for o in o1 o2 o3; do tmux -L "$KFK_TMUX_SOCKET" new-window -d -t "=kfk:" -n $o -c "$KFK_HOME" "exec '$B/node-screen' $o"; done
# Three example accounts with usage windows, one of them at its limit; the two agents at work on two of them. The
# repository of the tickets is said as /tmp/..., the way the project is: kfk wrote it as the system resolves it, which
# on macOS is /private/tmp/... .
python3 - "$KFK_HOME/kfk.db" "$COS" <<'PY'
import json, sqlite3, sys, time
now = time.time()
def windows(five, week, extra=None, full=False):
    w = {"five_hour": {"util": five, "reset": now + 2 * 3600}, "seven_day": {"util": week, "reset": now + 4 * 86400}}
    if full:
        w["five_hour"]["status"] = "rejected"
    w.update(extra or {})
    return json.dumps(w)
with sqlite3.connect(sys.argv[1]) as db:
    db.execute("update accounts set windows=?, asof=? where slot=0", (windows(42, 18), now - 90))
    db.execute("insert into accounts(slot,label,minted,asof,windows) values(1,'team@example.com','2026-01-01',?,?)",
               (now - 300, windows(71, 64, {"seven_day_opus@opus": {"util": 35, "reset": now + 4 * 86400}})))
    db.execute("insert into accounts(slot,label,minted,asof,windows) values(2,'ci@example.com','2026-01-01',?,?)", (now - 1500, windows(100, 88, full=True)))
    db.execute("update runs set slot=1 where status='running' and model='sonnet'")
    db.execute("update runs set slot=0 where status='running' and model='haiku'")
    db.execute("update tasks set repo='/tmp/' || substr(repo, 14) where repo like '/private/tmp/%'")
    db.execute("update seats set state='up', pid=?, since=? where seat='cos'", (int(sys.argv[2]), now - 3600))
PY
for _ in $(seq 150); do curl -sf -o /dev/null "$W/" && break; sleep 0.2; done
mkdir -p "$DEMO/out" "$OUT"
python3 "$B/screenshots.py" "$W" "$DEMO/out" || { echo "screenshots.sh: the pictures could not be taken" >&2; exit 1; }
for f in "$DEMO"/out/*.png; do
  name=$(basename "$f")
  [ "$name" = failed.png ] && continue
  cp "$f" "$OUT/$name"
  # what sips writes again (PNG is lossless: the picture stays the same) is kept only where it is smaller
  if command -v sips >/dev/null && sips -s format png "$f" --out "$DEMO/sips-$name" >/dev/null 2>&1 \
     && [ "$(wc -c < "$DEMO/sips-$name")" -lt "$(wc -c < "$OUT/$name")" ]; then
    cp "$DEMO/sips-$name" "$OUT/$name"
  fi
  echo "${OUT#"$ROOT/"}/$name: $(($(wc -c < "$OUT/$name") / 1024)) KB"
done
