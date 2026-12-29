#!/usr/bin/env python3
"""kfk's pages in Chrome, used as a person uses them, on a small data home with tickets at every level and in every
lane (seed-demo.sh): the goals tree, the drawer, pause and resume, the board, the grid, the side bar collapsed and
wide again, a ticket's own page, what the pages do when actions are turned off, and the fields of the Settings page.
pages.py <base url> <out dir>     (needs KFK_BIN and KFK_HOME)"""
import json, os, subprocess, sys, time
sys.argv = sys.argv[:3]
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "cdp.py")).read())

env = dict(os.environ)
kfk = os.environ["KFK_BIN"]

def silent(on):
    """no request of the page gets an answer, as when the web view was stopped"""
    call("Network.emulateNetworkConditions", offline=on, latency=0, downloadThroughput=-1, uploadThroughput=-1)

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
    check("navigation: a page for each view", nav == ["Overview", "Goals", "Board", "Grid", "Agents", "Nodes", "Terminals", "Accounts", "Analytics", "History", "Settings"])

    # ---- the side bar, as narrow as its icons
    def rail():
        """how wide the side bar is, where the page beside it begins, and the words that stand out of it"""
        return js("""(() => { const bar = document.querySelector('header.top').getBoundingClientRect();
            const words = [...document.querySelectorAll('header.top :is(a, button, summary) > span')].filter(e => { const r = e.getBoundingClientRect(); return r.right > bar.right + 8 && r.height > 20 && getComputedStyle(e).clipPath === 'none' && document.elementFromPoint(r.right - 6, r.top + r.height / 2) === e; });
            return {wide: Math.round(bar.width), page: Math.round(document.getElementById('main').getBoundingClientRect().left), words: words.map(e => e.textContent)}; })()""")
    def hover(selector):
        x, y = js(f"(() => {{ const r = document.querySelector({json.dumps(selector)}).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }})()")
        call("Input.dispatchMouseEvent", type="mouseMoved", x=x, y=y)
    def key(name, vk):
        # (without a native key code: with one, headless Chrome on macOS hides its window at Escape, and draws no more)
        for kind in ("keyDown", "keyUp"):
            call("Input.dispatchKeyEvent", type=kind, key=name, code=name, windowsVirtualKeyCode=vk)
    goto("/terminals")
    was, room = rail(), js("document.querySelector('.terms-grid').clientWidth")
    click(".rail-toggle")
    now = rail()
    check(f"side bar: its button makes it as narrow as its icons, and the page takes the room ({was}, then {now})", was["wide"] == 196 and now["wide"] == 68 and was["page"] - now["page"] == 128 and js("document.querySelector('.terms-grid').clientWidth") == room + 128)
    cookie = [c for c in call("Network.getCookies")["cookies"] if c["name"] == "kfk_rail"]
    check("side bar: the browser keeps that for every page and for months", len(cookie) == 1 and cookie[0]["value"] == "narrow" and cookie[0]["path"] == "/" and cookie[0]["expires"] > time.time() + 180 * 86400)
    check("side bar: the button then says that it makes it wide again, beside it while the pointer is there", now["words"] == ["Expand side bar"])
    goto("/history")
    check("side bar: the next page has it narrow before any script runs", js("fetch('/history').then(r => r.text()).then(t => t.includes('class=\"rail-narrow\"'))") and rail()["wide"] == 68)
    hover("header nav a[href='/goals']")
    check("side bar: the word of an icon stands beside it while the pointer is on it, and no other does", rail()["words"] == ["Goals"])
    key("Escape", 27)
    call("Input.dispatchMouseEvent", type="mouseMoved", x=34, y=js("document.querySelector(\"header nav a[href='/goals']\").getBoundingClientRect().top + 5"))
    check("side bar: Escape takes the word away, also while the pointer moves on the same icon", rail()["words"] == [])
    hover("header nav a[href='/board']")
    check("side bar: and the next icon shows its own again", rail()["words"] == ["Board"])
    hover("main h1")
    js("document.activeElement.blur(); 1")
    key("Tab", 9); key("Tab", 9); key("Tab", 9)
    check("side bar: the keyboard shows the word too", js("document.activeElement.getAttribute('href')") == "/" and rail()["words"] == ["Overview"])
    click(".languages summary")
    menu = js("(() => { const u = document.querySelector('.languages ul').getBoundingClientRect(), links = [...document.querySelectorAll('.languages li a')]; return {whole: u.left >= 68 && u.top >= 0 && u.bottom <= innerHeight, seen: links.every(a => { const r = a.getBoundingClientRect(); return document.elementFromPoint(r.left + 4, r.top + r.height / 2) === a && document.elementFromPoint(r.right - 4, r.top + r.height / 2) === a; })}; })()")
    check(f"side bar: the language menu opens beside it, whole {menu}", menu == {"whole": True, "seen": True} and rail()["words"] == [])
    key("Escape", 27)
    shot("8b-narrow-side-bar")
    # what is made narrow is the side bar and nothing else that is built like it (the tree of the goals was, once)
    goto("/goals")
    titles = js("[...document.querySelectorAll('#live summary .t-title')].map(e => { const r = e.getBoundingClientRect(); return r.width > 40 && document.elementFromPoint(r.left + 5, r.top + 8) === e; })")
    check(f"side bar: the goals, and what is open under them, keep their titles beside it ({titles})", len(titles) >= 2 and all(titles))
    # on a large screen, where a page has reached its greatest width, it takes the room too
    call("Emulation.setDeviceMetricsOverride", width=1920, height=1000, deviceScaleFactor=1, mobile=False)
    large = []
    for state in ("narrow", "wide"):
        js(f"document.documentElement.classList.toggle('rail-narrow', {json.dumps(state == 'narrow')}); 1")
        large.append(js("document.getElementById('main').getBoundingClientRect().width"))
    js("document.documentElement.classList.add('rail-narrow'); 1")
    check(f"side bar: on a large screen the page takes the room as well ({large})", large == [1728, 1600])
    # a low window, in which the side bar scrolls: the word goes with its icon, whichever way it is scrolled
    call("Emulation.setDeviceMetricsOverride", width=1500, height=420, deviceScaleFactor=1, mobile=False)
    hover("main h1")
    for before, selector, first, then in (("/history", "header nav a[href='/settings']", 9999, -12), ("/", "header nav a[href='/goals']", 0, 12)):
        js(f"document.querySelector('header.top').scrollTop = {first}; document.querySelector(\"header nav a[href='{before}']\").focus({{preventScroll: true}}); 1")
        key("Tab", 9)
        # (by the keyboard: a pointer comes to another part of the icon as it scrolls, and the word is measured for that)
        at = js(f"(() => {{ const bar = document.querySelector('header.top'); bar.scrollTop += {then}; return bar.scrollTop; }})()")
        wait(f"the word stands beside its icon ({selector}, scrolled to {at})", f"(() => {{ const a = document.querySelector({json.dumps(selector)}), b = a.getBoundingClientRect(), w = a.querySelector('span').getBoundingClientRect(); return {at} > 0 && w.width > 30 && Math.abs(b.top + b.height / 2 - w.top - w.height / 2) < 2; }})()", 4)
    check("side bar: scrolled in a low window, the word goes with its icon", True)
    call("Emulation.clearDeviceMetricsOverride")
    # a page the browser kept: it was left narrow, the bar was made wide on another page, and the reader goes back
    js("document.cookie = 'kfk_rail=wide; Path=/'; window.dispatchEvent(new PageTransitionEvent('pageshow', {persisted: true})); 1")
    check("side bar: a page that is shown again after Back has it as it is now", rail()["wide"] == 196)
    click(".rail-toggle"); click(".rail-toggle")
    check("side bar: pressed again it is as wide as its words, which stand in it, and so is the next page", rail()["wide"] == 196 and js("document.querySelector('.rail-toggle').innerText") == "Collapse side bar" and js("fetch('/').then(r => r.text()).then(t => !t.includes('rail-narrow'))"))
    # in a window without a side bar the cookie changes nothing, and there is no button for it
    click(".rail-toggle")
    call("Emulation.setDeviceMetricsOverride", width=1200, height=900, deviceScaleFactor=1, mobile=False)
    check("side bar: a window with the navigation on top shows its words, and no button", js("!document.querySelector('.rail-toggle').checkVisibility() && [...document.querySelectorAll('header nav a > span')].every(e => e.getBoundingClientRect().width > 20) && document.querySelector('header.top').getBoundingClientRect().width === document.documentElement.clientWidth"))
    call("Emulation.clearDeviceMetricsOverride")
    click(".rail-toggle")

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
    # the web view gives no answer (here: the browser has no network): the press says so among the buttons, and the rest
    # of the drawer stays
    silent(True)
    click("#drawer button[hx-post='/item/T-8/pause']")
    wait("the drawer says that the web view is not answering", "document.querySelector('#drawer .acts .notice.bad')?.textContent === 'The web view is not answering.'")
    check("drawer: a press that gets no answer says so among the buttons, as an alert, and the ticket stays", js("document.querySelector('#drawer .acts .notice.bad').getAttribute('role')") == "alert" and js("document.querySelectorAll('#drawer .acts .notice').length") == 1 and js("!!document.querySelector('#drawer .item[data-label=T-8] button[hx-post]')"))
    silent(False)
    still(True)   # (a click lets the page go again)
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
    # no answer on a ticket's own page: said there too, and gone at a later refresh, though that brings nothing new
    still(True)   # (a refresh that got no answer either would be one more failed request in the console)
    silent(True)
    click("button[hx-post='/item/T-8/pause?to=page']")
    wait("the page says that the web view is not answering", "document.querySelector('#live .acts .notice.bad')?.textContent === 'The web view is not answering.'")
    silent(False)
    wait("the word on the missing answer goes with a later refresh", "document.getElementById('live').innerText.includes('History') && !document.querySelector('#live .acts .notice')", 25)
    check("ticket page: a press that gets no answer says so, and the word goes once the web view answers again", js("!!document.querySelector('button[hx-post=\"/item/T-8/pause?to=page\"]')"))
    # ---- the Settings page: a number is set from it, and given its default again, once its switch is on
    conf = lambda key: subprocess.run([kfk, "config", key], env=env, capture_output=True, text=True).stdout.strip()
    switch = lambda to: subprocess.run([kfk, "config", "web_settings", to], env=env, stdout=subprocess.DEVNULL)
    enter = lambda: [call("Input.dispatchKeyEvent", type=kind, key="Enter", code="Enter", windowsVirtualKeyCode=13, **more) for kind, more in (("keyDown", {"text": "\r"}), ("keyUp", {}))]
    def typed(key, text):
        js(f"(() => {{ const f = document.getElementById('v-{key}'); f.focus(); f.select(); return 1; }})()")
        call("Input.insertText", text=text)
    switch("off")
    goto("/settings")
    check("settings: with its switch off the page has no field, and names the command that brings them", js("document.querySelectorAll('#settings input, #settings button').length") == 0 and js("document.getElementById('settings').innerText.includes('kfk config web_settings on')"))
    switch("on")
    goto("/settings")
    check("settings: with the switch on each number has a field and Set, and Default where the file names the setting", js("document.querySelectorAll('#settings input').length") == 27 and js("document.querySelectorAll('#settings button[id^=set-]').length") == 27 and js("[...document.querySelectorAll('#settings button[id^=unset-]')].map(b => b.id)") == ["unset-timeout_s"])
    # the page does not refresh itself, with its fields as without: no button that holds updates, and no notice in
    # a tab that holds them (a field's trigger names its setting, and two settings have "every" in their names)
    js("sessionStorage.setItem('kfk-pause-updates', '1'); 1")
    goto("/settings")
    held = js("({toggle: document.querySelector('header .refresh-toggle').hidden, note: document.querySelector('.paused-note').hidden, fields: document.querySelectorAll('#settings input').length})")
    js("sessionStorage.removeItem('kfk-pause-updates'); 1")
    goto("/settings")
    check(f"settings: the page with its fields offers no pause of updates and shows no notice of one ({held})", held == {"toggle": True, "note": True, "fields": 27})
    # What presses Set, counted where a press is about to be sent and stopped there. In the field: Enter alone, not
    # another key, not a key that is held down, and not the Enter that ends a composition (as Chrome and Firefox
    # mark it, and as Safari sends it: after the composition, with the key code 229). On a button: a click, and not
    # the second click of a double click. The count of a click is the system's, so a click that counts as a
    # second one still presses Set where another number was typed into the field since it was drawn.
    js("window.__sent = 0; window.__count = e => { window.__sent++; e.preventDefault(); }; document.body.addEventListener('htmx:beforeRequest', window.__count); 1")
    def key(init, code=0):
        return js(f"(() => {{ const e = new KeyboardEvent('keydown', Object.assign({{bubbles: true, cancelable: true}}, {json.dumps(init)})); if ({code}) Object.defineProperty(e, 'keyCode', {{get: () => {code}}}); document.getElementById('v-max_attempts').dispatchEvent(e); return window.__sent; }})()")
    def clicks(selector, count):
        box = js(f"(() => {{ const e = document.querySelector({json.dumps(selector)}); e.scrollIntoView({{block: 'center'}}); const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }})()")
        for kind in ("mousePressed", "mouseReleased"):
            call("Input.dispatchMouseEvent", type=kind, x=box[0], y=box[1], button="left", clickCount=count)
        return js("window.__sent")
    keys = [key({"key": "5"}), key({"key": "Enter", "repeat": True}), key({"key": "Enter", "isComposing": True}), key({"key": "Enter"}, 229), key({"key": "Enter"}, 13)]
    check(f"settings: in the field only a plain Enter presses Set: no other key, no key held down, no Enter that ends a composition ({keys})", keys == [0, 0, 0, 0, 1])
    # (A click made with the keyboard, or by a screen reader, counts none. The script makes it here, on Set with
    # the field as it was drawn and on Default, so that it presses by its count alone.)
    presses = [clicks("#set-max_attempts", 2), clicks("#set-max_attempts", 1), js("document.getElementById('set-max_attempts').click(); window.__sent")]
    typed("max_attempts", "9")
    presses += [clicks("#set-max_attempts", 2), clicks("#unset-timeout_s", 2), clicks("#unset-timeout_s", 1), js("document.getElementById('unset-timeout_s').click(); window.__sent")]
    check(f"settings: the second click of a double click presses nothing, on Set and on Default; one click does, and so does a click made with the keyboard (on Set with the field as it was drawn, and on Default); a click that counts as a second one does once another number was typed ({presses})", presses == [1, 2, 3, 4, 4, 5, 6])
    js("document.body.removeEventListener('htmx:beforeRequest', window.__count); 1")
    typed("max_attempts", "4")
    click("#set-max_attempts")
    wait("the row says what was set", "document.querySelector('#s-max_attempts .notice')?.textContent === 'max_attempts is now 4 (it was 3).'")
    check("settings: Set writes the number in the field, and the row shows it", conf("max_attempts") == "4" and js("document.getElementById('v-max_attempts').value") == "4" and js("document.querySelector('#s-max_attempts .num').textContent") == "4")
    check("settings: what was done is said in a place that stays, the keyboard is still on Set, and Default is offered", js("document.getElementById('live-status').textContent") == "max_attempts is now 4 (it was 3)." and js("document.activeElement.id") == "set-max_attempts" and js("!!document.getElementById('unset-max_attempts')"))
    # two presses that are answered alike are each said: the place that stays is emptied as a press is sent, so
    # that the answer is a change of it also where the words are those that stood there (what the place held,
    # each time it changed)
    js("window.__said = []; new MutationObserver(() => window.__said.push(document.getElementById('live-status').textContent)).observe(document.getElementById('live-status'), {childList: true, characterData: true, subtree: true}); 1")
    same = "max_attempts is 4 already: nothing was changed."
    for nth in (1, 2):
        click("#set-max_attempts")
        wait(f"the answer to press {nth} of two that are alike is said", f"window.__said.filter(t => t === {json.dumps(same)}).length === {nth}")
    said = js("window.__said")
    check(f"settings: a press that is answered as the one before it is said again: the place is emptied as each is sent ({said})", said == ["", same, "", same] and js("document.querySelector('#s-max_attempts .notice').textContent") == same and conf("max_attempts") == "4")
    # One press at a time: while the answer to a press is on its way its button is dimmed, and a press in another
    # row is not sent. The two are made in one go, and a number is typed into the other row first, so that its
    # press would change something.
    agents = conf("max_agents")
    typed("max_agents", "7")
    two = js("(() => { window.__sent = 0; window.__count = () => { window.__sent++; }; document.body.addEventListener('htmx:beforeRequest', window.__count); const a = document.getElementById('set-max_attempts'), b = document.getElementById('set-max_agents'); a.click(); const dim = a.classList.contains('htmx-request') && getComputedStyle(a).opacity === '0.55'; b.click(); return {dim: dim, sent: window.__sent}; })()")
    wait("the one press of two made in one go is answered", f"window.__said.filter(t => t === {json.dumps(same)}).length === 3")
    after = js("({dimmed: document.querySelectorAll('#settings .htmx-request').length, other: !!document.querySelector('#s-max_agents .notice')})")
    js("document.body.removeEventListener('htmx:beforeRequest', window.__count); 1")
    check(f"settings: one press at a time: the pressed button is dimmed while its answer is on its way, and a press in another row is not sent ({two}, then {after})", two == {"dim": True, "sent": 1} and after == {"dimmed": 0, "other": False} and conf("max_agents") == agents)
    # Enter in the field presses Set. A number that the page does not set is said in the row, as an alert; every
    # field then holds what is in force (also one that was typed into and not set), and the keyboard stays put
    typed("max_agents", "7")
    typed("max_attempts", "99")
    enter()
    wait("the row says why the number was not taken", "document.querySelector('#s-max_attempts .notice.bad')?.textContent === '99 is not taken: this page sets max_attempts from 2 to 10.'")
    check("settings: Enter in the field presses Set, and a number outside the limits is said as an alert in its row, and there alone", js("document.querySelector('#s-max_attempts .notice.bad').getAttribute('role')") == "alert" and js("document.getElementById('live-status').textContent") == "" and conf("max_attempts") == "4")
    check("settings: after the answer every field holds what is in force, and the keyboard is where it was", js("document.getElementById('v-max_attempts').value") == "4" and js("document.getElementById('v-max_agents').value") == conf("max_agents") and js("document.activeElement.id") == "v-max_attempts")
    click("#unset-max_attempts")
    wait("the row says that the default is back", "document.querySelector('#s-max_attempts .notice')?.textContent === 'max_attempts is at its default again, 3 (the file said 4).'")
    check("settings: Default takes the setting out of the file; its button is gone, and the keyboard is in the row's field", conf("max_attempts") == "3" and js("!document.getElementById('unset-max_attempts')") and js("document.activeElement.id") == "v-max_attempts")
    shot("10-settings")
    goto("/history")
    check("settings: each change is listed under History", js("['max_attempts 4, set in the web view (it was 3)', 'max_attempts at its default again (3), in the web view (the file said 4)'].every(t => document.querySelector('main').innerText.includes(t))"))
    # The switch is turned off under a page that still shows its fields, and Set is pressed with the keyboard: the
    # press is refused, which is said in the place of the tables, and the way back has the keyboard, since the
    # field that had it is gone. Enter on it shows the page again.
    goto("/settings")
    switch("off")
    typed("max_attempts", "5")
    enter()
    wait("the refusal takes the place of the tables", "document.getElementById('settings').innerText.includes('turned off') && document.querySelectorAll('#settings table').length === 0")
    check("settings: a press that is refused says why in the place of the tables, as an alert and there alone, and the way back takes the keyboard", js("document.querySelector('#settings .notice.bad').getAttribute('role')") == "alert" and js("document.getElementById('live-status').textContent") == "" and js("document.activeElement.matches('#settings a[href=\"/settings\"]')") and conf("max_attempts") == "3")
    enter()
    wait("the way back shows the page again, now without fields", "document.readyState === 'complete' && document.querySelectorAll('#settings table').length === 7 && document.querySelectorAll('#settings input').length === 0")
    check("settings: Enter on the way back shows the page again, which now says which command brings the fields", js("document.getElementById('settings').innerText.includes('kfk config web_settings on')"))
    # The web view is stopped under the page: a press that gets no answer says so in its row, in the place of what
    # the row said before (the last check that asks the web view for anything). The stop does not wait for the
    # web view to be gone, so the press is made once it no longer answers.
    switch("on")
    goto("/settings")
    click("#set-max_attempts")
    wait("the row says that nothing was changed", "document.querySelector('#s-max_attempts .notice')?.textContent === 'max_attempts is 3 already: nothing was changed.'")
    subprocess.run([kfk, "web", "stop"], env=env, stdout=subprocess.DEVNULL)
    for _ in range(100):
        try:
            urllib.request.urlopen(BASE + "/healthz", timeout=1).read()
        except OSError:
            break
        time.sleep(0.05)
    click("#set-max_attempts")
    wait("the row says that the web view is not answering", "document.querySelector('#s-max_attempts .notice.bad')?.textContent === 'The web view is not answering.'")
    check("settings: a press that gets no answer says so in its row, as an alert and in the place of what the row said, and the tables stay", js("document.querySelector('#s-max_attempts .notice.bad').getAttribute('role')") == "alert" and js("document.querySelectorAll('#s-max_attempts .notice').length") == 1 and js("document.querySelectorAll('#settings table').length") == 7)
    errors = [e for e in events if e.get("method") in ("Runtime.exceptionThrown",) or (e.get("method") == "Log.entryAdded" and e["params"]["entry"]["level"] == "error" and not e["params"]["entry"].get("url", "").endswith("/favicon.ico") and not any(known in e["params"]["entry"].get("url", "") for known in ("/item/T-8/pause", "/setting/max_attempts/")))]
    check("no script error and no failed request in the console", not errors)
    for e in errors[:5]:
        print("   ", json.dumps(e.get("params"))[:300])
finally:
    pass   # the browser and its profile are removed when this ends, however it ends (cdp.py)

bad = [n for n, c in ok if not c]
print(f"\n{len(ok) - len(bad)} of {len(ok)} checks passed")
sys.exit(1 if bad else 0)
