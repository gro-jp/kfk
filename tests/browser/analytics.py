#!/usr/bin/env python3
"""The Analytics page in Chrome, on a month of data (seed-scale.py): that a column is as high as its number, what stands
beside the pointer and when it goes, what a refresh leaves as it was, and that the labels of the axes have room at any
width, in any language, with letters of twice the size.   analytics.py <base url> <out dir>     (needs KFK_HOME)"""
import json, os, sys, time
sys.argv = sys.argv[:3]
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "cdp.py")).read())

DB = os.path.join(os.environ["KFK_HOME"], "kfk.db")
def sql(text):
    subprocess.run(["sqlite3", "-cmd", ".timeout 5000", DB, text], check=True)

def window(width, height=1000):
    call("Emulation.setDeviceMetricsOverride", width=width, height=height, deviceScaleFactor=1, mobile=False)
    js("new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done(1))))")   # (the page has heard of it)

def move(plot, column):
    """the pointer over a column of a chart (counted from the first; -1 is the last), a third of the way up"""
    x, y = js(f"""(() => {{ const p = document.getElementById('plot-{plot}'); p.scrollIntoView({{block: 'center'}});
        const r = p.getBoundingClientRect(), n = p.closest('.chart').querySelectorAll('tbody tr').length, i = {column} < 0 ? n + {column} : {column};
        return [r.x + (i + .5) / n * r.width, r.y + r.height * .66]; }})()""")
    call("Input.dispatchMouseEvent", type="mouseMoved", x=x, y=y)

# the box beside the pointer, and the row of the table that it should say: the words of each, and where the box stands
BOX = """(plot => { const p = document.getElementById('plot-' + plot), t = document.querySelector('.ch-tip'); if (!t) return null;
    const c = p.closest('.chart'), row = c.querySelector(`tr[data-at="${[...c.querySelectorAll('tbody tr')][+p.querySelector('.ch-at').style.getPropertyValue('--i')].dataset.at}"]`);
    const heads = [...c.querySelectorAll('thead th')].slice(1), foot = c.querySelector('tfoot tr');
    const says = [row.cells[0].textContent, ...heads.map((h, i) => row.cells[i + 1].textContent + h.textContent), ...(foot ? [foot.cells[1].textContent + foot.cells[0].textContent] : [])];
    const b = t.getBoundingClientRect(), a = p.getBoundingClientRect(), m = p.querySelector('.ch-at').getBoundingClientRect();
    return {here: p.contains(t), box: [...t.children].map(e => e.textContent), row: says, at: +row.dataset.at, inside: b.left >= a.left - 1 && b.right <= a.right + 1,
        clear: b.right <= m.left + 1 || b.left >= m.right - 1 || b.bottom <= a.top}; })"""
def box(plot):
    return js(f"{BOX}({json.dumps(plot)})")
def begins(plot, column):
    """when the column begins that stands at this place in the table, whatever the box says"""
    return js(f"+[...document.querySelectorAll('#values-{plot} tbody tr')].at({column}).dataset.at")

# every two labels of a time axis that can be seen keep a gap; none leaves its chart; those of a value axis stand on
# their lines and are not cut off; the page does not scroll sideways
AXES = """(() => { const out = [];
    if (document.documentElement.scrollWidth > innerWidth) out.push('the page scrolls sideways: ' + document.documentElement.scrollWidth);
    for (const c of document.querySelectorAll('.chart')) { const own = c.getBoundingClientRect(), name = c.getAttribute('aria-labelledby');
        const seen = [...c.querySelectorAll('.ch-x span')].map(e => e.getBoundingClientRect()).filter(r => r.width).sort((a, b) => a.left - b.left);
        if (c.querySelector('.ch-x') && !seen.length) out.push(name + ': no label at all');
        seen.forEach((r, i) => { if (r.left < own.left || r.right > own.right) out.push(name + ': a time leaves the chart'); if (i && r.left - seen[i - 1].right < 4) out.push(name + ': two times touch'); });
        const lines = [...c.querySelectorAll('.ch-rules i')].map(e => e.getBoundingClientRect().top);
        [...c.querySelectorAll('.ch-y span')].forEach((e, i) => { const range = document.createRange(); range.selectNodeContents(e); const r = range.getBoundingClientRect();
            if (r.left < own.left || Math.abs(r.top + r.height / 2 - lines[i]) > 3) out.push(name + ': the value ' + e.textContent + ' is off its line: ' + (r.top + r.height / 2 - lines[i])); });
        for (const e of c.querySelectorAll('.ch-legend li, .ch-limit span')) { const r = e.getBoundingClientRect(); if (r.left < own.left || r.right > own.right) out.push(name + ': ' + e.textContent + ' leaves the chart'); }
    }
    return out; })()"""

try:
    for domain in ("Page", "Runtime", "Log", "Network"):
        call(domain + ".enable")
    call("Network.setExtraHTTPHeaders", headers={"Accept-Language": "en"})
    call("Emulation.setEmulatedMedia", features=[{"name": "prefers-reduced-motion", "value": "reduce"}])
    for days in (90, 30):
        t = time.time()
        goto(f"/analytics?days={days}")
        first = js("Math.round(performance.getEntriesByType('navigation')[0].responseStart)")
        ms = round((time.time() - t) * 1000)
        print(f"  {days} days: first byte {first} ms, loaded after {ms} ms")
        if TIMED:
            check(f"{days} days are shown within a second", ms < 1000)

    # what is drawn is what the table says
    drawn = js("""(() => { const out = {}; for (const key of ['tasks', 'tokens', 'runs']) { const c = document.getElementById('plot-' + key).closest('.chart'), top = c.querySelector('.ch-rules i:last-child').getBoundingClientRect().top, foot = c.querySelector('.ch-rules i').getBoundingClientRect().bottom;
        const number = e => +e.textContent.replace(/[^0-9]/g, ''), rows = [...c.querySelectorAll('tbody tr')], cols = [...c.querySelectorAll('.ch-cols > div')];
        const high = cols.map(d => { const parts = [...d.children]; return parts.length ? foot - Math.min(...parts.map(p => p.getBoundingClientRect().top)) : 0; });
        const written = [...c.querySelectorAll('.ch-y span')].at(-1).textContent, most = parseFloat(written.replace(',', '')) * ({k: 1e3, M: 1e6}[written.at(-1)] || 1);
        out[key] = {columns: cols.length, rows: rows.length, top: written, // (a part that is not nought is drawn 3 px high at least, the one at the foot 1 px)
            off: Math.max(...rows.map((r, i) => Math.abs(high[i] - [...r.cells].slice(1, -1).map(number).filter(n => n).reduce((a, n, k) => a + Math.max(k ? 3 : 1, n / most * (foot - top)), 0)))),
            sums: rows.every(r => [...r.cells].slice(1, -1).reduce((a, e) => a + number(e), 0) === number(r.cells[r.cells.length - 1])),
            legend: [...c.querySelectorAll('.ch-legend b')].every((b, i) => /[kM]/.test(b.textContent) || number(b) === rows.reduce((a, r) => a + number(r.cells[i + 1]), 0))}; }
        return out; })()""")
    check(f"a column stands for each row of the table, as high as its number on the scale beside it, and the parts add up to it {drawn}", all(d["columns"] == d["rows"] == 30 and d["off"] < 2 and d["sums"] and d["legend"] for d in drawn.values()))
    check("the headline is what the columns come to", js("(() => { const number = e => +e.textContent.replace(/[^0-9]/g, ''); return number(document.querySelector('[data-watch=\"tasks passed\"] .stat-v')) === [...document.querySelectorAll('#values-tasks tbody tr')].reduce((a, r) => a + number(r.cells[3]), 0); })()"))

    # ---- the box beside the pointer
    check("nothing stands on the charts before the pointer comes", box("tokens") is None)
    move("tokens", 3)
    at = box("tokens")
    check(f"beside the pointer stands the row of the table for the column under it {at}", at and at["here"] and at["box"] == at["row"] and len(at["box"]) == 5 and at["at"] == begins("tokens", 3))
    move("busy", -1)
    last = box("busy")
    check(f"on another chart too, with its limit, and with the last column said to be unfinished {last}", last["here"] and last["box"] == last["row"] and last["at"] == begins("busy", -1) and last["box"][0].endswith(", so far") and last["box"][-1].endswith("Limit now"))
    check("there is one box, and it hides neither its column nor leaves its plot", js("document.querySelectorAll('.ch-tip').length") == 1 and at["inside"] and at["clear"] and last["inside"] and last["clear"])
    check("the mark of the last column lies on its tint, not under it, and both under the lines", js("(() => { const p = document.getElementById('plot-busy'); return [...p.children].slice(0, 3).map(e => e.className).join(' '); })()") == "ch-open ch-at ch-rules")
    for kind in ("keyDown", "keyUp"):   # (without a native key code: see pages.py)
        call("Input.dispatchKeyEvent", type=kind, key="Escape", code="Escape", windowsVirtualKeyCode=27)
    check("Escape takes it away", box("busy") is None)
    move("price", 5)
    there = box("price")
    call("Input.dispatchMouseEvent", type="mouseMoved", x=5, y=5)
    check("it goes when the pointer leaves", there["box"] == there["row"] and there["at"] == begins("price", 5) and box("price") is None)
    move("tasks", 10)
    shown = box("tasks") is not None
    js("scrollBy(0, document.getElementById('plot-runs').getBoundingClientRect().top - document.getElementById('plot-tasks').getBoundingClientRect().top); 1")
    wait("the box of a chart that was scrolled away from under the pointer is gone", "!document.querySelector('.ch-tip')")
    check("and when the page is scrolled away under a pointer that rests", shown)
    call("Input.dispatchMouseEvent", type="mouseMoved", x=5, y=5)
    finger = lambda what, on: js(f"(() => {{ const e = document.querySelector({json.dumps(on)}), r = e.getBoundingClientRect(); e.dispatchEvent(new PointerEvent({json.dumps(what)}, {{pointerType: 'touch', bubbles: {json.dumps(what != 'pointerleave')}, clientX: r.x + r.width / 2, clientY: r.y + r.height / 2}})); return 1; }})()")
    finger("pointerdown", "#plot-runs"); finger("pointerleave", "#live")
    stays = box("runs")
    finger("pointerdown", "h1")
    check("a finger brings it, it stays when the finger is lifted, and goes with a touch elsewhere", stays is not None and stays["here"] and box("runs") is None)
    finger("pointerdown", "#plot-runs"); shown = box("runs") is not None; finger("pointercancel", "#plot-runs")
    check("a finger that turns out to scroll the page leaves none", shown and box("runs") is None)
    finger("pointerdown", "#plot-runs"); shown = box("runs") is not None
    window(1100)
    check("a phone that is turned loses it: it was placed in the width that its plot had", shown and box("runs") is None)
    window(340)
    for column in (0, 14, -1):
        move("tokens", column)
        narrow = box("tokens")
        check(f"in a narrow window it hides no column that it speaks of (column {column}) {narrow['inside']} {narrow['clear']}", narrow["inside"] and narrow["clear"])
    window(1500)

    # ---- a refresh
    goto("/analytics?days=30")
    click("#sum-runs")
    js("document.getElementById('sum-runs').focus({preventScroll: true}); 1")
    move("runs", -1)
    before = box("runs")
    sql("insert into runs(task,attempt,slot,model,effort,status,started,ended,check_rc,in_tok,note) values((select min(id) from tasks where kind='task'),1,1,'a-new-model','medium','fail',strftime('%s','now')-60,strftime('%s','now')-1,1,1000,'');")
    refresh = "htmx.ajax('GET', '/part/analytics?days=30', {target: '#live', swap: 'innerHTML'}).then(() => 1)"
    js("window.__was = document.getElementById('plot-runs'); 1")
    top = js("scrollY")
    js(refresh)
    wait("the charts are new", "document.getElementById('plot-runs') !== window.__was")
    time.sleep(0.3)   # (the pointer is told what is under it now)
    after = box("runs")
    check(f"a refresh does not move the page, with the keyboard on an open table ({top} -> {js('scrollY')})", js("scrollY") == top)
    check(f"after a refresh the box stands on the same column, with what is true now ({before['box'][2]} -> {after and after['box'][2]})", after and after["at"] == before["at"] and after["box"] == after["row"] and int(after["box"][2].removesuffix("Fail")) == int(before["box"][2].removesuffix("Fail")) + 1)
    check("a table that was open is open, the keyboard is where it was, and the new model is in the list", js("document.getElementById('values-runs').open && document.activeElement.id === 'sum-runs' && document.querySelector('.rank').textContent.includes('a-new-model')"))
    # an open table keeps its place: a narrow window, where it is wider than its box
    call("Input.dispatchMouseEvent", type="mouseMoved", x=5, y=5)
    window(400)
    js("document.getElementById('rows-runs').scrollLeft = 60; window.__was = document.getElementById('plot-runs'); 1")
    sql("update runs set in_tok=1500 where model='a-new-model'")
    js(refresh)
    wait("the charts are new in the narrow window", "document.getElementById('plot-runs') !== window.__was")
    check("a table that was scrolled sideways stays where it was read", js("document.getElementById('rows-runs').scrollLeft") == 60)
    check("no date in it is broken over two lines", js("Math.max(...[...document.querySelectorAll('#values-runs tbody th')].map(e => { const r = document.createRange(); r.selectNodeContents(e); return r.getClientRects().length; }))") == 1)
    window(1500)
    # a column that has left the period takes the box with it
    js("[...document.querySelectorAll('#values-runs tbody tr')].at(-1).dataset.at = '1'; 1")
    move("runs", 4); move("runs", -1)
    sql("update runs set in_tok=2000 where model='a-new-model'")
    js("window.__was = document.getElementById('plot-runs'); 1")
    js(refresh)
    wait("the charts are new again", "document.getElementById('plot-runs') !== window.__was")
    check("a column that is no longer there takes the box with it", box("runs") is None)
    asks = js("document.getElementById('live').getAttribute('hx-trigger')")
    check(f"the page asks again by itself once a minute, unless the reader is busy ({asks})", asks.startswith("every 60s [window.kfkQuiet"))

    # ---- the way through the periods
    click("#days-90")
    wait("the page of 90 days", "location.search === '?days=90' && document.readyState === 'complete' && document.querySelector('.charts')")
    check("a period is a link: weeks for 90 days, and its own part to ask for again", js("document.querySelector('.seg [aria-current]').id") == "days-90" and js("document.querySelector('#values-tokens tbody th').textContent").startswith("Week from ") and js("document.getElementById('live').getAttribute('hx-get')") == "/part/analytics?days=90")

    # ---- the axes at any width, in any language, in letters of twice the size
    found, looks = [], 0
    for language in ("en", "ja", "tr"):
        for days in (1, 7, 30, 90):
            window(1500)
            goto(f"/analytics?days={days}&lang={language}")
            for size in ("100%", "200%"):
                js(f"document.documentElement.style.fontSize = {json.dumps(size)}; 1")
                for width in (320, 480, 700, 1100, 1500, 2000):
                    if size == "200%" and width < 640:
                        continue   # (a window of 320 at 200% is one of 160: less than any guideline asks for)
                    window(width)
                    looks += 1
                    found += [f"{language}, {days} days, {width} px, {size}: {f}" for f in js(AXES)]
    for f in found[:12]:
        print("   ", f)
    check(f"at every width, language and size of letters the labels have room and stand where they belong ({looks} looks, {len(found)} found)", not found)
    window(1500)
    goto("/analytics?days=30&lang=en")
    shot("analytics")
    errors = [e for e in events if e.get("method") == "Runtime.exceptionThrown" or (e.get("method") == "Log.entryAdded" and e["params"]["entry"]["level"] == "error")]
    check(f"no script error {[str(e)[:200] for e in errors[:3]]}", not errors)
finally:
    print(f"{sum(1 for _, c in ok if c)} of {len(ok)} checks passed")
sys.exit(0 if ok and all(c for _, c in ok) else 1)
