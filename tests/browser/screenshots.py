#!/usr/bin/env python3
"""The pictures of the web view for the README, in headless Chrome, from the demo data home that
tests/screenshots.sh makes and serves.   screenshots.py <base url> <out dir>
Each picture is one window (1440x900, the charts at 1440x1060, a phone at 390x844), still: reduced motion, and taken right after the page
has settled, before a refresh could mark anything as changed."""
import os, sqlite3, subprocess, sys, time
sys.argv = sys.argv[:3]
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "cdp.py")).read())

def window(width, height, phone=False):
    call("Emulation.setDeviceMetricsOverride", width=width, height=height, deviceScaleFactor=2 if phone else 1, mobile=phone)

def scheme(name):
    call("Emulation.setEmulatedMedia", features=[{"name": "prefers-color-scheme", "value": name}, {"name": "prefers-reduced-motion", "value": "reduce"}])

def settle():
    """the tree shown as it was left, the fonts in, nothing marked as just changed, the focus nowhere, no release number"""
    wait("the page is shown", "!document.getElementById('live') || getComputedStyle(document.getElementById('live')).visibility === 'visible'")
    js("document.fonts.ready.then(() => 1)")
    time.sleep(0.4)
    js("document.querySelectorAll('.changed').forEach(e => e.classList.remove('changed')); document.activeElement && document.activeElement.blur(); window.scrollTo(0, 0); 1")
    # (which release it was would be the one thing on a picture that is wrong a day later)
    js("document.querySelectorAll('.release').forEach(e => { e.style.visibility = 'hidden'; }); 1")

def picture(name, path, colours="light"):
    scheme(colours)
    goto(path)
    settle()
    shot(name)
    print(f"  {name}: {path} ({colours})")

try:
    for domain in ("Page", "Runtime", "Log"):
        call(domain + ".enable")
    window(1440, 900)
    picture("overview", "/?lang=en")
    # the goals with two branches open and a ticket in the drawer beside them
    scheme("light")
    goto("/goals?open=G-1,M-2,G-2&lang=en")
    settle()
    js("document.querySelector('a.t-title[href=\"/task/T-4\"]').click(); 1")
    wait("the drawer shows T-4", "document.querySelector('#drawer .item')?.dataset.label === 'T-4'")
    time.sleep(0.4)
    js("document.querySelectorAll('.changed').forEach(e => e.classList.remove('changed')); 1")
    shot("goals-drawer")
    print("  goals-drawer: /goals with T-4 in the drawer (light)")
    picture("board", "/board?levels=4&lang=en")
    picture("grid-dark", "/grid?lang=en", "dark")
    picture("accounts", "/accounts?lang=en")
    picture("overview-ja", "/?lang=ja")
    picture("board-tr-dark", "/board?levels=4&lang=tr", "dark")
    window(390, 844, phone=True)
    picture("overview-phone", "/?lang=en")
    # ten weeks of work under the same fleet, for the page that shows time (the other pictures are of its first hour)
    subprocess.run([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), "seed-month.py"), os.path.join(os.environ["KFK_HOME"], "kfk.db")], check=True)
    window(1440, 1060)
    picture("analytics", "/analytics?days=30&lang=en")
    # the last one: three orchestrators come up beside cos, and the other pictures are of a fleet without them
    with sqlite3.connect(os.path.join(os.environ["KFK_HOME"], "kfk.db"), timeout=20) as db:
        for seat in ("o1", "o2", "o3"):
            pid = subprocess.run(["tmux", "-L", os.environ["KFK_TMUX_SOCKET"], "display-message", "-p", "-t", f"=kfk:={seat}", "#{pane_pid}"], capture_output=True, text=True, check=True).stdout
            db.execute("insert into seats(seat,role,slot,model,effort,state,pid,since) values(?,'orch',0,'opus','high','up',?,?)", (seat, int(pid), time.time() - 3600))
    window(1440, 900)
    scheme("light")
    goto("/terminals?lang=en")
    click("[data-pick=up]")
    wait("the four terminals are connected", "document.querySelectorAll('.tile [data-term-type]:not(:disabled)').length === 4")
    time.sleep(1.5)
    settle()
    shot("terminals")
    print("  terminals: /terminals with four nodes (light)")
finally:
    pass   # the browser and its profile are removed when this ends, however it ends (cdp.py)
