// kfk: the Analytics page. Each chart's values stand in a table under it, as the server wrote them. This script shows
// one row of that table beside the column that the pointer is on. So it holds no number and no word of its own, and the
// box cannot say something else than the table. Without it, that box is all the page lacks.
(function () {
  'use strict';
  var part = document.getElementById('live'), tip = document.createElement('div'), mark = document.createElement('i');
  tip.className = 'ch-tip';
  tip.setAttribute('aria-hidden', 'true');   // (a screen reader has the table)
  mark.className = 'ch-at';
  // what is shown: the plot by its id and the column by the time it begins, for both still hold after a refresh, when
  // the element is another one and the column may have moved a place to the left
  var at = null;

  function rowsOf(plot) { return Array.from(plot.closest('.chart').querySelectorAll('tbody tr')); }
  function hide() { at = null; tip.remove(); mark.remove(); }
  // (always as text: the words are the table's)
  function line(head, cell) {
    var el = document.createElement('p'), key = document.createElement('i'), value = document.createElement('b'), name = document.createElement('span');
    key.className = head.className;
    value.textContent = cell.textContent;
    name.textContent = head.textContent;
    el.append(key, value, name);
    return el;
  }
  function show(plot, rows, i) {
    var row = rows[i], table = row.closest('table'), heads = table.tHead.rows[0].cells, title = document.createElement('p');
    title.textContent = row.cells[0].textContent;
    tip.replaceChildren(title);
    Array.from(row.cells).slice(1).forEach(function (cell, k) { tip.append(line(heads[k + 1], cell)); });
    if (table.tFoot) tip.append(line(table.tFoot.rows[0].cells[0], table.tFoot.rows[0].cells[1]));
    at = { plot: plot.id, column: row.dataset.at };
    mark.style.setProperty('--i', i);
    plot.querySelector('.ch-open').after(mark);   // (on the tint of the last column, which would cover it, and under the rest)
    plot.append(tip);
    // beside the column, on the side where there is room; above the plot where neither side has any
    var wide = plot.clientWidth, x = (i + .5) / rows.length * wide, w = tip.offsetWidth, off = 12 + wide / rows.length / 2;
    var after = x + off + w <= wide, before = x - off - w >= 0;
    tip.classList.toggle('over', !after && !before);
    tip.style.left = (after ? x + off : before ? x - off - w : Math.max(0, Math.min(wide - w, x - w / 2))) + 'px';
  }

  function point(e) {
    var plot = e.target.closest('.ch-plot');
    if (!plot) { hide(); return; }
    var rows = rowsOf(plot), box = plot.getBoundingClientRect();
    var i = Math.max(0, Math.min(rows.length - 1, Math.floor((e.clientX - box.left) / box.width * rows.length)));
    if (!at || at.plot !== plot.id || at.column !== rows[i].dataset.at) show(plot, rows, i);
  }
  // (on the document: a finger that comes down elsewhere puts the box away, which stays when the finger is lifted)
  document.addEventListener('pointerdown', point);
  part.addEventListener('pointermove', point);
  part.addEventListener('pointerleave', function (e) { if (e.pointerType === 'mouse') hide(); });
  document.addEventListener('keydown', function (e) { if (e.key === 'Escape') hide(); });
  // a finger that came down to scroll the page asked for nothing
  part.addEventListener('pointercancel', hide);
  // The page scrolls under a mouse that rests: the browser says what is under it now, but not that it moved. (Only to
  // take the box away: shown from here, it would be back at the next refresh after Escape.)
  part.addEventListener('pointerover', function (e) {
    var plot = e.target.closest('.ch-plot');
    if (at && (!plot || plot.id !== at.plot)) hide();
  });
  // the box is placed in the width that its plot had
  window.addEventListener('resize', hide);

  // An open table that was scrolled sideways stays where it was read, over a refresh.
  var places = {};
  document.body.addEventListener('htmx:beforeSwap', function (e) {
    if (e.detail.target !== part) return;
    places = {};
    part.querySelectorAll('.tablewrap[id]').forEach(function (box) { if (box.scrollLeft) places[box.id] = box.scrollLeft; });
  });

  // A refresh puts new charts in the place of the old ones: the box is shown again where it was, with what is true now.
  document.body.addEventListener('htmx:afterSwap', function (e) {
    if (e.detail.target !== part) return;
    Object.keys(places).forEach(function (id) { var box = document.getElementById(id); if (box) box.scrollLeft = places[id]; });
    if (!at) return;
    var plot = document.getElementById(at.plot), rows = plot ? rowsOf(plot) : [], column = at.column;
    var i = rows.findIndex(function (row) { return row.dataset.at === column; });
    if (i < 0) hide(); else show(plot, rows, i);
  });
})();
