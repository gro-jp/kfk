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

OVER = "!!document.querySelector('.term-screen.term-over')"

def fits(f):
    """no part of the terminal is cut off, and there is no room for one more column or row"""
    return all(-0.1 < spare < cell + 1 for spare, cell in zip(f["spare"], f["cell"])) and f["scrolls"] == [False, False]

def at_the_prompt(f):
    return f["at"][0] == 0 and abs(f["at"][1] - f["end"]) <= 1

def wheel(dx, dy, keys=0):
    """a turn of the wheel over the middle of the terminal's box: what was typed by it, and how far the box went"""
    before = js("(() => { const b = document.querySelector('.term-screen'), r = b.getBoundingClientRect(); window.__sock.typed = []; return [r.x + r.width / 2, r.y + r.height / 2, b.scrollLeft, b.scrollTop]; })()")
    call("Input.dispatchMouseEvent", type="mouseWheel", x=before[0], y=before[1], deltaX=dx, deltaY=dy, modifiers=keys)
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
              f["cols"] > 80 and f["rows"] > 24 and fits(f) and f["tab"] is None and f["role"] is None)
        typed, moved = wheel(0, -120)
        check(f"{path}: the wheel goes to the node", typed > 0 and moved == (0, 0))

    # ---- Full screen: the box is laid out by other rules
    before = f
    click("[data-term-full]")
    wait("the terminal has the whole window", f"document.querySelector('.term-max') && window.__sock.sizes.at(-1).rows > {before['rows']}")
    f = js(FIT)
    print("   /node/cos in full screen", json.dumps(f))
    check("in full screen it has the size of that box", fits(f) and f["cols"] >= before["cols"])
    click("[data-term-full]")
    wait("and its own size again", f"!document.querySelector('.term-max') && window.__sock.sizes.at(-1).rows === {before['rows']}")

    # ---- a window that is dragged takes its box through many sizes: the node is given the one it stays at
    terminal("/shell/cos")
    before = js("window.__sock.sizes.length")
    js("""(async () => {
        const box = document.querySelector('.term-screen'), wide = box.clientWidth;
        for (let step = 1; step <= 12; step++) { box.style.width = (wide - 30 * step) + 'px'; await new Promise(requestAnimationFrame); }
    })()""")
    wait("the terminal is as wide as the box that is left", f"(f => window.__sock.sizes.length > {before} && f.spare[0] > -0.1 && f.spare[0] < f.cell[0] + 1)({FIT})")
    given = js("window.__sock.sizes")[before:]
    print("   dragged through twelve sizes, the node was given", json.dumps(given))
    # (one; a machine that stalls between two frames may make it a few)
    check("a box that is dragged through twelve sizes gives the node the one it stays at", len(given) <= 6 and 80 < given[-1]["cols"])
    # (eight widths, as many as a character has pixels, each come to from a narrower box and from a wider one: from these
    # two, 900 pixels of Menlo once had room for 114 columns and for 115)
    found = js("""(async () => {
        const box = document.querySelector('.term-screen'), found = {};
        // (the page hears of a new size with the next frame, and asks for its own 120 ms after that)
        const frame = () => new Promise(requestAnimationFrame);
        const at = async wide => { box.style.width = wide + 'px'; await frame(); await frame(); await new Promise(done => setTimeout(done, 200)); return window.__sock.sizes.at(-1).cols; };
        for (const from of [790, 1070]) for (let wide = 900; wide < 908; wide++) { await at(from); (found[wide] = found[wide] || []).push(await at(wide)); }
        return found;
    })()""")
    print("   columns by the width of the box, come to from a narrower and from a wider one", json.dumps(found))
    check("a box of the same width gives the node the same size, whatever size it had before", all(a == b > 80 for a, b in found.values()) and len({a for a, _ in found.values()}) == 2)
    js("document.querySelector('.term-screen').style.width = ''; 1")
    check("what the node printed is still shown after it", js("document.querySelector('.xterm-rows').textContent.includes('printed-by-the-node')"))

    # ---- a window that has room for the rows, and not for the columns
    window(600, 1000)
    wait("the box scrolls", OVER)
    f = js(FIT)
    print("   /shell/cos in a narrow window", json.dumps(f))
    check("in a narrow window a terminal keeps 80 columns, and its box scrolls sideways only", f["cols"] == 80 and f["rows"] > 24 and f["scrolls"] == [True, False])
    js("document.activeElement.blur(); 1")
    typed, moved = wheel(0, -120)
    check("the wheel goes to the node there: the box cannot move that way", typed > 0 and moved == (0, 0))
    window(600, 400)
    wait("it has 24 rows now", "window.__sock.sizes.at(-1).rows === 24")
    f = js(FIT)
    check("a box that scrolled and is made lower shows the prompt again", f["scrolls"] == [True, True] and f["end"] > 0 and at_the_prompt(f))

    # ---- a small window
    window(1500, 1000)
    wait("the box has room again", "!" + OVER)
    window(320, 650)
    wait("the box scrolls", OVER)
    f = js(FIT)
    print("   /shell/cos in a small window", json.dumps(f))
    check("in a small window a terminal keeps 80 columns and 24 rows, and its box scrolls", f["cols"] == 80 and f["rows"] >= 24 and f["scrolls"][0])
    check("a box that scrolls can be reached with the keyboard and has a name", (f["tab"], f["role"], f["name"]) == ("0", "region", "Terminal screen of cos"))
    check("it is at the bottom left, where the prompt is", at_the_prompt(f))
    js("document.querySelector('.term-screen textarea').focus(); 1")
    typed, moved = wheel(120, 0)
    check("a sideways turn of the wheel moves the box, also while the terminal has the keyboard", typed == 0 and moved[0] > 0 and moved[1] == 0)
    typed, moved = wheel(0, 120, keys=8)
    check("so does one with Shift held, as far as the node is concerned: it hears nothing", typed == 0)
    typed, moved = wheel(0, -120)
    check("one up or down goes to the node then", typed > 0 and moved == (0, 0))
    outline = "getComputedStyle(document.querySelector('.term-screen')).outlineStyle"
    # (its padding on the left, which is in sight where the box is not moved sideways)
    edge = js("(() => { const b = document.querySelector('.term-screen'), r = b.getBoundingClientRect(); b.scrollTo(0, b.scrollHeight); return [r.x + 4, r.y + r.height / 2]; })()")
    seen = [js(outline)]
    for kind in ("mousePressed", "mouseReleased"):
        call("Input.dispatchMouseEvent", type=kind, x=edge[0], y=edge[1], button="left", clickCount=1)
    seen += [js("document.activeElement.className.includes('term-screen')"), js(outline)]
    check("a click beside the terminal takes the keyboard from it, and the outline goes too", seen == ["solid", True, "none"])
    typed, moved = wheel(0, -30)
    check("the wheel moves the box when the terminal has not the keyboard: the node hears nothing of it", typed == 0 and moved[0] == 0 and moved[1] < 0)
    window(1500, 1000)
    wait("the box has room again", "!" + OVER)
    f = js(FIT)
    check("a window that has room again: the terminal fills its box, which does not scroll any more", f["cols"] > 80 and fits(f) and (f["tab"], f["role"], f["name"]) == (None, None, None))

    # ---- a page that is opened in a small window: the size in the address, too
    window(320, 650)
    terminal("/node/cos")
    f, sizes = js(FIT), js("window.__sock.sizes")
    print("   /node/cos opened in a small window", json.dumps(sizes), json.dumps(f))
    check("a page opened in a small window asks for no fewer than 80 columns and 24 rows, from the first", all(a["cols"] == 80 and a["rows"] >= 24 for a in sizes))
    check("and its box scrolls, with its name, at the prompt", f["scrolls"][0] and (f["tab"], f["role"], f["name"]) == ("0", "region", "Terminal screen of cos") and at_the_prompt(f))
    terminal_errors = [e for e in events if e.get("method") == "Runtime.exceptionThrown"]
    check("no script error", not terminal_errors)
    for e in terminal_errors[:5]:
        print("   ", json.dumps(e.get("params"))[:300])
finally:
    pass   # the browser and its profile are removed when this ends, however it ends (cdp.py)

bad = [n for n, c in ok if not c]
print(f"\n{len(ok) - len(bad)} of {len(ok)} checks passed")
sys.exit(1 if bad else 0)
