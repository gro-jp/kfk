#!/usr/bin/env python3
"""The page of several terminals in Chrome, with everything real but Claude: the nodes are windows of a tmux server
of this run's own, in which `cat` runs, so that what is typed into a node stays on its screen, and the web view
opens each terminal with tmux as it does on a fleet.
several.py <base url> <out dir>     (needs KFK_HOME, KFK_TMUX_SOCKET and tmux; tests/browser.sh ends the server)"""
import json, os, sqlite3, subprocess, sys, time, urllib.parse
sys.argv = sys.argv[:3]
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "cdp.py")).read())

def tmux(*args):
    r = subprocess.run(["tmux", "-L", os.environ["KFK_TMUX_SOCKET"], *args], capture_output=True, text=True, timeout=20)
    return (r.stdout + r.stderr).strip()

def nodes(**state):
    with sqlite3.connect(os.path.join(os.environ["KFK_HOME"], "kfk.db"), timeout=20) as db:
        for seat, (says, pid) in state.items():
            db.execute("insert into seats(seat,role,slot,model,effort) values(?,'orch',0,'opus','high') on conflict(seat) do nothing", (seat,))
            db.execute("update seats set state=?, pid=?, since=? where seat=?", (says, pid, time.time() - 600, seat))

def window(width, height, pixels=1):
    call("Emulation.setDeviceMetricsOverride", width=width, height=height, deviceScaleFactor=pixels, mobile=False)
    time.sleep(0.6)

def press(name, vk, text="", modifiers=0):
    for kind in ("keyDown", "keyUp"):
        call("Input.dispatchKeyEvent", type=kind, key=name, code=name, windowsVirtualKeyCode=vk, modifiers=modifiers, **({"text": text} if text and kind == "keyDown" else {}))

def types(text):
    for c in text:
        call("Input.dispatchKeyEvent", type="keyDown", key=c, text=c)
        call("Input.dispatchKeyEvent", type="keyUp", key=c)
    press("Enter", 13, "\r")

def wheel(seat, down=False):
    x, y = js(f"(() => {{ const r = document.querySelector('[data-term={seat}] .term-screen').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }})()")
    call("Input.dispatchMouseEvent", type="mouseWheel", x=x, y=y, deltaX=0, deltaY=240 if down else -240)
    time.sleep(0.6)

def until(cond, seconds=8):
    """whether it comes to hold: tmux has a new size a moment after the page asked for it"""
    end = time.time() + seconds
    while not cond():
        if time.time() > end:
            return False
        time.sleep(0.15)
    return True

screen = lambda seat: tmux("capture-pane", "-p", "-t", f"=kfk:={seat}")
back_in_history = lambda seat: tmux("display-message", "-p", "-t", f"=kfk:={seat}", "#{pane_in_mode}") == "1"
sizes = lambda: {name: (int(w), int(h)) for name, w, h in (line.split() for line in tmux("list-windows", "-t", "=kfk:", "-F", "#{window_name} #{window_width} #{window_height}").splitlines())}
# (every connection of a terminal has a session of its own: the same names are the same connections)
viewers = lambda: {name for name in tmux("list-sessions", "-F", "#{session_name}").splitlines() if name != "kfk"}
def own(seat):
    """the session of the terminal on that node (the page says that it is connected a moment before tmux has it)"""
    clients = lambda: [line.split()[0] for line in tmux("list-clients", "-F", "#{session_name} #{window_name}").splitlines() if line.endswith(" " + seat)]
    until(clients)
    return clients()[0]
ticked = lambda: js("[...document.querySelectorAll('.picks input')].filter(b => b.checked).map(b => b.value)")
# (in a terminal itself it is the node's name and nothing more)
focus = lambda: js("(e => e.id || (e.closest('[data-term]') ? (e.closest('[data-term]').dataset.term + ' ' + Object.keys(e.dataset).join(' ')).trim() : e.tagName))(document.activeElement)")
status = lambda seat: js(f"document.querySelector('[data-term={seat}] .term-status').textContent")
connected = lambda *seats: " && ".join(f"(document.querySelector('.tile[data-term={s}] .term-status') || {{}}).textContent === 'Connected.'" for s in seats)
in_sight = lambda seat: js(f"(t => {{ const g = document.querySelector('.terms-grid').getBoundingClientRect(); return t.top >= Math.max(0, g.top) - 1 && t.bottom <= Math.min(innerHeight, g.bottom) + 1; }})(document.querySelector('.tile[data-term={seat}]').getBoundingClientRect())")

def hears(what, *seats):
    """the page says it of these nodes to a screen reader: in one sentence or, where a machine is slow, in more"""
    wait(f"the page says {what}: {', '.join(seats)}", f"(names => {json.dumps(seats)}.every(n => names.includes(n)))(window.__said.flatMap(s => s.split('. ')).filter(s => s.startsWith('{what}: ')).flatMap(s => s.slice({len(what) + 2}).split(', ')))")
    js("window.__said = []; 1")

def asked(since):
    """the sizes that each terminal has asked its node for from that event on, in their order: in the address of its
    connection, and in what it has sent on it"""
    js("1")   # (the events that came meanwhile)
    seats, last, found = {}, {}, {}
    for n, e in enumerate(events):
        p = e.get("params", {})
        if e.get("method") == "Network.webSocketCreated":
            at = urllib.parse.urlsplit(p["url"])
            seats[p["requestId"]], size = at.path.rsplit("/", 1)[1], {k: int(v[0]) for k, v in urllib.parse.parse_qs(at.query).items() if k in ("cols", "rows")}
        elif e.get("method") == "Network.webSocketFrameSent" and p["response"]["opcode"] == 1:
            size = json.loads(p["response"]["payloadData"])
        else:
            continue
        size = (size["cols"], size["rows"])
        if last.get(p["requestId"]) != size and n >= since:
            found.setdefault(seats[p["requestId"]], []).append(size)
        last[p["requestId"]] = size
    return found

# every tile: its node, where it stands, how large its terminal is, how much room is left beside that, and whether its
# box scrolls
TILES = """[...document.querySelectorAll('.tile')].map(t => {
  const at = t.getBoundingClientRect(), box = t.querySelector('.term-screen'), css = getComputedStyle(box), s = box.querySelector('.xterm-screen').getBoundingClientRect();
  return {seat: t.dataset.term, at: [at.left, at.top, at.right, at.bottom], drawn: [s.width, s.height], spare: [parseFloat(css.width) - s.width, parseFloat(css.height) - s.height], text: parseFloat(getComputedStyle(box.querySelector('.xterm-rows')).fontSize), scrolls: box.classList.contains('term-over')};
})"""

def laid_out(what, seats, across):
    """the tiles of these nodes in their order, so many beside each other, whole, inside the window and over no other;
    and every node with the size that fills its tile"""
    seen = {}
    def look():
        tiles, (tall, wide), size, last = js(TILES), js("[innerHeight, innerWidth]"), sizes(), asked(0)
        apart = all(a["at"][2] <= b["at"][0] or b["at"][2] <= a["at"][0] or a["at"][3] <= b["at"][1] or b["at"][3] <= a["at"][1] for i, a in enumerate(tiles) for b in tiles[i + 1:])
        inside = all(t["at"][0] >= 0 and t["at"][1] >= 0 and t["at"][2] <= wide and t["at"][3] <= tall for t in tiles)
        seen["stand"] = [t["seat"] for t in tiles] == seats and sum(t["at"][1] == tiles[0]["at"][1] for t in tiles) == across and apart and inside
        # (what is left beside a terminal is less than one more character)
        seen["fill"] = all(size[seat] == last[seat][-1] and size[seat][0] >= 80 and size[seat][1] >= 24 for seat in seats) and all(
            not t["scrolls"] and all(-0.1 < spare < drawn / n + 1 for spare, drawn, n in zip(t["spare"], t["drawn"], size[t["seat"]])) for t in tiles)
        seen["says"] = ", ".join(f"{t['seat']} {'x'.join(map(str, size[t['seat']]))} at {t['text']}px" for t in tiles)
        return seen["stand"] and seen["fill"]
    until(look)
    print(f"   {what}: {seen['says']}")
    check(f"{what}: each tile in its place, none over another, all in the window", seen["stand"])
    check(f"{what}: each node has the size that fills its tile, and never less than 80 by 24", seen["fill"])

ALL = ["cos", "o1", "o2", "o3"]
for n, seat in enumerate(ALL):
    wrong = tmux(*(("-f", "/dev/null", "new-session", "-d", "-s", "kfk", "-x", "200", "-y", "50") if n == 0 else ("new-window", "-d", "-t", "=kfk:")), "-n", seat, "cat")
    if wrong:
        raise SystemExit("no tmux window for " + seat + ": " + wrong)
    nodes(**{seat: ("up", int(tmux("display-message", "-p", "-t", f"=kfk:={seat}", "#{pane_pid}")))})
nodes(o4=("stopped", None))

for domain in ("Page", "Runtime", "Log", "Network"):
    call(domain + ".enable")
# all that the page says to a screen reader, in its order
call("Page.addScriptToEvaluateOnNewDocument", source="""window.__said = [];
  document.addEventListener('DOMContentLoaded', () => { const news = document.querySelector('.terms-news'); if (news) new MutationObserver(() => window.__said.push(news.textContent)).observe(news, {childList: true}); });""")
window(1500, 1000)
goto("/terminals")
check("every node is in the list, cos first, with its state and its milestones", js("[...document.querySelectorAll('.picks li')].map(l => l.innerText.split(/\\s+/).slice(0, 2).join(' '))") == ["cos up", "o1 up", "o2 up", "o3 up", "o4 stopped"]
      and js("document.querySelector('#pick-o1').closest('li').innerText").endswith("M-1 Landing page live · M-5 Old stream without a goal"))
check("nothing is shown before a node is picked, and the page says what to do", ticked() == [] and js("document.querySelectorAll('.tile').length === 0 && !document.querySelector('.terms-none').hidden") and not viewers())

# ---- one, and a second beside it
click("#pick-o1")
wait("o1 is connected", connected("o1"))
hears("Connected", "o1")
laid_out("one", ["o1"], 1)
click("[data-term=o1] [data-term-type]")
types("typed-into-o1")
wait("o1 answers", "document.querySelector('[data-term=o1] .xterm-rows').textContent.split('typed-into-o1').length === 3")
press("Enter", 13, "\r", modifiers=8 | 2)
check("Ctrl+Shift+Enter leaves the terminal for its own controls", focus() == "o1 termType")
alone = viewers()
click("#pick-cos")
wait("cos is connected", connected("cos", "o1"))
hears("Connected", "cos")
# (one over the other here: beside each other their text would be smaller)
laid_out("two", ["cos", "o1"], 1)
check("a tile that is there stays as it is when another comes", alone < viewers() and js("document.querySelector('[data-term=o1] .xterm-rows').textContent.includes('typed-into-o1')"))
shot("two")

# ---- the wheel, which the reader turns to move the page; and the keyboard, which goes to one terminal
wheel("cos")
check("a turn of the wheel over a terminal without the keyboard leaves its node alone", not back_in_history("cos"))
click("[data-term=cos] [data-term-type]")
wheel("cos")
check("with the keyboard in it, the wheel goes back in the node's history", back_in_history("cos"))
press("q", 81, "q")
types("typed-into-cos")
wait("cos answers", "document.querySelector('[data-term=cos] .xterm-rows').textContent.split('typed-into-cos').length === 3")
check("what is typed goes to the terminal that has the keyboard, and to no other",
      "typed-into-cos" in screen("cos") and "typed-into-cos" not in screen("o1") and "typed-into-o1" in screen("o1") and "typed-into-o1" not in screen("cos"))
check("and that one alone is read out", js("[...document.querySelectorAll('.tile .live-region')].map(l => l.getAttribute('aria-live'))") == ["polite", "off"])
# the frame around it says where typing goes, so it must stand out from the screen it is drawn on
for theme in ("light", "dark"):
    call("Emulation.setEmulatedMedia", features=[{"name": "prefers-color-scheme", "value": theme}])
    check(f"its frame stands out from the screen in the {theme} theme", js("""(box => {
      const css = getComputedStyle(box), light = c => c.match(/[\\d.]+/g).slice(0, 3).map(v => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4).reduce((sum, v, n) => sum + v * [.2126, .7152, .0722][n], 0);
      const [a, b] = [light(css.outlineColor), light(css.backgroundColor)].sort((x, y) => y - x);
      return css.outlineStyle === 'solid' && parseFloat(css.outlineWidth) >= 3 && (a + .05) / (b + .05) >= 3; })(document.querySelector('[data-term=cos] .term-screen'))"""))
call("Emulation.setEmulatedMedia", features=[])

# ---- the list refreshes itself: ticks, tiles and the keyboard stay
js("document.getElementById('pick-o2').focus(); window.__list = document.querySelector('.picks'); 1")
both = viewers()
nodes(o3=("stopped", None))
wait("the list is a new one", "!window.__list.isConnected && !document.querySelector('#pick-o3').dataset.up", 14)
check("a refresh of the list keeps the ticks, the terminals and the keyboard", ticked() == ["cos", "o1"] and js(connected("cos", "o1")) and focus() == "pick-o2" and "o3 stopped" in js("document.querySelector('.picks').innerText.replace(/\\s+/g, ' ')"))
nodes(o3=("up", int(tmux("display-message", "-p", "-t", "=kfk:=o3", "#{pane_pid}"))))
wait("o3 is up again", "document.querySelector('#pick-o3').dataset.up", 14)
check("nor did a terminal connect anew", viewers() == both)

# ---- all of them; one over the whole window and back
click("[data-pick=up]")
wait("all are connected", connected(*ALL))
hears("Connected", "o2", "o3")
laid_out("four", ALL, 2)
shot("four")
was, before = sizes(), len(events)
STATUS = "(e => e.getAttribute('aria-live') + ' ' + !!e.closest('[inert]'))(document.querySelector('[data-term=o2] .term-status'))"
click("[data-term=o2] [data-term-full]")
check("full screen gives one terminal the whole window and the node its size", until(lambda: sizes()["o2"][0] > was["o2"][0] + 40 and sizes()["o2"][1] > was["o2"][1] + 10)
      and [t for t in js(TILES) if t["seat"] == "o2"][0]["at"] == [0, 0, *js("[innerWidth, innerHeight]")] and js("document.querySelector('[data-term=cos]').inert"))
large = sizes()["o2"]
check("what becomes of its connection is said beside it now: the page's own sentence is out of reach", js(STATUS) == "polite false" and js("!!document.querySelector('.terms-news').closest('[inert]')"))
wheel("o2")
check("there the wheel goes to the node, as on a page with one terminal", back_in_history("o2"))
tmux("send-keys", "-t", "=kfk:=o2", "-X", "cancel")
click("[data-term=o2] [data-term-full]")
check("and back it stands where it stood, at the size it had", until(lambda: sizes() == was) and not js("document.querySelector('[data-term=cos]').inert") and js(STATUS) == "off false")
time.sleep(0.6)
check("its node was given one new size each way, and no other node any", asked(before) == {"o2": [large, was["o2"]]})
laid_out("four again", ALL, 2)

# ---- a window in which four have no room at once: they scroll, and one is whole in sight
window(1000, 560)
until(lambda: len(asked(before)) == 4)
time.sleep(0.6)
tiles, tall = js(TILES), js("innerHeight")
print("   four in a low window: " + ", ".join(f"{t['seat']} {'x'.join(map(str, sizes()[t['seat']]))} at {t['text']}px" for t in tiles))
check("four in a low window scroll, each whole in its tile and with more than the smallest text",
      tiles[0]["at"][3] <= tall < tiles[3]["at"][3] and all(not t["scrolls"] and min(t["spare"]) > -0.1 and t["text"] > 8 for t in tiles) and js("(g => g.scrollHeight > g.clientHeight + 100)(document.querySelector('.terms-grid'))"))
wheel("cos", down=True)
check("a turn of the wheel over a terminal without the keyboard scrolls them", js("document.querySelector('.terms-grid').scrollTop") > 100 and not back_in_history("cos"))
js("document.querySelector('.terms-grid').scrollTop = 0; 1")
click("#pick-o3")
click("#pick-o3")
check("a node that is picked there is brought into sight", in_sight("o3") and not in_sight("cos"))
js("document.querySelector('.terms-grid').scrollTop = 0; 1")
click("[data-term=o2] [data-term-type]")
check("and so is a terminal that is given the keyboard with its button", in_sight("o2") and focus() == "o2")
wait("o3 is back", connected("o3"))
window(1500, 1000)
check("with room again they are as they were", until(lambda: sizes() == was))

# ---- the window goes to another display and keeps its size: a character is a little higher there
window(1500, 1000, 1.25)
shot("display")   # (the browser tells the page of it when it draws)
time.sleep(1)
check("on another display the last line of each terminal stays in sight", js("devicePixelRatio") == 1.25 and all(min(t["spare"]) > -0.1 for t in js(TILES)))
window(1500, 1000)

# ---- all of them over the whole window: in the browser's own full screen, and where it cannot leave Escape to the node
# Headless Chrome refuses its own full screen. This stands in for it: it keeps which element has the screen and which
# keys were locked. As in a browser, the window gets its new size first (`turn`), then the page hears of it.
SCREEN = """(() => {
  let top = null;
  const moved = element => new Promise(done => addEventListener('resize', () => { top = element; document.dispatchEvent(new Event('fullscreenchange')); done(); }, {once: true}));
  window.__asked = [];
  Object.defineProperty(Document.prototype, 'fullscreenElement', {get: () => top});
  Element.prototype.requestFullscreen = function () { window.__asked.push(this.className.split(' ')[0]); return moved(this); };
  Document.prototype.exitFullscreen = () => moved(null);
  navigator.keyboard.lock = keys => { window.__locked = keys; return Promise.resolve(); };
})();"""
NO_LOCK = "Object.defineProperty(Navigator.prototype, 'keyboard', {get: () => undefined});"
FILLED = "document.querySelector('.terms').classList.contains('term-max')"
HIDDEN = "document.querySelector('header.top').inert && document.documentElement.classList.contains('term-open')"
BACK = "!document.querySelector('.term-max, [inert]') && !document.documentElement.classList.contains('term-open') && !document.fullscreenElement"

def full_screen(how, native):
    def turn(height):
        if native:
            time.sleep(0.3)   # (a box that does not wait for the browser has asked for a size by now)
            call("Emulation.setDeviceMetricsOverride", width=1500, height=height, deviceScaleFactor=1, mobile=False)
    script = call("Page.addScriptToEvaluateOnNewDocument", source=SCREEN if native else NO_LOCK)["identifier"]
    goto("/terminals")
    wait("the tab brings its terminals back", connected(*ALL))
    laid_out(f"{how}: at first", ALL, 2)
    normal, text, before = sizes(), js(TILES)[0]["text"], len(events)
    click("[data-terms-full]")
    turn(1100)
    wait("the terminals have the window", FILLED)
    time.sleep(0.8)
    check(f"{how}: the list and the terminals fill the window, and nothing else is there to operate",
          js("(r => [r.left, r.top, r.right, r.bottom])(document.querySelector('.terms').getBoundingClientRect())") == [0, 0, *js("[innerWidth, innerHeight]")] and js(HIDDEN)
          and js("!!document.fullscreenElement") == native and js("document.querySelector('[data-terms-full]').innerText.trim()") == "Exit full screen" and focus() == "BUTTON")
    laid_out(f"{how}: four", ALL, 2)
    filled = sizes()
    check(f"{how}: with larger text than before", all(t["text"] > text for t in js(TILES)))
    check(f"{how}: the row above them is read and tabbed through as it is seen", js("(e => e.length === 7 && e.every((r, i) => !i || r.top > e[i - 1].bottom || r.left >= e[i - 1].right))([...document.querySelectorAll('.terms-side :is(button, input)')].map(e => e.getBoundingClientRect()))"))
    check(f"{how}: each node was given one new size for it", asked(before) == {seat: [filled[seat]] for seat in ALL})
    shot("full-" + ("native" if native else "filled"))
    click("#pick-o3")
    wait("o3 is gone", "!document.querySelector('.tile[data-term=o3]')")
    click("#pick-o3")
    wait("o3 is back", connected(*ALL))
    check(f"{how}: the list can be used there", until(lambda: sizes() == filled))
    before = len(events)
    click("[data-term=o2] [data-term-full]")
    check(f"{how}: one of them can have it all", until(lambda: sizes()["o2"][0] > filled["o2"][0]) and [t for t in js(TILES) if t["seat"] == "o2"][0]["at"] == [0, 0, *js("[innerWidth, innerHeight]")])
    large = sizes()["o2"]
    click("[data-term=o2] [data-term-full]")
    check(f"{how}: and gives it back to all of them", until(lambda: sizes() == filled) and js(FILLED) and js(HIDDEN) and js("!!document.fullscreenElement") == native and focus() == "o2 termFull")
    time.sleep(0.6)
    check(f"{how}: the others kept their size meanwhile", asked(before) == {"o2": [large, filled["o2"]]})
    before = len(events)
    click("[data-terms-full]")
    turn(1000)
    wait("the page is back", BACK)
    check(f"{how}: the page is as it was, and the button that brought it back has the keyboard", until(lambda: sizes() == normal) and js("document.activeElement.matches('[data-terms-full]')"))
    time.sleep(0.6)
    check(f"{how}: and each node was given one new size again", asked(before) == {seat: [normal[seat]] for seat in ALL})
    if native:
        check(f"{how}: the browser was asked once, for all of them, and leaves Escape to the node", js("window.__asked") == ["terms"] and js("window.__locked") == ["Escape"])
        # the reader leaves it the browser's way (Escape held down), typing in one of them that is over the others
        click("[data-terms-full]")
        turn(1100)
        wait("the terminals have the window", FILLED)
        click("[data-term=o1] [data-term-full]")
        wait("o1 has it", "document.querySelector('[data-term=o1]').classList.contains('term-max')")
        click("[data-term=o1] [data-term-type]")
        js("document.exitFullscreen(); 1")
        turn(1000)
        wait("left the browser's way, everything is back in its place", BACK)
        check(f"{how}: left the browser's way, each terminal is as it was, and the keyboard is where it was", until(lambda: sizes() == normal) and focus() == "o1")
        # one of them alone, from the page; and closed while it has the screen
        before = len(events)
        click("[data-term=o2] [data-term-full]")
        turn(1100)
        wait("o2 has the screen", "document.querySelector('[data-term=o2]').classList.contains('term-max')")
        until(lambda: sizes()["o2"][1] > normal["o2"][1])
        time.sleep(0.8)
        check(f"{how}: one alone asks for it itself, and its node alone is given a new size, once", js("window.__asked.at(-1)") == "term" and asked(before) == {"o2": [sizes()["o2"]]})
        before = len(events)
        click("[data-term=o2] [data-term-close]")
        turn(1000)
        wait("closed while it has the screen, the page is back", BACK)
        time.sleep(0.8)
        check(f"{how}: closed there, the others are given no size that they do not keep", asked(before) == {} and focus() == "pick-o2")
        click("#pick-o2")
        wait("o2 is back", connected(*ALL))
        # (a keyboard lock that the browser refuses late, when the reader has left already)
        js("navigator.keyboard.lock = () => new Promise((_, no) => window.__refuse = no); 1")
        for height in (1100, 1000):
            click("[data-terms-full]")
            turn(height)
            wait("the page goes there and back", FILLED if height == 1100 else BACK)
        js("window.__refuse(new Error('refused')); 1")
        time.sleep(0.3)
        check(f"{how}: a keyboard lock that is refused after that changes nothing", js(BACK))
    call("Page.removeScriptToEvaluateOnNewDocument", identifier=script)

full_screen("full screen", True)
full_screen("without a keyboard lock", False)
goto("/terminals")
wait("the tab brings its terminals back", connected(*ALL))
laid_out("the page again", ALL, 2)
# (another window size while one terminal fills the window: the others take it once they are seen again)
kept = sizes()
click("[data-term=cos] [data-term-full]")
wait("cos has the window", "document.querySelector('[data-term=cos]').classList.contains('term-max')")
window(1300, 900)
until(lambda: sizes()["cos"] != kept["cos"])
behind = sizes()["o1"]
click("[data-term=cos] [data-term-full]")
laid_out("after another window size behind one that filled it", ALL, 2)
check("the ones behind it have kept their size until then", behind == kept["o1"] and sizes()["o1"] != behind)
window(1500, 1000)
check("and are as they were", until(lambda: sizes() == kept))

# ---- one is closed while it fills the window: the rest of the page must be there to operate again
click("[data-term=o1] [data-term-full]")
wait("o1 has the window", "document.querySelector('[data-term=o1]').classList.contains('term-max')")
click("[data-term=o1] [data-term-close]")
check("a tile that is closed leaves the page, its box is cleared and has the keyboard", ticked() == ["cos", "o2", "o3"] and focus() == "pick-o1" and js("!document.querySelector('.tile[data-term=o1]')") and js(BACK))
check("and its tmux session is gone", until(lambda: len(viewers()) == 3))
laid_out("three", ["cos", "o2", "o3"], 2)
# (the note that updates are paused comes late, and takes room from the terminals. The page stays paused for what
# follows: nothing connects again by itself there)
for paused in (False, True):
    js(f"sessionStorage.setItem('kfk-pause-updates', '{int(paused)}'); 1")
    before = len(events)
    goto("/terminals")
    wait("the tab brings its terminals back", connected("cos", "o2", "o3"))
    hears("Connected", "cos", "o2", "o3")
    how = "after the page was loaded again" + ", with updates paused" * paused
    laid_out(how, ["cos", "o2", "o3"], 2)
    check(f"{how}, each node was given the size it keeps, and no other before it", asked(before) == {seat: [sizes()[seat]] for seat in ("cos", "o2", "o3")})

# ---- a node that stops, and one that is not up
js("document.querySelector('[data-term=o2] [data-term-type]').focus(); 1")
tmux("kill-window", "-t", "=kfk:=o2")
wait("the tile of a node that stopped says so and offers to connect", "document.querySelector('[data-term=o2] .term-status').textContent === 'Disconnected.' && !document.querySelector('[data-term=o2] [data-term-connect]').hidden")
check("the keyboard was on a control that can do nothing now, and is on the one that can", focus() == "o2 termConnect")
hears("Disconnected", "o2")
for times in (1, 2):
    click("[data-term=o2] [data-term-connect]")
    wait("connected to while it is down, it says why not", "/^Not connected. o2 is down/.test(document.querySelector('[data-term=o2] .term-status').textContent)")
    check("the keyboard is on the button that was pressed", focus() == "o2 termConnect")
    wait("and the page says it", f"window.__said.filter(Boolean).length === {times}")
# (the same sentence again would be no change, and no screen reader would say it)
check("each time in a place that was empty before it", js("window.__said") == ["", "Not connected: o2"] * 2)
WHOLE = """(t => { t.scrollIntoView({block: 'nearest'});
  const e = t.querySelector('.term-status'), at = e.getBoundingClientRect(), box = t.getBoundingClientRect(), name = document.createRange();
  name.selectNodeContents(t.querySelector('h2'));
  return e.scrollWidth <= e.clientWidth && e.scrollHeight <= e.clientHeight && at.left >= box.left && at.right <= box.right && at.bottom <= box.bottom && document.elementFromPoint(at.left + at.width / 2, at.bottom - 6) === e
    && name.getClientRects().length === 1; })(document.querySelector('[data-term=SEAT]'))"""
readable = lambda seat: js(WHOLE.replace("SEAT", seat))
check("all of the reason can be read, and the node's name beside it", readable("o2"))
shot("refused")
click("[data-term=o2] [data-term-full]")
check("also where it fills the window, and the way out of a terminal with it", readable("o2") and js("(e => { const r = e.getBoundingClientRect(); return document.elementFromPoint(r.left + 20, r.top + r.height / 2) === e; })(document.querySelector('[data-term=o2] .term-keys'))"))
click("[data-term=o2] [data-term-full]")
click("#pick-o4")
check("a node that was not up is shown without a connection", status("o4") == "The node is not up." and js("!document.querySelector('[data-term=o4] [data-term-connect]').hidden"))
click("#pick-o4")

# ---- a connection takes a moment (it is held back here), and the reader may be elsewhere by then
goto("/terminals")
wait("the tab brings its terminals back, but for the one that is down", connected("cos", "o3") + " && document.querySelector('[data-term=o2] .term-status').textContent === 'The node is not up.'")
hears("Connected", "cos", "o3")
js("""window.__held = []; window.__real = WebSocket; window.WebSocket = class extends window.__real { set onopen(f) { super.onopen = f && (e => window.__held.push(() => f(e))); } }; window.__said = []; 1""")
click("#pick-o1")
wait("the connection is there", "window.__held.length === 1")
wait("the list says that o2 is not up", "!document.querySelector('#pick-o2').dataset.up", 14)
click("[data-pick=none]")
click("[data-pick=up]")
wait("the connections are there", "window.__held.length === 4")
js("window.__held.splice(1).forEach(f => f()); 1")
wait("all are connected", connected("cos", "o1", "o3"))
wait("the page says something", "window.__said.some(Boolean)")
check("what comes at once is said in one sentence", js("window.__said.filter(Boolean)") == ["Connected: cos, o1, o3"])
tmux("kill-session", "-t", "=" + own("o3"))
wait("o3 has lost its connection", "document.querySelector('[data-term=o3] .term-status').textContent === 'Disconnected.'")
click("[data-term=o3] [data-term-connect]")
click("[data-term=cos] [data-term-type]")
wait("the connection is there", "window.__held.length === 2")
js("window.__held[1](); 1")
check("a terminal that is connected does not take the keyboard from another", js(connected("o3")) and focus() == "cos")
tmux("kill-session", "-t", "=" + own("o3"))
wait("o3 has lost its connection", "document.querySelector('[data-term=o3] .term-status').textContent === 'Disconnected.'")
click("[data-term=o3] [data-term-connect]")
wait("the connection is there", "window.__held.length === 3")
js("window.__held[2](); 1")
check("it takes it when the reader went nowhere else", js(connected("o3")) and focus() == "o3")

# ---- the web view could not open the terminal after all: it says so on the connection
js("window.WebSocket = class extends window.__real { set onopen(f) { super.onopen = f && (e => { f(e); this.onmessage({data: 'The terminal could not be opened.'}); this.close(); }); } }; 1")
click("#pick-o1")
click("#pick-o1")
wait("the tile says why it is not connected", "document.querySelector('[data-term=o1] .term-status').textContent === 'Not connected. The terminal could not be opened.'")
hears("Not connected", "o1")
js("window.WebSocket = window.__real; 1")

# ---- a small window: the list first, then the terminals below each other, each in a box that scrolls
window(390, 800)
until(lambda: sizes()["cos"][0] == 80)
tiles, small = js(TILES), sizes()
high = [t["at"][3] - t["at"][1] for t in tiles]
print("   in a small window: " + ", ".join(f"{t['seat']} {'x'.join(map(str, small.get(t['seat'], ('no', 'window'))))} at {t['text']}px, {h} high" for t, h in zip(tiles, high)))
check("in a small window the terminals stand below each other and below the list", all(a["at"][3] <= b["at"][1] for a, b in zip(tiles, tiles[1:])) and js("document.querySelector('.terms-side').getBoundingClientRect().bottom") <= tiles[0]["at"][1])
check("each is as high as the others, whatever it was before, with 80 columns and at least 24 rows in a box that scrolls; the page does not scroll sideways",
      set(high) == {448} and all(small[seat][0] == 80 and small[seat][1] >= 24 for seat in ("cos", "o3")) and all(t["scrolls"] for t in tiles) and js("document.documentElement.scrollWidth <= innerWidth"))
shot("small")
click("[data-term=cos] [data-term-full]")
check("there too one can have the whole window", until(lambda: sizes()["cos"][1] > small["cos"][1]))
click("[data-term=cos] [data-term-full]")
check("and comes back from it to the size it had", until(lambda: sizes() == small) and [t["at"][3] - t["at"][1] for t in js(TILES)] == high)
window(320, 800)
tmux("kill-session", "-t", "=" + own("cos"))
wait("cos has lost its connection", "document.querySelector('[data-term=cos] .term-status').textContent === 'Disconnected.'")
check("in the narrowest window as well it can be read what became of a connection", readable("cos") and readable("o1"))
js("document.documentElement.style.fontSize = '24px'; 1")   # (text half as large again: `Connected.` has no room there)
click("[data-term=cos] [data-term-connect]")
wait("cos is connected again", connected("cos"))
check("and a word that has no room there never covers a terminal that is connected", js("(t => { const e = t.querySelector('.term-status'); return e.scrollWidth > e.clientWidth && !t.classList.contains('term-why'); })(document.querySelector('[data-term=cos]'))"))
js("document.documentElement.style.fontSize = ''; 1")
# (a laptop at 200%: lower than a tile is there)
window(720, 395)
click("[data-term=o3] [data-term-type]")
check("in a low window as well a terminal that is given the keyboard is whole in sight", until(lambda: in_sight("o3")) and focus() == "o3")

# ---- a terminal connects again by itself once the list says that its node is up, and the keyboard stays where it is
def start(seat):
    tmux("new-window", "-d", "-t", "=kfk:", "-n", seat, "cat")
    nodes(**{seat: ("up", int(tmux("display-message", "-p", "-t", f"=kfk:={seat}", "#{pane_pid}")))})
says = lambda seat, state: f"document.querySelector('#pick-{seat}').closest('li').dataset.value === '{state}'"
js("sessionStorage.removeItem('kfk-pause-updates'); sessionStorage.setItem('kfk-terminals', '[\"cos\", \"o2\", \"o3\", \"o4\"]'); 1")
window(1500, 1000)
goto("/terminals")
# (the limits of these waits: after a slow frame the page asks for its list again only after a while, at most a minute)
SOON = 70
js("window.__away = false; Object.defineProperty(document, 'hidden', {configurable: true, get: () => window.__away}); 1")
wait("those that are up are connected", connected("cos", "o3"))
hears("Connected", "cos", "o3")
check("and those that are not wait; a terminal that connects by itself does not take the keyboard", status("o2") == status("o4") == "The node is not up." and focus() == "BODY")
js("document.getElementById('pick-cos').focus(); 1")
start("o2")
wait("o2 is connected without a press", connected("o2"), SOON)
hears("Connected", "o2")
# (mostly within five seconds of being connected: once the list has said that the node is not up, it gets its tries back)
tmux("kill-window", "-t", "=kfk:=o2")
wait("the list says that o2 is down", says("o2", "down"), SOON)
check("the terminal of a node that stopped says so", status("o2").startswith(("Disconnected.", "Not connected. o2 is down")))
# (Connect is pressed while it is down, and the answer to why it was refused comes late: when it is connected again)
js("window.__why = []; window.__fetch = window.fetch; window.fetch = (...a) => new Promise(done => window.__why.push(() => done(window.__fetch(...a)))); 1")
click("[data-term=o2] [data-term-connect]")
wait("it was refused", "window.__why.length === 1")
js("document.getElementById('pick-cos').focus(); 1")
start("o2")
wait("o2 is connected again without a press", connected("o2"), SOON)
check("the keyboard is where it was", focus() == "pick-cos")
js("window.fetch = window.__fetch; window.__why.forEach(f => f()); 1")
time.sleep(0.8)
check("a late answer to an earlier try says nothing over it", js(connected("o2") + " && document.querySelector('[data-term=o2] [data-term-connect]').hidden"))
# (what is typed while it is lost does not reach the node, and neither does the rest of it)
for gap in (True, False):
    time.sleep(5)   # (a connection that ends within five seconds is left to its button: see below)
    click("[data-term=o2] [data-term-type]")
    js("window.__away = true; 1")
    tmux("kill-session", "-t", "=" + own("o2"))
    wait("o2 has lost its connection", "document.querySelector('[data-term=o2] .term-status').textContent === 'Disconnected.'")
    if gap:
        types("typed-while-lost")
    js("window.__away = false; 1")
    wait("o2 is connected again", connected("o2"), SOON)
    types("the-rest-of-it" if gap else "typed-on")
    if gap:
        time.sleep(0.6)
        check("a terminal in which something was typed while it was lost gives up the keyboard, and the node gets none of it",
              focus() == "BODY" and "typed-while-lost" not in screen("o2") and "the-rest" not in screen("o2"))
    else:
        check("one in which nothing was typed keeps it, and typing goes on", until(lambda: screen("o2").count("typed-on") == 2) and focus() == "o2")
# (on the button that goes away, it goes to the one beside it, and not into the terminal: a key that was meant for the
# button must not reach the node)
js("document.querySelector('[data-term=o4] [data-term-connect]').focus(); 1")
start("o4")
wait("o4 is connected without a press", connected("o4"), SOON)
check("from the button that went away it goes to the next one, not into the terminal", focus() == "o4 termType")
tmux("kill-session", "-t", "=" + own("o4"))
wait("a terminal that ends within seconds says so", "document.querySelector('[data-term=o4] .term-status').textContent === 'Disconnected.'")
js("window.__answers = 0; document.getElementById('live').addEventListener('htmx:afterRequest', () => window.__answers++); 1")
wait("the list has been asked for twice", "window.__answers >= 2", SOON)
check("it is not connected to by itself", status("o4") == "Disconnected.")
click("[data-term=o4] [data-term-connect]")
wait("its button connects it", connected("o4"))
# (one that cannot be opened although the list says that its node is up: refused at once, then after it was let in, and
# at once again)
time.sleep(5)
js("""window.__dials = 0; window.__real = WebSocket; window.WebSocket = class extends window.__real {
  constructor(at) { const n = ++window.__dials; super(n % 2 ? at.replace('/ws/node/o4?', '/ws/node/nobody?') : at); }
  set onopen(f) { super.onopen = f && (e => { f(e); this.onmessage({data: 'The terminal could not be opened.'}); this.close(); }); }
}; 1""")
js("document.querySelector('[data-term=o4] [data-term-type]').focus(); 1")
tmux("kill-session", "-t", "=" + own("o4"))
wait("o4 is lost", "document.querySelector('[data-term=o4] .term-status').textContent !== 'Connected.'")
js("window.__answers = 0; 1")
wait("the list has said five times that o4 is up", "window.__answers >= 5 && document.querySelector('#pick-o4').dataset.up", 2 * SOON)
time.sleep(0.5)
check("it has tried three times, says that it is not connected, and its button has the keyboard that was on the one beside it",
      js("window.__dials") == 3 and status("o4").startswith("Not connected. ") and focus() == "o4 termConnect")
js("window.WebSocket = window.__real; 1")
click("[data-term=o4] [data-term-close]")
# (the web view is started again, as an update of kfk asks for: every terminal comes back once somebody looks. A list
# that is not answered says nothing of the nodes: no try is made, or used up, for it)
js("window.__lost = 0; document.getElementById('live').addEventListener('htmx:afterRequest', e => window.__lost += !e.detail.successful); 1")
for what in ("stop", "start"):
    subprocess.run([os.environ["KFK_BIN"], "web", what], check=True, stdout=subprocess.DEVNULL, timeout=60)
    if what == "stop":
        wait("all are disconnected", " && ".join(f"document.querySelector('[data-term={seat}] .term-status').textContent !== 'Connected.'" for seat in ("cos", "o2", "o3")))
        wait("the list is not answered", "window.__lost >= 1", SOON)
        js("window.__away = true; 1")
        # (the reader is there first, clicks into one and turns the wheel: nothing is typed by that)
        click("[data-term=o2] .xterm-screen")
        wheel("o2")
js("window.__ok = 0; window.__said = []; document.getElementById('live').addEventListener('htmx:afterRequest', e => window.__ok += e.detail.successful); 1")
wait("the list is answered again", "window.__ok >= 2", SOON)
check("in a tab that nobody sees nothing connects by itself", not viewers() and all(status(seat) == "Disconnected." for seat in ("cos", "o2", "o3")))
js("window.__away = false; 1")
wait("all are connected again by themselves", connected("cos", "o2", "o3"), SOON)
hears("Connected", "cos", "o2", "o3")
check("a click and a turn of the wheel in one that was lost are not typing: it keeps the keyboard", focus() == "o2")
check("each has one session in tmux", {own(seat) for seat in ("cos", "o2", "o3")} == viewers())
laid_out("after the web view was started again", ["cos", "o2", "o3"], 2)

# ---- nothing is left
click("[data-pick=none]")
check("cleared, the page is as it was at first", ticked() == [] and js("document.querySelectorAll('.tile').length === 0 && !document.querySelector('.terms-none').hidden"))
check("and no terminal is left in tmux", until(lambda: not viewers()) and tmux("list-clients") == "")

# ---- terminals are turned off while the page is open: the list says so, and what is open can be closed
goto("/terminals")
click("#pick-cos")
wait("cos is connected", connected("cos"))
subprocess.run([os.environ["KFK_BIN"], "config", "web_shell", "off"], check=True, stdout=subprocess.DEVNULL, timeout=60)
wait("the list says so", "!document.querySelector('.picks') && document.getElementById('live').textContent.includes('Terminals are turned off')", 14)
click("[data-term=cos] [data-term-close]")
check("a terminal that was open is closed, and the keyboard stays on the page", focus() == "main" and js("!document.querySelector('.tile')"))
errors = [e for e in events if e.get("method") == "Runtime.exceptionThrown"]
check("no script error", not errors)
for e in errors[:5]:
    print("   ", json.dumps(e.get("params"))[:300])

bad = [n for n, c in ok if not c]
print(f"\n{len(ok) - len(bad)} of {len(ok)} checks passed")
sys.exit(1 if bad else 0)
