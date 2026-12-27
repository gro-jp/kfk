// kfk: the page of several terminals. The list of nodes refreshes itself. The tiles beside it are this script's: each
// is a copy of the template that stands in the list beside its node, so a refresh of the list never touches one.
(function () {
  'use strict';
  var list = document.getElementById('live'), pane = document.querySelector('.terms-pane'), whole = document.querySelector('.terms');
  if (!list || !pane) return;
  var grid = pane.querySelector('.terms-grid'), none = pane.querySelector('.terms-none'), news = pane.querySelector('.terms-news');
  var KEY = 'kfk-terminals', open = new Map();
  var LASTED = 5000, TRIES = 3;

  function picks() { return Array.from(list.querySelectorAll('input[type="checkbox"]')); }
  function saved() { try { return JSON.parse(sessionStorage.getItem(KEY)) || []; } catch (e) { return []; } }
  // the boxes say what is open, also after a refresh of the list has drawn them anew; and the tab remembers it
  function mark() {
    picks().forEach(function (b) { b.checked = open.has(b.value); });
    none.hidden = open.size > 0;
    try { sessionStorage.setItem(KEY, JSON.stringify(Array.from(open.keys()))); } catch (e) { /* private mode */ }
  }

  // Tiles stand in the order of the list. They are all in their places, and the page is as it stays, before the first of
  // them connects: a node is given the size it keeps.
  function show(seats) {
    var order = picks().map(function (b) { return b.value; });
    var fresh = order.filter(function (seat) { return seats.indexOf(seat) >= 0 && !open.has(seat); });
    fresh.forEach(function (seat) {
      var tile = document.importNode(list.querySelector('template[data-tile="' + seat + '"]').content, true).querySelector('.tile');
      var next = order.slice(order.indexOf(seat) + 1).find(function (s) { return open.has(s); });
      grid.insertBefore(tile, next ? open.get(next).tile : null);
      open.set(seat, { tile: tile, term: null, since: 0, tries: TRIES });
      tile.querySelector('[data-term-close]').addEventListener('click', function () {
        hide([seat]);
        // (the list has no boxes once terminals are turned off)
        (document.getElementById('pick-' + seat) || document.getElementById('main')).focus();
      });
    });
    mark();
    // (twice: the first can bring or take away a scroll bar that takes room)
    lay();
    lay();
    fresh.forEach(function (seat) {
      var o = open.get(seat);
      o.term = window.kfkTerm.start(o.tile, function (what) {
        if (what === 'uncovered') { layAll(); return; }
        if (what === 'connected') o.since = performance.now();
        if (what === 'disconnected') o.tries = performance.now() - o.since > LASTED ? TRIES : 0;
        tell(seat, what);
      });
    });
  }
  function hide(seats) {
    var leaving = null;
    seats.forEach(function (seat) {
      var gone = open.get(seat);
      if (!gone) return;
      open.delete(seat);
      heard.delete(seat);
      leaving = gone.term.stop() || leaving;
      gone.tile.remove();
    });
    mark();
    // (one that had the browser's own full screen: the window comes back first, so that the others get one new size)
    if (leaving) leaving.then(layAll, layAll);
    else layAll();
  }

  // A terminal connects by itself once the list says that its node has one: after the node was started, or the web view
  // was started again. It tries with three answers of the list, since a node can be up a moment before its terminal can
  // be opened. In a tab that nobody sees it waits: the node would get the size of a window that is out of sight. And one
  // that ended within seconds of being connected is left to its button, or it would come and go for ever.
  list.addEventListener('htmx:afterRequest', function (e) {
    if (!e.detail.successful) return;
    list.querySelectorAll('template[data-tile]').forEach(function (t) {
      var o = open.get(t.dataset.tile);
      if (!o) return;
      if (t.content.querySelector('.tile').dataset.auto !== '1') o.tries = TRIES;
      else if (!document.hidden && o.tries > 0 && o.term.connect()) o.tries -= 1;
    });
  });

  // What became of the connections, in one sentence a second after the last of them: with eight terminals a screen
  // reader would else say the same words eight times. (Emptied before it: the same sentence again would be no change,
  // and not be said.)
  var heard = new Map(), soon = 0;
  function tell(seat, what) {
    heard.set(seat, what);
    news.textContent = '';
    clearTimeout(soon);
    soon = setTimeout(function () {
      news.textContent = ['connected', 'disconnected', 'refused'].map(function (what) {
        var seats = Array.from(heard.keys()).filter(function (seat) { return heard.get(seat) === what; });
        return seats.length ? pane.dataset[what].replace('{items}', seats.join(', ')) : '';
      }).filter(Boolean).join('. ');
      heard.clear();
    }, 1000);
  }

  // As many tiles beside each other as give the terminals the most room, and so the largest text, with all of them in
  // the window. Where that cannot be, the tiles scroll: as many beside each other as the smallest text allows, each with
  // the largest text in which one of them is whole in sight. In a small window (terms.css) they stand below each other,
  // and the page scrolls.
  var wide = window.matchMedia('(min-width: 60rem) and (min-height: 34rem)');
  function together() { return wide.matches || whole.classList.contains('term-max'); }
  function lay() {
    // (one that fills the window is not laid out as a tile)
    var tile = Array.from(open.values(), function (o) { return o.tile; }).find(function (t) { return !t.classList.contains('term-max'); });
    if (!tile) return;
    var screen = tile.querySelector('.term-screen'), css = getComputedStyle(screen), kfk = window.kfkTerm;
    var size = { cols: Number(tile.dataset.cols), rows: Number(tile.dataset.rows) };
    function edges(a, b) { return ['padding' + a, 'padding' + b, 'border' + a + 'Width', 'border' + b + 'Width'].reduce(function (sum, name) { return sum + parseFloat(css[name]); }, 0); }
    // the frame of a tile (its bar, and the edges of its box, without the scroll bars that it may have just now), what
    // the least terminal takes, and both together
    var outer = tile.getBoundingClientRect(), inner = screen.getBoundingClientRect();
    var frame = { w: outer.width - inner.width + edges('Left', 'Right'), h: outer.height - inner.height + edges('Top', 'Bottom') };
    var text = kfk.needs(size, kfk.smallest);
    var least = { w: Math.ceil(text.w + frame.w), h: Math.ceil(text.h + frame.h) };
    var gap = parseFloat(getComputedStyle(grid).columnGap), across = 1, best = 0, n = open.size;
    if (together()) {
      for (var k = 1; k <= n; k++) {
        var rows = Math.ceil(n / k), w = (grid.clientWidth - (k - 1) * gap) / k, h = (grid.clientHeight - (rows - 1) * gap) / rows;
        var room = Math.min((w - frame.w) / text.w, (h - frame.h) / text.h);
        if (w >= least.w && h >= least.h && room > best) { best = room; across = k; }
      }
      if (!best) {
        across = Math.max(1, Math.min(n, Math.floor((grid.clientWidth + gap) / (least.w + gap))));
        var fits = kfk.textFor(size, (grid.clientWidth - (across - 1) * gap) / across - frame.w, grid.clientHeight - frame.h);
        least.h = Math.ceil(kfk.needs(size, fits).h + frame.h);
      }
    }
    grid.style.setProperty('--across', across);
    grid.style.setProperty('--least', least.h + 'px');
  }
  // the terminals behind one that filled the window have kept their size meanwhile
  function layAll() {
    lay();
    open.forEach(function (o) { if (o.term) o.term.refit(); });
  }
  window.kfkTerm.fullScreen(whole, pane.querySelector('[data-terms-full]'), whole.dataset, lay);
  new ResizeObserver(lay).observe(grid);
  wide.addEventListener('change', lay);
  window.kfkTerm.ratio(layAll);

  list.addEventListener('change', function (e) {
    (e.target.checked ? show : hide)([e.target.value]);
    // (in a small window the list is above the terminals, and stays in sight for the next box)
    if (e.target.checked && together()) open.get(e.target.value).tile.scrollIntoView({ block: 'nearest' });
  });
  list.addEventListener('htmx:afterSwap', mark);
  document.querySelectorAll('[data-pick]').forEach(function (button) {
    button.addEventListener('click', function () {
      if (button.dataset.pick === 'none') hide(Array.from(open.keys()));
      else show(picks().filter(function (b) { return b.dataset.up; }).map(function (b) { return b.value; }));
    });
  });
  show(saved());
})();
