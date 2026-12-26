#!/usr/bin/env python3
"""kfk's pages in Chrome, used as a person uses them, on a small data home with tickets at every level and in every
lane (seed-demo.sh): the goals tree, the drawer, pause and resume, the board, the grid, a ticket's own page, and
what the pages do when actions are turned off.   pages.py <base url> <out dir>     (needs KFK_BIN and KFK_HOME)"""
import json, os, subprocess, sys, time
sys.argv = sys.argv[:3]
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "cdp.py")).read())

env = dict(os.environ)
kfk = os.environ["KFK_BIN"]

try:
    for domain in ("Page", "Runtime", "Log", "Network"):
        call(domain + ".enable")
    call("Network.setExtraHTTPHeaders", headers={"Accept-Language": "en"})

    # ---- the goals: open level by level, stay open across a refresh, expand and collapse all
    goto("/goals")
    check("goals: every goal is listed, closed", js("document.querySelectorAll('ul.tree.top > li > details').length") == 2 and js("document.querySelectorAll('details[open]').length") == 0)
    check("goals: what a closed goal holds is not in the page", js("document.getElementById('n-M-1') === null && document.querySelectorAll('#live details').length") == 2)
    js("window.__kids = []; document.body.addEventListener('htmx:configRequest', e => { if ((e.detail.path || '').startsWith('/part/kids/')) window.__kids.push(e.detail.path); }); 1")
    click("#n-G-1 > summary")
    wait("G-1 opens and its milestones arrive", "document.querySelector('#n-G-1').open && document.getElementById('n-M-2')")
    click("#n-M-2 > summary")
    wait("M-2 opens and its tasks arrive", "document.querySelector('#n-M-2').open && document.getElementById('n-T-5')")
    click("#n-T-5 > summary")
    wait("T-5 opens and its sub tasks arrive", "document.querySelector('#n-T-5').open && document.querySelector('a[href=\"/task/T-5.2\"]')")
    check("goals: a goal opens to its milestones, a milestone to its tasks, a task to its sub tasks", js("getComputedStyle(document.querySelector('a[href=\"/task/T-5.2\"]')).display") != "none" and js("document.querySelector('#n-M-1').open") is False)
    check("goals: what a ticket holds is asked for when it is opened, not left to the next refresh", js("window.__kids") == ["/part/kids/G-1", "/part/kids/M-2", "/part/kids/T-5"])
    shot("1-goals-open")
    # Pause automatic updates while reading; a ticket action and a manual tree expansion are separate.
    click("header .refresh-toggle")
    js("document.body.addEventListener('htmx:configRequest', e => { if (e.detail.path === '/part/goals' && e.defaultPrevented) window.__pollHeld = true; }); 1")
    js("window.__mark = document.querySelector('#n-G-1'); 1")
    subprocess.run(["sqlite3", os.path.join(env["KFK_HOME"], "kfk.db"), "update tasks set title='Create the website, soon' where label='G-1'"], check=True)
    wait("a scheduled refresh is held", "window.__pollHeld", 14)
    check("pausing updates leaves the tree in place", js("window.__mark === document.querySelector('#n-G-1')"))
    # while they are held, the page says so plainly: the toggle reads as on, and a notice above the title says that
    # it holds for this tab, with a button that resumes them
    shown = js("(() => { const n = document.querySelector('.paused-note'), h = document.querySelector('main h1'); return {paused: document.documentElement.classList.contains('updates-paused'), note: !n.hidden && n.checkVisibility(), above: !!(n.compareDocumentPosition(h) & Node.DOCUMENT_POSITION_FOLLOWING), text: n.innerText, toggle: document.querySelector('header .refresh-toggle').innerText}; })()")
    check(f"pause: the toggle reads as on and a notice above the title says the updates are held in this tab ({shown})", shown["paused"] and shown["note"] and shown["above"] and "paused in this tab" in shown["text"] and shown["toggle"] == "Resume updates")
    goto("/goals")
    check("pause: it holds for the tab, also on the next page", js("document.documentElement.classList.contains('updates-paused') && !document.querySelector('.paused-note').hidden"))
    goto("/accounts")
    check("pause: a page that does not refresh itself shows no notice", js("document.querySelector('.paused-note').hidden"))
    goto("/goals")
    wait("the tree is shown as it was left", "getComputedStyle(document.getElementById('live')).visibility === 'visible' && document.getElementById('n-M-2')")
    js("window.__mark = document.querySelector('#n-G-1'); 1")
    subprocess.run(["sqlite3", os.path.join(env["KFK_HOME"], "kfk.db"), "update tasks set title='Create the website, sooner' where label='G-1'"], check=True)
    click(".paused-note [data-resume-updates]")
    check("resume: the notice's button resumes, the notice goes, and the keyboard is on the toggle", js("document.querySelector('.paused-note').hidden && !document.documentElement.classList.contains('updates-paused') && document.activeElement === document.querySelector('header .refresh-toggle')"))
    js("document.getElementById('gs-M-2').focus(); 1")
    wait("the page refreshed itself and shows what changed", "document.getElementById('gt-G-1').textContent === 'Create the website, sooner'", 14)
    check("goals: the refresh shows what changed", js("window.__mark !== document.querySelector('#n-G-1')"))
    check("goals: the keyboard's place is kept across the refresh", js("document.activeElement && document.activeElement.id") == "gs-M-2")
    check("goals: what was opened is still open after the page refreshed itself", js("['n-G-1','n-M-2','n-T-5'].every(i => document.getElementById(i).open) && !document.getElementById('n-M-1').open"))
    click("[data-tree=open]")
    wait("everything is open", "document.getElementById('n-M-3') && [...document.querySelectorAll('details[data-keep]')].every(d => d.open)")
    check("goals: expand all", js("document.querySelectorAll('details[data-keep]').length") >= 6 and js("location.pathname + location.search") == "/goals")
    # what the reader brought into view is new to the page, not changed: it is not marked as changed
    check("goals: the rows Expand all brings into view are not marked as changed", js("document.querySelectorAll('#live .changed').length") == 0)
    click("[data-tree=close]")
    wait("everything is closed", "document.getElementById('n-M-3') === null && [...document.querySelectorAll('details[data-keep]')].every(d => !d.open)")
    check("goals: collapse all", js("document.querySelectorAll('details[data-keep]').length") == 2)
    click("#n-G-1 > summary")
    wait("G-1 opens again", "document.getElementById('n-M-1')")
    click("#n-M-1 > summary")
    wait("M-1 opens and its tasks arrive", "document.querySelector('#n-M-1').open && document.querySelector('#n-M-1 > ul:not([data-kids]) > li')")
    check("goals: a dropped ticket is left out, a standalone one is listed apart", js("!document.body.innerText.includes('Footer links') && document.body.innerText.includes('Not under a goal')"))

    # ---- the drawer: a click on a ticket shows its detail beside the page
    check("drawer: hidden at first", js("document.getElementById('drawer').hidden"))
    tabs = len([t for t in targets() if t["type"] == "page"])
    box = js("(()=>{const e=document.querySelector('#n-M-1 a.id[href=\"/task/T-1\"]'); e.scrollIntoView({block:'center'}); const r=e.getBoundingClientRect(); return [r.x+r.width/2, r.y+r.height/2];})()")
    for kind in ("mousePressed", "mouseReleased"):
        call("Input.dispatchMouseEvent", type=kind, x=box[0], y=box[1], button="left", clickCount=1, modifiers=4)
    time.sleep(1.5)
    check("drawer: a Command-click is left to the browser: a new tab, and no drawer", js("document.getElementById('drawer').hidden") and len([t for t in targets() if t["type"] == "page"]) == tabs + 1)
    click("#n-M-1 a.t-title[href='/task/T-1']")
    wait("the drawer opens", "!document.getElementById('drawer').hidden && document.querySelector('#drawer .item')")
    text = js("document.getElementById('drawer').innerText")
    check("drawer: shows the ticket, its place, its brief, test cases and criteria", all(x in text for x in ["T-1", "Hero section", "G-1", "M-1", "Write the hero block", "h1 present", "The headline is visible at 320px wide", "No layout shift", "grep -q", "Attempts", "Open ticket history"]))
    check("drawer: the page stayed where it was", js("location.pathname") == "/goals")
    check("drawer: a finished ticket has no pause button", js("document.querySelectorAll('#drawer [hx-post]').length") == 0)
    shot("2-drawer")
    click("#drawer a.id[href='/task/M-1']")
    wait("the drawer follows a link inside it", "document.querySelector('#drawer .item')?.dataset.label === 'M-1'")
    busy = js("document.getElementById('drawer').innerText")
    check("drawer: with an agent at work it says which and offers both ways to pause", "Agents at work here: 1" in busy and "T-2 run" in busy and "Pause and stop them now" in busy and "Pause when they finish" in busy)
    call("Input.dispatchKeyEvent", type="keyDown", key="Escape", code="Escape", windowsVirtualKeyCode=27)
    call("Input.dispatchKeyEvent", type="keyUp", key="Escape", code="Escape", windowsVirtualKeyCode=27)
    wait("the drawer finishes closing", "document.getElementById('drawer').hidden")
    check("drawer: Escape closes it and gives the focus back to the link that opened it", js("document.getElementById('drawer').hidden && document.activeElement?.getAttribute('href') === '/task/T-1'"))
    time.sleep(6)
    check("drawer: it stays closed when the page refreshes", js("document.getElementById('drawer').hidden && document.getElementById('drawer-body').innerHTML === ''"))

    # ---- pause and resume from the page
    click("#n-G-1 a.id[href='/task/M-2']")
    wait("the drawer shows M-2", "document.querySelector('#drawer .item')?.dataset.label === 'M-2'")
    check("pause: M-2 has an agent at work beneath it (T-5.1)", js("document.getElementById('drawer').innerText.includes('T-5.1 run')"))
    click("#drawer button[hx-post='/item/M-2/pause-finish']")
    wait("M-2 is paused", "document.getElementById('drawer').innerText.includes('M-2 paused') && document.querySelector('#drawer button[hx-post=\"/item/M-2/resume\"]')")
    notice = "M-2 paused. One agent will finish its current attempt."
    said_now = js("document.querySelector('#drawer .notice')?.innerText || ''")
    check("pause: the drawer says what happened, names the agent that finishes (T-5.1), and offers Resume", said_now == notice and js("document.getElementById('drawer').innerText.includes('T-5.1 run')"))
    said = time.time()
    wait("the page behind refreshed at once and shows M-2 paused", "document.querySelector('#n-M-2 > summary .lane-paused')", 4)
    check("pause: the page behind the drawer shows it at once", js("!!document.querySelector('#n-M-2 > summary .lane-paused')"))
    time.sleep(max(0, said + 6.5 - time.time()))   # past the drawer's own refresh time (5 s), inside the time a notice is left to be read (8 s)
    check("pause: what the button did can still be read after the drawer's refresh time has passed, with T-5.1 named", js("document.querySelector('#drawer .notice')?.innerText || ''") == notice and js("document.getElementById('drawer').innerText.includes('T-5.1 run')"))
    shot("3-paused")
    click("#drawer button[hx-post='/item/M-2/resume']")
    wait("M-2 is resumed", "document.getElementById('drawer').innerText.includes('M-2 resumed') && document.querySelector('#drawer button[hx-post=\"/item/M-2/pause-stop\"]')")
    wait("the page behind shows M-2 back in its lane", "!document.querySelector('#n-M-2 > summary .lane-paused')", 6)
    check("resume: M-2 is back in its lane", js("!document.querySelector('#n-M-2 > summary .lane-paused')"))
    # another ticket is asked for from inside the drawer, and the drawer is closed before the answer is there
    js("document.querySelector('#drawer a[hx-target=\"#drawer-body\"]').click(); document.querySelector('#drawer [data-drawer-close]').click(); 1")
    wait("the close button closes the drawer", "document.getElementById('drawer').hidden")
    time.sleep(1.5)
    check("drawer: an answer that arrives after it was closed does not open it again", js("document.getElementById('drawer').hidden && document.getElementById('drawer-body').innerHTML === ''"))

    # ---- the board: seven lanes left to right, and a choice of levels
    goto("/board")
    lanes = js("[...document.querySelectorAll('.board > section')].map(s => s.getAttribute('aria-label'))")
    check("board: the lanes read planned, queued, in flight, paused, stuck, needs you, done", lanes == ["Planned", "Queued", "In flight", "Paused", "Stuck", "Needs you", "Done"])
    xs = js("[...document.querySelectorAll('.board > section')].map(s => Math.round(s.getBoundingClientRect().x))")
    ys = js("[...document.querySelectorAll('.board > section')].map(s => Math.round(s.getBoundingClientRect().y))")
    check("board: all seven are side by side on one row", xs == sorted(xs) and len(set(xs)) == 7 and len(set(ys)) == 1)
    kinds = lambda: js("[...new Set([...document.querySelectorAll('.board .card .kind')].map(k => k.textContent))].sort()")
    check("board: goals and milestones at first, and the one task that has nothing above it", kinds() == ["goal", "milestone", "task"] and js("[...document.querySelectorAll('.board .card')].filter(c => c.querySelector('.kind').textContent === 'task').map(c => c.querySelector('a.id').textContent)") == ["T-8"])
    shot("4-board-2")
    click("nav.seg a[href='/board?levels=1']")
    wait("goals only", "location.search === '?levels=1' && document.readyState === 'complete'")
    time.sleep(0.5)
    check("board: goals only", kinds() == ["goal"])
    goto("/board?levels=4")
    check("board: all four levels", kinds() == ["goal", "milestone", "sub task", "task"])
    check("board: the paused milestone is in the Paused lane, the dropped task nowhere", js("document.querySelector('section[aria-label=Paused]').innerText.includes('Monitoring') && !document.body.innerText.includes('Footer links')"))
    shot("5-board-4")
    click("section[aria-label='Stuck'] .card a.id")
    wait("a card opens the drawer", "!document.getElementById('drawer').hidden && document.querySelector('#drawer .item')")
    check("board: a click on a card opens the drawer", js("document.querySelector('#drawer .item').dataset.label") in ("T-6", "M-3", "G-2"))
    click("#drawer [data-drawer-close]")

    # ---- the grid: every ticket and every field; sort and filter
    goto("/grid")
    n = js("document.querySelectorAll('table.grid tbody tr').length")
    check("grid: every ticket has a row, the dropped one too", n == 17 and js("document.body.innerText.includes('Footer links')") and js("document.getElementById('grid-count').textContent") == "17 tickets")
    check("grid: 25 columns", js("document.querySelectorAll('table.grid thead th').length") == 25)
    first = lambda: js("[...document.querySelectorAll('table.grid tbody tr')].map(r => r.dataset.label)")
    # The small fixture also exercises a scrolled grid. Keep the viewport short over swaps.
    js("const shortGrid=document.createElement('style'); shortGrid.textContent='.gridwrap{max-height:13rem}'; document.head.append(shortGrid); document.querySelector('.gridwrap').scrollTop=60; 1")
    js("document.getElementById('gh-0').focus({preventScroll:true}); 1")
    call("Input.dispatchKeyEvent", type="keyDown", key="Enter", code="Enter", windowsVirtualKeyCode=13, text="\r")
    call("Input.dispatchKeyEvent", type="keyUp", key="Enter", code="Enter", windowsVirtualKeyCode=13)
    wait("sorted by ticket", "document.querySelector('table.grid thead th').getAttribute('aria-sort') === 'ascending'")
    check("grid: sorting preserves the vertical scroll", js("document.querySelector('.gridwrap').scrollTop") == 60)
    js("window.__beforeReload=document.querySelector('.gridwrap'); window.__beforeReload.scrollLeft=380; document.getElementById('grid-reload').click(); 1")
    wait("the grid reloads", "document.querySelector('.gridwrap') !== window.__beforeReload")
    check("grid: reload preserves both scroll positions", js("(()=>{const w=document.querySelector('.gridwrap');return [w.scrollLeft,w.scrollTop]})()") == [380,60])
    asc = first()
    check("grid: sorted by ticket, labels in counting order", asc[:2] == ["G-1", "G-2"] and asc.index("T-5.1") == asc.index("T-5") + 1 and asc.index("T-8") > asc.index("T-7") and js("location.search") == "?sort=0")
    click("#gh-0")
    wait("sorted the other way", "document.querySelector('table.grid thead th').getAttribute('aria-sort') === 'descending'")
    check("grid: a second click reverses", first() == asc[::-1])
    click("#gh-15")
    wait("sorted by weighted tokens", "document.querySelector('table.grid thead th:nth-child(16)').getAttribute('aria-sort') === 'ascending'")
    def tokens(cell):
        """a cell of the weighted-tokens column as a number: '', '900', '2.7k', '1.5M'"""
        cell = cell.strip().replace(",", "")
        scale = {"k": 1e3, "M": 1e6}.get(cell[-1:], 1)
        try:
            return float(cell[:-1] if scale != 1 else cell) * scale
        except ValueError:
            return 0.0
    weights = [tokens(c) for c in js("[...document.querySelectorAll('table.grid tbody tr td:nth-child(16)')].map(td => td.textContent)")]
    # as text, '11k' would come before '2.7k'
    check("grid: a numeric column sorts as numbers", weights == sorted(weights) and len({w for w in weights if w > 0}) >= 3)
    click("#grid-q")
    call("Input.insertText", text="o3 failed")
    wait("the filter applies", "document.getElementById('grid-count').textContent.includes(' of ')")
    check("grid: typing filters the rows and says how many are left", first() == ["T-6"] and js("document.getElementById('grid-count').textContent") == "1 of 17 tickets" and js("document.activeElement.id") == "grid-q")
    check("grid: a new filter starts at the top", js("document.querySelector('.gridwrap').scrollTop") == 0)
    shot("6-grid-filtered")
    js("(()=>{const b=document.getElementById('grid-q'); b.value=''; b.dispatchEvent(new Event('input', {bubbles: true}));})()")
    wait("the filter is cleared", "document.getElementById('grid-count').textContent === '17 tickets'")
    hx = js("(()=>{const w=document.querySelector('.gridwrap'); w.scrollTop=40; w.scrollLeft=600; const h=document.querySelector('table.grid thead th:nth-child(5)').getBoundingClientRect(), f=document.querySelector('table.grid tbody tr th').getBoundingClientRect(), b=w.getBoundingClientRect(); return [Math.abs(h.top-b.top) < 3, Math.abs(f.left-b.left) < 3]})()")
    check("grid: the headings and the first column stay in view while scrolling", hx == [True, True])
    shot("7-grid-scrolled")
    click("table.grid tbody tr th a.id")
    wait("a row opens the drawer", "!document.getElementById('drawer').hidden && document.querySelector('#drawer .item')")
    check("grid: a click on a ticket opens the drawer", js("!document.getElementById('drawer').hidden && location.pathname === '/grid'"))
    goto("/grid?q=paused")
    check("grid: a filter given in the address is applied on arrival", js("document.getElementById('grid-count').textContent").endswith("of 17 tickets") and js("document.getElementById('grid-q').value") == "paused")

    # ---- the other pages, and nothing went wrong in the console
    goto("/")
    check("overview: counts per lane, no tables", js("document.querySelectorAll('.stats.lanes .stat').length") == 7 and js("document.querySelectorAll('main table').length") == 0)
    shot("8-overview")
    goto("/agents")
    check("agents: the two attempts at work", js("document.querySelectorAll('main tbody tr').length") == 2)
    nav = js("[...document.querySelectorAll('header nav a')].map(a => a.textContent)")
    check("navigation: a page for each view", nav == ["Overview", "Goals", "Board", "Grid", "Agents", "Nodes", "Accounts", "History", "Settings"])
    goto("/task/T-4")
    check("ticket page: the same buttons, and test cases on the page", js("!!document.querySelector('button[hx-post=\"/item/T-4/pause?to=page\"]')") and js("document.body.innerText.includes('Locked account shows the unlock link')"))
    click("button[hx-post='/item/T-4/pause?to=page']")
    wait("T-4 is paused from its own page", "document.body.innerText.includes('T-4 paused') && document.querySelector('button[hx-post=\"/item/T-4/resume?to=page\"]')")
    check("ticket page: pause works there too and the page stays a page", js("!!document.querySelector('h1') && document.getElementById('drawer').hidden"))
    time.sleep(6.5)
    check("ticket page: what the button did is still there after the refresh time", js("document.getElementById('live').innerText.includes('T-4 paused')"))
    click("button[hx-post='/item/T-4/resume?to=page']")
    wait("T-4 is resumed", "document.body.innerText.includes('T-4 resumed')")
    # ---- a press that is refused says why, in the drawer, in a few words
    # what the tree looks like at the first moment it could be seen, before the remembered state has been fetched
    look = call("Page.addScriptToEvaluateOnNewDocument", source="document.addEventListener('DOMContentLoaded', () => { const l = document.getElementById('live'); if (l) sessionStorage.setItem('first-look', getComputedStyle(l).visibility + ', G-1 ' + ((document.getElementById('n-G-1') || {}).open ? 'open' : 'closed')); });")
    goto("/goals")
    call("Page.removeScriptToEvaluateOnNewDocument", identifier=look["identifier"])
    first = js("sessionStorage.getItem('first-look')")
    check(f"goals: a tab that remembers what was open does not show the tree closed first (at first: {first})", first in ("hidden, G-1 closed", "hidden, G-1 open", "visible, G-1 open"))
    wait("the tree is shown as it was left", "getComputedStyle(document.getElementById('live')).visibility === 'visible' && document.getElementById('n-G-1').open")
    check("goals: the tree shown again as it was left is not marked as changed", js("document.querySelectorAll('#live .changed').length") == 0)
    # The tree is replaced (something changed on the server) and the reader clicks in the very next moment: the
    # links of the new tree work as the old ones did. They did not, for a moment: the click left the page.
    js("""document.body.addEventListener('htmx:afterSwap', e => { if (e.detail.target.id === 'live' && !window.__did) { window.__did = true; setTimeout(() => { sessionStorage.setItem('clicked-at', location.pathname); document.querySelector("a.id[href='/task/T-8']").click(); }, 0); } }); 1""")
    subprocess.run(["sqlite3", os.path.join(env["KFK_HOME"], "kfk.db"), "update tasks set title='Release to production, soon' where label='G-2'"], check=True)
    wait("the tree was replaced, and a ticket in it clicked at once", "sessionStorage.getItem('clicked-at')", 14)
    wait("the drawer shows T-8", "document.querySelector('#drawer .item')?.dataset.label === 'T-8'")
    check("goals: a click in the moment after the tree was replaced opens the drawer and does not leave the page", js("location.pathname") == "/goals")
    still(True)   # the drawer does not refresh between turning actions off and the press: its button must be there to press
    subprocess.run([kfk, "config", "web_actions", "off"], env=env, stdout=subprocess.DEVNULL)
    click("#drawer button[hx-post='/item/T-8/pause']")
    wait("the refusal is shown in the drawer", "document.getElementById('drawer').innerText.includes('turned off')")
    check("refusal: said in the drawer in a few words, not as a page inside it", js("!document.querySelector('#drawer header.top') && !document.getElementById('drawer').hidden"))
    shot("9-refused")
    # a refusal on a ticket's own page is said there, and the page comes back at its next refresh
    js("document.querySelector('[data-drawer-close]').click(); 1")
    subprocess.run([kfk, "config", "web_actions", "on"], env=env, stdout=subprocess.DEVNULL)
    goto("/task/T-8")
    time.sleep(6)   # one refresh of its own has been and gone
    still(True)   # and none comes between turning actions off and the press
    subprocess.run([kfk, "config", "web_actions", "off"], env=env, stdout=subprocess.DEVNULL)
    click("button[hx-post='/item/T-8/pause?to=page']")
    wait("the refusal is shown on the page", "document.getElementById('live').innerText.includes('turned off')")
    check("ticket page: a refusal is said in place of the live part", js("!document.getElementById('live').innerText.includes('History')"))
    subprocess.run([kfk, "config", "web_actions", "on"], env=env, stdout=subprocess.DEVNULL)
    wait("the page comes back after the refusal", "document.getElementById('live').innerText.includes('History') && !document.getElementById('live').innerText.includes('turned off')", 25)
    check("ticket page: after a refusal the page comes back at its next refresh", js("!!document.querySelector('button[hx-post=\"/item/T-8/pause?to=page\"]')"))
    errors = [e for e in events if e.get("method") in ("Runtime.exceptionThrown",) or (e.get("method") == "Log.entryAdded" and e["params"]["entry"]["level"] == "error" and not e["params"]["entry"].get("url", "").endswith("/favicon.ico") and "/item/T-8/pause" not in e["params"]["entry"].get("url", ""))]
    check("no script error and no failed request in the console", not errors)
    for e in errors[:5]:
        print("   ", json.dumps(e.get("params"))[:300])
finally:
    pass   # the browser and its profile are removed when this ends, however it ends (cdp.py)

bad = [n for n, c in ok if not c]
print(f"\n{len(ok) - len(bad)} of {len(ok)} checks passed")
sys.exit(1 if bad else 0)
