/* Dot's head: what he does and where he is. No drawing, no clock, no platform in here.
 *
 *   var dot = new DotEngine.Dot({ art: DOT_ART, scale: 2, seed: 7 });
 *   dot.pointer(x, y, now);              the pointer moved (or a finger tapped there)
 *   dot.pet(now);                        he was clicked
 *   dot.device({ on: true, signal: 80 }, now);
 *   var v = dot.step(now, world);        { frame, x, y, visible, pettable, light, state, next }
 *
 * now is in milliseconds, all places are in pixels of the surface he is drawn on. x, y is the point on the edge
 * between his feet. next says in how many milliseconds step wants to be called again; null means not before
 * something happens (the pointer moves, the world changes), so a sleeping cat needs no timer at all.
 *
 * world = {
 *   bounds: { x, y, w, h },
 *   ledges: [{ id, x0, x1, y, ox, room, refuge, tall, perch, busy, ends }],
 *       what he can stand on. One id may come in several pieces. ox: the left end of the thing itself, so he rides
 *       along when it moves. room: pixels below the edge where a tail may hang. refuge: only to get out of the way,
 *       tall is the height he may cover there. perch: the top of a window, worth a visit. busy: somebody works in that
 *       window. ends: how far from both ends of the thing no tail may hang, because buttons are there.
 *   quiet: [{ x, y, w, h, hard }],       places to keep clear: hard at once, the others when the pointer has come to rest
 *   home: id,                            the edge to go to when a device connects
 *   hidden: true,                        full screen: he is not there
 *   calm: true                           battery saver or less motion: he sleeps and does not move
 * }
 * On a desktop there is also desk: true. Then he is calm: when the pointer has come to rest somewhere else he looks up,
 * strolls over on the edge he is on, and rests a good while. He keeps out of the window somebody works in, and visits a
 * perch by himself now and then. lively: true: the same, sooner and more often. keep(true) makes him stay where he is.
 * Written for old and small JavaScript engines on purpose: the same file runs in browsers and in QuickJS. */
var DotEngine = (function () {
  'use strict';

  var FOOT = 24, WIDE = 27, TALL = 41;                 // half of his feet, half of him, his height; in art pixels
  var LIE = 21, HANG = 14;                             // lying needs a little more edge, and room for the tail

  function washing() {                                 // the headset slides down to his neck, two rounds, and up again
    var out = [['neck', 300]], lick = ['lick1', 'lick2', 'lick3', 'lick4'], i;
    function add(list, ms) { list.forEach(function (n) { out.push(['w_' + n, ms]); }); }
    add(['lift1', 'lift2', 'lift3'], 85); add(lick, 95); add(lick, 95);
    for (i = 0; i < 2; i++) { add(['up1', 'up2', 'up3'], 80); add(['over1', 'over2', 'over3', 'over4', 'over5'], 95); add(lick, 95); }
    add(['lift3', 'lift2', 'lift1'], 85);
    return out.concat([['neck_shut', 200], ['neck', 320]]);
  }
  // * stands for the way he rests just now, > for the side he faces.
  var MOVES = {
    blink: [['*blink', 130]],
    ears: [['sit_ear1', 90], ['sit_ear2', 420], ['sit_ear1', 90]],
    listen: [['sit_ear2', 90], ['sit_listen', 900], ['sit_ear2', 90]],
    wag: [['sit_wag1', 130], ['sit_wag2', 190], ['sit_wag1', 130], ['sit', 110], ['sit_wag3', 190]],
    wash: washing(),
    circle: [['riser1', 90], ['riser2', 90], ['turn1', 110], ['away1', 120], ['away2', 120], ['away3', 130], ['away4', 120], ['away5', 120], ['turn2', 110], ['downl1', 100], ['downl2', 110]],
    seat: [['down>1', 75], ['down>2', 75]],
    yawn: [['yawn0', 420], ['yawn1', 170], ['yawn2', 300], ['yawn2', 300], ['yawn2', 300], ['yawn3', 190], ['yawn0', 500]],
    tail: [['loaf_tail', 420]],
    swing: [['lie_wag1', 150], ['lie_wag2', 260], ['lie_wag1', 150], ['lie', 130], ['lie_wag3', 260]],
    doze: [['loaf_sleepy', 700], ['loaf_shut', 900]],
    breath: [['sleep1', 520], ['sleep2', 900], ['sleep3', 520], ['sleep0', 900]],
    flick: [['sleep_ear', 150]],
    wake: [['sleep_ear', 170], ['loaf_shut', 220], ['loaf_alert', 420]],
    petsit: [['sit_happy', 260], ['sit_happy2', 260], ['sit_happy', 260], ['sit_happy2', 260], ['sit_happy', 500]],
    petloaf: [['loaf_happy', 1500]],
    petlie: [['lie_happy', 1500]],
    petsleep: [['loaf_happy', 1500], ['loaf_shut', 700]],
    charge: [['sit_ear1', 120], ['sit_listen', 260], ['charge0', 130], ['charge1', 130], ['charge2', 130], ['charge3', 140], ['charge4', 170], ['charge5', 620], ['sit_alert', 240]]
  };

  // Ground under each picture of the gallop, from where its paws stand: 1 pushes off with the hind paws, 2 is in the air,
  // 3 comes down on the front paws, 0 has passed over them.
  var GALLOP = [11, 17, 16, 16];

  function random(seed) {
    var a = seed >>> 0;
    return function () {
      a = (a + 0x6D2B79F5) >>> 0;
      var t = a;
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }
  function clamp(v, a, b) { return v < a ? a : v > b ? b : v; }
  function far(a, b) { var x = a.x - b.x, y = a.y - b.y; return Math.sqrt(x * x + y * y); }

  function Dot(o) {
    this.art = o.art;
    this.s = o.scale || 2;
    this.grid = o.grid || 1;                           // one pixel of the screen, in the units of the places
    this.pace = o.pace || 1;                           // below 1 his moods change sooner (the demo)
    this.own = o.own !== false;                        // may he walk off on his own
    this.desk = !!o.desk;                              // he lives on a desktop, where people work all day
    this.lively = !!o.lively;                          // on a desktop: comes along sooner and more often
    this.alone = !!o.alone;                            // nobody tells him where the pointer is: he wakes by himself now and then
    this.rnd = random(o.seed === undefined ? 1 : o.seed);
    this.mode = 'new';                                 // rest walk turn wait leap fall away
    this.phase = 'sit';                                // while he rests: sit loaf lie sleep
    this.frame = 'sit'; this.x = 0; this.y = 0; this.dir = 1;
    this.id = null; this.off = 0; this.gait = 0; this.until = 0; this.moving = false;
    this.p = null; this.seen = null; this.fast = false; this.moved = -1e9;
    this.goal = null; this.anim = null; this.after = null;
    this.on = false; this.light = 1; this.lightTo = 1; this.lightAt = 0;
    this.petted = false; this.scene = false; this.stay = 0; this.over = null; this.t = null;
    this.kept = false; this.due = null; this.leave = 0; this.easy = 0; this.slept = 0; this.last = null; this.was = null; this.arrived = null; this.halt = false;
    this.hopped = -1e9; this.settle = 1500; this.steps = 0;
    this.setArt();
  }
  var D = Dot.prototype;

  D.q = function (v) { return Math.round(v / this.grid) * this.grid; };
  D.setArt = function () {                             // a move whose pictures are not drawn yet is left out
    var f = this.art.frames, can = {};
    Object.keys(MOVES).forEach(function (k) {
      can[k] = MOVES[k].every(function (q) { return q[0].charAt(0) === '*' || f[q[0].replace('>', 'r')]; });
    });
    this.can = can;
  };
  D.span = function (a, b) { return (a + (b - a) * this.rnd()) * this.pace; };

  // ---- what comes from outside ----

  D.pointer = function (x, y, now) {
    var q = { x: x, y: y, t: now };
    if (this.p) {
      var d = far(q, this.p), dt = Math.max(8, now - this.p.t);
      if (d < 1) return;
      if (d > 60 * this.s && d / dt > 1.1 * this.s) this.fast = true;
    }
    this.p = q; this.moved = now;
  };
  D.call = function (x, y, now) {                      // a finger tapped: come here, however near it is
    this.p = { x: x, y: y, t: now }; this.moved = now; this.fast = true; this.called = true; this.stay = 0; this.kept = false; this.easy = 0;
    if (this.due !== null) this.due = Math.max(this.due, now + 60000 * this.pace);
  };
  D.keep = function (on) { this.kept = !!on; if (on && this.goal && this.goal.kind !== 'quiet') this.halt = true; };
  D.pet = function () { this.petted = true; };
  D.bye = function (now) {                             // off the edge and out of sight; he comes back when the pointer moves
    if (this.visible && this.mode !== 'away') { this.fall(now); this.gone = true; }
  };
  D.device = function (m, now) {
    var on = !!m.on;
    if (on && !this.on) this.scene = true;
    if (!on && this.on) { this.scene = false; this.fade = true; this.stay = 0; }
    this.on = on;
    var q = typeof m.signal === 'number' ? clamp(m.signal, 0, 100) : 100;
    this.lightTo = on ? 2 + Math.round(q / 50) : 1;    // 1 as he is, 2 to 4 with a device
    this.lightAt = now;
  };

  // ---- the edges ----

  D.look = function (w) {
    var s = this.s, b = w.bounds, raw = [], open = [], i;
    function use(l) {
      var g = { id: l.id, x0: Math.max(l.x0, b.x), x1: Math.min(l.x1, b.x + b.w), y: l.y, ox: l.ox === undefined ? l.x0 : l.ox,
        room: l.room || 0, refuge: !!l.refuge, tall: l.tall || 1e9, perch: !!l.perch, busy: !!l.busy };
      g.t0 = Math.max(l.x0, g.ox + (l.ends || 0)); g.t1 = Math.min(l.x1, (l.wide ? g.ox + l.wide : l.x1) - (l.ends || 0));
      g.lo = Math.ceil(g.x0 + FOOT * s); g.hi = Math.floor(g.x1 - FOOT * s);
      return g;
    }
    var list = w.ledges || [];
    for (i = 0; i < list.length && raw.length < 60; i++) {
      var l = use(list[i]);
      if (l.hi >= l.lo && l.y - TALL * s >= b.y && l.y <= b.y + b.h) raw.push(l);
    }
    if (!raw.some(function (l) { return !l.refuge; })) raw.push(use({ id: 'floor', x0: b.x, x1: b.x + b.w, y: b.y + b.h }));
    var hard = (w.quiet || []).filter(function (q) { return q.hard; });
    raw.forEach(function (l) {
      var parts = [[l.lo, l.hi]];
      hard.forEach(function (q) {
        if (l.y <= q.y || l.y - TALL * s >= q.y + q.h) return;
        var a = q.x - (WIDE + 3) * s, z = q.x + q.w + (WIDE + 3) * s, next = [];   // he may stop a step short
        parts.forEach(function (p) {
          if (p[0] < a) next.push([p[0], Math.min(p[1], a)]);
          if (p[1] > z) next.push([Math.max(p[0], z), p[1]]);
        });
        parts = next;
      });
      parts.forEach(function (p) {
        var g = {}; for (var k in l) g[k] = l[k];
        g.lo = p[0]; g.hi = p[1];
        if (g.hi >= g.lo) open.push(g);
      });
    });
    this.w = w; this.raw = raw; this.open = open;
  };
  function find(list, id, x) {
    var best = null;
    list.forEach(function (l) {
      if (l.id === id && x >= l.lo - 1 && x <= l.hi + 1) best = l;
    });
    return best;
  }
  D.under = function () { return find(this.raw, this.id, this.x); };

  D.blocked = function (x, y, soft, ease) {            // would he cover something that should stay clear
    var s = this.s, wide = (WIDE - (ease || 0)) * s, q = this.w.quiet || [];
    for (var i = 0; i < q.length; i++) {
      if (!q[i].hard && !soft) continue;
      if (x + wide > q[i].x && x - wide < q[i].x + q[i].w && y > q[i].y && y - TALL * s < q[i].y + q[i].h) return q[i];
    }
    return null;
  };

  // The best place near the pointer: on an edge, better below it than above, and not on top of it.
  D.near = function (p) {
    var s = this.s, me = this, best = null, cost = 1e18;
    this.open.forEach(function (l) {
      if (l.refuge) return;
      var x = clamp(p.x, l.lo, l.hi), up = l.y - p.y;
      if (up > -30 * s && up < 70 * s) {               // the pointer is where he would sit: stop beside it
        var side = (me.x <= p.x ? -1 : 1) * 32 * s;
        x = p.x + side;
        if (x < l.lo || x > l.hi) x = p.x - side;
        if (x < l.lo || x > l.hi) {                    // no room on either side: stay, or the far end; never to and fro
          x = l.id === me.id && me.x >= l.lo && me.x <= l.hi ? me.x : p.x - l.lo > l.hi - p.x ? l.lo : l.hi;
        }
      }
      var c = Math.abs(p.x - x) + (up < 0 ? -1.7 * up : up);
      if (l.id === me.id) c -= 50 * s;
      if (c < cost) { cost = c; best = { id: l.id, x: x, off: x - l.ox }; }
    });
    return best;
  };

  // The same on a desktop: beside the pointer on the edge he is on, where he covers nothing somebody works in. Onto another
  // edge only when this one does not lead there, one hop at a time and not soon after the last one.
  D.close = function (p, now) {
    var s = this.s, me = this, w = this.w, here = this.under(), hop = now > this.hopped + (this.lively ? 25000 : 50000) * this.pace;
    if (!here) return null;
    here = find(this.open, this.id, this.x) || here;
    function spot(l) {                                 // the best place on one edge
      var xs = [p.x - 34 * s, p.x + 34 * s, l.lo, l.hi], best = null, cost = 1e18;
      (w.quiet || []).forEach(function (q) { xs.push(q.x - WIDE * s - 1, q.x + q.w + WIDE * s + 1); });
      xs.forEach(function (x) {
        x = Math.round(x);
        if (x < l.lo || x > l.hi || !l.refuge && me.blocked(x, l.y, true)) return;
        var c = Math.abs(p.x - x) + Math.abs(me.x - x) * .1 + (Math.abs(x - p.x) < 30 * s && Math.abs(l.y - p.y) < 80 * s ? 200 * s : 0);
        if (c < cost) { cost = c; best = { id: l.id, x: x, off: x - l.ox, far: Math.abs(p.x - x), y: l.y }; }
      });
      return best;
    }
    var stay = spot(here), other = null, low = 1e18;
    if (here.refuge && p.y > here.y - here.tall) return null;          // somebody uses the panel
    if (stay && stay.far < 350 && !here.refuge || !hop) return stay;
    this.open.forEach(function (l) {
      if (l === here || l.refuge && l.tall < TALL * s || !me.hop(here, l)) return;
      var q = spot(l), c;
      if (!q) return;
      c = q.far + .3 * Math.abs(l.y - p.y) + (l.refuge ? 300 : 0) + (l.busy ? 200 : 0);
      if (c < low) { low = c; other = q; other.hop = true; other.x = clamp(me.x, l.lo, l.hi); if (!l.refuge && me.blocked(other.x, l.y, true)) other.x = q.x; other.off = other.x - l.ox; }
    });
    return other && (!stay || low + 250 < stay.far + (here.refuge ? 300 : 0)) ? other : stay;
  };

  // He notices that the pointer has come to rest somewhere else: a look, then he strolls over. Small moves do not count.
  D.notice = function (now) {
    var s = this.s, live = this.lively, p = this.p, g, me = this, asleep = this.phase === 'sleep';
    if (!p || this.kept || now < this.stay || this.anim && !this.called && !/^(blink|wash|ears|listen|wag|swing|tail|breath)$/.test(this.anim.name)) return;
    if (!this.called) {
      if (now < this.easy || now < this.moved + this.settle) return;
      var d = this.seen ? far(p, this.seen) : 1e9;
      if (asleep ? d < 420 || now < this.slept + 25000 * this.pace : d < (live ? 90 : 140)) {
        if (asleep && d > 40 && now > (this.flicked || -1e9) + 20000) { this.flicked = now; this.play('flick', now); }
        return;
      }
    }
    var called = this.called;
    if (asleep) { this.play('wake', now, function (t) { this.rest(t); this.seen = null; this.easy = t + 300; this.called = called; }); return; }
    g = this.close(p, now);
    this.seen = p; this.called = false;
    this.settle = live ? this.span(500, 1000) : this.span(1000, 2200);
    if (!g || !g.hop && Math.abs(g.x - this.x) < (called ? 8 : live ? 80 : 120)) return;
    this.play([[this.phase + '_alert', called ? 200 : this.span(live ? 350 : 500, live ? 700 : 1100)]], now, function (t) {
      g = me.close(me.p, t);                           // the pointer may have gone on meanwhile
      if (!g || !g.hop && Math.abs(g.x - me.x) < 8 * s) { me.rest(t); return; }
      g.kind = 'follow'; g.trot = called || Math.abs(g.x - me.x) > (live ? 240 : 360); me.seen = me.p; me.go(g, t);
    });
  };

  // The top of a window worth a visit: rather near, rather not where he was last or where somebody works.
  D.perch = function (not) {
    var s = this.s, me = this, best = null, cost = 1e18, here = this.under();
    here = here && find(this.open, this.id, this.x) || here;
    if (!here) return null;
    this.open.forEach(function (l) {
      if (!l.perch || l === here || l.id === not) return;
      var in0 = clamp(me.x, l.lo, l.hi), x = null, k;
      for (k = 0; k < 6 && x === null; k++) {
        x = Math.round(l.lo + me.rnd() * (l.hi - l.lo));
        if (k < 4 && l.hi - l.lo > 220 * s && Math.abs(x - in0) < 90 * s) x = null;        // a little walk along the edge
        else if (me.blocked(x, l.y, true)) x = null;
      }
      if (x === null || !me.route(here, l)) return;
      var c = .4 * (Math.abs(x - me.x) + Math.abs(l.y - me.y)) + me.rnd() * 500 * s + (l.busy ? 400 * s : 0) + (l.id === me.last ? 500 * s : 0);
      if (c < cost) { cost = c; best = { id: l.id, x: x, off: x - l.ox }; }
    });
    return best;
  };

  // A place where he covers nothing: the nearest one, a refuge only when there is no other.
  D.clear = function (not) {
    var s = this.s, me = this, best = null, cost = 1e18;
    this.open.forEach(function (l) {
      if (l.refuge && l.tall < 20 * s || l.id === not) return;
      var n = Math.min(40, Math.ceil((l.hi - l.lo) / (20 * s)));
      for (var i = 0; i <= n; i++) {
        var x = Math.round(l.lo + (l.hi - l.lo) * (n ? i / n : .5));
        if (!l.refuge && me.blocked(x, l.y, true)) continue;
        var c = Math.abs(x - me.x) + 1.5 * Math.abs(l.y - me.y) + (l.refuge ? 1e6 : 0);
        if (c < cost) { cost = c; best = { id: l.id, x: x, off: x - l.ox }; }
      }
    });
    return best;
  };

  D.hop = function (a, b) {                            // what it costs to jump from one edge to another; 0: he cannot
    var s = this.s, gap = Math.max(0, b.lo - a.hi, a.lo - b.hi), dy = Math.abs(a.y - b.y);
    if (gap > (this.desk ? Math.max(340, 170 * s) : 170 * s)) return 0;
    if (a.y - b.y > (this.desk ? this.w.bounds.h : Math.max(260 * s, .8 * this.w.bounds.h))) return 0;
    return 40 * s + gap * 1.5 + dy * .5 + dy * dy / (260 * s);
  };
  D.route = function (from, to) {                      // the first edge to jump to on the cheapest way
    var list = this.open.filter(function (l) { return !l.refuge || l === to; }), n = list.length, me = this;
    var cost = [], first = [], at = [], done = [], i, k;
    for (i = 0; i < n; i++) {
      var c = list[i] === from ? 0 : this.hop(from, list[i]);
      var same = list[i] === from;
      cost[i] = same ? 1e18 : c ? c : 1e18; first[i] = i; done[i] = same;
      at[i] = clamp(me.x, list[i].lo, list[i].hi);
      cost[i] += Math.abs(at[i] - me.x);
    }
    for (k = 0; k < n; k++) {
      var b = -1;
      for (i = 0; i < n; i++) if (!done[i] && cost[i] < 1e17 && (b < 0 || cost[i] < cost[b])) b = i;
      if (b < 0) return null;
      if (list[b] === to) return list[first[b]];
      done[b] = true;
      for (i = 0; i < n; i++) {
        if (done[i]) continue;
        c = this.hop(list[b], list[i]);
        if (!c) continue;
        var x = clamp(at[b], list[i].lo, list[i].hi);
        c += cost[b] + Math.abs(x - at[b]);
        if (c < cost[i]) { cost[i] = c; first[i] = first[b]; at[i] = x; }
      }
    }
    return null;
  };

  // ---- moving ----

  D.stand = function (l, x) { this.id = l.id; this.x = this.q(x); this.y = l.y; this.off = this.x - l.ox; };
  D.play = function (name, now, after) {
    if (typeof name !== 'string') {                    // a list of pictures of its own: [picture, time, steps to take]
      var art = this.art.frames, me = this;
      name = name.filter(function (q) { return art[q[0].replace('>', me.face(me.dir))]; });
      if (!name.length) { this.anim = null; if (after) after.call(this, now); return; }
      this.anim = { list: name, i: 0, until: now + name[0][1], name: 'look' }; this.after = after || null; this.show(); return;
    }
    if (!this.can[name]) { this.anim = null; if (after) after.call(this, now); return; }
    this.anim = { list: MOVES[name], i: 0, until: now + MOVES[name][0][1], name: name };
    this.after = after || null;
    this.show();
  };
  D.show = function () {
    var base = this.phase === 'sleep' ? 'sleep0' : this.phase, f = base;
    if (this.anim) {
      f = this.anim.list[this.anim.i][0].replace('>', this.face(this.dir));
      if (f === '*blink') f = this.phase === 'sleep' ? 'sleep0' : base + '_blink';
    }
    this.frame = f;
  };
  D.rest = function (now, phase) {
    this.mode = 'rest'; this.phase = phase || 'sit'; this.goal = null; this.anim = null; this.after = null;
    if (!this.desk) this.seen = this.p;                // on a desktop: only what he has thought about counts as seen
    this.fast = false; this.called = false;
    this.act = now + this.span(1400, 3200);
    if (this.phase === 'sleep') this.slept = now;
    this.change = this.phase === 'sleep' ? 1e18 : now + (this.phase === 'sit' ? this.span(13000, 21000) : this.span(14000, 26000));
    if (this.phase === 'sit') this.washed = false;
    this.breaths = 0; this.nap = false; this.show();
  };
  D.go = function (goal, now) {
    if (this.scene) return;
    this.goal = goal; this.anim = null; this.after = null;
    if (this.mode === 'rest') {
      this.mode = 'walk'; this.gait = 0; this.until = now; this.moving = false; this.steps = 0; this.rise = this.desk && goal.run ? 0 : 2;
    }
  };
  D.face = function (d) { return d > 0 ? 'r' : 'l'; };

  D.leap = function (to, x, now, low) {                // an arc from here to a place on another edge
    var s = this.s, g = (low ? 2600 : 2300) * (this.desk ? Math.max(s, 1.1) : s) / 1e6, top = Math.min(this.y, to.y) - (low ? 5 : this.desk ? Math.max(13, .14 * Math.abs(x - this.x) / s) : 13) * s;
    var up = Math.sqrt(2 * (this.y - top) / g), down = Math.sqrt(2 * (to.y - top) / g);
    this.mode = 'leap'; this.rise = 0;
    if (!low) this.hopped = now;
    this.air = { x: this.x, y: this.y, t: now, up: up, all: up + down, g: g, top: top, id: to.id, off: x - to.ox, y1: to.y, low: !!low };
    if (x !== this.x) this.dir = x > this.x ? 1 : -1;
    this.frame = 'leap' + this.face(this.dir);
  };
  D.fall = function (now) { this.mode = 'fall'; this.rise = 0; this.v = 0; this.t = now; this.goal = null; this.anim = null; this.after = null; this.frame = 'land' + this.face(this.dir); };

  D.walk = function (now) {                            // called when the last step is over: decide the next one
    var s = this.s, step = this.q(this.art.stride * s), here = this.under(), g = this.goal;
    if (!here) return this.fall(now);
    if (this.landed) { this.landed = false; this.frame = 'stand' + this.face(this.dir); this.until = now + this.span(500, 900) / this.pace; return; }
    here = find(this.open, this.id, this.x) || here;
    if (!g) return this.rest(now);
    var to = null, me = this;
    this.open.forEach(function (l) {
      if (l.id !== g.id) return;
      var x = clamp(l.ox + g.off, l.lo, l.hi);
      if (!to || Math.abs(x - l.ox - g.off) < Math.abs(to.x - l.ox - g.off)) to = { l: l, x: x };
    });
    if (!to) { this.goal = null; return this.settleIn(now); }
    var aim = to.x, hop = null;
    if (to.l !== here && !(to.l.id === here.id && to.x >= here.lo && to.x <= here.hi)) {
      hop = this.route(here, to.l);
      if (!hop) return this.settleIn(now);
      aim = clamp(this.x, Math.max(here.lo, hop.lo - 60 * s), Math.min(here.hi, hop.hi + 60 * s));
      if (Math.max(here.lo, hop.lo - 60 * s) > Math.min(here.hi, hop.hi + 60 * s)) aim = hop.lo > here.hi ? here.hi : here.lo;
    }
    var d = aim - this.x, dir = d > 0 ? 1 : -1;
    if (Math.abs(d) < step || (d > 0 ? this.x + step > here.hi : this.x - step < here.lo)) {
      if (!hop) return this.settleIn(now);
      var lead = to.x > this.x ? 1 : -1, x = clamp(this.x + lead * 26 * s, hop.lo, hop.hi);
      if (Math.abs(x - this.x) < 8 * s) x = clamp(this.x - lead * 26 * s, hop.lo, hop.hi);
      this.mode = 'wait'; this.frame = hop.y < this.y - 20 * s ? 'sit_alert' : 'stand' + this.face(x > this.x ? 1 : -1);
      this.jump = { id: hop.id, off: x - hop.ox, dir: x > this.x ? 1 : -1, low: this.desk && !!this.art.frames.pouncer0 }; this.until = now + (hop.y < this.y ? 230 : 130);
      return;
    }
    if (this.moving && dir !== this.dir) {             // he turns through the front, never mirrored
      this.dir = dir; this.moving = false; this.frame = 'sit'; this.until = now + 110; return;
    }
    this.dir = dir;
    if (this.rise && !this.moving) {                   // up from sitting
      this.frame = 'rise' + this.face(dir) + (3 - this.rise); this.rise--; this.until = now + 65; return;
    }
    var left = Math.abs(d);
    if (!this.desk && g.run && this.moving && this.gait % 4 === 3 && left > 95 * s) {
      var x1 = this.x + dir * 42 * s;                  // running: a flat bound, then a few steps
      if (x1 >= here.lo && x1 <= here.hi) { this.gait++; this.leap(here, x1, now, true); return; }
    }
    if (this.desk && g.run && left > 60 * s && this.art.frames.runr0) {      // a gallop: the third picture is in the air
      var k = this.galop = this.moving && this.galop !== undefined ? (this.galop + 1) % 4 : 0, x2 = this.x + dir * this.q(GALLOP[k] * s);
      if (x2 >= here.lo && x2 <= here.hi) {
        this.x = x2; this.off = this.x - here.ox; this.moving = true; this.gait = 0;
        this.frame = 'run' + this.face(dir) + k; this.until = now + 45; return;
      }
    }
    this.galop = undefined;
    if (this.moving) { this.x += dir * step; this.off = this.x - here.ox; }
    this.gait = (this.gait + 1) % 8; this.moving = true;
    this.frame = 'walk' + this.face(dir) + this.gait;
    if (this.desk && !g.run) {                         // he starts and stops slowly, a trot only on a long way
      var n = this.steps++, slow = left < 10 * s ? 115 : left < 20 * s ? 92 : left < 34 * s ? 76 : 0, base = g.trot ? 36 : 56;
      this.until = now + Math.max(slow, n < 2 ? 105 : n < 4 ? 84 : n < 7 && g.trot ? 62 : base); return;
    }
    this.until = now + (left < 14 * s ? 100 : left < 40 * s ? 67 : g.run && left > 95 * s ? 33 : g.kind === 'own' ? 67 : 50);
  };
  D.settleIn = function (now) {                        // he is there, or as near as he can get
    var g = this.goal, l = this.under();
    this.mode = 'rest'; this.phase = 'sit';
    if (this.desk && g) this.easy = now + (g.hop ? this.span(4000, 7000) : this.lively ? this.span(2500, 6000) : this.span(5000, 13000));
    this.arrived = l && l.busy ? l.id : null;          // he came on purpose: standing on the edge is in nobody's way
    if (g && g.kind === 'visit') { this.last = this.id; this.due = now + this.span(70000, 160000); }
    if (l && l.refuge) { this.rest(now, l.tall >= TALL * this.s ? 'sit' : 'sleep'); return; }
    this.rest(now);
    this.play('seat', now);
    if (g && g.kind === 'device') { this.stay = now + 25000 * this.pace; this.play('seat', now, function (t) { this.play('listen', t); }); }
  };

  D.idle = function (now) {                            // at rest: the small things, and slowly to sleep
    var a = this.anim, l = this.under();
    if (a) {
      while (now >= a.until) {
        a.i++;
        if (a.i >= a.list.length) {
          var f = this.after; this.anim = null; this.after = null;
          this.act = now + this.span(1800, 5200); this.show();
          if (f) f.call(this, now);
          return;
        }
        a.until = Math.max(a.until + a.list[a.i][1], now + 1);
      }
      this.show(); return;
    }
    if (now >= this.change) {
      if (this.phase === 'sit') {
        this.change = 1e18;
        this.play('yawn', now, function (t) {
          var u = this.under();
          var lie = u && !u.busy && u.room >= HANG * this.s && this.x - LIE * this.s >= u.t0 && this.x + LIE * this.s <= u.t1;
          var room = u && this.x - 26 * this.s >= u.x0 && this.x + 26 * this.s <= u.x1;
          if (lie || !room || this.rnd() < .3) this.rest(t, lie ? 'lie' : 'loaf');
          else this.play('circle', t, function (q) { this.rest(q, 'loaf'); });      // once round before he folds up
        });
      } else if (this.phase !== 'sleep') {
        this.change = 1e18;
        this.play('doze', now, function (t) { this.rest(t, 'sleep'); this.act = t + 500; });
      }
      return;
    }
    if (now < this.act) return;
    if (this.phase === 'sleep') {
      if (this.breaths < 6) { this.breaths++; this.play('breath', now); if (this.anim) this.after = function (t) { this.act = t + 300; }; }
      else if (this.alone && this.act < 1e17 && !this.nap) { this.nap = true; this.act = now + this.span(180000, 480000); }
      else if (this.nap) { this.nap = false; this.play('wake', now, function (t) { this.rest(t); }); }
      else this.act = 1e18;
      return;
    }
    if (this.own && (!this.desk || this.alone) && !this.kept && !this.on && now > this.moved + 6000 * this.pace && !(l && l.refuge) && this.rnd() < .13) {
      var spots = this.open.filter(function (q) { return !q.refuge && !q.busy; });
      if (spots.length) {
        var q = spots[Math.floor(this.rnd() * spots.length)], x = Math.round(q.lo + this.rnd() * (q.hi - q.lo));
        if (!this.blocked(x, q.y, true) && Math.abs(x - this.x) + Math.abs(q.y - this.y) > 60 * this.s) {
          this.go({ id: q.id, x: x, off: x - q.ox, kind: 'own' }, now); return;
        }
      }
    }
    var r = this.rnd(), pick;
    if (this.phase === 'sit') {
      if (!this.washed && r < .45) { pick = 'wash'; this.washed = true; } else pick = r < .62 ? 'blink' : r < .74 ? 'ears' : r < .84 ? 'listen' : 'wag';
    } else if (this.phase === 'lie') pick = r < .45 ? 'blink' : 'swing';
    else pick = r < .6 ? 'blink' : 'tail';
    this.act = now + this.span(1800, 5200);
    this.play(pick, now);
  };

  D.isOver = function () {
    var f = this.art.frames[this.frame], s = this.s, p = this.p;
    if (!f || !p) return false;
    var x = p.x - (this.x - f.ax * s), y = p.y - (this.y - f.ay * s);
    return x >= 0 && y >= 0 && x < f.w * s && y < f.ay * s;
  };

  // What a guest on somebody's desktop does by himself: give a window back when it is worked in, visit another now and then.
  D.manners = function (now) {
    var s = this.s, l = this.under(), g = null;
    if (!l) return;
    var busy = l.busy ? l.id : null;
    if (busy && this.was !== busy && this.arrived !== busy) {
      this.leave = now + this.span(5000, 9000);
      if (this.phase === 'lie') this.rest(now);        // his tail is off it at once
    }
    if (!busy) { this.leave = 0; this.arrived = null; }
    this.was = busy;
    if (this.due === null) this.due = now + this.span(12000, 26000);
    if (this.leave && now >= this.leave && !this.kept && now > this.moved + 4000) {
      this.leave = 0;
      g = this.perch(l.id) || this.clear(l.id);
      if (g) { g.kind = 'quiet'; g.trot = Math.abs(g.x - this.x) > 300; this.go(g, now); this.seen = this.p; this.due = now + this.span(60000, 150000); return; }
    }
    if (l.refuge && this.phase !== 'sleep' && !this.kept && this.isOver() && now - this.moved > 600) {     // the pointer wants something in the panel
      var x = this.p.x + (this.x < this.p.x || this.p.x + 110 * s > l.hi ? -110 : 110) * s;
      if (x < l.lo) x = this.p.x + 110 * s;
      if (x <= l.hi) { this.go({ id: l.id, x: x, off: x - l.ox, kind: 'quiet' }, now); return; }
    }
    if (this.kept || !this.own || this.on || this.called || now < this.due || now < this.stay || now < this.moved + 12000 * this.pace || now < this.hopped + 30000 * this.pace) return;
    if (this.phase === 'sleep' || this.anim) return;
    g = this.perch(null);
    if (g) {
      g.kind = 'visit'; this.go(g, now);
    } else this.due = now + this.span(20000, 40000);
  };

  D.sleepNow = function (now) {
    this.rest(now, 'sleep'); this.breaths = 99; this.act = 1e18; this.change = 1e18;
  };
  D.appear = function (now) {                          // comes up from below the lower edge
    var s = this.s, best = null, me = this, px = this.p ? this.p.x : this.x;
    this.open.forEach(function (l) { if (!l.refuge && (!best || l.y > best.y || (l.y === best.y && Math.abs(clamp(px, l.lo, l.hi) - px) < Math.abs(clamp(px, best.lo, best.hi) - px)))) best = l; });
    if (!best) return false;
    var x = Math.round(clamp(me.x, best.lo, best.hi)), c;
    if (this.desk && this.blocked(x, best.y, true)) {   // not into somebody's work, only to be sent off again
      this.y = this.w.bounds.y + this.w.bounds.h; c = this.clear();
      if (!c) return false;
      best = null; this.open.forEach(function (l) { if (l.id === c.id && c.x >= l.lo && c.x <= l.hi) best = l; });
      x = c.x;
    }
    this.x = x; this.y = this.w.bounds.y + this.w.bounds.h + 44 * s;
    this.leap(best, x, now);
    return true;
  };

  D.step = function (now, w) {
    var s = this.s, b = w.bounds, l, me = this, dt, k, x;
    this.look(w);
    if (this.t === null) this.t = now;

    while (this.light !== this.lightTo && now >= this.lightAt + 260) { this.light += this.light < this.lightTo ? 1 : -1; this.lightAt += 260; }

    if (w.hidden) { this.mode = 'away'; this.visible = false; this.scene = false; this.goal = null; return this.view(now, null); }

    if (w.calm) {                                      // no way there, no movement: he is simply asleep somewhere sensible
      this.light = this.lightTo; this.scene = false;
      l = this.mode === 'new' || this.mode === 'away' ? null : this.under();
      if (l) this.stand(l, l.ox + this.off);
      l = l && find(this.raw, this.id, this.x);
      if (!l || this.blocked(this.x, this.y, true)) {
        if (!l) {
          this.open.forEach(function (q) { if (!q.refuge && (!l || q.y > l.y || (q.y === l.y && q.hi > l.hi))) l = q; });
          if (l) this.stand(l, l.hi - 14 * s);
        }
        if (this.blocked(this.x, this.y, true)) {
          var c = this.clear();
          if (c) { this.id = c.id; this.x = c.x; this.y = this.under().y; this.off = c.off; } else { this.mode = 'away'; this.visible = false; return this.view(now, null); }
        }
      }
      this.visible = true;
      if (this.petted) { this.petted = false; this.rest(now, 'sleep'); this.play('petloaf', now); }
      if (this.phase !== 'sleep' || this.mode !== 'rest' || !this.anim) this.sleepNow(now);
      else if (now >= this.anim.until) this.sleepNow(now);
      return this.view(now, this.anim ? this.anim.until - now : null);
    }

    if (this.mode === 'new' || this.mode === 'away') {
      if (this.mode === 'new') { this.x = Math.round(b.x + b.w * (.35 + .3 * this.rnd())); this.gone = false; }
      if (this.gone && now - this.moved > 400) return this.view(now, null);
      this.gone = false;
      if (!this.appear(now)) { if (this.desk) { this.mode = 'away'; this.visible = false; this.gone = true; } return this.view(now, null); }
      this.visible = true;
    }

    // The edge he is on may have moved or gone.
    if (this.mode === 'rest' || this.mode === 'walk' || this.mode === 'wait') {
      var had = null;
      this.raw.forEach(function (q) { if (q.id === me.id && !had) had = q; });
      if (had) { this.x = this.q(had.ox + this.off); this.y = had.y; }
      if (!this.under()) this.fall(now);
    }

    if (this.scene && (this.mode === 'rest' || this.mode === 'walk')) {   // a device: charge up, then to its window
      this.scene = false; this.rest(now); this.change = 1e18; this.stay = now + 6000;
      this.play('charge', now, function (t) {
        this.rest(t);
        var h = null;
        this.open.forEach(function (q) { if (q.id === me.w.home && !q.refuge && (!h || q.hi - q.lo > h.hi - h.lo)) h = q; });
        if (h) { var x = Math.round(clamp(this.x, h.lo + (h.hi - h.lo) * .25, h.hi - (h.hi - h.lo) * .25)); this.go({ id: h.id, x: x, off: x - h.ox, kind: 'device', run: true }, t); }
      });
    }

    if (this.mode === 'rest') {
      l = this.under();
      if (this.halt) this.halt = false;
      if (this.fade) { this.fade = false; if (this.phase === 'sit') this.change = Math.min(this.change, now + 1500); }
      if (this.petted && !(this.anim && this.anim.name === 'charge')) {
        this.play(this.phase === 'sleep' ? 'petsleep' : 'pet' + this.phase, now);
        this.seen = this.p;
      }
      this.petted = false;
      var busy = this.anim && (this.anim.name === 'charge' || this.anim.name === 'wake' || this.anim.name.slice(0, 3) === 'pet');
      // Out of the way of the text, or of the window somebody works in.
      if (!busy) {
        var bad = this.blocked(this.x, this.y, now - this.moved > 2500, this.desk ? 4 : 0);   // he stops up to a step short
        if (bad && !(l && l.refuge)) {
          var go = this.clear();
          if (go) { go.kind = 'quiet'; go.run = bad.hard; go.trot = Math.abs(go.x - this.x) > 300; this.go(go, now); this.seen = this.p; } else { this.fall(now); this.gone = true; }
        }
      }
      if (this.desk && this.mode === 'rest' && !busy) this.manners(now);
      if (this.desk && this.mode === 'rest' && !busy) this.notice(now);
      if (!this.desk && this.mode === 'rest' && !busy && this.p && now >= this.stay && !this.kept) {
        var d = this.seen ? far(this.p, this.seen) : 1e9, g, need = this.phase !== 'sleep' ? 45 * s : Math.min(300 * s, .35 * b.w);
        if (this.phase === 'sleep') {
          if (this.fast || d > need) { this.play('wake', now, function (t) { this.rest(t); this.seen = null; }); }
          else if (d > 20 * s && now > (this.flicked || -1e9) + 4000 && !this.anim) { this.flicked = now; this.play('flick', now); }
          this.fast = false;
        } else if (d > need || this.called) {
          g = this.near(this.p);
          if (g && (g.id !== this.id || Math.abs(g.x - this.x) > (this.called ? 8 : 45) * s)) {
            g.kind = 'follow'; g.run = this.fast || Math.abs(g.x - this.x) > 150 * s; this.go(g, now);
          } else if (this.called) { this.called = false; this.seen = this.p; }
        }
      }
      if (this.mode === 'rest') this.idle(now);
    }

    if (this.halt && this.mode === 'walk') { this.halt = false; this.rest(now); this.play('seat', now); }
    for (k = 0; k < 4 && this.mode === 'walk' && now >= this.until; k++) {
      if (this.desk) {                                 // no new way while he is under way; far gone, he stops and thinks again
        if (this.goal && (this.goal.kind === 'follow' || this.goal.kind === 'visit') && this.p && this.seen && !this.goal.cut && !this.goal.hop && far(this.p, this.seen) > (this.goal.kind === 'visit' ? 300 : 650) && now > this.moved + 400) {
          l = find(this.open, this.id, this.x);
          if (l) { x = Math.round(clamp(this.x + this.dir * 12 * s, l.lo, l.hi)); this.goal = { id: l.id, x: x, off: x - l.ox, kind: 'stop', cut: true }; }
        }
      } else if (this.goal && this.goal.kind === 'follow' && this.p) {
        g = this.near(this.p);
        if (g && (g.id !== this.goal.id || Math.abs(g.x - this.goal.x) > 6 * s)) { g.kind = 'follow'; g.run = this.goal.run || Math.abs(g.x - this.x) > 150 * s; this.goal = g; }
      } else if (this.goal && this.goal.kind === 'own' && this.p && (!this.seen || far(this.p, this.seen) > 120 * s)) {
        g = this.near(this.p); if (g) { g.kind = 'follow'; g.run = this.fast; this.goal = g; }
      }
      this.walk(Math.max(this.until, now - 60));
      if (this.mode === 'rest') { this.idle(now); break; }
    }

    if (this.mode === 'wait' && now >= this.until && this.jump.low) {        // he ducks before he jumps
      this.jump.low = false; this.frame = 'pounce' + this.face(this.jump.dir) + 0; this.until = now + 190;
    }
    if (this.mode === 'wait' && now >= this.until) {
      l = null;
      this.open.forEach(function (q) { if (q.id === me.jump.id && q.ox + me.jump.off >= q.lo - 1 && q.ox + me.jump.off <= q.hi + 1) l = q; });
      if (l) this.leap(l, Math.round(l.ox + this.jump.off), now); else { this.mode = 'walk'; this.moving = false; this.until = now; this.walk(now); }
    }

    if (this.mode === 'leap') {
      var a = this.air, to = null, t = now - a.t;
      this.raw.forEach(function (q) { if (q.id === a.id && q.ox + a.off >= q.lo - 1 && q.ox + a.off <= q.hi + 1) to = q; });
      if (!to) this.fall(now);
      else if (t >= a.all) {
        this.stand(to, to.ox + a.off);
        this.mode = 'walk'; this.moving = a.low; this.frame = (a.low || this.desk ? 'land' : 'stand') + this.face(this.dir); this.landed = this.desk && !a.low;
        if (a.low) this.gait = 0;
        this.until = now + (a.low ? 48 : this.desk ? 120 : 130); this.steps = 0;
        if (!this.goal) { this.goal = { id: this.id, off: this.off, x: this.x, kind: 'own' }; }
      } else {
        var v = t < a.up ? a.up - t : t - a.up;
        this.x = this.q(a.x + (to.ox + a.off - a.x) * t / a.all);
        this.y = this.q(a.top + a.g * v * v / 2 + (to.y - a.y1) * t / a.all);
        this.frame = (t < a.all * .62 ? 'leap' : 'land') + this.face(this.dir);
      }
    }

    if (this.mode === 'fall') {
      dt = clamp(now - this.t, 0, 60);
      this.v = Math.min(this.v + dt * 1000 * s / 1e6, 420 * s / 1000);
      var y = this.y + this.v * dt;
      if (this.gone) {
        this.y = this.q(y);
        if (this.y > b.y + b.h + 42 * s) { this.mode = 'away'; this.visible = false; return this.view(now, null); }
      } else {
        l = null;
        this.raw.forEach(function (q) { if (!q.refuge && q.y >= me.y - 1 && me.x >= q.lo && me.x <= q.hi && (!l || q.y < l.y)) l = q; });
        if (!l) {                                      // nothing under him: over to the nearest edge
          var best = 1e18;
          this.raw.forEach(function (q) { var c = Math.abs(clamp(me.x, q.lo, q.hi) - me.x) + Math.abs(q.y - me.y); if (!q.refuge && c < best) { best = c; l = q; } });
          if (l) this.leap(l, Math.round(clamp(this.x, l.lo, l.hi)), now);
        } else if (y >= l.y) {
          this.stand(l, this.x); this.mode = 'walk'; this.moving = false; this.frame = 'stand' + this.face(this.dir);
          this.goal = { id: l.id, off: this.off, x: this.x, kind: 'own' }; this.until = now + 160;
        } else this.y = this.q(y);
      }
    }
    this.t = now;

    var next;
    if (this.mode === 'leap' || this.mode === 'fall') next = 16;
    else if (this.mode === 'rest') next = Math.max(1, (this.anim ? this.anim.until : Math.min(this.act, this.change)) - now);
    else next = Math.max(1, this.until - now);
    if (this.mode === 'rest') {
      if ((w.quiet || []).length && now - this.moved <= 2500 && !(this.under() || {}).refuge) next = Math.min(next, this.moved + 2510 - now);
      if (this.stay > now && !(this.desk && this.phase === 'sleep')) next = Math.min(next, this.stay - now);
      if (this.leave > now) next = Math.min(next, this.leave - now);
      if (this.desk && !this.anim && this.p && !this.kept && (!this.seen || far(this.p, this.seen) >= (this.phase === 'sleep' ? 420 : 90))) {
        l = Math.max(this.moved + this.settle, this.easy, this.stay, this.phase === 'sleep' ? this.slept + 25000 * this.pace : 0) + 1;
        if (l > now) next = Math.min(next, l - now);
      }
    }
    return this.view(now, next > 1e15 ? null : next);
  };

  D.view = function (now, next) {
    if (this.light !== this.lightTo) next = Math.min(next === null ? 1e9 : next, Math.max(1, this.lightAt + 260 - now));
    var here = this.mode === 'rest' && this.visible, hover = here && this.isOver(), l = here ? this.under() : null;
    if (!hover || (l && l.refuge)) this.over = null; else if (this.over === null) this.over = now;
    var pet = this.over !== null && now - this.over >= 250;       // a click on its way to something else goes through
    if (this.over !== null && !pet) next = Math.min(next === null ? 1e9 : next, 251 - (now - this.over));
    return { frame: this.frame, x: this.x, y: this.y, visible: !!this.visible, pettable: pet, light: this.light, next: next,
      state: this.mode === 'rest' ? (this.anim ? this.anim.name : this.phase) : this.mode, phase: this.phase, mode: this.mode,
      veiled: !!this.visible && !!this.blocked(this.x, this.y, false) };
  };

  // ---- pictures ----

  // One picture as rows of letters, and the colors for a brightness of the light (1 to 4).
  function pixels(art, name) {
    var f = art.frames[name];
    return f.px.split('/').map(function (r) {
      var out = '', n = '';
      for (var i = 0; i < r.length; i++) {
        var c = r.charAt(i);
        if (c >= '0' && c <= '9') { n += c; continue; }
        for (var k = n ? +n : 1; k > 0; k--) out += c;
        n = '';
      }
      while (out.length < f.w) out += '.';
      return out;
    });
  }
  function mix(a, b, t) {
    var out = '#';
    for (var i = 1; i < 7; i += 2) {
      var v = Math.round(parseInt(a.substr(i, 2), 16) * (1 - t) + parseInt(b.substr(i, 2), 16) * t);
      out += (v < 16 ? '0' : '') + v.toString(16);
    }
    return out;
  }
  function colors(art, light) {
    var p = {}, k, t = (light - 1) / 3;
    for (k in art.palette) p[k] = art.palette[k];
    p.C = mix(art.palette.C, art.palette.c, t);                   // the signal eye
    p.t = mix(mix(art.palette.C, art.palette.c, .6), art.palette.c, t);   // the tail light
    return p;
  }

  return { Dot: Dot, pixels: pixels, colors: colors, MOVES: MOVES, FOOT: FOOT, TALL: TALL, WIDE: WIDE };
})();
if (typeof module !== 'undefined') module.exports = DotEngine;
