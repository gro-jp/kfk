#!/usr/bin/env python3
"""An automated accessibility pass over kfk's pages in headless Chrome: the accessibility tree (names of everything
that can be operated), headings, landmarks, tables, duplicate ids, text and control contrast in light and dark, and the keyboard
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
    if (!t.caption || !t.caption.textContent.trim()) out.push('a table with no caption');
  }
  for (const icon of document.querySelectorAll('svg.icon')) {
    if (icon.getAttribute('aria-hidden') !== 'true') out.push('a decorative icon is exposed to screen readers');
  }
  if (document.querySelector('[hx-trigger*="every"]') && !document.querySelector('[aria-live="polite"], [role="status"]')) out.push('no polite live region for refreshes');
  const ids = {};
  for (const e of document.querySelectorAll('[id]')) ids[e.id] = (ids[e.id] || 0) + 1;
  const dup = Object.keys(ids).filter(i => ids[i] > 1);
  if (dup.length) out.push('ids used more than once: ' + dup.slice(0, 6).join(', ') + (dup.length > 6 ? ' and ' + (dup.length - 6) + ' more' : ''));
  for (const i of document.querySelectorAll('img:not([alt])')) out.push('an image with no alt');
  for (const e of document.querySelectorAll('[aria-labelledby], [aria-controls], [aria-describedby], label[for]')) {
    for (const a of ['aria-labelledby', 'aria-controls', 'aria-describedby', 'for']) { const v = e.getAttribute(a); if (v && v.split(/\s+/).some(i => !document.getElementById(i))) out.push(a + ' points at nothing: ' + v); }
  }
  // Pointer targets must remain large enough with long labels and narrow layouts.
  for (const e of [...document.querySelectorAll('button, summary, input:not([type=hidden]), select, textarea, a[href]')].filter(vis)) {
    // xterm routes pointer input from its screen into an invisible IME textarea.
    const target = e.matches('.xterm-helper-textarea') ? e.closest('.term-screen') : e;
    const r = target.getBoundingClientRect();
    if (r.height < 24 || r.width < 24) { out.push('a small control (' + Math.round(r.width) + 'x' + Math.round(r.height) + '): ' + (e.textContent.trim() || e.outerHTML).slice(0, 40)); break; }
  }
  return out;
})()"""

CONTRAST = r"""((focus = false) => {
  const parse = c => {
    let m = c.match(/^rgba?\(([^)]+)\)$/);
    if (m) { const p = m[1].split(/[,\s\/]+/).filter(Boolean).map(parseFloat); return [p[0], p[1], p[2], p.length > 3 ? p[3] : 1]; }
    m = c.match(/^color\(srgb ([^)]+)\)$/);
    if (m) { const p = m[1].split(/[\s\/]+/).filter(Boolean).map(parseFloat); return [p[0] * 255, p[1] * 255, p[2] * 255, p.length > 3 ? p[3] : 1]; }
    return null;
  };
  const over = (top, under) => { const a = top[3]; return [top[0] * a + under[0] * (1 - a), top[1] * a + under[1] * (1 - a), top[2] * a + under[2] * (1 - a), 1]; };
  const lum = c => { const f = v => { v /= 255; return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); }; return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]); };
  const ratio = (a, b) => (Math.max(lum(a), lum(b)) + .05) / (Math.min(lum(a), lum(b)) + .05);
  const backdrop = e => {
    const layers = [];
    for (let n = e; n && n.nodeType === 1; n = n.parentElement) { const c = parse(getComputedStyle(n).backgroundColor); if (c && c[3] > 0) { layers.push(c); if (c[3] >= 1) break; } }
    let bg = [255, 255, 255, 1];
    const root = parse(getComputedStyle(document.documentElement).backgroundColor);
    if (root && root[3] > 0) bg = root;
    for (const c of layers.reverse()) bg = over(c, bg);
    return bg;
  };
  if (focus) {
    const e = document.activeElement, style = getComputedStyle(e);
    const c = parse(style.outlineColor), bg = backdrop(parseFloat(style.outlineOffset) < 0 ? e : e.parentElement);
    if (!c) return 0;
    return ratio(over(c, bg), bg);
  }
  const seen = {}, out = [];
  const visible = e => e.checkVisibility({opacityProperty: true, visibilityProperty: true}) && e.getBoundingClientRect().width > 0;
  // A bordered control can be identified by its border or by a solid silhouette against its surroundings.
  const controls = 'button, .btn, input:not([type=hidden]), textarea:not(.xterm-helper-textarea), select, .languages > summary, .seg a[aria-current], .term-screen, [role=meter]';
  for (const e of [...document.querySelectorAll(controls)].filter(visible)) {
    const s = getComputedStyle(e), outside = backdrop(e.parentElement), surface = backdrop(e);
    const edge = parse(s.borderTopColor);
    const hasEdge = edge && parseFloat(s.borderTopWidth) > 0 && s.borderTopStyle !== 'none';
    const boundary = Math.max(ratio(surface, outside), hasEdge ? ratio(over(edge, surface), outside) : 1);
    const name = e.getAttribute('aria-label') || e.textContent.trim() || e.id || e.tagName;
    if (boundary < 3) out.push(boundary.toFixed(2) + ':1 control boundary "' + name.slice(0, 45) + '"');
  }
  for (const fill of [...document.querySelectorAll('.meter > .bar, .bars > .hbar')].filter(visible)) {
    const amount = ratio(backdrop(fill), backdrop(fill.parentElement));
    if (amount < 3) out.push(amount.toFixed(2) + ':1 meter fill against track: ' + (fill.parentElement.getAttribute('aria-label') || fill.className));
  }
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let t = walk.nextNode(); t; t = walk.nextNode()) {
    if (!t.textContent.trim()) continue;
    const e = t.parentElement, s = getComputedStyle(e), r = e.getBoundingClientRect();
    if (!r.width || !r.height || s.visibility === 'hidden' || e.closest('[hidden]') || e.closest('.skip')) continue;
    let fg = parse(s.color);
    if (!fg) { out.push('cannot read the colour ' + s.color); continue; }
    const bg = backdrop(e);
    fg = over([fg[0], fg[1], fg[2], fg[3] * parseFloat(s.opacity || 1)], bg);
    const contrast = ratio(fg, bg);
    const size = parseFloat(s.fontSize), large = size >= 24 || (size >= 18.66 && parseInt(s.fontWeight) >= 700);
    if (contrast < (large ? 3 : 4.5)) {
      const key = (e.className || e.tagName) + '|' + s.color + '|' + bg.map(Math.round).join(',');
      if (!seen[key]) { seen[key] = 1; out.push(contrast.toFixed(2) + ':1 ' + e.tagName.toLowerCase() + (e.className ? '.' + String(e.className).split(' ').join('.') : '') + ' "' + t.textContent.trim().slice(0, 24) + '" ' + s.color + ' on rgb(' + bg.slice(0, 3).map(Math.round).join(',') + ') ' + Math.round(size) + 'px'); }
    }
  }
  return out;
})()"""

# Run the same color calculations for a focus outline against its surroundings.
FOCUS_CONTRAST = CONTRAST.removesuffix("()") + "(true)"

# What the Tab key should reach. What is inside a closed <details> has a size when it is asked for one, but is not
# rendered and cannot take the focus: `checkVisibility` says so.
FOCUSABLE = "[...document.querySelectorAll('a[href], button, summary, input:not([type=hidden]), select, textarea, [tabindex]:not([tabindex=\"-1\"])')].filter(e => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && e.checkVisibility() && !e.closest('[hidden]') && !e.disabled && e.tabIndex >= 0; })"

def key(name, code, vk, shift=False, ctrl=False):
    modifiers = (8 if shift else 0) | (2 if ctrl else 0)
    extra = {"text": "\r"} if name == "Enter" else {}
    call("Input.dispatchKeyEvent", type="keyDown", key=name, code=code, windowsVirtualKeyCode=vk, nativeVirtualKeyCode=vk, modifiers=modifiers, **extra)
    call("Input.dispatchKeyEvent", type="keyUp", key=name, code=code, windowsVirtualKeyCode=vk, nativeVirtualKeyCode=vk, modifiers=modifiers)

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
        elif js(FOCUS_CONTRAST) < 3:
            flag(page, f"focus outline contrast below 3:1 on {at['what']}")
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


def media(scheme, motion="reduce"):
    call("Emulation.setEmulatedMedia", features=[{"name": "prefers-color-scheme", "value": scheme},
                                                  {"name": "prefers-reduced-motion", "value": motion}])


SCROLLBAR_MOTION = r"""(() => {
  // Both scrollbar states are created by xterm as the pointer enters and leaves the viewport.
  const scroller = document.querySelector('.term-screen .xterm-scrollable-element');
  if (!scroller) return [];
  const sample = document.createElement('div');
  scroller.append(sample);
  try {
    return ['visible', 'invisible fade'].map(state => {
      sample.className = 'scrollbar ' + state;
      const style = getComputedStyle(sample);
      return {property: style.transitionProperty, seconds: parseFloat(style.transitionDuration), delay: parseFloat(style.transitionDelay)};
    });
  } finally { sample.remove(); }
})()"""


def scrollbar_motion(name, scheme):
    try:
        for motion in ("no-preference", "reduce"):
            media(scheme, motion)
            states = js(SCROLLBAR_MOTION)
            if len(states) != 2:
                flag(name, "could not inspect both terminal scrollbar states")
            for state in states:
                elapsed = state["seconds"] + state["delay"]
                if elapsed >= .2 or (motion == "reduce" and elapsed > 0) or (state["seconds"] > 0 and state["property"] != "opacity"):
                    flag(name, f"terminal scrollbar motion ({motion}): {state}")
    finally:
        media(scheme)


def drawer(language, scheme):
    name = f"drawer {language} {scheme}"
    goto("/goals?lang=" + language)
    wait("the tree is visible", "getComputedStyle(document.getElementById('live')).visibility === 'visible'")
    js("document.querySelector('#live a.id').focus(); 1")
    opener = js("document.activeElement.id")
    key("Enter", "Enter", 13)
    wait("Enter opens the drawer", "document.getElementById('drawer').matches(':modal') && document.querySelector('#drawer .item')")
    if not js("document.querySelector('#drawer').contains(document.activeElement)"):
        flag(name, "opening the drawer left focus outside")
    if not js("document.querySelector('#drawer').getAttribute('aria-label').includes(document.querySelector('#drawer .item').dataset.label)"):
        flag(name, "dialog name is missing its ticket")
    ax(name)
    for finding in js(STRUCTURE) + js(CONTRAST):
        flag(name, finding)
    stops = js(FOCUSABLE + ".filter(e => e.closest('#drawer')).length")
    for reverse in (False, True):
        seen = set()
        for _ in range(stops + 1):
            key("Tab", "Tab", 9, shift=reverse)
            at = js(FOCUSABLE + ".filter(e => e.closest('#drawer')).indexOf(document.activeElement)")
            seen.add(at)
        if -1 in seen or len(seen) != stops:
            flag(name, f"Tab (reverse={reverse}) reached {seen} across {stops} dialog controls")
    key("Escape", "Escape", 27)
    wait("Escape closes the drawer", "document.getElementById('drawer').hidden")
    if js("document.activeElement.id") != opener:
        flag(name, "Escape did not return focus to the opener")


def terminal_keys(language):
    # The demo seat is stopped. Capture bytes locally, without opening a terminal connection.
    name = f"terminal keyboard {language}"
    goto("/shell/cos?lang=" + language)
    js("""window.__terminalBytes = [];
        window.WebSocket = class {
            constructor() { this.readyState = 1; queueMicrotask(() => this.onopen()); }
            send(data) { if (data instanceof Uint8Array) window.__terminalBytes.push(...data); }
        };
        document.querySelector('[data-term-connect]').focus(); 1""")
    key("Enter", "Enter", 13)
    wait("Connect focuses the terminal input", "document.activeElement.matches('.xterm-helper-textarea')")
    key("Escape", "Escape", 27)
    key("Tab", "Tab", 9, shift=True)
    if not js("document.activeElement.matches('.xterm-helper-textarea')"):
        flag(name, "Shift+Tab must reach the node")
    key("Enter", "Enter", 13, shift=True, ctrl=True)
    if not js("document.activeElement.matches('[data-term-type]')"):
        flag(name, "Ctrl+Shift+Enter did not return to the toolbar")
    if js("window.__terminalBytes") != [27, 27, 91, 90]:
        flag(name, "the terminal did not receive exactly Escape and Shift+Tab")


def reflow(name):
    # A 640-device-pixel window at 200% page zoom has a 320-CSS-pixel layout viewport.
    call("Emulation.setDeviceMetricsOverride", width=320, height=650, deviceScaleFactor=2, mobile=False)
    try:
        if js("document.documentElement.scrollWidth > document.documentElement.clientWidth + 1"):
            flag(name, "the page scrolls horizontally at 320 CSS pixels")
        # Individual tables and terminals can scroll in two dimensions. Navigation must fit.
        for finding in js(STRUCTURE):
            flag(name, "narrow: " + finding)
    finally:
        call("Emulation.clearDeviceMetricsOverride")


def check_page(path, name, language, scheme):
    goto(path + ("&" if "?" in path else "?") + "lang=" + language)
    if js("document.documentElement.lang") != language:
        flag(name, "wrong document language")
    for finding in js(STRUCTURE) + js(CONTRAST):
        flag(name, finding)
    if js("document.getAnimations().some(a => a.effect.getTiming().duration > 0)"):
        flag(name, "an animation is running with reduced motion requested")
    if js("!!document.querySelector('[data-term]')"):
        scrollbar_motion(name, scheme)
    ax(name)
    keyboard(name)
    js("document.querySelector('.skip').focus(); 1")
    key("Enter", "Enter", 13)
    if js("document.activeElement.id") != "main":
        flag(name, "activating the skip link did not focus main")
    reflow(name)


try:
    for domain in ("Page", "Runtime", "Log", "DOM", "Accessibility"):
        call(domain + ".enable")
    goto("/")
    js("document.body.insertAdjacentHTML('beforeend', " + json.dumps('<p id="probe-bad" style="color:#999;background:#fff">probe grey</p><p id="probe-good" style="color:#000;background:#fff">probe black</p>') + "); 1")
    probe = [c for c in js(CONTRAST) if "probe" in c]
    assert len(probe) == 1 and "probe grey" in probe[0] and probe[0].startswith("2.85"), probe
    js("""document.body.insertAdjacentHTML('beforeend', '<div id="ui-probes" style="background:#fff"><button style="background:#fff;color:#000;border:1px solid #aaa">probe boundary</button><span class="meter" role="meter" aria-label="probe meter" style="background:#fff;border-color:#000"><span class="bar" style="background:#aaa"></span></span></div>'); 1""")
    probes = js(CONTRAST)
    assert any('control boundary "probe boundary"' in finding for finding in probes), probes
    assert any('meter fill against track: probe meter' in finding for finding in probes), probes
    js("document.getElementById('ui-probes').remove(); 1")
    paths = ["/", "/goals?open=G-1", "/board", "/board?levels=4", "/grid?n=40", "/grid?q=no-such-word-anywhere",
             "/agents", "/nodes", "/node/cos", "/shell/cos", "/accounts", "/history", f"/task/{TICKET}",
             "/run/3", "/session/demo", "/no-such-page"]
    for language in ("en", "ja", "tr"):
        for scheme in ("light", "dark"):
            media(scheme)
            for path in paths:
                name = f"{path} {language} {scheme}"
                print("== " + name)
                check_page(path, name, language, scheme)
            drawer(language, scheme)
        terminal_keys(language)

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
