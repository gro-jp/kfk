// kfk: a live terminal on a node. One per element with data-term="<seat>". The page of several terminals (terms.js)
// starts and stops its own.
(function () {
  'use strict';
  var FONT = 'ui-monospace, SFMono-Regular, Menlo, Consolas, "Liberation Mono", "Hiragino Sans", "Yu Gothic", "Noto Sans JP", monospace';
  var LARGEST = 13, SMALLEST = 8;

  // the width and the height of one character at a text size, as xterm measures them
  var cells = {}, ruler = document.createElement('canvas').getContext('2d');
  function cell(size) {
    var key = size + '@' + devicePixelRatio;
    if (!cells[key]) {
      ruler.font = size + 'px ' + FONT;
      var m = ruler.measureText('W');
      cells[key] = { w: m.width, h: Math.ceil((m.fontBoundingBoxAscent + m.fontBoundingBoxDescent) * devicePixelRatio) / devicePixelRatio };
    }
    return cells[key];
  }
  // the largest text in which so many columns and rows fit into a width and a height, and never less than the smallest
  function textFor(least, width, height) {
    var size = LARGEST;
    while (size > SMALLEST && (cell(size).w * least.cols > width || cell(size).h * least.rows > height)) size -= 0.5;
    return size;
  }

  // `told`, where a page gives one, hears what becomes of the connection (connected, disconnected or refused), and when
  // a terminal that filled the window does so no more (uncovered). What comes back ends the terminal, with nothing of
  // it left behind (stop), and looks at its size again in a moment (refit).
  function start(box, told) {
    var seat = box.dataset.term, tile = box.classList.contains('tile');
    var path = '/ws/node/' + encodeURIComponent(seat) + '?lang=' + encodeURIComponent(document.documentElement.lang);
    var screen = box.querySelector('.term-screen');
    var status = box.querySelector('.term-status');
    var again = box.querySelector('[data-term-connect]');
    var full = box.querySelector('[data-term-full]');
    var type = box.querySelector('[data-term-type]');
    var words = box.dataset;
    var least = { cols: Number(words.cols) || 0, rows: Number(words.rows) || 0 };
    Terminal.strings.promptLabel = words.input;
    Terminal.strings.tooMuchOutput = words.tooFast;
    var term = new Terminal({
      cursorBlink: false,
      screenReaderMode: true,
      minimumContrastRatio: 4.5,
      scrollback: 0,
      fontFamily: FONT,
      fontSize: LARGEST,
      macOptionClickForcesSelection: true,
      theme: { background: '#13201d', foreground: '#e6f2e9', cursor: '#e6f2e9' }
    });
    var fit = new FitAddon.FitAddon();
    var enc = new TextEncoder();
    var ws = null, dialled = null, stopped = false;
    term.loadAddon(fit);
    term.open(screen);
    var live = screen.querySelector('.xterm-accessibility .live-region');
    live.setAttribute('aria-live', tile ? 'off' : 'polite');
    if (tile) {
      // of several, only the one that has the keyboard is read out as it prints
      term.textarea.addEventListener('focus', function () { live.setAttribute('aria-live', 'polite'); });
      term.textarea.addEventListener('blur', function () { live.setAttribute('aria-live', 'off'); });
    }
    term.textarea.tabIndex = -1;
    term.textarea.setAttribute('aria-describedby', 'term-keys');
    type.setAttribute('aria-describedby', 'term-keys');
    // (where the tiles scroll, one can be out of sight, or its prompt can)
    function enter() {
      if (tile) box.scrollIntoView({ block: 'nearest' });
      term.focus();
    }
    type.addEventListener('click', enter);
    term.attachCustomKeyEventHandler(function (e) {
      // In screen-reader mode xterm sends Tab but also lets the browser move focus.
      if (e.type === 'keydown' && e.key === 'Tab' && !e.ctrlKey && !e.altKey && !e.metaKey) e.preventDefault();
      if (e.key !== 'Enter' || !e.ctrlKey || !e.shiftKey || e.altKey || e.metaKey) return true;
      if (e.type === 'keydown') {
        e.preventDefault();
        // (the first that can take the keyboard: while it connects, neither of the first two can)
        var out = [type, again, full].find(function (b) { return b && !b.disabled && !b.hidden; });
        if (out) out.focus();
      }
      return false;
    });

    function say(text, offerRetry) { status.textContent = text; again.hidden = !offerRetry; }
    // As many columns and rows as the box has room for, and never fewer than the least: a node has one screen, at the
    // size of whoever was active on it last, and keeps it. A box with less room than that scrolls.
    var over = false, height = 0;
    function room() {
      var fits = null;
      try { fits = fit.proposeDimensions(); } catch (e) { /* not laid out yet */ }
      return fits && !isNaN(fits.cols) && !isNaN(fits.rows) ? fits : null;
    }
    function short(fits) { return fits.cols < least.cols || fits.rows < least.rows; }
    // In a tile the text is as large as the least columns and rows allow, down to the smallest. (On a page with one
    // terminal it stays as the reader has it.)
    function sizeText() {
      var css = getComputedStyle(screen), size = textFor(least, parseFloat(css.width), parseFloat(css.height));
      if (term.options.fontSize !== size) term.options.fontSize = size;
      // (what a browser draws can be a hair wider than what it measured)
      for (var fits = room(); fits && short(fits) && size > SMALLEST; fits = room()) term.options.fontSize = size -= 0.5;
    }
    // (a tile behind the one that fills the window keeps its size: its node would be drawn anew for nobody)
    function covered() { var top = tile && document.querySelector('.tile.term-max'); return !!top && top !== box; }
    function refit() {
      if (stopped || covered()) return;
      if (tile && room()) sizeText();
      var fits = room();
      if (!fits) return;
      var was = over;
      scrolls(short(fits));
      // (scroll bars that take room of their own have come or gone with that)
      if (over !== was) fits = room() || fits;
      var cols = Math.max(fits.cols, least.cols), rows = Math.max(fits.rows, least.rows);
      if (cols !== term.cols || rows !== term.rows) term.resize(cols, rows);
      // a box that scrolls shows the bottom left, where the prompt is, until its viewer moves it
      if (over && (!was || fits.rows !== height)) screen.scrollTop = screen.scrollHeight;
      height = fits.rows;
    }
    function scrolls(on) {
      if (on === over) return;
      over = on;
      screen.classList.toggle('term-over', on);
      if (on) {
        // what scrolls has a name and can be reached with the keyboard
        screen.tabIndex = 0;
        screen.setAttribute('role', 'region');
        screen.setAttribute('aria-label', words.screen);
      } else {
        ['tabindex', 'role', 'aria-label'].forEach(function (name) { screen.removeAttribute(name); });
      }
    }
    // xterm takes every turn of the wheel over a terminal, also a sideways one, which it does nothing with. A box that
    // can move the way the wheel turns takes it instead: sideways always, up and down while the terminal has not the
    // keyboard. And a tile among others leaves every turn to the page until its terminal has the keyboard: else each
    // node that the pointer passes would scroll back in its history.
    screen.addEventListener('wheel', function (e) {
      var keys = document.activeElement === term.textarea, among = tile && !box.classList.contains('term-max');
      var sideways = e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY);
      var moves = over && (sideways ? screen.scrollWidth > screen.clientWidth : screen.scrollHeight > screen.clientHeight && !keys);
      if (moves || among && !keys) e.stopPropagation();
    }, { capture: true, passive: true });
    function send(data) { if (ws && ws.readyState === 1) ws.send(data); }
    function sendSize() { send(JSON.stringify({ cols: term.cols, rows: term.rows })); }

    function connect(requested) {
      refit();
      say(words.connecting, false);
      var scheme = location.protocol === 'https:' ? 'wss://' : 'ws://';
      var sock = new WebSocket(scheme + location.host + path + '&cols=' + term.cols + '&rows=' + term.rows);
      var opened = false;
      dialled = sock;
      sock.binaryType = 'arraybuffer';
      sock.onopen = function () {
        opened = true;
        ws = sock;
        type.disabled = false;
        say(words.connected, false);
        if (told) told('connected');
        sendSize();
        if (requested) enter();
      };
      sock.onmessage = function (e) { term.write(typeof e.data === 'string' ? e.data : new Uint8Array(e.data)); };
      sock.onclose = function () {
        // (the button that has the keyboard goes away: the one that takes its place gets it)
        var had = document.activeElement === type;
        ws = null;
        type.disabled = true;
        if (told) told(opened ? 'disconnected' : 'refused');
        if (opened) {
          say(words.disconnected, true);
          if (had) again.focus();
          return;
        }
        // the server says why in plain text when asked without a WebSocket
        function refused(reason) {
          if (stopped) return;
          say(words.refused.replace('{reason}', function () { return reason; }), true);
          if (requested && document.activeElement === document.body) again.focus();
        }
        fetch(path).then(function (r) { return r.text(); }).then(refused, function () { refused(words.unreachable); });
      };
    }

    term.onData(function (d) { send(enc.encode(d)); });
    term.onBinary(function (d) { var b = new Uint8Array(d.length); for (var i = 0; i < d.length; i++) b[i] = d.charCodeAt(i) & 255; send(b); });
    term.onResize(sendSize);
    // a window that is being dragged passes through many sizes, and one that goes to full screen may: the node is given
    // the one it stays at
    var settling = 0;
    function settle() {
      clearTimeout(settling);
      settling = setTimeout(refit, 120);
    }
    var watch = new ResizeObserver(settle);
    watch.observe(screen);
    again.addEventListener('click', function () { connect(true); });

    var leave = full && fullScreen(box, full, words, function (on) {
      // (what says it for all the tiles is outside this one, and out of reach while it fills the window)
      if (tile) status.setAttribute('aria-live', on ? 'polite' : 'off');
      if (told && !on) told('uncovered');
    });

    if (box.dataset.auto === '1') connect(false);
    function stop() {
      stopped = true;
      if (leave) leave();
      clearTimeout(settling);
      watch.disconnect();
      // (also one that has not opened yet: it would, and stay)
      if (dialled) { dialled.onopen = dialled.onmessage = dialled.onclose = null; dialled.close(); }
      term.dispose();
    }
    return { stop: stop, refit: settle };
  }

  // Full screen: `box` fills the window, and only what is in it can take the keyboard until the reader leaves it. Where
  // the browser can leave Escape to the page (keyboard lock) it is the browser's own full screen; elsewhere Escape would
  // leave that instead of reaching the node. A box inside one that has the screen only fills it. `changed` hears each
  // way, once the box has its new size. What comes back takes it all back, for a box that leaves the page.
  function fullScreen(box, button, words, changed) {
    var native = !!(navigator.keyboard && navigator.keyboard.lock && box.requestFullscreen);
    var outside = [];
    function filled() { return box.classList.contains('term-max'); }
    function mine() { return document.fullscreenElement === box; }
    function cover(on) {
      if (on) {
        for (var node = box; node.parentElement && node !== document.body; node = node.parentElement) {
          Array.from(node.parentElement.children).forEach(function (sibling) {
            if (sibling !== node && !sibling.inert) {
              sibling.inert = true;
              outside.push(sibling);
            }
          });
        }
      } else {
        outside.forEach(function (sibling) { sibling.inert = false; });
        outside = [];
      }
      box.classList.toggle('term-max', on);
      document.documentElement.classList.toggle('term-open', !!document.querySelector('.term-max'));
    }
    function set(on) {
      cover(on);
      button.setAttribute('aria-pressed', on ? 'true' : 'false');
      button.querySelector('span').textContent = on ? words.exitFull : words.full;
      if (button.title) button.title = on ? words.exitFull : words.full;
      changed(on);
      button.focus();
    }
    // (with the browser's own full screen the box follows it, so that a node is given one new size and not two)
    function moved() {
      if (mine() && !filled()) set(true);
      else if (native && filled() && !document.fullscreenElement) set(false);
    }
    button.addEventListener('click', function () {
      if (mine()) document.exitFullscreen().then(moved);
      else if (filled() || !native || document.fullscreenElement) set(!filled());
      else {
        box.requestFullscreen().then(function () {
          moved();
          return navigator.keyboard.lock(['Escape']);
        }).catch(function () { if (!filled()) set(true); });
      }
    });
    document.addEventListener('fullscreenchange', moved);
    return function () {
      document.removeEventListener('fullscreenchange', moved);
      if (mine()) document.exitFullscreen();
      if (filled()) cover(false);
    };
  }

  // A window that goes to another display can keep its size while a character does not. `changed` hears it.
  function ratio(changed) {
    window.matchMedia('(resolution: ' + devicePixelRatio + 'dppx)').addEventListener('change', function () { ratio(changed); changed(); }, { once: true });
  }

  window.kfkTerm = { start: start, fullScreen: fullScreen, ratio: ratio, cell: cell, textFor: textFor, smallest: SMALLEST };
  document.querySelectorAll('[data-term]').forEach(function (box) { ratio(start(box).refit); });
})();
