#!/usr/bin/env python3
"""The goals tree and the grid in Chrome with thousands of tickets (seed-scale.py): that they do what they should,
and how long each thing a reader does takes. The times are printed; they fail the run only with KFK_BROWSER_TIMED=1,
since they say as much about the machine as about kfk.   scale.py <base url> <out dir>     (needs KFK_HOME)"""
import json, os, sys, time
sys.argv = sys.argv[:3]
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "cdp.py")).read())

slow = []
def took(label, since, limit=1000):
    ms = round((time.time() - since) * 1000)
    print(f"  {label}: {ms} ms" + ("   <-- over a second" if ms > limit else ""))
    if ms > limit:
        slow.append((label, ms))
    return ms

def until(what, expr, seconds=20):
    """poll fast, for timing"""
    end = time.time() + seconds
    while time.time() < end:
        if js('!!(' + expr + ')'):
            return
        time.sleep(0.02)
    raise SystemExit("never happened: " + what)

def load(path, label):
    t = time.time()
    goto(path)
    nav = js("(()=>{const n=performance.getEntriesByType('navigation')[0]; return {ttfb: Math.round(n.responseStart), dom: Math.round(n.domContentLoadedEventEnd), nodes: document.getElementsByTagName('*').length, kb: Math.round(n.transferSize/1024)}})()")
    js("new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done(1))))")
    took(f"{label} {path}: first byte {nav['ttfb']} ms, ready {nav['dom']} ms, {nav['nodes']} elements, {nav['kb']} KB; painted after", t)

LONG = "window.__long = []; new PerformanceObserver(l => l.getEntries().forEach(e => window.__long.push(Math.round(e.duration)))).observe({entryTypes: ['longtask']}); 1"

try:
    for domain in ("Page", "Runtime", "Log", "Network"):
        call(domain + ".enable")
    call("Network.setExtraHTTPHeaders", headers={"Accept-Language": "en"})
    goto("/goals")
    js("sessionStorage.clear(); 1")

    print("== the goals tree")
    load("/goals", "goals")
    js(LONG)
    goals = js("document.querySelectorAll('#live > ul.tree.top > li > details').length")
    check("every goal is listed, closed, and nothing beneath a goal was sent", goals > 0 and js("document.querySelectorAll('#live details[open]').length") == 0 and js("document.querySelectorAll('#live details').length") == goals)
    check("a closed goal holds a link to the tree with it open, for a reader without the page script", js("(() => { const a = document.querySelector('#live details ul[data-kids] li.more a'); return a && /^\\/goals\\?open=G-\\d+#n-G-\\d+$/.test(a.getAttribute('href')); })()"))
    t = time.time()
    click("#live summary")
    until("the milestones of the first goal are there", "document.querySelector('#live details[open] > ul.tree:not([data-kids]) > li')")
    took("open a goal (its milestones are fetched)", t)
    first = js("document.querySelector('#live details').id.slice(2)")
    mile = js("(() => { const d = document.querySelector('#live details[open] > ul > li > details'); return d ? d.id : null; })()")
    t = time.time()
    click(f"#{mile} > summary")
    until("the tasks of the milestone are there", f"document.querySelector('#{mile}[open] > ul.tree:not([data-kids]) > li')")
    took("open a milestone under it (its tasks are fetched)", t)
    mlabel = mile[2:]
    check("what is open is remembered for this tab", js("sessionStorage.getItem('kfk-tree')") == json.dumps({"all": False, "ids": {first: 1, mlabel: 1}}, separators=(",", ":")))
    shown = js("document.getElementsByTagName('*').length")
    js("window.__long.length = 0; 1")
    time.sleep(11.5)
    lt = js("window.__long")
    print(f"  two tickets open, {shown} elements; long tasks over two refreshes: {lt}")
    check("a refresh that changes nothing rebuilds nothing, and what is open stays open", (not TIMED or max(lt + [0]) < 200) and js(f"document.getElementById('{mile}').open && document.querySelector('#{mile} > ul > li') !== null"))
    js("window.__probe = document.querySelector('#live summary'); 1")
    time.sleep(5.5)
    check("the tree is not rebuilt while nothing changed (the same elements are still there)", js("window.__probe.isConnected"))
    # a reload: the tab remembers, and the tree comes back as it was
    t = time.time()
    goto("/goals")
    until("the tree is as it was left", f"getComputedStyle(document.getElementById('live')).visibility === 'visible' && document.getElementById('{mile}') && document.getElementById('{mile}').open && document.querySelector('#{mile} > ul > li')")
    took("reload, and the tree is as it was left", t)
    js(LONG)
    # close the goal: its milestone keeps its state for when the goal is opened again
    click("#live summary")
    time.sleep(0.4)
    check("closing a goal is remembered, and what was open under it too", js("sessionStorage.getItem('kfk-tree')") == json.dumps({"all": False, "ids": {mlabel: 1}}, separators=(",", ":")))
    t = time.time()
    click("#live summary")
    until("the milestone is open again under the reopened goal", f"document.getElementById('{mile}') && document.getElementById('{mile}').open")
    took("reopen the goal", t)
    # three goals opened faster than one answer comes back: each gets what it holds
    click("[data-tree=close]")
    until("everything is closed again", "document.querySelectorAll('#live details[open]').length === 0")
    js("[...document.querySelectorAll('#live > ul.tree.top > li > details')].slice(1, 4).forEach(d => { d.open = true; }); 1")
    until("three goals have what they hold", "[...document.querySelectorAll('#live > ul.tree.top > li > details')].slice(1, 4).every(d => d.open && d.querySelector(':scope > ul.tree:not([data-kids]) > li'))", 8)
    check("three goals opened at once each get what they hold", js("document.querySelectorAll('#live ul[data-loading]').length") == 0)
    # everything
    t = time.time()
    click("[data-tree=open]")
    until("everything is open", "document.querySelectorAll('#live details').length > 200 && document.querySelectorAll('#live details:not([open])').length === 0")
    took("Expand all (the whole tree is sent)", t, limit=4000)
    every = js("document.querySelectorAll('#live details').length")
    print(f"  everything open: {every} tickets that hold others, {js('document.getElementsByTagName(String.fromCharCode(42)).length')} elements")
    check("Expand all opens every ticket that holds others", every > goals and js("JSON.parse(sessionStorage.getItem('kfk-tree')).all") is True)
    # with everything open, closing one stays closed across a refresh
    click(f"#{mile} > summary")
    js("window.__long.length = 0; 1")
    time.sleep(6.5)
    check("with everything open, one that is closed stays closed", js(f"!document.getElementById('{mile}').open") and js("Object.keys(JSON.parse(sessionStorage.getItem('kfk-tree')).ids)") == [mlabel])
    print(f"  everything open, long tasks over one refresh: {js('window.__long')}")
    # a tree this big is not rebuilt every five seconds: change something on the server every few seconds and count
    js("window.__swaps = 0; document.body.addEventListener('htmx:afterSwap', e => { if (e.detail.target.id === 'live') window.__swaps++; }); 1")
    for i in range(6):
        subprocess.run(["sqlite3", os.path.join(os.environ["KFK_HOME"], "kfk.db"), f"update tasks set title='Changed {i} ' || id where id=(select min(id) from tasks where kind='goal')"], check=True)
        time.sleep(4)
    swaps = js("window.__swaps")
    print(f"  everything open and the fleet changing all the time: {swaps} rebuild(s) in 24 s")
    # how costly a rebuild is depends on the machine: on one that rebuilds the tree in no time, every five seconds
    # is right. So this is judged only where times are (KFK_BROWSER_TIMED=1), and otherwise said and not counted.
    if TIMED:
        check("a tree that is costly to rebuild is refreshed less often than every five seconds", swaps <= 2)
    t = time.time()
    click("[data-tree=close]")
    until("everything is closed", f"document.querySelectorAll('#live details').length === {goals} && document.querySelectorAll('#live details[open]').length === 0")
    took("Collapse all", t)
    check("Collapse all forgets what was open", js("sessionStorage.getItem('kfk-tree')") == '{"all":false,"ids":{}}')
    # an address that says what is open is taken over, and made plain
    goto(f"/goals?open={first}")
    time.sleep(0.5)
    check("an address that says what is open is taken over and made plain again", js("location.pathname + location.search") == "/goals" and js(f"document.getElementById('n-{first}').open") and js("Object.keys(JSON.parse(sessionStorage.getItem('kfk-tree')).ids)") == [first])
    # a kept value of a shape this script does not know is not trusted
    js("sessionStorage.setItem('kfk-tree', JSON.stringify({all: true})); 1")
    goto("/goals")
    time.sleep(0.5)
    click("#live summary")
    until("a goal opens after a kept value of the wrong shape", "document.querySelector('#live details[open] > ul.tree:not([data-kids]) > li')", 8)
    check("a kept value of the wrong shape is put aside, and the tree works", js("JSON.parse(sessionStorage.getItem('kfk-tree')).all") is False)
    goto(f"/goals?open={first}")
    time.sleep(0.5)
    # the drawer from the tree still opens, and the tree stays
    click(f"#n-{first} > ul > li a.id")
    wait("the drawer opens from the tree", "!document.getElementById('drawer').hidden && document.getElementById('drawer-body').textContent.length > 40")
    check("a ticket opens in the drawer, which takes the focus and is named after the ticket", js("document.activeElement.id") == "drawer" and js("document.getElementById('drawer').getAttribute('aria-label')").startswith("Ticket detail: "))
    # the keyboard on the drawer's × is still there after the drawer refreshed itself
    js("document.getElementById('d-close').focus(); window.__item = document.querySelector('#drawer .item'); 1")
    until("the drawer refreshed itself", "window.__item !== document.querySelector('#drawer .item')", 14)
    check("the keyboard stays on the drawer's close button across the drawer's own refresh", js("document.activeElement.id") == "d-close")
    js("document.querySelector('#drawer a.id').focus(); window.__item = document.querySelector('#drawer .item'); 1")
    until("the drawer refreshed itself again", "window.__item !== document.querySelector('#drawer .item')", 14)
    check("and on a link in the drawer that has no name of its own, it stays in the drawer", js("document.getElementById('drawer').contains(document.activeElement)"))
    js("document.querySelector('[data-drawer-close]').click(); 1")
    wait("the drawer finishes closing", "document.getElementById('drawer').hidden")
    check("closing gives the drawer its plain name back", js("document.getElementById('drawer').getAttribute('aria-label')") == "Ticket detail")

    print("== the grid")
    load("/grid", "grid")
    js(LONG)
    rows = lambda: js("document.querySelectorAll('#grid-part tbody tr').length")
    first_row = lambda: js("document.querySelector('#grid-part tbody tr').getAttribute('data-label')")
    status = lambda: js("document.getElementById('grid-count').textContent")
    total = int(status().split(" of ")[1].split(" ")[0].replace(",", ""))
    check("the grid shows the first 200 tickets and says how many there are", rows() == 200 and status() == f"The first 200 of {total:,} tickets")
    t = time.time()
    click("#gh-0")
    until("sorted by ticket", "document.querySelector('#grid-part th[aria-sort=ascending] #gh-0')")
    took("sort by a heading", t)
    check("sorted by ticket, upwards: the first goal first; the address says so; the keyboard is still on the heading", first_row() == "G-1" and js("location.pathname + location.search") == "/grid?sort=0" and js("document.activeElement.id") == "gh-0")
    t = time.time()
    click("#gh-0")
    until("sorted downwards", "document.querySelector('#grid-part th[aria-sort=descending] #gh-0')")
    took("sort the other way", t)
    check("the same heading again sorts downwards", first_row().startswith("T-") and js("location.search") == "?sort=0&dir=desc")
    # scrolled to the right, a sort keeps the table where it is
    js("document.querySelector('.gridwrap').scrollLeft = 900; 1")
    click("#gh-19")
    until("sorted by the last change", "document.querySelector('#grid-part th[aria-sort=ascending] #gh-19')")
    check("a sort keeps the table scrolled to where it was, with the heading in view", js("document.querySelector('.gridwrap').scrollLeft") == 900 and js("(() => { const h = document.getElementById('gh-19').getBoundingClientRect(), w = document.querySelector('.gridwrap').getBoundingClientRect(); return h.left >= w.left && h.right <= w.right; })()"))
    js("document.querySelector('.gridwrap').scrollLeft = 0; 1")
    t = time.time()
    click("#gh-15")
    until("sorted by weighted tokens", "document.querySelector('#grid-part th[aria-sort=ascending] #gh-15')")
    click("#gh-15")
    until("sorted by weighted tokens, downwards", "document.querySelector('#grid-part th[aria-sort=descending] #gh-15')")
    took("sort by a number column, both ways", t, limit=2000)
    check("a number column sorts as numbers: a goal, which carries everything beneath it, comes first", first_row().startswith("G-"))
    # the filter, typed
    js("document.getElementById('grid-q').focus(); 1")
    t = time.time()
    for ch in "billing":
        call("Input.insertText", text=ch)
        time.sleep(0.03)
    until("the filter is applied", "/ of /.test(document.getElementById('grid-count').textContent) && location.search.indexOf('q=billing') >= 0")
    took("type a word into the filter (it waits a quarter second for the typing to stop)", t)
    matching = js("document.querySelectorAll('#grid-part tbody tr').length")
    check("the filter keeps the rows with the word, the order, and the keyboard in the box with what was typed", js("document.activeElement.id") == "grid-q" and js("document.getElementById('grid-q').value") == "billing" and js("location.search") == "?q=billing&sort=15&dir=desc" and js("[...document.querySelectorAll('#grid-part tbody tr')].every(r => r.textContent.toLowerCase().indexOf('billing') >= 0)") and matching > 0 and js("document.querySelector('#grid-part th[aria-sort=descending] #gh-15') !== null"))
    print(f"  {status()}")
    js("(() => { const i = document.getElementById('grid-q'); i.value = ''; i.dispatchEvent(new Event('input', {bubbles: true})); })()")
    until("the filter is cleared", f"document.getElementById('grid-count').textContent === 'The first 200 of {total:,} tickets'")
    # more rows
    js("document.querySelector('.gridwrap').scrollTop = 99999; 1")
    top = js("document.querySelector('.gridwrap').scrollTop")
    t = time.time()
    js("document.getElementById('grid-more').focus(); 1")
    key_enter = lambda: [call("Input.dispatchKeyEvent", type="keyDown", key="Enter", code="Enter", windowsVirtualKeyCode=13, nativeVirtualKeyCode=13, text="\r"), call("Input.dispatchKeyEvent", type="keyUp", key="Enter", code="Enter", windowsVirtualKeyCode=13, nativeVirtualKeyCode=13)]
    key_enter()
    until("400 rows", "document.querySelectorAll('#grid-part tbody tr').length === 400")
    took("Show 200 more", t)
    check("Show more adds a step and keeps the order", js("location.search") == "?sort=15&dir=desc&n=400" and status() == f"The first 400 of {total:,} tickets")
    check("after more rows the table is where it was, and the keyboard is on the first new row", js("document.querySelector('.gridwrap').scrollTop") >= top and js("document.activeElement.closest('tr') === document.querySelectorAll('#grid-part tbody tr')[200]"))
    check("the address followed the view without htmx keeping copies of the page", js("localStorage.getItem('htmx-history-cache')") is None and js("history.state === null || !history.state.htmx"))
    # Escape gives the focus back to the very link the ticket was opened from, not to another with the same address
    src = js("(() => { const cells = [...document.querySelectorAll('#grid-part tbody tr td:nth-child(8) a')]; const a = cells[5]; a.id = ''; window.__src = a; a.focus(); a.click(); return a.getAttribute('href'); })()")
    wait("the ticket above opens in the drawer", "!document.getElementById('drawer').hidden && document.getElementById('drawer-body').textContent.length > 40")
    js("document.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true})); 1")
    time.sleep(0.3)
    wait("the drawer closes with Escape", "document.getElementById('drawer').hidden")
    check("Escape gives the focus back to the very link the ticket was opened from", js("document.activeElement === window.__src") and js("[...document.querySelectorAll('#grid-part a')].filter(a => a.getAttribute('href') === " + json.dumps(src) + ").length") > 1)
    click("#grid-part tbody tr th a")
    wait("the drawer opens from the grid", "!document.getElementById('drawer').hidden && document.getElementById('drawer-body').textContent.length > 40")
    check("the drawer opens from a row, and the grid stays", js("!document.getElementById('drawer').hidden && location.pathname === '/grid'"))
    js("document.querySelector('[data-drawer-close]').click(); 1")
    # the address alone gives the same view
    load("/grid?q=deploy&sort=0&n=50", "grid, from an address")
    check("an address gives the view it says: the filter in the box, the order, the rows", js("document.getElementById('grid-q').value") == "deploy" and rows() <= 50 and js("document.querySelector('#grid-part th[aria-sort=ascending] #gh-0') !== null"))
    t = time.time()
    click("#grid-all")
    until("all of the matching rows", "!document.getElementById('grid-all') && !document.getElementById('grid-more')", 90)
    took(f"Show all ({rows()} rows that match)", t, limit=4000)
    errors = [e for e in events if e.get("method") == "Runtime.exceptionThrown" or (e.get("method") == "Log.entryAdded" and e["params"]["entry"].get("level") == "error")]
    check("no script error and no failed request in the console", not errors)
    for e in errors[:3]:
        print("   ", json.dumps(e.get("params"))[:300])
    bad = [n for n, good in ok if not good]
    print(f"\n{len(ok) - len(bad)} of {len(ok)} checks passed" + ("" if not bad else "; FAILED: " + "; ".join(bad)))
    print("over a second: " + (", ".join(f"{l} ({ms} ms)" for l, ms in slow) or "nothing"))
finally:
    pass   # the browser and its profile are removed when this ends, however it ends (cdp.py)

sys.exit(1 if [n for n, good in ok if not good] or (TIMED and slow) else 0)
