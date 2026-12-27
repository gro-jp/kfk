#!/usr/bin/env python3
"""The web view's terminals in Chrome: the size they ask for, and what their box does where it has no room for it.
The demo's node is stopped and nothing is opened here: a WebSocket of the check's own keeps what a terminal asks for
and what it sends, and says what a node would.
terminals.py <base url> <out dir>     (needs KFK_HOME)"""
import json, os, sys, time
sys.argv = sys.argv[:3]
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "cdp.py")).read())

# In place of the browser's own, from before the scripts of a page run. `sizes` begins with the one in the address.
SOCKET = """window.WebSocket = class {
  constructor(url) {
    const asked = new URL(url).searchParams;
    this.sizes = [{cols: Number(asked.get('cols')), rows: Number(asked.get('rows'))}];
    this.typed = [];
    window.__sock = this;
    setTimeout(() => { this.readyState = 1; this.onopen(); }, 0);
  }
  send(data) { if (typeof data === 'string') this.sizes.push(JSON.parse(data)); else this.typed.push(...data); }
  says(text) { this.onmessage({data: new TextEncoder().encode(text).buffer}); }
};"""

# the terminal against the room inside its box (between the paddings), in CSS pixels
FIT = """(() => {
  const box = document.querySelector('.term-screen'), css = getComputedStyle(box), at = box.getBoundingClientRect(), t = box.querySelector('.xterm-screen').getBoundingClientRect();
  const left = side => parseFloat(css['border' + side + 'Width']) + parseFloat(css['padding' + side]);
  const {cols, rows} = window.__sock.sizes.at(-1);
  return {cols, rows, cell: [t.width / cols, t.height / rows], spare: [at.right - left('Right') - t.right, at.bottom - left('Bottom') - t.bottom],
    scrolls: [box.scrollWidth > box.clientWidth, box.scrollHeight > box.clientHeight], at: [box.scrollLeft, box.scrollTop], end: box.scrollHeight - box.clientHeight,
    tab: box.getAttribute('tabindex'), role: box.getAttribute('role'), name: box.getAttribute('aria-label')};
})()"""

def window(width, height):
    call("Emulation.setDeviceMetricsOverride", width=width, height=height, deviceScaleFactor=1, mobile=False)

def terminal(path):
    """the page with its terminal connected, and what runs in it asking for the mouse, as tmux does"""
    goto(path)
    click("[data-term-connect]")
    wait("the terminal is connected", "window.__sock && !document.querySelector('[data-term-type]').disabled")
    js("window.__sock.says('\\x1b[?1000h\\x1b[?1006hprinted-by-the-node'); 1")
    wait("it shows what the node prints", "document.querySelector('.xterm-rows').textContent.includes('printed-by-the-node')")

def wheel(dx, dy):
    """a turn of the wheel over the middle of the terminal's box: what was typed by it, and how far the box went"""
    before = js("(() => { const b = document.querySelector('.term-screen'), r = b.getBoundingClientRect(); window.__sock.typed = []; return [r.x + r.width / 2, r.y + r.height / 2, b.scrollLeft, b.scrollTop]; })()")
    call("Input.dispatchMouseEvent", type="mouseWheel", x=before[0], y=before[1], deltaX=dx, deltaY=dy)
    time.sleep(0.5)
    typed, left, top = js("(() => { const b = document.querySelector('.term-screen'); return [window.__sock.typed.length, b.scrollLeft, b.scrollTop]; })()")
    return typed, (left - before[2], top - before[3])

try:
    for domain in ("Page", "Runtime", "Log"):
        call(domain + ".enable")
    call("Page.addScriptToEvaluateOnNewDocument", source=SOCKET)

    # ---- a window with room: the terminal fills its box and stays inside it
    for path in ("/shell/cos", "/node/cos"):
        window(1500, 1000)
        terminal(path)
        f = js(FIT)
        print("  ", path, json.dumps(f))
        check(f"{path}: a terminal takes the columns and rows its box has room for, and no part of it is cut off",
              f["cols"] > 80 and f["rows"] > 24 and all(-0.6 <= spare < cell + 1 for spare, cell in zip(f["spare"], f["cell"])) and f["scrolls"] == [False, False] and f["tab"] is None and f["role"] is None)
        typed, moved = wheel(0, -120)
        check(f"{path}: the wheel goes to the node", typed > 0 and moved == (0, 0))

    # ---- a window that is dragged takes its box through many sizes: the node is given the one it ends with
    terminal("/shell/cos")
    js("""(async () => {
        const box = document.querySelector('.term-screen'), wide = box.clientWidth;
        window.__sock.sizes = [];
        for (let step = 1; step <= 12; step++) { box.style.width = (wide - 30 * step) + 'px'; await new Promise(requestAnimationFrame); }
    })()""")
    time.sleep(0.6)
    f = js("window.__sock.sizes")
    print("   dragged through twelve sizes, the node was given", json.dumps(f))
    # (one; a machine that stalls between two frames may make it two or three)
    check("a box that is dragged through twelve sizes gives the node the one it stays at", 1 <= len(f) <= 3 and 80 < f[-1]["cols"] < 120)
    js("document.querySelector('.term-screen').style.width = ''; 1")
    check("what the node printed is still shown after it", js("document.querySelector('.xterm-rows').textContent.includes('printed-by-the-node')"))

    # ---- a window with less room than a terminal needs
    window(320, 650)
    time.sleep(0.6)
    f = js(FIT)
    print("   /shell/cos in a small window", json.dumps(f))
    check("in a small window a terminal keeps 80 columns and 24 rows, and its box scrolls", f["cols"] == 80 and f["rows"] >= 24 and f["scrolls"][0])
    check("a box that scrolls can be reached with the keyboard and has a name", (f["tab"], f["role"], f["name"]) == ("0", "region", "Terminal screen of cos"))
    check("it begins at the bottom left, where the prompt is", f["at"][0] == 0 and abs(f["at"][1] - f["end"]) <= 1)
    # (the terminal has had the keyboard since it was connected)
    typed, moved = wheel(120, 0)
    check("a sideways turn of the wheel moves the box, also while the terminal has the keyboard", typed == 0 and moved[0] > 0 and moved[1] == 0)
    typed, moved = wheel(0, -120)
    check("one up or down goes to the node then", typed > 0 and moved == (0, 0))
    js("document.activeElement.blur(); 1")
    typed, moved = wheel(0, -30)
    check("and moves the box when the terminal has not the keyboard: the node hears nothing of it", typed == 0 and moved[0] == 0 and moved[1] < 0)
    window(1500, 1000)
    time.sleep(0.6)
    f = js(FIT)
    check("a window that has room again: the terminal fills its box, which does not scroll any more", f["cols"] > 80 and f["scrolls"] == [False, False] and (f["tab"], f["role"], f["name"]) == (None, None, None))
    terminal_errors = [e for e in events if e.get("method") == "Runtime.exceptionThrown"]
    check("no script error", not terminal_errors)
    for e in terminal_errors[:5]:
        print("   ", json.dumps(e.get("params"))[:300])
finally:
    pass   # the browser and its profile are removed when this ends, however it ends (cdp.py)

bad = [n for n, c in ok if not c]
print(f"\n{len(ok) - len(bad)} of {len(ok)} checks passed")
sys.exit(1 if bad else 0)
