// kfk's own page script: the ticket drawer; the goals tree, which fetches what is opened and remembers it; and the
// grid's place while the server sorts and filters it.
// The pages work without it (every link leads somewhere); this makes them quicker to use.
(function () {
  'use strict';
  var drawer = document.getElementById('drawer'), body = document.getElementById('drawer-body');
  var wanted = false, opening = false, from = null;

  // ---- htmx makes what it puts into the page work (its links, its buttons) a moment after it is there: twenty
  // milliseconds by default, for transitions these pages do not have. A click in that moment followed the plain
  // link and left the page. No wait: what is new works from the moment it is shown.
  htmx.config.defaultSettleDelay = 0;

  // Hold automatic GETs for this tab (not for a new one). User requests, including pause/resume actions, still go
  // through. While they are held the toggle reads as on, and a notice above the page's title says so, with a button
  // that resumes them.
  var paused = false, liveToggle = document.querySelector('.refresh-toggle'), pausedNote = document.querySelector('.paused-note');
  // (a part that refreshes itself begins its trigger with "every": the word inside one is no sign of it, and a
  // field of the Settings page names a setting such as probe_every_s there)
  var polling = !!document.querySelector('[hx-trigger^="every "]');
  try { paused = sessionStorage.getItem('kfk-pause-updates') === '1'; } catch (_) { /* private mode */ }
  function updateToggle(button) {
    button.querySelector('span').textContent = paused ? button.dataset.play : button.dataset.pause;
    button.querySelector('use').setAttribute('href', paused ? '#icon-flight' : '#icon-paused');
  }
  function showPause() {
    document.querySelectorAll('.refresh-toggle').forEach(updateToggle);
    document.documentElement.classList.toggle('updates-paused', paused);
    pausedNote.hidden = !(paused && polling);
  }
  if (polling) liveToggle.hidden = false;
  showPause();
  function automatic(cfg) {
    return !cfg.triggeringEvent && cfg.elt && (cfg.elt.getAttribute('hx-trigger') || '').indexOf('every ') === 0;
  }
  document.addEventListener('click', function (e) {
    var resume = e.target.closest('[data-resume-updates]');
    if (!resume && !e.target.closest('.refresh-toggle')) return;
    paused = !resume && !paused;
    try { sessionStorage.setItem('kfk-pause-updates', paused ? '1' : '0'); } catch (_) { /* private mode */ }
    showPause();
    // the notice's button is gone with the notice: the keyboard goes on from the toggle that does the same
    if (resume) liveToggle.focus();
  });

  // ---- The rail of a wide window is as wide as its words, or as narrow as its icons. That is kept in a cookie, for
  // the server draws by it: the next page has its width from the start.
  var rail = document.querySelector('header.top'), railToggle = rail.querySelector('.rail-toggle');
  function showRail(narrow) {
    document.documentElement.classList.toggle('rail-narrow', narrow);
    railToggle.querySelector('span').textContent = narrow ? railToggle.dataset.expand : railToggle.dataset.collapse;
    railToggle.querySelector('use').setAttribute('href', narrow ? '#icon-widen' : '#icon-narrow');
  }
  function keepRail(narrow) { document.cookie = 'kfk_rail=' + (narrow ? 'narrow' : 'wide') + '; Path=/; Max-Age=31536000; SameSite=Lax'; }
  // (written again with every page: Safari forgets after a week what a script wrote into a cookie, whatever its age)
  if (document.documentElement.classList.contains('rail-narrow')) keepRail(true);
  railToggle.hidden = false;
  railToggle.addEventListener('click', function () {
    var narrow = !document.documentElement.classList.contains('rail-narrow');
    keepRail(narrow);
    showRail(narrow);
    beside();
  });
  // a page that the browser kept, and shows again when its reader goes back, is as it was left: the rail is not
  window.addEventListener('pageshow', function (e) { if (e.persisted) showRail(/(^|; )kfk_rail=narrow(;|$)/.test(document.cookie)); });
  // The word beside an icon stands at the icon's height, wherever the rail was scrolled to in a low window. It lies
  // over a little of the page: Escape takes it away, until the pointer or the keyboard comes to another icon.
  function beside() {
    rail.querySelectorAll(':is(a, button, summary):is(:hover, :focus-visible)').forEach(function (el) {
      var box = el.getBoundingClientRect();
      el.style.setProperty('--at', box.top + box.height / 2 + 'px');
    });
  }
  function control(el) { return el && el.closest('a, button, summary'); }
  rail.addEventListener('scroll', beside);
  window.addEventListener('resize', beside);
  ['mouseover', 'focusin'].forEach(function (name) {
    rail.addEventListener(name, function (e) {
      if (control(e.target) !== control(e.relatedTarget)) rail.classList.remove('hush');
      beside();
    });
  });
  document.addEventListener('keydown', function (e) { if (e.key === 'Escape') rail.classList.add('hush'); });

  // ---- a click with Command, Control, Shift or Option held belongs to the browser (a new tab, a new window, a
  // download): it must not reach the handler that would turn it into a request for the drawer
  document.addEventListener('click', function (e) {
    var link = e.target.closest && e.target.closest('a[hx-get]');
    if (link && (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey)) e.stopPropagation();
  }, true);

  // ---- what a button did is said in a notice: the parts that refresh themselves hold off for a while, so that it
  // can be read, and never refresh under a selection. And a part that is costly to rebuild (a tree with everything
  // open and thousands of tickets) is refreshed less often: no sooner than twenty times what its last rebuild took.
  var said = 0, calm = 0;
  window.kfkQuiet = function () { return Date.now() - said > 8000 && Date.now() >= calm && !window.getSelection().toString(); };
  // a tab in the background draws nothing, so the time until its next frame says nothing about the rebuild
  document.addEventListener('visibilitychange', function () { calm = 0; });

  // ---- the drawer: a click on a ticket fills it and gives it the focus; Escape or its × closes it and gives the
  // focus back to the link the ticket was opened from
  var motion = window.matchMedia('(prefers-reduced-motion: no-preference)');
  function fill(template, values) {
    return template.replace(/\{(\w+)\}/g, function (match, key) { return values[key] === undefined ? match : values[key]; });
  }
  function close() {
    if (drawer.hidden || drawer.classList.contains('closing')) return;
    wanted = opening = false;
    function finish() {
      wanted = opening = false;
      drawer.close();
      drawer.hidden = true;
      drawer.classList.remove('closing');
      body.replaceChildren();
      drawer.setAttribute('aria-label', drawer.dataset.name);
      document.getElementById('drawer-status').textContent = '';
      document.documentElement.classList.remove('drawer-open');
      // If the opener was replaced during a refresh, focus the replacement.
      var back = from && (from.link.isConnected ? from.link : (from.id && document.getElementById(from.id)) || document.querySelector('a[href="' + CSS.escape(from.href) + '"]'));
      (back || document.getElementById('main')).focus();
    }
    if (motion.matches) {
      drawer.classList.add('closing');
      setTimeout(finish, 120);
    } else {
      finish();
    }
  }
  drawer.addEventListener('cancel', function (e) { e.preventDefault(); close(); });
  // The language menu closes when a click lands elsewhere, and when the keyboard moves on to something outside it:
  // open, it would cover what the focus went to.
  var languages = document.querySelector('.languages');
  languages.addEventListener('focusout', function (e) {
    if (languages.open && e.relatedTarget && !languages.contains(e.relatedTarget)) languages.open = false;
  });
  document.addEventListener('click', function (e) {
    if (languages.open && !languages.contains(e.target)) languages.open = false;
    var link = e.target.closest('a[hx-target="#drawer-body"]');
    if (link && !e.metaKey && !e.ctrlKey && !e.shiftKey) {
      wanted = opening = true;
      if (!drawer.contains(link)) from = { link: link, id: link.id, href: link.getAttribute('href') };
    }
    if (e.target.closest('[data-drawer-close]')) close();
    var all = e.target.closest('[data-tree]');
    if (all && !e.metaKey && !e.ctrlKey && !e.shiftKey && !e.altKey) {
      e.preventDefault();
      fold(all.getAttribute('data-tree') === 'open');
    }
  });
  document.addEventListener('keydown', function (e) {
    if (e.key === 'Escape' && !drawer.hidden) { e.preventDefault(); close(); return; }
    if (e.key === 'Escape' && languages.open) {
      languages.open = false;
      languages.querySelector('summary').focus();
    }
    if (e.key === 'Tab' && drawer.open) {
      var links = stops(drawer).filter(function (el) { return !el.disabled && el.tabIndex >= 0 && el.checkVisibility(); });
      var first = links[0] || drawer, end = links[links.length - 1] || drawer;
      if (e.shiftKey && (document.activeElement === first || document.activeElement === drawer)) {
        e.preventDefault(); end.focus();
      } else if (!e.shiftKey && document.activeElement === end) {
        e.preventDefault(); first.focus();
      }
    }
  });

  // Enhance plain text blocks only when the browser can write to the clipboard.
  function copyControls(part) {
    if (!navigator.clipboard) return;
    var template = document.getElementById('copy-control');
    part.querySelectorAll('section.block > pre').forEach(function (pre) {
      var heading = pre.previousElementSibling;
      if (!heading || heading.matches('.copy')) return;
      var button = template.content.firstElementChild.cloneNode(true);
      button.setAttribute('aria-label', fill(button.dataset.copy, {field: heading.textContent}));
      pre.before(button);
    });
  }
  copyControls(document);
  document.addEventListener('click', async function (e) {
    var button = e.target.closest('button.copy');
    if (!button) return;
    var label = button.querySelector('span');
    var region = document.getElementById(drawer.contains(button) ? 'drawer-status' : 'live-status');
    try {
      await navigator.clipboard.writeText(button.nextElementSibling.textContent);
      var original = document.querySelector('#copy-control').content.querySelector('span').textContent;
      label.textContent = region.textContent = button.dataset.copied;
      button.setAttribute('data-success', '');
      button.querySelector('use').setAttribute('href', '#icon-done');
      setTimeout(function () {
        label.textContent = original;
        button.removeAttribute('data-success');
        button.querySelector('use').setAttribute('href', '#icon-copy');
      }, 1600);
    } catch (_) {
      label.textContent = region.textContent = button.dataset.failed;
    }
  });

  // ---- What a refresh changed. Polling replaces nodes: small summaries are compared, never a second copy of the
  // expanded tree. Whatever changed is tinted for about two seconds, and a count ticks to its new value. Only what
  // the reader needs to hear is said: a question that now waits for them (or no longer does), a ticket that is now
  // stuck or done. At most once in ten seconds; what comes in between is kept and said then. The meters of a node
  // move on every turn: they are shown, never said.
  var snapshots = new WeakMap();
  // On long trees, sample the rows around the viewport. A reader at ticket 4,000 gets the same
  // update feedback as a reader at the top, without reading the content of every expanded row.
  function watched(part) {
    var items = part.querySelectorAll('[data-watch]');
    if (items.length <= 256) return items;
    var box = part.getBoundingClientRect();
    var x = Math.max(0, Math.min(innerWidth - 1, box.left + box.width / 2));
    var y = Math.max(0, Math.min(innerHeight - 1, box.top + 1));
    var at = document.elementFromPoint(x, y);
    var row = at && at.closest('.row, .leaf, summary');
    var watch = row && (row.matches('[data-watch]') ? row : row.querySelector('[data-watch]'));
    var index = Array.prototype.indexOf.call(items, watch);
    var start = Math.max(0, index - 40);
    return Array.prototype.slice.call(items, start, start + 256);
  }
  // the number a watched element shows in large, if it has one: a lane's count, a card's figure
  function figure(el) { return el.matches('.count') ? el : el.querySelector(':scope > .stat-v'); }
  // `polled`: the part refreshed itself. What a refresh the reader asked for brings into view (a branch opened, the
  // whole tree expanded) is new to the page, not changed: it is not marked.
  function remember(part, polled) {
    var values = new Map(), disclosures = [], items = watched(part);
    Array.prototype.forEach.call(items, function (el) {
      var n = figure(el);
      values.set(el.dataset.watch, { text: el.dataset.value || el.textContent, lane: el.dataset.lane, need: el.dataset.need, figure: n ? n.textContent.trim() : null,
        bars: Array.from(el.querySelectorAll('.bar'), function (bar) { return bar.style.transform; }) });
    });
    part.querySelectorAll('details[id][open]:not([data-keep])').forEach(function (el) { disclosures.push(el.id); });
    // `whole`: every watched element was looked at, so one that is gone now is really gone
    snapshots.set(part, {values: values, disclosures: disclosures, polled: polled, whole: items.length === part.querySelectorAll('[data-watch]').length});
  }
  function mark(el) {
    var parts = el.matches('tr') ? Array.from(el.children) : [el];
    parts.forEach(function (p) { p.classList.add('changed'); });
    setTimeout(function () { parts.forEach(function (p) { p.classList.remove('changed'); }); }, motion.matches ? 2100 : 2000);
  }
  // A whole number written as the page writes it (1,234 or 1.234), not a short form (55k, 1.2万) nor a share.
  function integer(text) { return /^\d[\d.,\s]*$/.test(text) ? parseInt(text.replace(/\D/g, ''), 10) : NaN; }
  function tick(holder, was) {
    var to = holder.textContent.trim(), from = integer(was), end = integer(to);
    if (isNaN(from) || isNaN(end) || from === end) return;
    var format = new Intl.NumberFormat(document.documentElement.lang), began = performance.now();
    (function step(now) {
      var k = Math.min(1, (now - began) / 280);
      if (k < 1 && holder.isConnected) {
        holder.textContent = format.format(Math.round(from + (end - from) * (1 - Math.pow(1 - k, 3))));
        requestAnimationFrame(step);
      } else {
        holder.textContent = to; // as the page wrote it
      }
    })(began);
  }
  var news = new Map(), spoken = -1e9, speaking = 0, SAID = { needs: 1, stuck: 1, done: 1 };
  function tell(label, kind) {
    news.delete(label);
    news.set(label, kind); // the latest word on a ticket is the one said
    if (!speaking) speaking = setTimeout(speak, Math.max(0, spoken + 10000 - Date.now()));
  }
  function speak() {
    speaking = 0;
    var region = document.getElementById('live-status'), by = {}, list = new Intl.ListFormat(document.documentElement.lang);
    news.forEach(function (kind, label) { (by[kind] = by[kind] || []).push(label); });
    news.clear();
    var text = ['needs', 'answered', 'stuck', 'done'].filter(function (k) { return by[k]; }).map(function (k) { return fill(region.dataset[k], {items: list.format(by[k])}); }).join(' ');
    if (!text) return;
    // with the drawer open, the rest of the page is out of reach (also for a screen reader): it is said in there
    (drawer.open ? document.getElementById('drawer-status') : region).textContent = text;
    spoken = Date.now();
  }
  function changes(part) {
    var before = snapshots.get(part);
    if (!before) return;
    snapshots.delete(part);
    before.disclosures.forEach(function (id) {
      var el = document.getElementById(id);
      if (el && part.contains(el)) el.open = true;
    });
    Array.prototype.forEach.call(watched(part), function (el) {
      var key = el.dataset.watch, old = before.values.get(key);
      before.values.delete(key);
      if (old && old.text === (el.dataset.value || el.textContent)) return;
      if (old || before.polled) mark(el);
      if (old && el.dataset.lane && el.dataset.lane !== old.lane && SAID[el.dataset.lane]) tell(key, el.dataset.lane);
      if (!old && el.dataset.need) tell(el.dataset.need, 'needs');
      if (!old || !motion.matches) return;
      var n = figure(el);
      if (n && old.figure !== null) tick(n, old.figure);
      el.querySelectorAll('.bar').forEach(function (bar, index) {
        if (old.bars[index] && old.bars[index] !== bar.style.transform) {
          bar.animate([{transform: old.bars[index]}, {transform: bar.style.transform}], {duration: 160, easing: 'ease-out'});
        }
      });
    });
    if (before.whole) before.values.forEach(function (old) { if (old.need) tell(old.need, 'answered'); });
  }
  // the pulse beside the agents at work keeps its beat when a refresh puts a new one in its place
  function beat(part) { part.querySelectorAll('.pulse').forEach(function (p) { p.style.setProperty('--beat', -(Date.now() % 2400) + 'ms'); }); }
  beat(document);

  var swaps = new WeakMap(), last = {};
  // what the keyboard can be on, in the order of the page
  function stops(part) { return [].slice.call(part.querySelectorAll('a[href], button, summary, input, select, textarea, [tabindex]:not([tabindex="-1"])')); }
  document.body.addEventListener('htmx:beforeSwap', function (e) {
    var into = e.detail.target, status = e.detail.xhr.status, cfg = e.detail.requestConfig || {};
    if (paused && automatic(cfg)) { e.detail.shouldSwap = false; return; }
    var began = 0;
    var polled = into.id && (into.getAttribute('hx-trigger') || '').indexOf('every ') === 0;
    // An answer for the tree as it was before a ticket was opened or closed is not shown: it would undo what the
    // reader just did. The tree is asked for again, as it is now.
    if (root && into === root && cfg.kfkTree !== undefined && cfg.kfkTree !== now()) {
      e.detail.shouldSwap = false;
      refresh();
      return;
    }
    if (polled && status === 200) {
      // a part that refreshes itself and got word for word what it shows already is left alone: nothing is rebuilt,
      // however much there is of it
      if (last[into.id] === e.detail.serverResponse) { e.detail.shouldSwap = false; return; }
      last[into.id] = e.detail.serverResponse;
      began = document.hidden ? 0 : performance.now();
      remember(into, automatic(cfg));
    } else if (into === body && !opening && wanted) {
      remember(into, automatic(cfg));
    } else if (polled) {
      delete last[into.id]; // whatever is shown there after this (a refusal, say), the next refresh is to replace it
    }
    // where the keyboard is, if it is inside what is about to be replaced
    // by its name where it has one; else by its place among what can be operated there (a link in a table that is
    // rebuilt every few seconds has no name of its own)
    var on = document.activeElement, inside = on && into.contains(on);

    var wrap = into.id === 'grid-part' && into.querySelector('.gridwrap');
    swaps.set(e.detail.xhr, {
      began: began, focused: inside && on.id ? on.id : null,
      spot: inside && !on.id ? stops(into).indexOf(on) : -1, inDrawer: into === body && inside,
      place: wrap ? { left: wrap.scrollLeft, top: wrap.scrollTop, rows: wrap.querySelectorAll('tbody tr').length } : null
    });
    // a refusal (403) or a ticket that is gone (404) is said where the button or the link was. A refresh that
    // failed is not: the page keeps what it showed
    if (status >= 400 && (cfg.verb === 'post' || (into === body && wanted))) { e.detail.shouldSwap = true; e.detail.isError = false; }
    // an answer that arrives after the drawer was closed is not shown
    if (into === body && !wanted) e.detail.shouldSwap = false;
    // A browser that scrolls along when something above grows holds on to what has the keyboard. The swap puts another
    // element in its place, and the page would jump by as much as it could: the browser is told to leave this part out
    // of it. Only for the swap: at other times the part is what keeps the reader's place, when the note on paused
    // updates comes above it, say.
    if (inside && e.detail.shouldSwap) into.style.overflowAnchor = 'none';
  });
  document.body.addEventListener('htmx:afterSwap', function (e) {
    var into = e.detail.target, previous = swaps.get(e.detail.xhr) || {};
    swaps.delete(e.detail.xhr);
    if (into.style.overflowAnchor) requestAnimationFrame(function () { requestAnimationFrame(function () { into.style.overflowAnchor = ''; }); });
    changes(into);
    beat(into);
    copyControls(into);
    if (previous.began) {
      var since = previous.began;
      requestAnimationFrame(function () { if (!document.hidden) calm = Date.now() + Math.min(60000, 20 * (performance.now() - since)); });
    }
    if (into.querySelector && into.querySelector('.notice')) said = Date.now();
    // what a press on the Settings page came to is said in a place that stays, so that a screen reader hears it (a
    // value that was not taken is an alert, and says itself)
    var made = into.id === 'settings' && into.querySelector('.notice:not(.bad)');
    if (made) document.getElementById('live-status').textContent = made.textContent;
    if (into === body) {
      var item = body.querySelector('.item'), title = item && item.querySelector('h2');
      var bar = body.querySelector('.item[data-label] .item-head');
      if (bar) {
        var toggle = liveToggle.cloneNode(true);
        toggle.id = 'drawer-refresh';
        toggle.hidden = false;
        bar.querySelector('[data-drawer-close]').before(toggle);
      }
      drawer.hidden = false;
      if (!drawer.open) drawer.showModal();
      document.documentElement.classList.add('drawer-open');
      // the drawer is named after the ticket in it, and a ticket that was asked for gives it the focus: a screen
      // reader says what opened, and the next Tab is inside it. Not when the drawer only refreshed itself.
      drawer.setAttribute('aria-label', item && item.dataset.label ? fill(drawer.dataset.named, {ticket: item.dataset.label, title: title ? title.textContent : ''}) : drawer.dataset.name);
      if (opening) { opening = false; previous.focused = null; previous.spot = -1; previous.inDrawer = false; drawer.focus({ preventScroll: true }); }
    } else {
      settle(into);
    }
    if (into.id === 'grid-part') grid(into, e.detail.xhr, previous);
    // put the keyboard back where it was: only now, since a row inside a ticket that had not been opened again yet
    // could not take the focus. Something in the drawer that has no name to be found by again: the drawer itself.
    var back = (previous.focused && document.getElementById(previous.focused)) || (previous.spot >= 0 && stops(into)[previous.spot]) || null;
    if (drawer.open && into !== body) return;
    if (back && document.activeElement !== back) back.focus({ preventScroll: true });
    else if (!back && previous.inDrawer && !drawer.contains(document.activeElement)) drawer.focus({ preventScroll: true });
  });
  // a request that failed: a ticket that was asked for is no longer on its way, and a fetch for the tree can be
  // tried again by closing and opening
  ['htmx:responseError', 'htmx:sendError', 'htmx:timeout'].forEach(function (name) {
    document.body.addEventListener(name, function (e) {
      var t = e.detail.target;
      if (t === body) opening = false;
      if (t && t.removeAttribute) t.removeAttribute('data-loading');
    });
  });
  // What a press on the Settings page came to is said by a change of the place that stays, and a sentence that
  // stands there already would be no change: two presses that are answered alike would be said once. So the place
  // is emptied as a press is sent.
  document.body.addEventListener('htmx:beforeRequest', function (e) {
    if (e.detail.target && e.detail.target.id === 'settings') document.getElementById('live-status').textContent = '';
  });
  // A press that got no answer (the web view was stopped, or the machine was asleep) says so where it was made: in the
  // row of its setting, or among the buttons of its ticket. Nothing else on the page shows that the web view is gone.
  document.body.addEventListener('htmx:sendError', function (e) {
    var from = e.detail.elt, near = from && from.closest && from.closest('#settings tr, .acts');
    if (!near || (e.detail.requestConfig || {}).verb !== 'post') return;
    var old = near.querySelector('.notice'), note = document.createElement('p'), part = near.closest('[id][hx-trigger]');
    if (old) old.remove();
    note.className = 'notice bad';
    note.setAttribute('role', 'alert');
    (near.querySelector('td.value') || near).appendChild(note);
    note.textContent = near.closest('[data-unreachable]').dataset.unreachable;
    // it stands for a while like any notice, and goes with the next refresh, though that brings nothing else new
    said = Date.now();
    if (part) delete last[part.id];
  });

  // ---- the grid: the server sorts, filters and cuts; here the reader keeps their place
  function updateAddress(url) {
    var current = new URL(location.href);
    if (current.searchParams.has('lang')) url.searchParams.set('lang', document.documentElement.lang);
    history.replaceState(history.state, '', url);
    languages.querySelectorAll('a[hreflang]').forEach(function (link) {
      var target = new URL(url);
      target.searchParams.set('lang', link.hreflang);
      link.href = target.href;
    });
  }
  function grid(part, xhr, previous) {
    var place = previous.place;
    // the address follows the view, as the server says it; not through htmx's own history, which would keep a copy
    // of the whole page for every step
    var at = xhr && xhr.getResponseHeader('X-Kfk-Address'), count = part.querySelector('[data-count]'), status = document.getElementById('grid-count');
    var current = new URL(location.href), nextAddress = new URL(at || current.href, current);
    var sameFilter = ['q', 'lane'].every(function (key) { return current.searchParams.get(key) === nextAddress.searchParams.get(key); });
    if (at) updateAddress(nextAddress);
    // how many there are is said in a place that stays, so that a screen reader hears it change
    if (count && status) status.textContent = count.getAttribute('data-count');
    var wrap = part.querySelector('.gridwrap'), rows = wrap && wrap.querySelectorAll('tbody tr');
    if (wrap && place) {
      wrap.scrollLeft = place.left;
      if (sameFilter) wrap.scrollTop = place.top;
      if (sameFilter && rows.length > place.rows) {
        // More rows in the same order: the keyboard can continue at the first new row.
        var next = rows[place.rows].querySelector('a');
        if (next && (previous.focused === 'grid-more' || previous.focused === 'grid-all')) { previous.focused = null; previous.spot = -1; next.focus({ preventScroll: true }); }
      }
    }
  }

  // ---- the tree: which tickets are open is remembered for this tab and said with every request for the tree, so
  // that the server sends what is open and no more. `all`: everything is open but `ids`; else only `ids` are.
  var KEY = 'kfk-tree', root = document.querySelector('[data-tree-root]');
  var tree = { all: false, ids: {} };
  try {
    var kept = JSON.parse(sessionStorage.getItem(KEY));
    if (kept && kept.ids && typeof kept.ids === 'object') tree = { all: !!kept.all, ids: kept.ids };
  } catch (x) { /* nothing kept, or private mode */ }
  function save() { try { sessionStorage.setItem(KEY, JSON.stringify(tree)); } catch (x) { /* private mode */ } }
  function isOpen(label) { return tree.all !== !!tree.ids[label]; }
  // what is open, as a request says it (`open`, `shut`) and as one word to compare
  function asks() { var ids = Object.keys(tree.ids).join(','); return tree.all ? { open: '*', shut: ids } : { open: ids, shut: '' }; }
  function now() { var a = asks(); return a.open + '|' + a.shut; }
  // each request for the tree is its own element's, so that one does not push another out of htmx's queue
  function refresh() { delete last[root.id]; htmx.ajax('GET', root.getAttribute('hx-get'), { source: root, target: root, event: new Event('kfk-tree'), swap: 'innerHTML' }); }
  function fold(wide) { tree = { all: wide, ids: {} }; save(); refresh(); }
  // after a part of the tree was replaced: a ticket opened or closed while the answer was on its way stays as it
  // was left
  function settle(part) {
    if (!root || !root.contains(part)) return;
    if (part.hasAttribute('data-kids')) { part.removeAttribute('data-kids'); part.removeAttribute('data-loading'); delete last[root.id]; }
    part.querySelectorAll('details[data-keep]').forEach(function (d) { var want = isOpen(d.id.slice(2)); if (d.open !== want) d.open = want; });
  }
  document.body.addEventListener('htmx:configRequest', function (e) {
    if (paused && automatic(e.detail)) { e.preventDefault(); return; }
    e.detail.headers['X-Kfk-Language'] = document.documentElement.lang;
    var path = e.detail.path || '', a = asks();
    if (path.indexOf('/part/goals') !== 0 && path.indexOf('/part/kids/') !== 0) return;
    if (a.open) e.detail.parameters.open = a.open;
    if (a.shut) e.detail.parameters.shut = a.shut;
    e.detail.kfkTree = now(); // what this request asked for, to know its answer by
  });
  document.addEventListener('toggle', function (e) {
    var d = e.target;
    if (!root || !d.matches || !d.matches('details[data-keep]')) return;
    var label = d.id.slice(2), kids = d.querySelector(':scope > ul[data-kids]');
    if (isOpen(label) !== d.open) {
      if (tree.ids[label]) delete tree.ids[label]; else tree.ids[label] = 1;
      save();
      delete last[root.id];
    }
    // what it holds is fetched the first time it is opened; until it is there, a link says so
    if (d.open && kids && !kids.hasAttribute('data-loading')) {
      kids.setAttribute('data-loading', '');
      htmx.ajax('GET', '/part/kids/' + encodeURIComponent(label), { source: kids, target: kids, swap: 'innerHTML' });
    }
  }, true);
  if (root) {
    var asked = new URLSearchParams(location.search);
    if (asked.has('open')) {
      // an address that says what is open (a link followed without this script, or one passed on) is taken over
      // and made plain again: from here on this tab remembers
      tree = { all: asked.get('open') === '*', ids: {} };
      (asked.get(tree.all ? 'shut' : 'open') || '').split(',').forEach(function (l) { if (l && l !== '*') tree.ids[l] = 1; });
      save();
      var url = new URL(location.href);
      url.searchParams.delete('open');
      url.searchParams.delete('shut');
      updateAddress(url);
    } else if (tree.all || Object.keys(tree.ids).length) {
      // The tab remembers what was open, and the page came with everything closed. The tree is shown when it is as
      // it was left, so that it does not appear closed and then jump open under the reader's hand; in any case after
      // three seconds.
      var show = function () { root.style.visibility = ''; };
      root.style.visibility = 'hidden';
      root.addEventListener('htmx:afterSwap', show, { once: true });
      setTimeout(show, 3000);
      document.addEventListener('DOMContentLoaded', refresh);
    }
  }
})();
