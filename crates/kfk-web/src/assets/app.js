// kfk's own page script: the ticket drawer, and the goals tree, which fetches what is opened and remembers it.
// The pages work without it (every link leads somewhere); this makes them quicker to use.
(function () {
  'use strict';
  var drawer = document.getElementById('drawer'), body = document.getElementById('drawer-body');
  var wanted = false, from = null, opening = false;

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

  // ---- the drawer: a click on a ticket fills it; Escape or its × closes it and gives the focus back
  function close() {
    wanted = false;
    drawer.hidden = true;
    body.innerHTML = '';
    document.documentElement.classList.remove('drawer-open');
    var back = from && document.querySelector('a[href="' + from + '"]');
    if (back) back.focus();
  }
  document.addEventListener('click', function (e) {
    var link = e.target.closest('a[hx-target="#drawer-body"]');
    if (link && !e.metaKey && !e.ctrlKey && !e.shiftKey) {
      wanted = opening = true;
      if (!drawer.contains(link)) from = link.getAttribute('href');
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
  var focused = null, last = {};
  document.body.addEventListener('htmx:beforeSwap', function (e) {
    var into = e.detail.target, bad = e.detail.xhr.status >= 400;
    // a part that refreshes itself and got word for word what it shows already is left alone: nothing is rebuilt,
    // however much there is of it
    if (into.id && e.detail.xhr.status === 200 && (into.getAttribute('hx-trigger') || '').indexOf('every') >= 0) {
      if (last[into.id] === e.detail.serverResponse) { e.detail.shouldSwap = false; return; }
      last[into.id] = e.detail.serverResponse;
      began = performance.now();
    }
    // where the keyboard is, if it is inside what is about to be replaced
    var on = document.activeElement;
    focused = on && on.id && into.contains(on) ? on.id : null;
    var pressed = e.detail.requestConfig && e.detail.requestConfig.verb === 'post';
    // a refusal (403) or a ticket that is gone (404) is said where the button or the link was. A refresh that
    // failed is not: the page keeps what it showed
    if (bad && (pressed || (into === body && wanted))) { e.detail.shouldSwap = true; e.detail.isError = false; }
    // an answer that arrives after the drawer was closed is not shown
    if (into === body && !wanted) e.detail.shouldSwap = false;
  });
  document.body.addEventListener('htmx:afterSwap', function (e) {
    if (began) {
      var since = began;
      began = 0;
      requestAnimationFrame(function () { calm = Date.now() + Math.min(60000, 20 * (performance.now() - since)); });
    }
    if (e.detail.target.querySelector && e.detail.target.querySelector('.notice')) said = Date.now();
    if (e.detail.target === body) {
      drawer.hidden = false;
      document.documentElement.classList.add('drawer-open');
      // a ticket that was asked for: the focus goes to the drawer, so that a screen reader says what opened and the
      // next Tab is inside it. Not when the drawer only refreshed itself.
      if (opening) { opening = false; focused = null; drawer.focus({ preventScroll: true }); }
    } else {
      settle(e.detail.target);
    }
    // put the keyboard back where it was: only now, since a row inside a ticket that had not been opened again yet
    // could not take the focus
    var back = focused && document.getElementById(focused);
    if (back && document.activeElement !== back) back.focus({ preventScroll: true });
    focused = null;
  });

  // ---- the tree: which tickets are open is remembered for this tab and said with every request for the tree, so
  // that the server sends what is open and no more. `all`: everything is open but `ids`; else only `ids` are.
  var KEY = 'kfk-tree', root = document.querySelector('[data-tree-root]');
  var tree = { all: false, ids: {} };
  try { tree = JSON.parse(sessionStorage.getItem(KEY)) || tree; } catch (x) { /* nothing kept, or private mode */ }
  function save() { try { sessionStorage.setItem(KEY, JSON.stringify(tree)); } catch (x) { /* private mode */ } }
  function isOpen(label) { return tree.all !== !!tree.ids[label]; }
  function refresh() { delete last[root.id]; htmx.ajax('GET', root.getAttribute('hx-get'), { target: root, swap: 'innerHTML' }); }
  function fold(wide) { tree = { all: wide, ids: {} }; save(); refresh(); }
  // after a part of the tree was replaced: a ticket opened or closed while the answer was on its way stays as it
  // was left
  function settle(part) {
    if (!root || !root.contains(part)) return;
    if (part.hasAttribute('data-kids')) { part.removeAttribute('data-kids'); part.removeAttribute('data-loading'); delete last[root.id]; }
    part.querySelectorAll('details[data-keep]').forEach(function (d) { var want = isOpen(d.id.slice(2)); if (d.open !== want) d.open = want; });
  }
  document.body.addEventListener('htmx:configRequest', function (e) {
    var path = e.detail.path || '';
    if (path.indexOf('/part/goals') !== 0 && path.indexOf('/part/kids/') !== 0) return;
    var ids = Object.keys(tree.ids).join(',');
    if (tree.all) { e.detail.parameters.open = '*'; if (ids) e.detail.parameters.shut = ids; }
    else if (ids) e.detail.parameters.open = ids;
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
      htmx.ajax('GET', '/part/kids/' + encodeURIComponent(label), { target: kids, swap: 'innerHTML' });
    }
  }, true);
  // a fetch that failed can be tried again by closing and opening
  ['htmx:responseError', 'htmx:sendError', 'htmx:timeout'].forEach(function (name) {
    document.body.addEventListener(name, function (e) { var t = e.detail.target; if (t && t.removeAttribute) t.removeAttribute('data-loading'); });
  });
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
