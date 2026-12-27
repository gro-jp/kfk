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
  // the whole pixels that so many columns and rows of a text size take
  function needs(least, size) { return { w: Math.ceil(least.cols * cell(size).w), h: Math.ceil(least.rows * cell(size).h) }; }
  // the largest text in which they fit into a width and a height, and never less than the smallest
  function textFor(least, width, height) {
    var size = LARGEST;
    while (size > SMALLEST && (needs(least, size).w > width || needs(least, size).h > height)) size -= 0.5;
    return size;
  }

  // `told`, where a page gives one, hears what becomes of the connection (connected, disconnected or refused), and when
  // a terminal that filled the window does so no more (uncovered). What comes back ends the terminal, with nothing of
  // it left behind (stop: a promise if the browser has to leave its full screen for that), looks at its size again in a
  // moment (refit), and connects it if it is not (connect: whether it had to).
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
    var enc = new TextEncoder();
    var ws = null, dialled = null, stopped = false;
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

    // (a reason is longer than the bar of a tile, and so is a word in a small window: while there is no connection it
    // stands over the screen then, see terms.css)
    function say(text, offerRetry, reason) {
      status.textContent = reason ? text.replace('{reason}', function () { return reason; }) : text;
      again.hidden = !offerRetry;
      if (!tile) return;
      box.classList.toggle('term-why', !!reason);
      if (offerRetry && status.scrollWidth > status.clientWidth) box.classList.add('term-why');
    }
    // the keyboard is on nothing in particular: neither in another terminal by now, nor on another control
    function free() { var at = document.activeElement; return !at || at.contains(box); }
    // As many columns and rows as the box has room for, and never fewer than the least: a node has one screen, at the
    // size of whoever was active on it last, and keeps it. A box with less room than that scrolls.
    var over = false, height = 0;
    // The same box has room for the same size every time. (Not so with xterm's own addon for it, which divides by the
    // width of a character as it is rounded for the columns of the moment: there was room for 91 at one look and for 92
    // at the next, and the node was drawn anew for it.)
    function room() {
      var css = getComputedStyle(screen), one = term._core._renderService.dimensions.device.cell;
      // (the hair is for a ratio like 12/11, where 24 rows would come out as 23.999999999999996)
      function fit(side, length) { return Math.floor(Math.floor(parseFloat(side)) * devicePixelRatio / length + 1e-6); }
      var fits = { cols: fit(css.width, one.width), rows: fit(css.height, one.height) };
      return isFinite(fits.cols) && isFinite(fits.rows) ? fits : null;   // (null: it is not laid out)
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
    // node that the pointer passes would scroll back in its history. (Without a connection there is nobody to turn it.)
    screen.addEventListener('wheel', function (e) {
      var keys = document.activeElement === term.textarea, among = tile && !box.classList.contains('term-max');
      var sideways = e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY);
      var moves = over && (sideways ? screen.scrollWidth > screen.clientWidth : screen.scrollHeight > screen.clientHeight && !keys);
      if (!ws || moves || among && !keys) e.stopPropagation();
    }, { capture: true, passive: true });
    function send(data) { if (ws && ws.readyState === 1) ws.send(data); }
    // What is typed while there is no connection is lost. If the terminal is then connected without a press, the rest of
    // that sentence must not reach the node: it would be another sentence. (What xterm says of the mouse and of the
    // focus comes the same way, and nobody typed it.)
    var lost = false, REPORT = /^\x1b\[(<|[IO]$)/;
    function typed(text) {
      if (!(ws && ws.readyState === 1) && !REPORT.test(text)) lost = true;
      send(enc.encode(text));
    }
    function sendSize() { send(JSON.stringify({ cols: term.cols, rows: term.rows })); }

    function connect(requested) {
      // (its button goes away while it connects, also when nobody pressed it)
      var had = document.activeElement === again;
      if (had) again.blur();
      refit();
      say(words.connecting, false);
      var scheme = location.protocol === 'https:' ? 'wss://' : 'ws://';
      var sock = new WebSocket(scheme + location.host + path + '&cols=' + term.cols + '&rows=' + term.rows);
      var opened = false, why = '';
      dialled = sock;
      sock.binaryType = 'arraybuffer';
      sock.onopen = function () {
        opened = true;
        ws = sock;
        type.disabled = false;
        say(words.connected, false);
        if (told) told('connected');
        sendSize();
        // (not into the terminal unasked: a key that was meant for the button must not reach the node)
        if (requested && free()) enter();
        else if (lost && document.activeElement === term.textarea) term.blur();
        else if (had && free()) type.focus({ preventScroll: true });
        lost = false;
      };
      // what the node prints comes as bytes. A text is the web view's own: why it could not open the terminal after all
      sock.onmessage = function (e) {
        if (typeof e.data === 'string') why = e.data;
        else term.write(new Uint8Array(e.data));
      };
      sock.onclose = function () {
        // (so does this one, and the one that takes its place gets the keyboard, wherever the page is by now)
        var typing = document.activeElement === type;
        ws = dialled = null;
        type.disabled = true;
        if (why) lost = true;   // (what was typed since it was let in went nowhere)
        if (told) told(opened && !why ? 'disconnected' : 'refused');
        if (opened) {
          say(why ? words.refused : words.disconnected, true, why);
          if (typing) again.focus({ preventScroll: true });
          return;
        }
        // the server says why in plain text when asked without a WebSocket
        function refused(reason) {
          if (stopped || dialled) return;   // (it dials again by now)
          say(words.refused, true, reason);
          if ((requested || had) && free()) again.focus({ preventScroll: true });
        }
        fetch(path).then(function (r) { return r.text(); }).then(refused, function () { refused(words.unreachable); });
      };
    }

    term.onData(typed);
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
      var left = leave ? leave() : null;
      clearTimeout(settling);
      watch.disconnect();
      // (also one that has not opened yet: it would, and stay)
      if (dialled) { dialled.onopen = dialled.onmessage = dialled.onclose = null; dialled.close(); }
      term.dispose();
      return left;
    }
    return { stop: stop, refit: settle, connect: function () { return !dialled && (connect(false), true); } };
  }

  // Full screen: `box` fills the window, and only what is in it can take the keyboard until the reader leaves it. Where
  // the browser can leave Escape to the page (keyboard lock) it is the browser's own full screen; elsewhere Escape would
  // leave that instead of reaching the node. A box inside one that has the screen only fills it. `changed` hears each
  // way, once the box has its new size. What comes back takes it all back, for a box that leaves the page; it gives a
  // promise if the browser has to leave its own full screen for that.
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
      // (left while the reader types in a terminal, the keyboard stays there, and the terminal in sight)
      var at = document.activeElement;
      if (on || !box.contains(at)) button.focus();
      else (at.closest('.term') || at).scrollIntoView({ block: 'nearest' });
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
          navigator.keyboard.lock(['Escape']).catch(function () { /* Escape leaves it, then */ });
        }, function () { if (!filled()) set(true); });
      }
    });
    document.addEventListener('fullscreenchange', moved);
    return function () {
      document.removeEventListener('fullscreenchange', moved);
      var left = mine() ? document.exitFullscreen() : null;
      if (filled()) cover(false);
      return left;
    };
  }

  // A window that goes to another display can keep its size while a character does not. `changed` hears it.
  function ratio(changed) {
    window.matchMedia('(resolution: ' + devicePixelRatio + 'dppx)').addEventListener('change', function () { ratio(changed); changed(); }, { once: true });
  }

  window.kfkTerm = { start: start, fullScreen: fullScreen, ratio: ratio, needs: needs, textFor: textFor, smallest: SMALLEST };
  document.querySelectorAll('[data-term]').forEach(function (box) { ratio(start(box).refit); });
})();
