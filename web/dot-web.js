/* Dot on a web page. Needs engine/dot.js and art/dot-art.js before it, nothing else.
 *
 *   <script src="dot-art.js"></script><script src="dot.js"></script><script src="dot-web.js"></script>
 *   <script>var dot = DotWeb.start({ scale: 2 });</script>
 *
 * He stands on every element that has data-dot-edge, and on the lower edge of the window. data-dot-cover marks a bar
 * fixed to the top that he must not go behind. data-dot-home marks the element he goes to when a device connects.
 * dot.set(false) sends him away and remembers it, dot.set(true) brings him back. dot.device({on: true}) lights him up.
 *
 * He is one picture above the page that no click ever touches, so nothing moves in the layout and nothing is in the way. */
var DotWeb = (function () {
  'use strict';
  var KEY = 'phylax-dot', FIELD = 'input:not([type=button]):not([type=submit]):not([type=checkbox]):not([type=radio]):not([type=range]):not([type=color]),textarea,[contenteditable=""],[contenteditable=true]';
  var USEFUL = 'a,button,input,label,select,textarea,summary,[role=button],[contenteditable=""],[contenteditable=true]';

  function recall() { try { return JSON.parse(localStorage.getItem(KEY)) || {}; } catch (e) { return {}; } }
  function remember(v) { try { localStorage.setItem(KEY, JSON.stringify(v)); } catch (e) { /* private window: he forgets */ } }

  function start(o) {
    o = o || {};
    var keep = recall(), name = o.name || 'Dot';
    var scale = keep.scale || o.scale || 2, on = keep.on !== undefined ? keep.on : o.on !== false;
    var now = o.now || function () { return performance.now(); };
    var less = window.matchMedia('(prefers-reduced-motion: reduce)');
    var art = o.art || DOT_ART, dot = null, box = null, ctx = null, timer = 0, frame = 0, drawn = '', ids = new WeakMap(), count = 0;
    var look = null, watch = null, sizes = null, down = null, v = null, sheet = {}, k = 1, px = 1, whole = true, big = document.createElement('canvas'), listeners = [];

    // ---- the page as he sees it ----
    function edges() {
      var list = [], top = 0, home, H = window.innerHeight, W = document.documentElement.clientWidth;
      document.querySelectorAll('[data-dot-cover]').forEach(function (e) { top = Math.max(top, e.getBoundingClientRect().bottom); });
      document.querySelectorAll(o.edges || '[data-dot-edge]').forEach(function (e) {
        var r = e.getBoundingClientRect();
        if (!r.width || r.top < top || r.top > H) return;
        if (!ids.has(e)) ids.set(e, 'e' + (++count));
        var c = parseFloat(getComputedStyle(e).borderTopLeftRadius) || 0;     // round corners carry nobody
        c = Math.min(c, r.height / 2) * .7;
        list.push({ id: ids.get(e), x0: r.left + c, x1: r.right - c, ox: Math.round(r.left), y: Math.round(r.top), room: Math.min(r.height, H - r.top) });
        if (e.hasAttribute('data-dot-home')) home = ids.get(e);
      });
      list.push({ id: 'floor', x0: 0, x1: W, ox: 0, y: H });
      var quiet = [], f = document.activeElement;
      if (f && f.matches && f.matches(FIELD)) { var q = f.getBoundingClientRect(); quiet.push({ x: q.left, y: q.top, w: q.width, h: q.height, hard: true }); }
      return { bounds: { x: 0, y: top, w: W, h: H - top }, ledges: list, quiet: quiet, home: home,
        hidden: !!document.fullscreenElement, calm: less.matches };
    }

    // ---- drawing: one picture, whole pixels of the screen ----
    function picture(f, light) {
      var key = f + light;
      if (sheet[key]) return sheet[key];
      var a = art.frames[f], c = document.createElement('canvas'), g = c.getContext('2d'), col = DotEngine.colors(art, light);
      c.width = a.w; c.height = a.h;
      DotEngine.pixels(art, f).forEach(function (r, y) {
        for (var x = 0; x < r.length; x++) if (r[x] !== '.') { g.fillStyle = col[r[x]]; g.fillRect(x, y, 1, 1); }
      });
      return (sheet[key] = c);
    }
    function draw() {
      box.style.visibility = v.visible ? 'visible' : 'hidden';
      if (!v.visible) return;
      var a = art.frames[v.frame], ratio = px;
      var key = v.frame + v.light;
      if (key !== drawn) {
        ctx.clearRect(0, 0, box.width, box.height);
        var p = picture(v.frame, v.light);
        if (whole) ctx.drawImage(p, 0, 0, a.w * k, a.h * k);
        else {                                                         // first twice as large in whole pixels, then exactly half: even and calm
          big.width = a.w * 2 * k; big.height = a.h * 2 * k;
          var g = big.getContext('2d'); g.imageSmoothingEnabled = false; g.drawImage(p, 0, 0, big.width, big.height);
          ctx.drawImage(big, 0, 0, big.width / 2, big.height / 2);
        }
        drawn = key;
      }
      var X = Math.round(v.x * ratio - a.ax * k), Y = Math.round(v.y * ratio - a.ay * k);
      box.style.transform = 'translate(' + X / ratio + 'px,' + Y / ratio + 'px)';
      box.style.opacity = v.veiled ? 0 : 1;
    }
    function size() {
      var w = 0, h = 0, f;
      px = window.devicePixelRatio || 1;
      k = Math.max(1, Math.round(scale * px));                         // pixels of the screen for one of his, always whole
      if (scale === 1.5 && px < 1.3) k = 1.5;                          // only here it cannot be: see draw()
      whole = k === Math.round(k);
      for (f in art.frames) { w = Math.max(w, art.frames[f].w); h = Math.max(h, art.frames[f].h); }
      box.width = Math.ceil(w * k); box.height = Math.ceil(h * k);
      box.style.width = box.width / px + 'px'; box.style.height = box.height / px + 'px';
      ctx.imageSmoothingEnabled = !whole; drawn = '';
    }

    // ---- time: a timer only when he asks for one ----
    function tick() {
      timer = frame = 0;
      if (!dot || document.hidden) return;
      if ((window.devicePixelRatio || 1) !== px) { size(); dot.s = k / px; dot.grid = 1 / px; }     // zoomed, or moved to another screen
      v = dot.step(now(), edges());
      draw();
      if (o.manual || v.next === null) return;
      if (v.next <= 20) frame = requestAnimationFrame(tick); else timer = setTimeout(tick, v.next);
    }
    function kick() {                                                  // something happened: look once, before the next picture
      if (!dot || frame || o.manual) return;
      clearTimeout(timer); timer = 0;
      frame = requestAnimationFrame(tick);
    }

    function listen(t, n, f) { t.addEventListener(n, f, { passive: true, capture: true }); listeners.push([t, n, f]); }
    function over(e) {
      if (!v || !v.visible) return false;
      var a = art.frames[v.frame], s = k / px, x = Math.floor((e.clientX - v.x) / s + a.ax), y = Math.floor((e.clientY - v.y) / s + a.ay);
      var r = DotEngine.pixels(art, v.frame)[y];
      return !!r && !!r[x] && r[x] !== '.';
    }
    function appear() {
      if (dot) return;
      box = document.createElement('canvas'); ctx = box.getContext('2d');
      box.setAttribute('aria-hidden', 'true');
      box.style.cssText = 'position:fixed;left:0;top:0;z-index:2147483000;pointer-events:none;visibility:hidden;margin:0;border:0;padding:0;max-width:none;contain:strict;image-rendering:pixelated;transition:opacity .12s';
      size();
      document.body.appendChild(box);
      dot = new DotEngine.Dot({ art: art, scale: k / px, grid: 1 / px, seed: o.seed === undefined ? Date.now() % 1e9 : o.seed, pace: o.pace });
      listen(document, 'pointermove', function (e) { if (e.pointerType !== 'touch') { dot.pointer(e.clientX, e.clientY, now()); kick(); } });
      listen(document, 'pointerdown', function (e) { down = e.pointerType === 'touch' ? { x: e.clientX, y: e.clientY, t: now() } : null; });
      listen(document, 'click', function (e) {
        var tap = down && Math.abs(e.clientX - down.x) + Math.abs(e.clientY - down.y) < 12 && now() - down.t < 600;
        if (!e.clientX && !e.clientY) return;                          // from the keyboard
        var free = !(e.target.closest && e.target.closest(USEFUL));
        if (over(e) && free && (tap || v.pettable)) dot.pet(now()); else if (tap) dot.call(e.clientX, e.clientY, now()); else return;
        kick();
      });
      ['scroll', 'resize'].forEach(function (n) { listen(window, n, kick); });
      ['focusin', 'focusout', 'fullscreenchange', 'visibilitychange', 'transitionend', 'toggle'].forEach(function (n) { listen(document, n, kick); });
      watch = new MutationObserver(function (m) { if (m.some(function (q) { return q.target !== box; })) kick(); });
      watch.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'hidden', 'open', 'data-dot-edge'] });
      sizes = new ResizeObserver(kick); sizes.observe(document.body);
      if (less.addEventListener) less.addEventListener('change', kick);
      kick();
    }
    function leave() {
      if (!dot) return;
      clearTimeout(timer); cancelAnimationFrame(frame); timer = frame = 0;
      listeners.forEach(function (l) { l[0].removeEventListener(l[1], l[2], { capture: true }); }); listeners = [];
      watch.disconnect(); sizes.disconnect();
      if (less.removeEventListener) less.removeEventListener('change', kick);
      box.remove(); dot = box = v = null;
    }

    look = {
      name: name,
      get on() { return on; },
      get scale() { return scale; },
      get view() { return v; },
      get engine() { return dot; },
      set: function (yes) { on = !!yes; keep.on = on; remember(keep); if (on) appear(); else leave(); },
      size: function (n) { scale = +n === 1.5 ? 1.5 : Math.min(3, Math.max(1, Math.round(n))); keep.scale = scale; remember(keep); sheet = {}; if (dot) { leave(); appear(); } },
      device: function (m) { if (dot) { dot.device(m, now()); kick(); } },
      tick: tick                                                       // for tests and the recorder, with manual: true
    };
    if (on) appear();
    return look;
  }
  return { start: start };
})();
