// kfk: a live terminal on a node. One per element with data-term="<seat>".
(function () {
  'use strict';
  var FONT = 'ui-monospace, SFMono-Regular, Menlo, Consolas, "Liberation Mono", "Hiragino Sans", "Yu Gothic", "Noto Sans JP", monospace';

  function start(box) {
    var seat = box.dataset.term;
    var path = '/ws/node/' + encodeURIComponent(seat) + '?lang=' + encodeURIComponent(document.documentElement.lang);
    var screen = box.querySelector('.term-screen');
    var status = box.querySelector('.term-status');
    var again = box.querySelector('[data-term-connect]');
    var full = box.querySelector('[data-term-full]');
    var type = box.querySelector('[data-term-type]');
    var words = box.dataset;
    Terminal.strings.promptLabel = words.input;
    Terminal.strings.tooMuchOutput = words.tooFast;
    var term = new Terminal({
      cursorBlink: false,
      screenReaderMode: true,
      minimumContrastRatio: 4.5,
      scrollback: 0,
      fontFamily: FONT,
      fontSize: 13,
      macOptionClickForcesSelection: true,
      theme: { background: '#14151a', foreground: '#e8e6df', cursor: '#e8e6df' }
    });
    var fit = new FitAddon.FitAddon();
    var enc = new TextEncoder();
    var ws = null;
    term.loadAddon(fit);
    term.open(screen);
    screen.querySelector('.xterm-accessibility .live-region').setAttribute('aria-live', 'polite');
    term.textarea.tabIndex = -1;
    term.textarea.setAttribute('aria-describedby', 'term-keys');
    type.setAttribute('aria-describedby', 'term-keys');
    type.addEventListener('click', function () { term.focus(); });
    term.attachCustomKeyEventHandler(function (e) {
      // In screen-reader mode xterm sends Tab but also lets the browser move focus.
      if (e.type === 'keydown' && e.key === 'Tab' && !e.ctrlKey && !e.altKey && !e.metaKey) e.preventDefault();
      if (e.key !== 'Enter' || !e.ctrlKey || !e.shiftKey || e.altKey || e.metaKey) return true;
      if (e.type === 'keydown') {
        e.preventDefault();
        (type.disabled ? again : type).focus();
      }
      return false;
    });

    function say(text, offerRetry) { status.textContent = text; again.hidden = !offerRetry; }
    function refit() { try { fit.fit(); } catch (e) { /* not laid out yet */ } }
    function send(data) { if (ws && ws.readyState === 1) ws.send(data); }
    function sendSize() { send(JSON.stringify({ cols: term.cols, rows: term.rows })); }

    function connect(requested) {
      refit();
      say(words.connecting, false);
      var scheme = location.protocol === 'https:' ? 'wss://' : 'ws://';
      var sock = new WebSocket(scheme + location.host + path + '&cols=' + term.cols + '&rows=' + term.rows);
      var opened = false;
      sock.binaryType = 'arraybuffer';
      sock.onopen = function () {
        opened = true;
        ws = sock;
        type.disabled = false;
        say(words.connected, false);
        sendSize();
        if (requested) term.focus();
      };
      sock.onmessage = function (e) { term.write(typeof e.data === 'string' ? e.data : new Uint8Array(e.data)); };
      sock.onclose = function () {
        ws = null;
        type.disabled = true;
        if (opened) { say(words.disconnected, true); return; }
        // the server says why in plain text when asked without a WebSocket
        function refused(reason) { say(words.refused.replace('{reason}', function () { return reason; }), true); }
        fetch(path).then(function (r) { return r.text(); }).then(refused, function () { refused(words.unreachable); });
      };
    }

    term.onData(function (d) { send(enc.encode(d)); });
    term.onBinary(function (d) { var b = new Uint8Array(d.length); for (var i = 0; i < d.length; i++) b[i] = d.charCodeAt(i) & 255; send(b); });
    term.onResize(sendSize);
    new ResizeObserver(refit).observe(screen);
    again.addEventListener('click', function () { connect(true); });

    // Full screen fills the window. Where the browser can leave Escape to the page (keyboard lock), it also
    // goes to real full screen; elsewhere Escape would leave full screen instead of reaching the node.
    var native = !!(navigator.keyboard && navigator.keyboard.lock && box.requestFullscreen);
    // The fallback also fills the window on browsers without keyboard lock. Only its
    // controls should receive focus until the reader exits full screen.
    var outside = [];
    function setFull(on) {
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
      document.documentElement.classList.toggle('term-open', on);
      full.setAttribute('aria-pressed', on ? 'true' : 'false');
      full.querySelector('span').textContent = on ? words.exitFull : words.full;
      refit();
      full.focus();
    }
    if (full) {
      full.addEventListener('click', function () {
        var on = !box.classList.contains('term-max');
        setFull(on);
        if (!native) return;
        if (on) box.requestFullscreen().then(function () { return navigator.keyboard.lock(['Escape']); }).catch(function () {});
        else if (document.fullscreenElement) document.exitFullscreen();
      });
      document.addEventListener('fullscreenchange', function () {
        if (native && !document.fullscreenElement && box.classList.contains('term-max')) setFull(false);
        else refit();
      });
    }

    if (box.dataset.auto === '1') connect(false);
  }

  document.querySelectorAll('[data-term]').forEach(start);
})();
