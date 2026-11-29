// kfk's own page script: the ticket drawer, the goals tree that stays open across refreshes, and the grid.
// The pages work without it (every ticket link leads to the ticket's page); this makes them quicker to use.
(function () {
  'use strict';
  var drawer = document.getElementById('drawer'), body = document.getElementById('drawer-body');
  var wanted = false, from = null;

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
      wanted = true;
      if (!drawer.contains(link)) from = link.getAttribute('href');
    }
    if (e.target.closest('[data-drawer-close]')) close();
    var tree = e.target.closest('[data-tree]');
    if (tree) fold(tree.getAttribute('data-tree') === 'open');
  });
  document.addEventListener('keydown', function (e) {
    if (e.key === 'Escape' && !drawer.hidden) close();
  });
  document.body.addEventListener('htmx:beforeSwap', function (e) {
    var into = e.detail.target, bad = e.detail.xhr.status >= 400;
    // a refusal (403) or a ticket that is gone (404) is said where the button or the link was: in the drawer, or
    // in the live part of a ticket's own page
    if (bad && (into === body || into.id === 'live')) { e.detail.shouldSwap = true; e.detail.isError = false; }
    // an answer that arrives after the drawer was closed is not shown
    if (into === body && !wanted) e.detail.shouldSwap = false;
  });
  document.body.addEventListener('htmx:afterSwap', function (e) {
    if (e.detail.target === body) {
      drawer.hidden = false;
      document.documentElement.classList.add('drawer-open');
    } else {
      restore(e.detail.target);
    }
  });

  // ---- the tree: which tickets are open is remembered for this tab, across refreshes of the page's content
  var KEY = 'kfk-open';
  var open = {};
  try { open = JSON.parse(sessionStorage.getItem(KEY) || '{}'); } catch (x) { open = {}; }
  function save() { try { sessionStorage.setItem(KEY, JSON.stringify(open)); } catch (x) { /* private mode */ } }
  function restore(root) {
    (root || document).querySelectorAll('details[data-keep]').forEach(function (d) { d.open = !!open[d.id]; });
  }
  function fold(wide) {
    document.querySelectorAll('details[data-keep]').forEach(function (d) { d.open = wide; if (wide) open[d.id] = 1; else delete open[d.id]; });
    save();
  }
  document.addEventListener('toggle', function (e) {
    var d = e.target;
    if (!d.matches || !d.matches('details[data-keep]')) return;
    if (d.open) open[d.id] = 1; else delete open[d.id];
    save();
  }, true);
  restore(document);

  // ---- the grid: click a heading to sort, type to filter
  var grid = document.querySelector('table[data-grid]');
  if (grid) {
    var rows = Array.prototype.slice.call(grid.tBodies[0].rows);
    var box = document.querySelector('[data-grid-filter]'), count = document.querySelector('[data-grid-count]');
    var key = function (row, i) {
      var c = row.cells[i], k = c.getAttribute('data-sort');
      return k !== null ? k : c.textContent.trim().toLowerCase();
    };
    grid.tHead.addEventListener('click', function (e) {
      var b = e.target.closest('[data-sort-by]');
      if (!b) return;
      var th = b.parentNode, i = th.cellIndex, down = th.getAttribute('aria-sort') === 'ascending';
      var num = th.classList.contains('num') || rows.every(function (r) { return /^-?\d*$/.test(key(r, i)); });
      rows.sort(function (a, z) {
        var x = key(a, i), y = key(z, i);
        var d = num ? (parseFloat(x) || 0) - (parseFloat(y) || 0) : (x < y ? -1 : x > y ? 1 : 0);
        return down ? -d : d;
      });
      Array.prototype.forEach.call(grid.tHead.rows[0].cells, function (c) { c.setAttribute('aria-sort', 'none'); });
      th.setAttribute('aria-sort', down ? 'descending' : 'ascending');
      rows.forEach(function (r) { grid.tBodies[0].appendChild(r); });
    });
    var filter = function () {
      var words = box.value.toLowerCase().split(/\s+/).filter(Boolean), shown = 0;
      rows.forEach(function (r) {
        var text = r.textContent.toLowerCase();
        var ok = words.every(function (w) { return text.indexOf(w) >= 0; });
        r.hidden = !ok;
        if (ok) shown++;
      });
      count.textContent = shown === rows.length ? rows.length + ' tickets' : shown + ' of ' + rows.length + ' tickets';
    };
    box.addEventListener('input', filter);
    if (box.value) filter();
  }
})();
