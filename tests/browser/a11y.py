#!/usr/bin/env python3
"""An automated accessibility pass over kfk's pages in headless Chrome: the accessibility tree (names of everything
that can be operated), headings, landmarks, tables, duplicate ids, text contrast in light and dark, and the keyboard
(order, visible focus, the drawer).   a11y.py <base url> <out dir> [<ticket label>]"""
import json, os, sys, time
TICKET = sys.argv[3] if len(sys.argv) > 3 else "T-5"
sys.argv = sys.argv[:3]
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "cdp.py")).read())

found = []
def flag(page, what):
    found.append((page, what))
    print(f"  FLAG {what}")

OPERABLE = {"button", "link", "textbox", "searchbox", "combobox", "checkbox", "radio", "menuitem", "tab", "switch", "slider", "spinbutton", "listbox", "meter", "progressbar"}

def ax(page):
    nodes = call("Accessibility.getFullAXTree")["nodes"]
    val = lambda n, k: (n.get(k) or {}).get("value", "")
    bad = [(val(n, "role"), n.get("backendDOMNodeId")) for n in nodes if not n.get("ignored") and val(n, "role") in OPERABLE and not str(val(n, "name")).strip()]
    for role, node in bad[:8]:
        html = ""
        try:
            html = call("DOM.getOuterHTML", backendNodeId=node)["outerHTML"][:140]
        except SystemExit:
            pass
        flag(page, f"a {role} with no name: {html}")
    if len(bad) > 8:
        flag(page, f"... and {len(bad) - 8} more without a name")
    roles = {}
    for n in nodes:
        if not n.get("ignored"):
            roles[val(n, "role")] = roles.get(val(n, "role"), 0) + 1
    return roles

STRUCTURE = r"""(() => {
  const out = [];
  const vis = e => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none' && !e.closest('[hidden]'); };
  if (!document.documentElement.lang) out.push('the page says no language');
  if (!document.title.trim()) out.push('the page has no title');
  const hs = [...document.querySelectorAll('h1,h2,h3,h4,h5,h6')].filter(vis).map(h => [+h.tagName[1], h.textContent.trim().slice(0, 40)]);
  if (hs.filter(h => h[0] === 1).length !== 1) out.push('headings: ' + hs.filter(h => h[0] === 1).length + ' h1');
  let prev = 0;
  for (const [l, t] of hs) { if (l > prev + 1) out.push('heading level jumps from h' + prev + ' to h' + l + ': ' + t); prev = l; }
  if (document.querySelectorAll('main').length !== 1) out.push('not exactly one main landmark');
  for (const n of document.querySelectorAll('nav, aside, section[aria-label], section[aria-labelledby]')) {
    if (!n.getAttribute('aria-label') && !(n.getAttribute('aria-labelledby') && document.getElementById(n.getAttribute('aria-labelledby')))) out.push('a ' + n.tagName.toLowerCase() + ' landmark with no name');
  }
  for (const t of [...document.querySelectorAll('table')].filter(vis)) {
    if (!t.querySelector('th')) out.push('a table with no header cells');
    for (const th of t.querySelectorAll('th')) if (!th.getAttribute('scope')) { out.push('a header cell with no scope: ' + th.textContent.trim().slice(0, 30)); break; }
    if (!t.caption && !t.getAttribute('aria-label') && !t.getAttribute('aria-labelledby')) out.push('a table with no name (caption or aria-label): first heading ' + (t.querySelector('th') || {textContent: ''}).textContent.trim().slice(0, 20));
  }
  const ids = {};
  for (const e of document.querySelectorAll('[id]')) ids[e.id] = (ids[e.id] || 0) + 1;
  const dup = Object.keys(ids).filter(i => ids[i] > 1);
  if (dup.length) out.push('ids used more than once: ' + dup.slice(0, 6).join(', ') + (dup.length > 6 ? ' and ' + (dup.length - 6) + ' more' : ''));
  for (const i of document.querySelectorAll('img:not([alt])')) out.push('an image with no alt');
  for (const e of document.querySelectorAll('[aria-labelledby], [aria-controls], [aria-describedby], label[for]')) {
    for (const a of ['aria-labelledby', 'aria-controls', 'aria-describedby', 'for']) { const v = e.getAttribute(a); if (v && v.split(/\s+/).some(i => !document.getElementById(i))) out.push(a + ' points at nothing: ' + v); }
  }
  // a control (not a link in a line of text) is at least 24 by 24
  for (const e of [...document.querySelectorAll('button, summary, input:not([type=hidden]), select, textarea, a.btn')].filter(vis)) {
    const r = e.getBoundingClientRect();
    if (r.height < 24 || r.width < 24) { out.push('a small control (' + Math.round(r.width) + 'x' + Math.round(r.height) + '): ' + (e.textContent.trim() || e.outerHTML).slice(0, 40)); break; }
  }
  return out;
})()"""

CONTRAST = r"""(() => {
  const parse = c => {
    let m = c.match(/^rgba?\(([^)]+)\)$/);
    if (m) { const p = m[1].split(/[,\s\/]+/).filter(Boolean).map(parseFloat); return [p[0], p[1], p[2], p.length > 3 ? p[3] : 1]; }
    m = c.match(/^color\(srgb ([^)]+)\)$/);
    if (m) { const p = m[1].split(/[\s\/]+/).filter(Boolean).map(parseFloat); return [p[0] * 255, p[1] * 255, p[2] * 255, p.length > 3 ? p[3] : 1]; }
    return null;
  };
  const over = (top, under) => { const a = top[3]; return [top[0] * a + under[0] * (1 - a), top[1] * a + under[1] * (1 - a), top[2] * a + under[2] * (1 - a), 1]; };
  const lum = c => { const f = v => { v /= 255; return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); }; return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]); };
  const backdrop = e => {
    const layers = [];
    for (let n = e; n && n.nodeType === 1; n = n.parentElement) { const c = parse(getComputedStyle(n).backgroundColor); if (c && c[3] > 0) { layers.push(c); if (c[3] >= 1) break; } }
    let bg = [255, 255, 255, 1];
    const root = parse(getComputedStyle(document.documentElement).backgroundColor);
    if (root && root[3] > 0) bg = root;
    for (const c of layers.reverse()) bg = over(c, bg);
    return bg;
  };
  const seen = {}, out = [];
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let t = walk.nextNode(); t; t = walk.nextNode()) {
    if (!t.textContent.trim()) continue;
    const e = t.parentElement, s = getComputedStyle(e), r = e.getBoundingClientRect();
    if (!r.width || !r.height || s.visibility === 'hidden' || e.closest('[hidden]') || e.closest('.skip')) continue;
    let fg = parse(s.color);
    if (!fg) { out.push('cannot read the colour ' + s.color); continue; }
    const bg = backdrop(e);
    fg = over([fg[0], fg[1], fg[2], fg[3] * parseFloat(s.opacity || 1)], bg);
    const l1 = lum(fg), l2 = lum(bg), ratio = (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
    const size = parseFloat(s.fontSize), large = size >= 24 || (size >= 18.66 && parseInt(s.fontWeight) >= 700);
    if (ratio < (large ? 3 : 4.5)) {
      const key = (e.className || e.tagName) + '|' + s.color + '|' + bg.map(Math.round).join(',');
      if (!seen[key]) { seen[key] = 1; out.push(ratio.toFixed(2) + ':1 ' + e.tagName.toLowerCase() + (e.className ? '.' + String(e.className).split(' ').join('.') : '') + ' "' + t.textContent.trim().slice(0, 24) + '" ' + s.color + ' on rgb(' + bg.slice(0, 3).map(Math.round).join(',') + ') ' + Math.round(size) + 'px'); }
    }
  }
  return out;
})()"""

# What the Tab key should reach. What is inside a closed <details> has a size when it is asked for one, but is not
# rendered and cannot take the focus: `checkVisibility` says so.
FOCUSABLE = "[...document.querySelectorAll('a[href], button, summary, input:not([type=hidden]), select, textarea, [tabindex]:not([tabindex=\"-1\"])')].filter(e => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && e.checkVisibility() && !e.closest('[hidden]') && !e.disabled; })"

def key(name, code, vk, shift=False):
    extra = {"text": "\r"} if name == "Enter" else {}
    call("Input.dispatchKeyEvent", type="keyDown", key=name, code=code, windowsVirtualKeyCode=vk, nativeVirtualKeyCode=vk, modifiers=8 if shift else 0, **extra)
    call("Input.dispatchKeyEvent", type="keyUp", key=name, code=code, windowsVirtualKeyCode=vk, nativeVirtualKeyCode=vk, modifiers=8 if shift else 0)

def keyboard(page, limit=45):
    """Tab through the page: every stop is visible, shows where the focus is, and comes in the order of the page."""
    still(True)   # the page does not refresh itself under the walk: that is looked at by itself, below
    total = js(FOCUSABLE + ".length")
    js("document.activeElement && document.activeElement.blur(); window.scrollTo(0, 0); 1")
    stops, bare = [], []
    for _ in range(min(total, limit)):
        key("Tab", "Tab", 9)
        at = js("""(() => { const e = document.activeElement; if (!e || e === document.body) return null; const s = getComputedStyle(e), r = e.getBoundingClientRect();
            const all = """ + FOCUSABLE + """;
            return {i: all.indexOf(e), what: (e.textContent.trim() || e.getAttribute('aria-label') || e.name || e.tagName).slice(0, 30), ring: s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0, inview: r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth}; })()""")
        if at is None:
            break
        stops.append(at["i"])
        if not at["ring"]:
            bare.append(at["what"])
        if not at["inview"]:
            flag(page, f"the focus went to something out of view: {at['what']}")
    if bare:
        flag(page, f"{len(bare)} stop(s) show no focus ring, first: {bare[0]}")
    if stops != sorted(stops):
        flag(page, f"the Tab order is not the order of the page: {stops[:20]}")
    if -1 in stops:
        flag(page, "the focus went to something that should not take it")
    if len(set(stops)) < min(total, limit):
        missed = [i for i in range(min(total, limit)) if i not in stops]
        flag(page, f"Tab skipped {len(missed)} of the first {min(total, limit)} things that can be operated, first at index {missed[0]}: " + str(js(FOCUSABLE + f"[{missed[0]}].outerHTML.slice(0, 120)")))
    print(f"  keyboard: {len(stops)} stops of {total} things that can be operated")
    still(False)

def look(path, name, scheme):
    call("Emulation.setEmulatedMedia", features=[{"name": "prefers-color-scheme", "value": scheme}])
    goto(path)
    time.sleep(0.4)
    for c in js(CONTRAST):
        flag(name, f"contrast ({scheme}) {c}")

try:
    for domain in ("Page", "Runtime", "Log", "DOM", "Accessibility"):
        call(domain + ".enable")
    # the contrast check itself is checked first: grey on white must be flagged, black on white must not
    goto("/")
    js("document.body.insertAdjacentHTML('beforeend', " + json.dumps('<p id="probe-bad" style="color:#999;background:#fff">probe grey</p><p id="probe-good" style="color:#000;background:#fff">probe black</p>') + "); 1")
    probe = [c for c in js(CONTRAST) if "probe" in c]
    assert len(probe) == 1 and "probe grey" in probe[0] and probe[0].startswith("2.85"), probe
    print("the contrast check flags grey on white (2.85:1) and passes black on white")
    PAGES = [("/", "overview"), ("/goals?open=G-1", "goals"), ("/board", "board"), ("/board?levels=4", "board, all levels"), ("/grid?n=40", "grid"), ("/grid?q=no-such-word-anywhere", "grid, nothing found"), ("/agents", "agents"), ("/nodes", "nodes"), ("/accounts", "accounts"), ("/history", "history"), (f"/task/{TICKET}", "a ticket's page"), ("/no-such-page", "not found")]
    for path, name in PAGES:
        print(f"== {name} {path}")
        call("Emulation.setEmulatedMedia", features=[{"name": "prefers-color-scheme", "value": "light"}])
        goto(path)
        time.sleep(0.4)
        roles = ax(name)
        for finding in js(STRUCTURE):
            flag(name, finding)
        for c in js(CONTRAST):
            flag(name, f"contrast (light) {c}")
        keyboard(name)
        look(path, name, "dark")
        print("  roles:", {k: v for k, v in sorted(roles.items()) if k in OPERABLE or k in ("heading", "main", "navigation", "complementary", "table", "row", "columnheader", "status", "DisclosureTriangle", "search", "form")})

    # the drawer, by keyboard: open a ticket from the goals tree with Enter, read where the focus is, close with Escape
    print("== the drawer, by keyboard")
    call("Emulation.setEmulatedMedia", features=[{"name": "prefers-color-scheme", "value": "light"}])
    goto("/goals")
    wait("the tree is shown", "getComputedStyle(document.getElementById('live')).visibility === 'visible'")
    time.sleep(0.3)
    js("document.querySelector('#live a.id').focus(); 1")
    opener = js("document.activeElement.id")
    key("Enter", "Enter", 13)
    wait("the drawer opens with Enter", "!document.getElementById('drawer').hidden && document.getElementById('drawer-body').textContent.length > 40")
    time.sleep(0.3)
    where = js("(() => { const e = document.activeElement, d = document.getElementById('drawer'); return {inside: d.contains(e), what: e.tagName + '#' + e.id, role: d.getAttribute('role'), label: d.getAttribute('aria-label'), live: !!d.querySelector('[aria-live], [role=status], [role=alert]') || !!d.closest('[aria-live]'), heading: (d.querySelector('h1,h2,h3') || {tagName: 'none'}).tagName, expanded: document.getElementById(%s) ? document.getElementById(%s).getAttribute('aria-expanded') : null}; })()" % (json.dumps(opener), json.dumps(opener)))
    print("  after Enter:", where)
    if not where["inside"] and not where["live"]:
        flag("drawer", "the drawer opens without the focus moving into it and without a live region: a screen reader says nothing")
    ax("drawer")
    for finding in js(STRUCTURE):
        flag("drawer", finding)
    for c in js(CONTRAST):
        flag("drawer", f"contrast (light) {c}")
    # everything in the drawer can be reached from where the focus is, in order
    reach = js("(() => { const d = document.getElementById('drawer'); return [...d.querySelectorAll('a[href], button, summary')].filter(e => e.getBoundingClientRect().width > 0).length; })()")
    seen_in = 0
    for _ in range(reach + 3):
        key("Tab", "Tab", 9)
        if js("document.getElementById('drawer').contains(document.activeElement)"):
            seen_in += 1
    print(f"  Tab reached {seen_in} of {reach} things inside the drawer")
    if seen_in < reach:
        flag("drawer", f"from the link that opened it, Tab reaches {seen_in} of the {reach} things in the drawer")
    js("document.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true})); 1")
    time.sleep(0.3)
    back = js("({hidden: document.getElementById('drawer').hidden, at: document.activeElement.id})")
    print("  after Escape:", back)
    if not back["hidden"] or back["at"] != opener:
        flag("drawer", f"Escape did not close the drawer and return the focus to {opener}: {back}")
    call("Emulation.setEmulatedMedia", features=[{"name": "prefers-color-scheme", "value": "dark"}])
    js("document.querySelector('#live a.id').click(); 1")
    wait("the drawer opens", "!document.getElementById('drawer').hidden && document.getElementById('drawer-body').textContent.length > 40")
    for c in js(CONTRAST):
        flag("drawer", f"contrast (dark) {c}")

    # the tree by keyboard: Enter on a summary opens it, and says so
    print("== the tree, by keyboard")
    call("Emulation.setEmulatedMedia", features=[{"name": "prefers-color-scheme", "value": "light"}])
    goto("/goals")
    js("sessionStorage.clear(); 1")
    goto("/goals")
    js("document.querySelector('#live summary').focus(); 1")
    key("Enter", "Enter", 13)
    wait("what the goal holds is fetched", "document.querySelector('#live details[open] ul.tree:not([data-kids]) li')")
    time.sleep(0.3)
    state = js("(() => { const s = document.querySelector('#live summary'), d = s.parentElement; return {open: d.open, focus: document.activeElement === s || document.activeElement.id === s.id, kids: d.querySelectorAll(':scope > ul > li').length}; })()")
    print("  after Enter on a goal:", state)
    if not (state["open"] and state["focus"] and state["kids"] > 0):
        flag("tree", f"Enter on a goal did not open it with the focus kept: {state}")
    # a part that refreshes itself while the keyboard is in it, on something that has no name to be found by again:
    # the focus stays where it was in the part, and is not thrown back to the top of the page
    print("== a part that refreshes itself under the keyboard")
    goto("/agents")
    js("(() => { const part = document.querySelector('[hx-get^=\"/part/\"]'), links = [...part.querySelectorAll('a[href]')]; window.__part = part; window.__at = links.length - 1; window.__was = part.firstElementChild; links[window.__at].focus(); })(); 1")
    wait("the part of the agents page refreshes itself", "window.__part.firstElementChild !== window.__was", 14)
    kept = js("(() => { const links = [...window.__part.querySelectorAll('a[href]')]; return {inside: window.__part.contains(document.activeElement), same: links.indexOf(document.activeElement) === window.__at, on: document.activeElement.tagName}; })()")
    print("  after its refresh:", kept)
    if not (kept["inside"] and kept["same"]):
        flag("agents", f"the page refreshed itself and took the keyboard's place away: {kept}")
    errors = [e for e in events if e.get("method") == "Runtime.exceptionThrown"]
    if errors:
        flag("script", f"{len(errors)} script error(s): " + json.dumps(errors[0].get("params"))[:300])
    print(f"\n{len(found)} flag(s)")
    by = {}
    for page, what in found:
        by.setdefault(what.split(":")[0] if what.startswith("contrast") else what, []).append(page)
    for what, pages in sorted(by.items()):
        print(f"- {what}  [{', '.join(sorted(set(pages)))}]")
finally:
    pass   # the browser and its profile are removed when this ends, however it ends (cdp.py)

sys.exit(1 if found else 0)
