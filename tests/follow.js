// How well does he come along, and how calmly? Ten minutes of somebody at work, always the same ones, on ordinary desktops.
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
// How near he is while the pointer rests, and how calm he is on the way. In a minute: hops, starts, turns on the way.
function measure(E, ART, o, wins, kind, seed) {
  const s = o.scale, d = new E.Dot(Object.assign({ art: ART, seed }, o)), w = world(wins, s), p = paths(kind, seed), END = 600000;
  let i = 0, k = 0, t = 0, due = 0, last = 0, cur = null, hops = 0, starts = 0, turns = 0, fast = 0, moving = 0, near = 0, still = 0, long = 0, came = 0;
  let mode = 'new', dir = 0, x = 0, since = 0, rest = 0, stepAt = 0, quick = false;
  while (t < END) {
    while (i < p.out.length && p.out[i][0] <= t) { d.pointer(p.out[i][1], p.out[i][2], t); i++; due = t; }
    if (k < p.stops.length && p.stops[k].t <= t) cur = p.stops[k++];
    if (t >= due) { const v = d.step(t, w); due = v.next === null ? 1e18 : t + Math.max(1, v.next); }
    const up = d.mode === 'leap' && !d.air.low;
    if (up && mode !== 'hop') hops++;
    const going = d.mode === 'walk' || d.mode === 'wait' || d.mode === 'leap' || d.mode === 'fall';
    if (going && mode === 'rest') { starts++; rest = Math.max(rest, t - since); dir = d.dir; }
    if (!going && mode !== 'rest') since = t;
    if (going && d.dir !== dir) { turns++; dir = d.dir; }
    if (d.x !== x) { quick = d.mode === 'walk' && t - stepAt < 40 || /^run/.test(d.frame) || d.mode === 'leap' && d.air.low; stepAt = t; x = d.x; }
    mode = up ? 'hop' : going ? 'going' : 'rest';
    const dt = t - last; last = t;
    if (going) { moving += dt; if (quick) fast += dt; }
    if (cur && t < cur.t + cur.rest) { still += dt; if (Math.abs(d.x - cur.x) < 300) near += dt; }
    if (cur && cur.rest > 8000 && !cur.done && t >= cur.t + cur.rest - 100) { cur.done = 1; long++; if (Math.abs(d.x - cur.x) < 250) came++; }
    t += 8;
  }
  rest = Math.max(rest, mode === 'rest' ? END - since : 0);
  return { near: near / still, came, long, hops: hops / 10, starts: starts / 10, turns: turns / 10, fast: fast / END, moving: moving / END, rest: rest / 1000 };
}
function all(E, ART, o) {
  const out = {};
  for (const name in DESKS) for (const kind of ['read', 'write', 'busy']) {
    const r = [1, 2, 3].map(seed => measure(E, ART, o, DESKS[name], kind, seed)), q = {};
    for (const k in r[0]) q[k] = r.reduce((a, v) => a + v[k], 0) / 3;
    q.rest = Math.max(...r.map(v => v.rest));
    out[name + ', ' + kind] = q;
  }
  return out;
}
module.exports = { all, measure, DESKS };
if (require.main === module) {
  const E = require(require('path').resolve(process.argv[2] || __dirname + '/../engine/dot.js')), ART = require('../art/dot-art.js');
  const o = JSON.parse(process.argv[3] || '{"scale":1,"desk":true}');
  const r = all(E, ART, o);
  const show = (n, q) => console.log(n.padEnd(42) + `${(q.near * 100).toFixed(0)} %`.padStart(7) + (q.long ? `${(q.came / q.long * 100).toFixed(0)} %` : '-').padStart(7) + q.hops.toFixed(1).padStart(7) + q.starts.toFixed(1).padStart(8)
    + q.turns.toFixed(1).padStart(7) + `${(q.fast * 100).toFixed(0)} %`.padStart(7) + `${(q.moving * 100).toFixed(0)} %`.padStart(8) + q.rest.toFixed(0).padStart(9));
  console.log(''.padEnd(42) + '   near   came   hops  starts  turns   fast  moving  longest');
  const sum = {};
  for (const k in r) { show(k, r[k]); const g = sum[k.split(', ')[1]] = sum[k.split(', ')[1]] || {}; for (const q in r[k]) g[q] = q === 'rest' ? Math.max(g[q] || 0, r[k][q]) : (g[q] || 0) + r[k][q] / 4; }
  for (const k in sum) show('ALL DESKTOPS, ' + k, sum[k]);
}
