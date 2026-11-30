"""Drive a headless Chrome over its debugging protocol with nothing but the standard library, to check kfk's web
pages as a person would use them. Not run by itself: each check in this directory reads it in (`exec`), with
<base url> <out dir> as its first two arguments. Chrome is $KFK_CHROME, or looked for in the usual places.

The checks change the data home they are pointed at (they rename, pause and resume tickets through its database
and its binary). So they run only on a throwaway one that tests/browser.sh made: KFK_HOME must lie under
KFK_BROWSER_TMP. Never against a data home that is in use."""
import atexit, base64, json, os, shutil, socket, struct, subprocess, sys, tempfile, time, urllib.request

BASE, OUT = sys.argv[1], sys.argv[2]
_home, _tmp = os.path.realpath(os.environ.get("KFK_HOME") or "/nowhere"), os.environ.get("KFK_BROWSER_TMP")
if not _tmp or not _home.startswith(os.path.realpath(_tmp) + os.sep):
    raise SystemExit("the browser checks run through tests/browser.sh, on a throwaway data home of its making (KFK_HOME under KFK_BROWSER_TMP)")
os.makedirs(OUT, exist_ok=True)
CHROME = os.environ.get("KFK_CHROME") or next((c for c in ("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/Applications/Chromium.app/Contents/MacOS/Chromium") if os.path.exists(c)), None)
if not CHROME:
    raise SystemExit("no Chrome found: set KFK_CHROME to its binary")
# checks that depend on how fast this machine is (how long a rebuild takes) are made only when asked for
TIMED = os.environ.get("KFK_BROWSER_TIMED") == "1"

def _free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]

PORT = int(os.environ.get("KFK_CDP_PORT") or _free_port())
profile = tempfile.mkdtemp(prefix="kfk-chrome-")
proc = subprocess.Popen([CHROME, "--headless=new", f"--remote-debugging-port={PORT}", f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--disable-gpu",
                         "--window-size=1500,1000", "--force-prefers-color-scheme=dark", "about:blank"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

@atexit.register
def _leave_nothing():
    """however the check ends (also before it began: Chrome that did not start), no browser and no profile stay"""
    proc.terminate()
    try:
        proc.wait(5)
    except Exception:
        proc.kill()
    shutil.rmtree(profile, ignore_errors=True)

def targets():
    for _ in range(100):
        try:
            return json.load(urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json", timeout=2))
        except Exception:
            time.sleep(0.3)
    raise SystemExit("chrome did not start")

ws_url = [t for t in targets() if t["type"] == "page"][0]["webSocketDebuggerUrl"]
path = ws_url.split(f":{PORT}", 1)[1]
s = socket.create_connection(("127.0.0.1", PORT), timeout=30)
s.sendall((f"GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
           f"Sec-WebSocket-Key: {base64.b64encode(os.urandom(16)).decode()}\r\nSec-WebSocket-Version: 13\r\n\r\n").encode())
buf = b""
while b"\r\n\r\n" not in buf:
    buf += s.recv(65536)
buf = buf.split(b"\r\n\r\n", 1)[1]

def send(text):
    data, mask = text.encode(), os.urandom(4)
    n = len(data)
    size = bytes([0x80 | n]) if n < 126 else (bytes([0x80 | 126]) + struct.pack(">H", n) if n < 65536 else bytes([0x80 | 127]) + struct.pack(">Q", n))
    s.sendall(bytes([0x81]) + size + mask + bytes(b ^ mask[i % 4] for i, b in enumerate(data)))

def need(n):
    global buf
    while len(buf) < n:
        chunk = s.recv(1 << 20)
        if not chunk:
            raise SystemExit("chrome closed the connection")
        buf += chunk

def recv():
    """one whole message (frames joined)"""
    global buf
    out = b""
    while True:
        need(2)
        fin, op, n, at = buf[0] & 0x80, buf[0] & 0x0F, buf[1] & 0x7F, 2
        if n == 126:
            need(4); n = struct.unpack(">H", buf[2:4])[0]; at = 4
        elif n == 127:
            need(10); n = struct.unpack(">Q", buf[2:10])[0]; at = 10
        need(at + n)
        payload, buf = buf[at:at + n], buf[at + n:]
        if op in (0, 1, 2):
            out += payload
            if fin:
                return out.decode("utf-8", "replace")

ids, events = 0, []
def call(method, **params):
    global ids
    ids += 1
    send(json.dumps({"id": ids, "method": method, "params": params}))
    while True:
        m = json.loads(recv())
        if m.get("id") == ids:
            if "error" in m:
                raise SystemExit(f"{method}: {m['error']}")
            return m["result"]
        events.append(m)

def js(expr):
    r = call("Runtime.evaluate", expression=expr, returnByValue=True, awaitPromise=True)
    if "exceptionDetails" in r:
        raise SystemExit(f"js failed: {expr[:80]} -> {r['exceptionDetails'].get('exception', {}).get('description', r['exceptionDetails'])}")
    return r["result"].get("value")

# The parts of a page refresh themselves every few seconds, when `kfkQuiet()` says they may. A check that needs the
# page to hold still for a moment (between the press and the release of a click, while the Tab key walks through
# it) says so with `still(True)`; the page's own rule is asked as before once it is let go.
HOLD = "if (window.kfkQuiet && !window.__quiet) { window.__quiet = window.kfkQuiet; window.kfkQuiet = () => !window.__still && window.__quiet(); }"

def still(on):
    js(HOLD + f" window.__still = {json.dumps(bool(on))}; 1")

def goto(path):
    call("Page.navigate", url=BASE + path)
    for _ in range(300):
        if js("document.readyState") == "complete" and js("typeof htmx") == "object":
            js(HOLD + " 1")
            return
        time.sleep(0.1)
    fail("page did not load: " + path)

def shot(name):
    data = call("Page.captureScreenshot", format="png")["data"]
    open(os.path.join(OUT, name + ".png"), "wb").write(base64.b64decode(data))

def click(selector):
    """A real mouse click in the middle of the first element that matches. As a person does, it looks before it
    presses: if the page moved meanwhile and something else is under the pointer, it aims again."""
    aim = f"(()=>{{const e=document.querySelector({json.dumps(selector)}); if(!e) return null; e.scrollIntoView({{block:'center'}}); const r=e.getBoundingClientRect(), x=r.x+r.width/2, y=r.y+r.height/2, at=document.elementFromPoint(x, y); return [x, y, !!at && (at === e || e.contains(at) || at.contains(e)), at ? at.tagName + (at.id ? '#' + at.id : '') + ' ' + Math.round(y) : 'nothing'];}})()"
    for again in range(40):
        box = js(aim)
        if not box:
            raise SystemExit("nothing matches " + selector)
        if box[2]:
            break
        if again == 0:
            print(f"  (aiming again at {selector}: {box[3]} was under the pointer)")
        time.sleep(0.1)
    else:
        fail("something else stays in front of " + selector)
    # nothing is replaced between the press and the release: a link that was swapped in between gets no click
    still(True)
    box = js(aim) or box
    for kind in ("mousePressed", "mouseReleased"):
        call("Input.dispatchMouseEvent", type=kind, x=box[0], y=box[1], button="left", clickCount=1)
    still(False)

def fail(what):
    """say what the page looked like, keep a picture of it, and stop"""
    try:
        print("  the page then: " + json.dumps(js("({at: location.pathname + location.search, focus: (document.activeElement && (document.activeElement.id || document.activeElement.tagName)) || null, drawer: (() => { const d = document.getElementById('drawer'); return d ? (d.hidden ? 'closed' : (d.querySelector('.item') || {dataset: {}}).dataset.label || 'open') : null; })()})")))
        shot("failed")
    except BaseException:
        pass
    raise SystemExit(what)

def wait(what, expr, seconds=15):
    end = time.time() + seconds
    while time.time() < end:
        if js('!!(' + expr + ')'):
            return
        time.sleep(0.15)
    fail("never happened: " + what)

ok = []
def check(name, cond):
    ok.append((name, bool(cond)))
    print(("ok   " if cond else "FAIL ") + name)
