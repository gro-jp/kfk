#!/usr/bin/env python3
"""An automated accessibility pass over kfk's pages in headless Chrome: the accessibility tree (names of everything
that can be operated), headings, landmarks, tables, duplicate ids, text and control contrast in light and dark, the
language menu, and the keyboard (order, visible focus that nothing covers, the drawer). At the end, with the data home
changed under the pages: what a live update says and how it moves, with and without reduced motion.
a11y.py <base url> <out dir> [<ticket label>]     (needs KFK_HOME: the end changes its database)"""
import json, os, subprocess, sys, time
TICKET = sys.argv[3] if len(sys.argv) > 3 else "T-5"
sys.argv = sys.argv[:3]
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "cdp.py")).read())

found = []
def flag(page, what):
    found.append((page, what))
    print(f"  FLAG {what}")

OPERABLE = {"button", "link", "textbox", "searchbox", "combobox", "checkbox", "radio", "menuitem", "tab", "switch", "slider", "spinbutton", "listbox", "meter", "progressbar"}

def ax_roles():
    """the accessibility tree as it is now: its nodes, and how many of each role it holds"""
    nodes = call("Accessibility.getFullAXTree")["nodes"]
    val = lambda n, k: (n.get(k) or {}).get("value", "")
    roles = {}
    for n in nodes:
        if not n.get("ignored"):
            roles[val(n, "role")] = roles.get(val(n, "role"), 0) + 1
    return nodes, roles

def ax(page):
    nodes, roles = ax_roles()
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

CONTRAST = r"""((focus = false, scope = null) => {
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
    for (let n = e; n && n.nodeType === 1; n = n.parentElement) {
      // the tint of what a live update just changed lies over the background of the part, under its words
      if (n.classList.contains('changed')) { const t = parse(getComputedStyle(n, '::after').backgroundColor); if (t && t[3] > 0) layers.push(t); }
      const c = parse(getComputedStyle(n).backgroundColor); if (c && c[3] > 0) { layers.push(c); if (c[3] >= 1) break; }
    }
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
  const root = scope || document.body;
  for (const e of [...root.querySelectorAll(controls)].filter(visible)) {
    const s = getComputedStyle(e), outside = backdrop(e.parentElement), surface = backdrop(e);
    const edge = parse(s.borderTopColor);
    const hasEdge = edge && parseFloat(s.borderTopWidth) > 0 && s.borderTopStyle !== 'none';
    const boundary = Math.max(ratio(surface, outside), hasEdge ? ratio(over(edge, surface), outside) : 1);
    const name = e.getAttribute('aria-label') || e.textContent.trim() || e.id || e.tagName;
    if (boundary < 3) out.push(boundary.toFixed(2) + ':1 control boundary "' + name.slice(0, 45) + '"');
  }
  for (const fill of [...root.querySelectorAll('.meter > .bar, .bars > .hbar, .ch-cols i, .ch-dot, .ch-legend i, .rank i')].filter(visible)) {
    // (the last column of a chart lies on a tint, which is no parent of it)
    const plot = fill.closest('.ch-plot'), last = plot && plot.querySelector('.ch-open'), open = last && fill.getBoundingClientRect().left >= last.getBoundingClientRect().left;
    const amount = ratio(backdrop(fill), backdrop(open ? last : fill.parentElement));
    if (amount < 3) out.push(amount.toFixed(2) + ':1 meter fill against track: ' + (fill.parentElement.getAttribute('aria-label') || fill.className));
  }
  const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let t = walk.nextNode(); t; t = walk.nextNode()) {
    if (!t.textContent.trim()) continue;
    const e = t.parentElement, s = getComputedStyle(e), r = e.getBoundingClientRect();
    // (the skip link is off screen until it has the focus: it is measured then, by itself)
    if (!r.width || !r.height || s.visibility === 'hidden' || e.closest('[hidden]') || (e.closest('.skip') && !scope)) continue;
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

# Run the same color calculations for a focus outline against its surroundings, or for one part of the page.
FOCUS_CONTRAST = CONTRAST.removesuffix("()") + "(true)"
def contrast_in(selector):
    return js(CONTRAST.removesuffix("()") + f"(false, document.querySelector({json.dumps(selector)}))")

# The language menu: the button names the language of the page, each language is named in itself and marked as
# such (lang, hreflang), and exactly one, the page's, is the current one.
LANGUAGES = r"""(() => {
  const out = [], names = {en: 'English', ja: '日本語', tr: 'Türkçe'}, here = document.documentElement.lang;
  const menu = document.querySelector('.languages'), summary = menu && menu.querySelector('summary');
  if (!summary) return ['no language menu'];
  if (!(summary.getAttribute('aria-label') || '').includes(names[here]) || !summary.textContent.includes(names[here])) out.push('the language button does not name the language of the page: ' + summary.getAttribute('aria-label'));
  const links = [...menu.querySelectorAll('a')];
  if (links.map(a => a.textContent.trim()).join('|') !== 'English|日本語|Türkçe') out.push('the languages are not each named in itself: ' + links.map(a => a.textContent.trim()).join('|'));
  for (const a of links) if (names[a.hreflang] !== a.textContent.trim() || a.lang !== a.hreflang) out.push('a language link without its own lang and hreflang: ' + a.outerHTML.slice(0, 90));
  const current = links.filter(a => a.hasAttribute('aria-current'));
  if (current.length !== 1 || current[0].hreflang !== here) out.push('not exactly one current language, the one of the page');
  return out;
})()"""

# What has the focus is not under something else (a sticky heading, the first column of a table, a menu): the
# middle of it is it, or something inside it. Not what lies outside the window: that is looked at by itself. (What
# holds it, found there instead, is a scroll bar drawn over the edge of a scrolling box for a moment, not a cover.)
COVERED = r"""(() => {
  const e = document.activeElement, r = e.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2;
  if (e.matches('.xterm-helper-textarea') || x < 0 || y < 0 || x >= innerWidth || y >= innerHeight) return null;
  const hit = document.elementFromPoint(x, y);
  return hit && (hit === e || e.contains(hit) || hit.contains(e)) ? null : (hit ? hit.tagName.toLowerCase() + (hit.className ? '.' + String(hit.className).split(' ').join('.') : '') + ' "' + hit.textContent.trim().slice(0, 20) + '"' : 'nothing');
})()"""

# What the Tab key should reach. What is inside a closed <details> has a size when it is asked for one, but is not
# rendered and cannot take the focus: `checkVisibility` says so.
FOCUSABLE = "[...document.querySelectorAll('a[href], button, summary, input:not([type=hidden]), select, textarea, [tabindex]:not([tabindex=\"-1\"])')].filter(e => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && e.checkVisibility() && !e.closest('[hidden], [inert]') && !e.disabled && e.tabIndex >= 0; })"

def key(name, code, vk, shift=False, ctrl=False):
    modifiers = (8 if shift else 0) | (2 if ctrl else 0)
    extra = {"text": "\r"} if name == "Enter" else {}
    # (without a native key code: with one, headless Chrome on macOS hides its window at Escape, and draws no more)
    call("Input.dispatchKeyEvent", type="keyDown", key=name, code=code, windowsVirtualKeyCode=vk, modifiers=modifiers, **extra)
    call("Input.dispatchKeyEvent", type="keyUp", key=name, code=code, windowsVirtualKeyCode=vk, modifiers=modifiers)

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
        else:
            over = js(COVERED)
            if over:
                flag(page, f"the focus is under something else: {at['what']} under {over}")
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
            over = js(COVERED)   # (the drawer's heading stays at its top while the rest scrolls under it)
            if over:
                flag(name, f"the focus is under {over} (reverse={reverse})")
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
    # while it connects no control can take the keyboard: the way out leads nowhere, and is no script error
    goto("/shell/cos?lang=" + language)
    js("window.WebSocket = class { send() {} close() {} }; document.querySelector('[data-term-connect]').click(); document.querySelector('.xterm-helper-textarea').focus(); 1")
    key("Enter", "Enter", 13, shift=True, ctrl=True)
    if not js("document.activeElement.matches('.xterm-helper-textarea') && document.querySelector('[data-term-connect]').hidden"):
        flag(name, "Ctrl+Shift+Enter while it connects moved the keyboard")


# The tables of the Settings page, which a narrow window lays out as blocks: each is blocks and fits its frame, and
# its header row is out of sight. (That row stays in the tree, which the count of the roles holds: a setting's
# blocks are still cells under the three column headers.)
BLOCKS = r"""(() => {
  const out = [];
  for (const t of document.querySelectorAll('table.settings')) {
    const name = (t.caption ? t.caption.textContent.trim() : '').slice(0, 30);
    if (getComputedStyle(t).display !== 'block') out.push('the table "' + name + '" is not laid out as blocks');
    if ([...t.querySelectorAll('tbody, tbody tr, tbody th, tbody td')].some(e => getComputedStyle(e).display !== 'block')) out.push('a row or a cell of the table "' + name + '" is not laid out as a block');
    if (t.parentElement.scrollWidth > t.parentElement.clientWidth + 1) out.push('the frame of the table "' + name + '" scrolls sideways');
    const head = t.tHead && t.tHead.getBoundingClientRect();
    if (head && (head.width > 1 || head.height > 1)) out.push('the header row of the table "' + name + '" is shown');
  }
  return out;
})()"""
TABLE_ROLES = ("table", "row", "columnheader", "rowheader", "cell")

def reflow(name, wide):
    """the page in a narrow window; `wide` is how many of each role its accessibility tree held in the wide one"""
    # A 640-device-pixel window at 200% page zoom has a 320-CSS-pixel layout viewport.
    call("Emulation.setDeviceMetricsOverride", width=320, height=650, deviceScaleFactor=2, mobile=False)
    try:
        if js("document.documentElement.scrollWidth > document.documentElement.clientWidth + 1"):
            flag(name, "the page scrolls horizontally at 320 CSS pixels")
        # Individual tables and terminals can scroll in two dimensions. Navigation must fit.
        for finding in js(STRUCTURE):
            flag(name, "narrow: " + finding)
        # A table that a narrow window lays out as blocks is blocks, fits its frame, and is still a table to a screen
        # reader, with as many rows, headers and cells as in the wide window. (The tree is only counted here: what
        # has no name in it was flagged in the wide window.)
        if js("!!document.querySelector('table.settings')"):
            for finding in js(BLOCKS):
                flag(name, "narrow: " + finding)
            narrow = ax_roles()[1]
            for role in TABLE_ROLES:
                if not wide.get(role):
                    flag(name, f"the accessibility tree of the wide window holds no {role}")
                elif narrow.get(role, 0) != wide[role]:
                    flag(name, f"narrow: the accessibility tree holds {narrow.get(role, 0)} of the role {role}, and {wide[role]} in the wide window")
    finally:
        call("Emulation.clearDeviceMetricsOverride")


def language_menu_closes(language):
    """the open language menu closes when the keyboard leaves it, either way: open, it would cover what the focus
    went to (in the rail of a wide window, the toggle for updates just above it)"""
    name = f"language menu {language}"
    print("== " + name)
    goto("/?lang=" + language)
    for leave, shift, start in (("Shift+Tab from its button", True, ".languages summary"), ("Tab from its last language", False, ".languages li:last-child a")):
        js("document.querySelector('.languages summary').focus(); 1")
        key("Enter", "Enter", 13)
        if not js("document.querySelector('.languages').open"):
            flag(name, "Enter on the language button did not open the menu")
        js(f"document.querySelector({json.dumps(start)}).focus(); 1")
        key("Tab", "Tab", 9, shift=shift)
        state = js("({open: document.querySelector('.languages').open, inside: !!document.activeElement.closest('.languages')})")
        if state["open"] or state["inside"]:
            flag(name, f"{leave}: the menu stays open over the page {state}")
        else:
            over = js(COVERED)
            if over:
                flag(name, f"{leave}: the focus is under {over}")


def paused_view(language, scheme):
    """with the updates held, the page says so above its title, and the notice and the toggle that reads as on are
    as readable as the rest"""
    name = f"updates paused {language} {scheme}"
    print("== " + name)
    media(scheme)
    goto("/?lang=" + language)
    js("sessionStorage.setItem('kfk-pause-updates', '1'); 1")
    goto("/?lang=" + language)
    if not js("!document.querySelector('.paused-note').hidden && document.documentElement.classList.contains('updates-paused')"):
        flag(name, "the page does not say that its updates are held")
    for finding in js(STRUCTURE) + contrast_in(".paused-note") + contrast_in("header .preferences"):
        flag(name, finding)
    js("sessionStorage.removeItem('kfk-pause-updates'); 1")
    media("light")


def narrow_rail(language, scheme):
    """the pages with the side bar as narrow as its icons: everything in it still has a name, and the word that
    stands beside an icon while the keyboard is on it can be read"""
    media(scheme)
    goto("/?lang=" + language)
    js("document.cookie = 'kfk_rail=narrow; Path=/'; 1")
    try:
        for path in ("/", "/goals?open=G-1", "/terminals"):
            name = f"{path} narrow side bar {language} {scheme}"
            print("== " + name)
            goto(path)
            if js("document.querySelector('header.top').getBoundingClientRect().width") > 80:
                flag(name, "the side bar is not narrow")
            js("document.querySelector('.rail-toggle').focus(); 1")
            key("Tab", "Tab", 9, shift=True); key("Tab", "Tab", 9)   # (the ring, and the word, are the keyboard's)
            if js("document.querySelector('.rail-toggle > span').getBoundingClientRect().width") < 40:
                flag(name, "the word of the icon that the keyboard is on is not shown")
            for finding in contrast_in("header.top"):
                flag(name, finding)
            check_page(path, name, language, scheme)
    finally:
        js("document.cookie = 'kfk_rail=wide; Path=/'; 1")
    media("light")


def grid_under_its_headings(language, scheme):
    """Shift+Tab back through a grid scrolled to its far corner: each link that takes the focus is brought into
    view clear of the sticky heading row and the sticky first column, not under them"""
    name = f"grid, backwards under its sticky headings {language} {scheme}"
    print("== " + name)
    goto("/grid?lang=" + language)
    still(True)
    js("""(() => { const short = document.createElement('style'); short.textContent = '.gridwrap { max-height: 13rem }'; document.head.append(short);
        const w = document.querySelector('.gridwrap'); w.scrollTop = w.scrollHeight; w.scrollLeft = w.scrollWidth;
        const links = [...w.querySelectorAll('tbody a')]; links[links.length - 1].focus({preventScroll: true}); })(); 1""")
    seen, moved = 0, js("document.querySelector('.gridwrap').scrollTop")
    for _ in range(45):
        key("Tab", "Tab", 9, shift=True)
        if not js("!!document.activeElement.closest('.gridwrap tbody')"):
            break
        seen += 1
        over = js(COVERED)
        if over:
            flag(name, f"a link with the focus is under {over}: " + js("document.activeElement.textContent.trim().slice(0, 30)"))
            break
    if seen < 30 or js("document.querySelector('.gridwrap').scrollTop") >= moved:
        flag(name, f"the walk did not go up through the table ({seen} links)")
    still(False)


def sql(statement):
    subprocess.run(["sqlite3", os.path.join(os.environ["KFK_HOME"], "kfk.db"), statement], check=True)


# Every animation and transition that starts from now on, and every one the page script asks for, with its length.
RECORD = r"""(() => {
  window.__motion = [];
  const note = () => { for (const a of document.getAnimations()) { const t = a.effect.getTiming(); window.__motion.push({name: a.animationName || a.transitionProperty || 'script', duration: t.duration, delay: t.delay}); } };
  document.addEventListener('animationstart', note, true);
  document.addEventListener('transitionrun', note, true);
  // What started is also taken from the event itself: on a busy machine a short animation can be over before
  // note() asks for the animations that run. These entries carry no duration: the check of what lasts too long reads
  // the others.
  document.addEventListener('animationstart', e => window.__motion.push({name: e.animationName, duration: 0, delay: 0}), true);
  document.addEventListener('transitionrun', e => window.__motion.push({name: e.propertyName, duration: 0, delay: 0}), true);
  // The drawer's two are taken from what the page asks for, in the moment it asks: it closes the drawer by the clock,
  // and a machine that draws no frame in that time never starts the animation, so that there is no event either.
  const drawer = document.getElementById('drawer');
  new MutationObserver(() => {
    const a = getComputedStyle(drawer);
    if (drawer.open && a.animationName !== 'none') window.__motion.push({name: a.animationName, duration: parseFloat(a.animationDuration) * 1000, delay: 0});
  }).observe(drawer, {attributes: true, attributeFilter: ['open', 'class']});
  // and when the page first shows a change as changed, and when nothing is shown so any more (in the page's own clock)
  window.__tint = []; let was = false;
  new MutationObserver(() => { const on = !!document.querySelector('.changed'); if (on !== was) { window.__tint.push([performance.now(), on]); was = on; } })
    .observe(document.body, {subtree: true, childList: true, attributes: true, attributeFilter: ['class']});
  const animate = Element.prototype.animate;
  Element.prototype.animate = function (frames, options) {
    window.__motion.push({name: 'script', duration: typeof options === 'number' ? options : (options && options.duration) || 0, delay: 0});
    return animate.call(this, frames, options);
  };
  return 1;
})()"""


def motion(scheme):
    """What moves, and for how long, while a person uses the board: the drawer opened and closed, a card under the
    pointer, a card that a live update changed. With reduced motion nothing moves at all: the change is tinted, still,
    and the tint is gone after about two seconds. Without, nothing takes longer than 200 ms but the pulse beside the
    agents at work, which runs only then."""
    for pref in ("reduce", "no-preference"):
        name = f"motion ({pref}) {scheme}"
        print("== " + name)
        media(scheme, pref)
        goto("/board?levels=4&lang=en")
        js(RECORD)
        click("[id='bt-T-5.2']")
        wait("the drawer opens", "document.getElementById('drawer').open && document.querySelector('#drawer .item')")
        key("Escape", "Escape", 27)
        wait("the drawer closes", "document.getElementById('drawer').hidden")
        box = js("(() => { const r = document.querySelector(\"[data-watch='T-7']\").getBoundingClientRect(); return [r.x + r.width / 2, r.y + 8]; })()")
        call("Input.dispatchMouseEvent", type="mouseMoved", x=box[0], y=box[1])
        sql("update tasks set title = title || ' (renamed)', updated = strftime('%s','now') + 1 where label = 'T-5.2'")
        wait("the board refreshed and marked the changed card", "document.querySelector(\"[data-watch='T-5.2'].changed\")", 15)
        if pref == "reduce":
            tint = js("(() => { const a = getComputedStyle(document.querySelector(\"[data-watch='T-5.2']\"), '::after'); return {animation: a.animationName, transition: a.transitionDuration, colour: a.backgroundColor}; })()")
            if tint["animation"] != "none" or tint["transition"] not in ("0s", "") or tint["colour"] in ("rgba(0, 0, 0, 0)", "transparent"):
                flag(name, f"a change is not shown as a still tint: {tint}")
            for finding in contrast_in("[data-watch='T-5.2']"):
                flag(name, "under the tint of a change: " + finding)
        wait("the tint of the change goes", "!document.querySelector('.changed')", 4)
        shown = js("(() => { const on = window.__tint.find(t => t[1]), off = on && window.__tint.find(t => !t[1] && t[0] > on[0]); return off ? off[0] - on[0] : null; })()")
        if shown is None or shown < 1800:
            flag(name, f"the tint of a change was shown for {shown} ms, not about two seconds")
        moved = js("window.__motion")
        names = sorted({m["name"] for m in moved})
        if pref == "reduce" and moved:
            flag(name, f"{len(moved)} animation(s) or transition(s) ran with reduced motion requested: {names}")
        if pref == "no-preference":
            if not {"drawer-in", "drawer-out", "changed-in", "changed-out", "transform"} <= set(names):
                flag(name, f"what should move did not, or was not seen: {names}")
            long = sorted({f"{m['name']} {m['duration']:.0f} ms" for m in moved if m["duration"] > 200 and m["name"] != "pulse"})
            if long:
                flag(name, "longer than 200 ms: " + ", ".join(long))
        goto("/?lang=en")
        pulse = js("document.getAnimations().filter(a => a.animationName === 'pulse').map(a => a.effect.getTiming().duration)")
        if pref == "reduce" and pulse:
            flag(name, "the pulse beside the agents at work runs with reduced motion requested")
        if pref == "no-preference" and not pulse:
            flag(name, "the pulse beside the agents at work does not run")
        if pref == "no-preference":
            # Pause updates is the page's own way to stop the one thing that moves by itself; Resume starts it again.
            # (The pause is kept for the tab: it is taken off again whatever happened, or every later check would
            # be held.)
            running = "document.getAnimations().some(a => a.animationName === 'pulse' && a.playState === 'running')"
            try:
                click("header .refresh-toggle")
                wait("the updates are held", "document.documentElement.classList.contains('updates-paused')", 4)
                if js(running):
                    flag(name, "the pulse beside the agents at work goes on while the updates are held")
                click("header .refresh-toggle")
                wait("the updates go on", "!document.documentElement.classList.contains('updates-paused')", 4)
                if not js(running):
                    flag(name, "the pulse beside the agents at work does not start again when the updates go on")
            finally:
                js("sessionStorage.removeItem('kfk-pause-updates'); 1")
    media(scheme)


def said():
    return js("document.getElementById('live-status').textContent")


def live():
    """What a live update says, in its polite live region: only what the reader needs to hear (a question that now
    waits for them, or no longer does; a ticket that is now stuck or done), at most once in ten seconds, the rest
    kept for then; nothing for a routine change, nothing for the refresh of a node's page; and with the drawer open,
    in the drawer."""
    name = "live updates"
    print("== " + name)
    media("light")
    goto("/?lang=en")
    # every word written to the live region, with the time in the page's own clock
    js("window.__said = []; new MutationObserver(() => window.__said.push([performance.now(), document.getElementById('live-status').textContent])).observe(document.getElementById('live-status'), {childList: true, characterData: true, subtree: true}); 1")
    sql("update tasks set status='blocked', result='needs owner: which domain name?', updated=strftime('%s','now') where label='T-8'")
    wait("the overview says that T-8 waits for the owner", "document.getElementById('live-status').textContent.includes('T-8')", 15)
    if said() != "Needs you now: T-8":
        flag(name, f"a new question is said as {said()!r}")
    sql("update tasks set status='blocked', result='needs owner: which cloud region?', updated=strftime('%s','now') where label='T-7'")
    wait("M-3, which holds T-7, is under Needs you", "document.querySelector('[data-need=\"M-3\"]')", 15)
    wait("the second question is said once ten seconds have passed", "document.getElementById('live-status').textContent.includes('M-3')", 15)
    sayings = js("window.__said")
    gap = js("(() => { const a = window.__said.find(s => s[1].includes('T-8')), b = window.__said.find(s => s[1].includes('M-3')); return b[0] - a[0]; })()")
    if gap < 9900 or len(sayings) != 2:
        flag(name, f"the second question was said {gap:.0f} ms after the first, with {len(sayings)} announcement(s) in all: {[s[1] for s in sayings]}")
    if said() != "Needs you now: M-3":
        flag(name, f"the second question is said as {said()!r}")
    sql("update tasks set status='todo', result='', updated=strftime('%s','now') where label='T-8'")
    wait("an answered question is said", "document.getElementById('live-status').textContent.includes('T-8')", 25)
    if said() != "No longer waiting for you: T-8":
        flag(name, f"an answered question is said as {said()!r}")
    # the board: a ticket that is now stuck is named; a new title, past the ten seconds, is shown and not said
    goto("/board?levels=4&lang=en")
    sql("update tasks set status='failed', result='check failed', updated=strftime('%s','now') + 2 where label='T-5.2'")
    wait("the board says that T-5.2 is stuck", "document.getElementById('live-status').textContent.includes('T-5.2')", 15)
    if said() != "Stuck now: T-5.2":
        flag(name, f"a stuck ticket is said as {said()!r}")
    time.sleep(10.5)
    sql("update tasks set title='Terraform for Cloud Run, renamed', updated=strftime('%s','now') + 3 where label='T-7'")
    wait("the board shows the new title", "document.getElementById('bt-T-7').textContent.includes('renamed')", 15)
    time.sleep(0.5)
    if said() != "Stuck now: T-5.2":
        flag(name, f"a routine change was said: {said()!r}")
    # a node's page: what changes is shown, never said
    goto("/node/cos?lang=en")
    sql("update seats set model='opus' where seat='cos'")
    wait("the node's row is marked as changed", "document.querySelector('tr[data-watch=\"cos\"] > .changed')", 12)
    time.sleep(0.5)
    if said():
        flag(name, f"the refresh of a node's page was said: {said()!r}")
    # the drawer: what happens to the ticket in it is said in the drawer, where the reader is
    goto("/board?levels=4&lang=en")
    click("[id='bt-T-2']")
    wait("the drawer shows T-2", "document.querySelector('#drawer .item')?.dataset.label === 'T-2'")
    sql("update tasks set status='done', updated=strftime('%s','now') + 4 where label='T-2'")
    wait("the drawer says that T-2 is done", "document.getElementById('drawer-status').textContent.includes('T-2')", 15)
    if js("document.getElementById('drawer-status').textContent") != "Done now: T-2":
        flag(name, "a finished ticket in the drawer is said as " + repr(js("document.getElementById('drawer-status').textContent")))
    key("Escape", "Escape", 27)


def ticket_grows():
    """A ticket's page has more below the part that refreshes itself: what is read in that part stays where it is when a
    refresh brings a row more, and is not pushed up by the browser holding on to what comes after it."""
    call("Emulation.setDeviceMetricsOverride", width=1500, height=500, deviceScaleFactor=1, mobile=False)
    goto(f"/task/{TICKET}?lang=en")
    js("document.activeElement && document.activeElement.blur(); 1")
    js("(() => { const rows = document.querySelectorAll('#live tbody tr'); window.__was = document.getElementById('live').firstElementChild; rows[rows.length - 1].scrollIntoView({block: 'center'}); })(); 1")
    time.sleep(0.3)
    top, below = js("scrollY"), js("(() => { const next = document.getElementById('live').nextElementSibling.getBoundingClientRect(); return next.top < innerHeight; })()")
    sql(f"insert into runs(task,attempt,slot,model,effort,status,started,ended,check_rc,note) select id,9,0,'opus','high','fail',strftime('%s','now')-60,strftime('%s','now'),1,'one more' from tasks where label='{TICKET}'")
    wait("the ticket's page refreshes itself", "document.getElementById('live').firstElementChild !== window.__was", 14)
    time.sleep(0.3)
    print(f"  the ticket's page, scrolled to {top}, stands at {js('scrollY')} with a row more")
    if not top or not below or js("scrollY") != top:
        flag("ticket", f"a refresh that brought a row moved the page from {top} to {js('scrollY')} (what comes after the part in view: {below})")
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
    wide = ax(name)
    # the language menu: what it says of itself, and its words measured while it is open
    for finding in js(LANGUAGES):
        flag(name, finding)
    js("document.querySelector('.languages').open = true; 1")
    if not js("[...document.querySelectorAll('.languages a')].every(a => a.checkVisibility())"):
        flag(name, "the open language menu does not show every language")
    for finding in contrast_in(".languages"):
        flag(name, "language menu: " + finding)
    js("document.querySelector('.languages').open = false; 1")
    keyboard(name)
    js("document.querySelector('.skip').focus(); 1")
    for finding in contrast_in(".skip"):
        flag(name, "skip link: " + finding)
    key("Enter", "Enter", 13)
    if js("document.activeElement.id") != "main":
        flag(name, "activating the skip link did not focus main")
    if path.startswith("/analytics"):
        # the tables of the charts, each opened (on the page anew, for the walk begins where the keyboard is)
        goto(path + ("&" if "?" in path else "?") + "lang=" + language)
        js("document.querySelectorAll('.ch-values').forEach(d => { d.open = true; }); 1")
        for finding in js(STRUCTURE) + js(CONTRAST):
            flag(name + " tables", finding)
        ax(name + " tables")
        keyboard(name + " tables")
    if path == "/terminals":
        # the list and the terminals with the whole window: another layout, and nothing else on the page to reach
        js("document.querySelector('[data-terms-full]').click(); 1")
        wait("the terminals have the window", "document.querySelector('.terms').classList.contains('term-max')")
        for finding in js(STRUCTURE) + js(CONTRAST):
            flag(name + " full screen", finding)
        ax(name + " full screen")
        js("document.getElementById('main').focus(); 1")   # (the walk begins where the keyboard is)
        keyboard(name + " full screen")
        js("document.querySelector('[data-terms-full]').click(); 1")
    reflow(name, wide)


try:
    for domain in ("Page", "Runtime", "Log", "DOM", "Accessibility"):
        call(domain + ".enable")
    goto("/")
    js("document.body.insertAdjacentHTML('beforeend', " + json.dumps('<p id="probe-bad" style="color:#999;background:#fff">probe grey</p><p id="probe-good" style="color:#000;background:#fff">probe black</p>') + "); 1")
    probe = [c for c in js(CONTRAST) if "probe" in c]
    assert len(probe) == 1 and "probe grey" in probe[0] and probe[0].startswith("2.85"), probe
    js("""document.body.insertAdjacentHTML('beforeend', '<div id="ui-probes" style="background:#fff"><button style="background:#fff;color:#000;border:1px solid #aaa">probe boundary</button><span class="meter" role="meter" aria-label="probe meter" style="background:#fff;border-color:#000"><span class="bar" style="background:#aaa"></span></span><div class="ch-cols"><i class="probe-column" style="display:block;width:9px;height:9px;background:#aaa"></i></div></div>'); 1""")
    probes = js(CONTRAST)
    assert any('control boundary "probe boundary"' in finding for finding in probes), probes
    assert any('meter fill against track: probe meter' in finding for finding in probes), probes
    assert any('meter fill against track: probe-column' in finding for finding in probes), probes
    js("document.getElementById('ui-probes').remove(); 1")
    js("sessionStorage.setItem('kfk-terminals', JSON.stringify(['cos'])); 1")   # the page of several terminals shows this one
    paths = ["/", "/goals?open=G-1", "/board", "/board?levels=4", "/grid?n=40", "/grid?q=no-such-word-anywhere",
             "/agents", "/nodes", "/node/cos", "/shell/cos", "/terminals", "/accounts", "/analytics", "/analytics?days=1", "/history", "/settings", f"/task/{TICKET}",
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
    # nor does the page move under it: a low window that is scrolled, with the keyboard on a link in the middle
    call("Emulation.setDeviceMetricsOverride", width=1500, height=500, deviceScaleFactor=1, mobile=False)
    goto("/")
    js("(() => { const part = document.getElementById('live'), links = [...part.querySelectorAll('a[href]')], on = links[links.length >> 1]; window.__was = part.firstElementChild; on.focus(); on.scrollIntoView({block: 'center'}); })(); 1")
    top = js("scrollY")
    wait("the overview refreshes itself", "document.getElementById('live').firstElementChild !== window.__was", 14)
    time.sleep(0.3)
    print(f"  the overview, scrolled to {top}, stands at {js('scrollY')} after its refresh")
    if not top or js("scrollY") != top:
        flag("overview", f"a refresh moved the page from {top} to {js('scrollY')} with the keyboard on a link")
    # what is read stays where it is when the note on paused updates comes above it, and when it goes
    place = "Math.round([...document.querySelectorAll('#live a[href]')].at(-1).getBoundingClientRect().top)"
    js("document.activeElement.blur(); [...document.querySelectorAll('#live a[href]')].at(-1).scrollIntoView({block: 'center'}); 1")
    time.sleep(0.3)
    stood = [js(place)]
    for _ in range(2):
        js("document.querySelector('header .refresh-toggle').click(); 1")
        time.sleep(0.3)
        stood.append(js(place))
    print(f"  what is read stands at {stood[0]}, with updates paused at {stood[1]}, and resumed at {stood[2]}")
    if max(stood) - min(stood) > 1:
        flag("overview", f"pausing the updates moved what is read: {stood}")
    call("Emulation.clearDeviceMetricsOverride")
    for language in ("en", "ja", "tr"):
        language_menu_closes(language)
        for scheme in ("light", "dark"):
            paused_view(language, scheme)
            narrow_rail(language, scheme)
    grid_under_its_headings("en", "light")
    grid_under_its_headings("tr", "dark")
    # what follows changes the data home under the pages: it comes last
    motion("light")
    motion("dark")
    live()
    ticket_grows()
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
