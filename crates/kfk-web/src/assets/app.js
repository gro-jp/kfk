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

  // ---- a click with Command, Control, Shift or Option held belongs to the browser (a new tab, a new window, a
  // download): it must not reach the handler that would turn it into a request for the drawer
  document.addEventListener('click', function (e) {
    var link = e.target.closest && e.target.closest('a[hx-get]');
    if (link && (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey)) e.stopPropagation();
  }, true);

  // ---- what a button did is said in a notice: the parts that refresh themselves hold off for a while, so that it
  // can be read, and never refresh under a selection. And a part that is costly to rebuild (a tree with everything
  // open and thousands of tickets) is refreshed less often: no sooner than twenty times what its last rebuild took.
  var said = 0, calm = 0, began = 0;
  window.kfkQuiet = function () { return Date.now() - said > 8000 && Date.now() >= calm && !window.getSelection().toString(); };
  // a tab in the background draws nothing, so the time until its next frame says nothing about the rebuild
  document.addEventListener('visibilitychange', function () { calm = 0; began = 0; });

  // ---- the drawer: a click on a ticket fills it and gives it the focus; Escape or its × closes it and gives the
  // focus back to the link the ticket was opened from
  function close() {
    wanted = opening = false;
    drawer.hidden = true;
    body.innerHTML = '';
    drawer.setAttribute('aria-label', 'Ticket detail');
    document.documentElement.classList.remove('drawer-open');
    // if the page has replaced that link since, the one that took its place
    var back = from && (document.contains(from.link) ? from.link : (from.id && document.getElementById(from.id)) || document.querySelector('a[href="' + from.href + '"]'));
    if (back) back.focus();
  }
  document.addEventListener('click', function (e) {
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
    if (e.key === 'Escape' && !drawer.hidden) close();
  });

  var focused = null, spot = -1, inDrawer = false, last = {}, place = null;
  // what the keyboard can be on, in the order of the page
  function stops(part) { return [].slice.call(part.querySelectorAll('a[href], button, summary, input, select, textarea')); }
  document.body.addEventListener('htmx:beforeSwap', function (e) {
    var into = e.detail.target, status = e.detail.xhr.status, cfg = e.detail.requestConfig || {};
    var polled = into.id && (into.getAttribute('hx-trigger') || '').indexOf('every') >= 0;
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
    } else if (polled) {
      delete last[into.id]; // whatever is shown there after this (a refusal, say), the next refresh is to replace it
    }
    // where the keyboard is, if it is inside what is about to be replaced
    // by its name where it has one; else by its place among what can be operated there (a link in a table that is
    // rebuilt every few seconds has no name of its own)
    var on = document.activeElement, inside = on && into.contains(on);
    focused = inside && on.id ? on.id : null;
    spot = inside && !on.id ? stops(into).indexOf(on) : -1;
    inDrawer = into === body && body.contains(on);
    var wrap = into.id === 'grid-part' && into.querySelector('.gridwrap');
    place = wrap ? { left: wrap.scrollLeft, top: wrap.scrollTop, rows: wrap.querySelectorAll('tbody tr').length } : null;
    // a refusal (403) or a ticket that is gone (404) is said where the button or the link was. A refresh that
    // failed is not: the page keeps what it showed
    if (status >= 400 && (cfg.verb === 'post' || (into === body && wanted))) { e.detail.shouldSwap = true; e.detail.isError = false; }
    // an answer that arrives after the drawer was closed is not shown
    if (into === body && !wanted) e.detail.shouldSwap = false;
  });
  document.body.addEventListener('htmx:afterSwap', function (e) {
    var into = e.detail.target;
    if (began) {
      var since = began;
      began = 0;
      requestAnimationFrame(function () { if (!document.hidden) calm = Date.now() + Math.min(60000, 20 * (performance.now() - since)); });
    }
    if (into.querySelector && into.querySelector('.notice')) said = Date.now();
    if (into === body) {
      var item = body.querySelector('.item'), title = item && item.querySelector('h2');
      drawer.hidden = false;
      document.documentElement.classList.add('drawer-open');
      // the drawer is named after the ticket in it, and a ticket that was asked for gives it the focus: a screen
      // reader says what opened, and the next Tab is inside it. Not when the drawer only refreshed itself.
      drawer.setAttribute('aria-label', 'Ticket detail' + (item && item.getAttribute('data-label') ? ': ' + item.getAttribute('data-label') + (title ? ' ' + title.textContent : '') : ''));
      if (opening) { opening = false; focused = null; spot = -1; inDrawer = false; drawer.focus({ preventScroll: true }); }
    } else {
      settle(into);
    }
    if (into.id === 'grid-part') grid(into, e.detail.xhr);
    // put the keyboard back where it was: only now, since a row inside a ticket that had not been opened again yet
    // could not take the focus. Something in the drawer that has no name to be found by again: the drawer itself.
    var back = (focused && document.getElementById(focused)) || (spot >= 0 && stops(into)[spot]) || null;
    if (back && document.activeElement !== back) back.focus({ preventScroll: true });
    else if (!back && inDrawer && !drawer.contains(document.activeElement)) drawer.focus({ preventScroll: true });
    focused = null;
    spot = -1;
    inDrawer = false;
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

  // ---- the grid: the server sorts, filters and cuts; here the reader keeps their place
  function grid(part, xhr) {
    // the address follows the view, as the server says it; not through htmx's own history, which would keep a copy
    // of the whole page for every step
    var at = xhr && xhr.getResponseHeader('X-Kfk-Address'), count = part.querySelector('[data-count]'), status = document.getElementById('grid-count');
    if (at) history.replaceState(history.state, '', at);
    // how many there are is said in a place that stays, so that a screen reader hears it change
    if (count && status) status.textContent = count.getAttribute('data-count');
    var wrap = part.querySelector('.gridwrap'), rows = wrap && wrap.querySelectorAll('tbody tr');
    if (wrap && place) {
      wrap.scrollLeft = place.left;
      if (rows.length > place.rows) {
        // more rows in the same order: the table stays where it was, and the keyboard goes on with the first new row
        wrap.scrollTop = place.top;
        var next = rows[place.rows].querySelector('a');
        if (next && (focused === 'grid-more' || focused === 'grid-all')) { focused = null; next.focus({ preventScroll: true }); }
      }
    }
    place = null;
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
  function refresh() { delete last[root.id]; htmx.ajax('GET', root.getAttribute('hx-get'), { source: root, target: root, swap: 'innerHTML' }); }
  function fold(wide) { tree = { all: wide, ids: {} }; save(); refresh(); }
  // after a part of the tree was replaced: a ticket opened or closed while the answer was on its way stays as it
  // was left
  function settle(part) {
    if (!root || !root.contains(part)) return;
    if (part.hasAttribute('data-kids')) { part.removeAttribute('data-kids'); part.removeAttribute('data-loading'); delete last[root.id]; }
    part.querySelectorAll('details[data-keep]').forEach(function (d) { var want = isOpen(d.id.slice(2)); if (d.open !== want) d.open = want; });
  }
  document.body.addEventListener('htmx:configRequest', function (e) {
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
      history.replaceState(null, '', location.pathname + location.hash);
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
