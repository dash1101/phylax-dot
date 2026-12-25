// How well does he come along? Ten minutes of somebody at work, always the same ones, on ordinary desktops.
//   node tests/follow.js [engine.js]     prints the numbers; tests/engine.test.js keeps them from fading
// The way of a hand: quick at first, slower at the end, then a rest. Most of it inside the window in front.
function paths(kind, seed) {
  let a = seed * 7919 + 13; const rnd = () => (a = (a * 48271) % 2147483647) / 2147483647;
  const out = [], stops = []; let t = 1500, x = 900, y = 500;
  const go = (nx, ny, ms, rest) => {
    const x0 = x, y0 = y, n = Math.max(2, Math.round(ms / 16));
    for (let i = 1; i <= n; i++) { const u = i / n, e = u * u * (3 - 2 * u); x = Math.round(x0 + (nx - x0) * e); y = Math.round(y0 + (ny - y0) * e); out.push([t += 16, x, y]); }
    stops.push({ t, x, y, rest, far: Math.hypot(x - x0, y - y0) }); t += rest;
  };
  while (t < 600000) {
    const r = rnd();
    if (kind === 'read') { for (let i = 0; i < 5; i++) go(400 + rnd() * 1000, 200 + rnd() * 700, 500 + rnd() * 500, 1500 + rnd() * 7000); }
    else if (kind === 'write') { go(400 + rnd() * 1100, 200 + rnd() * 700, 400 + rnd() * 400, r < .5 ? 15000 + rnd() * 45000 : 2000 + rnd() * 4000); }
    else { go(60 + rnd() * 1800, 60 + rnd() * 1000, 300 + rnd() * 900, 300 + rnd() * 2500); }
  }
  return { out, stops };
}
const FULL = { x: 0, y: 0, w: 1920, h: 1080 };
const DESKS = {
  'one large window': [[160, 90, 1600, 860]],
  'two side by side': [[0, 60, 955, 976], [965, 60, 955, 976]],
  'a small one over a maximized one': [[500, 300, 900, 500], [0, 0, 1920, 1036]],
  'only a maximized one': [[0, 0, 1920, 1036]],
};
// The first window is the one somebody works in. The same edges the desktop program makes (desk/src/lib.rs).
function world(wins, s) {
  const l = [{ id: 'panel0', x0: 0, x1: 1920, y: 1036, ox: 0, room: 44 }, { id: 'under0', x0: 0, x1: 1920, y: 1080, ox: 0, refuge: true, tall: 44 }];
  wins.forEach((q, i) => { if (q[1] >= 41 * s) l.push({ id: 'w' + i, x0: q[0] + 9 * Math.min(s, 2), x1: q[0] + q[2] - 9 * Math.min(s, 2), y: q[1], ox: q[0], room: q[3], perch: true, busy: i === 0, wide: q[2], ends: 140 }); });
  return { bounds: FULL, ledges: l, quiet: [{ x: wins[0][0], y: wins[0][1], w: wins[0][2], h: wins[0][3] }] };
}
// For every stop of the pointer that lasts: does he set out, how soon, and how near does he come (sideways, in pixels of the screen)?
function measure(E, ART, o, wins, kind, seed) {
  const s = o.scale, d = new E.Dot(Object.assign({ art: ART, seed }, o)), w = world(wins, s), p = paths(kind, seed);
  let i = 0, k = 0, t = 0, due = 0, moving = 0, last = 0, near = [], wait = [], came = 0, asked = 0, cur = null, from = 0;
  while (t < 600000) {
    while (i < p.out.length && p.out[i][0] <= t) { d.pointer(p.out[i][1], p.out[i][2], t); i++; due = t; }
    if (k < p.stops.length && p.stops[k].t <= t) {
      cur = p.stops[k++]; from = d.x;
      cur.ask = cur.rest >= 1500 && Math.abs(d.x - cur.x) > 150; if (cur.ask) asked++;
      cur.done = false;
    }
    if (t >= due) { const v = d.step(t, w); due = v.next === null ? 1e18 : t + Math.max(1, v.next); }
    if (d.mode !== 'rest' && d.mode !== 'away') moving += t - last;
    last = t;
    if (cur && cur.ask && !cur.done) {
      if (Math.abs(d.x - from) > 12 && (cur.x - from) * (d.x - from) > 0 && cur.went === undefined) { cur.went = t - cur.t; wait.push(cur.went); }
      if (Math.abs(d.x - cur.x) <= 100) { cur.done = true; came++; }
    }
    if (cur && t < cur.t + cur.rest) near.push(Math.abs(d.x - cur.x));
    t += 16;
  }
  near.sort((a, b) => a - b); wait.sort((a, b) => a - b);
  return { came: came / Math.max(1, asked), soon: wait.length / Math.max(1, asked), wait: wait[wait.length >> 1] || 0, near: near[near.length >> 1], moving: moving / 600000 };
}
function all(E, ART, o) {
  const out = {};
  for (const name in DESKS) for (const kind of ['read', 'write', 'busy']) {
    const r = [1, 2, 3].map(seed => measure(E, ART, o, DESKS[name], kind, seed)), m = k => r.reduce((a, q) => a + q[k], 0) / 3;
    out[name + ', ' + kind] = { came: m('came'), soon: m('soon'), wait: m('wait'), near: m('near'), moving: m('moving') };
  }
  return out;
}
module.exports = { all, measure, DESKS };
if (require.main === module) {
  const E = require(require('path').resolve(process.argv[2] || __dirname + '/../engine/dot.js')), ART = require('../art/dot-art.js');
  const o = JSON.parse(process.argv[3] || '{"scale":1,"desk":true}');
  const r = all(E, ART, o);
  console.log('                                              came near  set out  after ms  distance  moving');
  for (const k in r) console.log(k.padEnd(48) + `${(r[k].came * 100).toFixed(0)} %`.padStart(6) + `${(r[k].soon * 100).toFixed(0)} %`.padStart(10) + r[k].wait.toFixed(0).padStart(8) + r[k].near.toFixed(0).padStart(10) + `${(r[k].moving * 100).toFixed(0)} %`.padStart(9));
}
