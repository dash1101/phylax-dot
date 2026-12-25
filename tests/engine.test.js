// Dot's engine by itself, with fixed seeds: node tests/engine.test.js
const E = require('../engine/dot.js'), ART = require('../art/dot-art.js');
let bad = 0, n = 0;
function ok(v, what) { n++; if (!v) { bad++; console.log('FAILED: ' + what); } }
function test(name, f) { const b = bad; f(); console.log((b === bad ? 'ok   ' : 'BAD  ') + name); }
const W = (o) => Object.assign({ bounds: { x: 0, y: 0, w: 1600, h: 900 }, ledges: [{ id: 'floor', x0: 0, x1: 1600, y: 900 }, { id: 'card', x0: 500, x1: 900, y: 600, room: 200 }, { id: 'high', x0: 1000, x1: 1300, y: 330, room: 200 }], quiet: [] }, o);
// Runs him from t for ms, at 60 steps a second or at the times he asks for, and checks what must always be true.
function run(d, w, t, ms, each, lazy) {
  const end = t + ms; let last = null, calls = 0;
  while (t < end) {
    const world = typeof w === 'function' ? w(t) : w;
    if (each) each(d, t);
    const v = d.step(t, world); calls++;
    check(d, v, world, last);
    last = Object.assign({ t }, v);
    if (lazy) { if (v.next === null) break; t += Math.max(1, v.next); } else t += 16;
  }
  return { t: Math.min(t, end), v: last, calls };
}
function check(d, v, w, last) {
  if (!v.visible) return;
  ok(ART.frames[v.frame], 'picture ' + v.frame);
  ok(Math.abs(v.x / d.grid - Math.round(v.x / d.grid)) < 1e-6 && Math.abs(v.y / d.grid - Math.round(v.y / d.grid)) < 1e-6, 'whole pixels of the screen');
  if (v.mode === 'rest' || v.mode === 'walk' || v.mode === 'wait') {
  const f = ART.frames[v.frame]; if (!f) return;
    ok(w.ledges.concat([{ x0: w.bounds.x, x1: w.bounds.x + w.bounds.w, y: w.bounds.y + w.bounds.h }]).some(l => l.y === v.y && v.x + f.feet[0] * d.s >= l.x0 - 1 && v.x + f.feet[1] * d.s <= l.x1 + 1), `feet on an edge: ${v.mode} ${v.frame} ${v.x},${v.y}`);
    if (last && last.mode === v.mode && last.y === v.y && !w.moves) {
      const dx = Math.abs(v.x - last.x);
      const g = /^run[lr](\d)/.exec(v.frame), a = g ? [11, 17, 16, 16][g[1]] : ART.stride;
      ok(dx === 0 || (Math.abs(dx - d.q(a * d.s)) < 1e-6 && last.frame !== v.frame), `a step is ${a} art pixels and a new picture: ${dx} ${last.frame} ${v.frame}`);
    }
  }
}
const make = (o) => new E.Dot(Object.assign({ art: ART, scale: 2, seed: 3 }, o));

test('comes after the pointer and stops beside it', () => {
  for (const seed of [1, 2, 3, 4, 5]) for (const [scale, grid] of [[1, 1], [2, 1], [3, 1], [1.5, .5], [1.5, 1]]) {
    const d = make({ seed, scale, grid, own: false }), w = W({ ledges: [{ id: 'floor', x0: 0, x1: 1600, y: 900 }] });
    let r = run(d, w, 0, 1500);
    d.pointer(1500, 880, r.t); d.pointer(200, 880, r.t + 40);
    r = run(d, w, r.t + 41, 14000);
    ok(Math.abs(Math.abs(d.x - 200) - 32 * scale) <= 5 * scale, `beside the pointer, not on it: ${d.x} scale ${scale}`);
    ok(d.mode === 'rest', 'rests there');
  }
});
test('slows down before he arrives', () => {
  const d = make(), w = W({ ledges: [{ id: 'floor', x0: 0, x1: 1600, y: 900 }] });
  let r = run(d, w, 0, 1500); d.pointer(100, 880, r.t); d.pointer(1500, 880, r.t + 30);
  const speed = []; let px = null, pt = 0;
  run(d, w, r.t + 31, 12000, (q, t) => { if (px !== null && q.x !== px && (q.mode === 'walk')) { speed.push(t - pt); pt = t; } if (px !== q.x) pt = t; px = q.x; });
  ok(speed.length > 8 && speed[speed.length - 1] > 1.8 * Math.min(...speed), 'the last steps are the slow ones: ' + speed.slice(-4) + ' / ' + Math.min(...speed));
});
test('sits, yawns, settles, sleeps, and then needs no timer', () => {
  for (const seed of [1, 2, 3, 4, 5, 6, 7, 8]) {
    const d = make({ seed, own: false }), seen = {};
    const r = run(d, W(), 0, 300000, q => { seen[q.anim ? q.anim.name : q.phase] = 1; }, true);
    ok(d.phase === 'sleep' && r.v.next === null, 'asleep without a timer, seed ' + seed);
    ok(seen.sit && seen.yawn && (seen.loaf || seen.lie) && seen.doze && seen.breath, 'all moods seen: ' + Object.keys(seen));
    ok(r.calls < 420, 'few calls on the way: ' + r.calls);
  }
});
test('where nobody knows the pointer he wakes up by himself', () => {
  const d = make({ alone: true }); let slept = 0, up = 0;
  const r = run(d, W(), 0, 3600000, q => { if (q.phase === 'sleep') slept = 1; else if (slept) up = 1; }, true);
  ok(slept && up, 'slept and got up'); ok(r.calls < 6000, 'and still costs little: ' + r.calls + ' calls in an hour');
});
test('washes', () => {
  let c = 0;
  for (let seed = 1; seed < 21; seed++) { const d = make({ seed, own: false }); let w = 0; run(d, W(), 0, 30000, q => { if (q.frame === 'w_over2') w = 1; }); c += w; }
  ok(c >= 10, 'most of the time: ' + c + ' of 20');
});
test('sleeps through small moves, wakes for far or fast ones', () => {
  const asleep = () => { const d = make({ own: false }); d.pointer(800, 100, 0); const r = run(d, W(), 0, 300000, null, true); return [d, r.t]; };
  let [d, t] = asleep(); d.pointer(860, 100, t + 100000); run(d, W(), t + 100000, 3000); ok(d.phase === 'sleep', 'a small move');
  [d, t] = asleep(); d.pointer(1500, 200, t + 100000); run(d, W(), t + 100000, 1500); ok(d.phase !== 'sleep' || d.mode !== 'rest', 'a far move');
  [d, t] = asleep(); d.pointer(805, 100, t + 99990); d.pointer(1000, 100, t + 100000); run(d, W(), t + 100000, 1500); ok(d.phase !== 'sleep' || d.mode !== 'rest', 'a fast move');
});
test('goes up to an edge near the pointer and lies there with his tail over it', () => {
  let lay = 0;
  for (let seed = 1; seed < 9; seed++) {
    const d = make({ seed, own: false }); let r = run(d, W(), 0, 1500);
    d.pointer(1150, 200, r.t); r = run(d, W(), r.t, 9000);
    ok(d.id === 'high', 'on the high edge, seed ' + seed + ' ' + d.id);
    run(d, W(), r.t, 40000, q => { if (q.phase === 'lie') lay = 1; });
  }
  ok(lay, 'lies on it');
});
test('rides along when his edge moves, drops softly when it goes', () => {
  const d = make({ own: false }); let r = run(d, W(), 0, 1500);
  d.pointer(1150, 200, r.t); r = run(d, W(), r.t, 9000); ok(d.id === 'high', 'up there');
  const x = d.x, w2 = W({ moves: 1, ledges: [{ id: 'floor', x0: 0, x1: 1600, y: 900 }, { id: 'high', x0: 940, x1: 1240, y: 400, room: 200 }] });
  d.step(r.t + 5, w2); ok(d.x === x - 60 && d.y === 400, 'moved with it');
  const w3 = W({ ledges: [{ id: 'floor', x0: 0, x1: 1600, y: 900 }] }); let max = 0, y = d.y;
  r = run(d, w3, r.t + 21, 5000, q => { max = Math.max(max, q.y - y); y = q.y; });
  ok(d.y === 900 && d.mode !== 'fall', 'down on the floor'); ok(max <= 16, 'softly: ' + max + ' pixels a step at most');
});
test('keeps off the text field, and leaves when typing starts under him', () => {
  for (let seed = 1; seed < 12; seed++) {
    const d = make({ seed }), q = { x: 600, y: 840, w: 300, h: 60, hard: true };
    d.pointer(750, 890, 0); let r = run(d, W(), 0, 6000);
    r = run(d, W({ quiet: [q] }), r.t, 4000);
    ok(!d.blocked(d.x, d.y, false), 'gone after four seconds, seed ' + seed);
    for (let k = 0; k < 20; k++) { d.pointer(650 + 11 * k, 700 + (k % 2) * 190, r.t); r = run(d, W({ quiet: [q] }), r.t, 700, m => { if (m.mode === 'rest' && !m.goal) ok(!m.blocked(m.x, m.y, false), 'never rests on it'); }); }
  }
});
test('a window that fills the screen: he curls up on the panel, or goes', () => {
  const w = W({ ledges: [{ id: 'panel', x0: 0, x1: 1600, y: 856, room: 44 }, { id: 'in', x0: 0, x1: 1600, y: 900, refuge: true, tall: 44 }], quiet: [{ x: 0, y: 0, w: 1600, h: 856 }] });
  const d = make(); d.pointer(700, 300, 0); let r = run(d, w, 0, 12000);
  ok(d.id === 'in' && d.phase === 'sleep', 'on the panel: ' + d.id + ' ' + d.phase);
  const v = W({ ledges: [{ id: 'floor', x0: 0, x1: 1600, y: 900 }], quiet: [{ x: 0, y: 0, w: 1600, h: 900 }] });
  const e = make(); e.pointer(700, 300, 0); r = run(e, v, 0, 12000); ok(!r.v.visible && r.v.next === null, 'away');
  e.pointer(900, 500, r.t + 50000); r = run(e, v, r.t + 50000, 1000); ok(r.v.visible, 'and back when the pointer moves');
});
test('full screen, battery saver, less motion', () => {
  const d = make(); let r = run(d, W(), 0, 3000);
  let v = d.step(r.t, W({ hidden: true })); ok(!v.visible && v.next === null, 'hidden at once');
  r = run(d, W(), r.t + 1000, 3000); ok(r.v.visible, 'back again');
  const c = make(), w = W({ calm: true }); v = c.step(0, w); ok(v.visible && v.frame === 'sleep0' && v.next === null, 'asleep from the first moment');
  const x = c.x; for (let t = 0; t < 60000; t += 500) { c.pointer(t % 1600, 400, t); v = c.step(t, w); ok(v.frame === 'sleep0' && c.x === x && v.next === null, 'and stays so'); }
  c.device({ on: true }, 60001); v = c.step(60001, w); ok(v.light === 4 && v.frame === 'sleep0', 'a device only lights the light');
});
test('petting: only at rest, only after a moment', () => {
  const d = make({ own: false }); let r = run(d, W(), 0, 4000);
  d.pointer(d.x, d.y - 30, r.t); let v = d.step(r.t, W()); ok(!v.pettable, 'not the first instant');
  v = d.step(r.t + 260, W()); ok(v.pettable, 'then yes'); d.pet(); v = d.step(r.t + 270, W()); ok(/happy/.test(v.frame), 'happy: ' + v.frame);
  d.pointer(d.x + 300, 300, r.t + 300); v = d.step(r.t + 310, W()); ok(!v.pettable, 'not any more');
});
test('a device connects: charge up, run to the window, hop on; gone: the light fades', () => {
  for (let seed = 1; seed < 9; seed++) {
    const d = make({ seed }); let r = run(d, W({ home: 'high' }), 0, 2000), seen = {};
    d.device({ on: true, kind: 'd2', signal: 90 }, r.t);
    r = run(d, W({ home: 'high' }), r.t, 12000, q => { seen[q.frame] = 1; });
    ok(seen.charge0 && seen.charge5, 'charged up'); ok(d.id === 'high' && r.v.light === 4, 'on the window, lit ' + d.id + r.v.light);
    d.device({ on: false }, r.t); r = run(d, W(), r.t, 1500); ok(r.v.light === 1, 'faded');
    const e = make({ seed }); r = run(e, W(), 0, 2000); const id = e.id; e.device({ on: true }, r.t); r = run(e, W(), r.t, 4000); ok(e.id === id && r.v.light === 4, 'no window known: stays');
  }
});
test('same seed, same cat', () => {
  const go = () => { const d = make({ seed: 42 }), out = []; let r = { t: 0 }; for (let k = 0; k < 30; k++) { d.pointer((k * 487) % 1600, (k * 311) % 900, r.t); r = run(d, W(), r.t, 1700, q => out.push(q.x, q.y, q.frame)); } return out.join(); };
  ok(go() === go(), 'twice the same');
});
test('anything at all for a long time', () => {
  let worst = 0;
  for (let seed = 1; seed < 60; seed++) {
    let a = seed * 7919; const rnd = () => (a = (a * 48271) % 2147483647) / 2147483647;
    const d = make({ seed, scale: 1 + seed % 3, pace: .3 });
    const wins = [1, 2, 3, 4].map(i => ({ id: 'w' + i, x0: rnd() * 1300 | 0, y: 100 + rnd() * 700 | 0 }));
    let t = 0, w = null;
    for (let k = 0; k < 400; k++) {
      if (rnd() < .1) { const q = wins[rnd() * 4 | 0]; q.x0 = rnd() * 1300 | 0; q.y = rnd() * 950 | 0; q.gone = rnd() < .3; }
      if (rnd() < .3) d.pointer(rnd() * 1700 - 50, rnd() * 1000 - 50, t);
      if (rnd() < .03) d.device({ on: rnd() < .5, signal: rnd() * 140 - 20 }, t);
      if (rnd() < .05) d.pet();
      w = W({ moves: 1, hidden: rnd() < .02, calm: rnd() < .02, home: 'w1', ledges: wins.filter(q => !q.gone).map(q => ({ id: q.id, x0: q.x0, x1: q.x0 + 300, y: q.y, room: 200 })).concat(rnd() < .02 ? [] : [{ id: 'floor', x0: 0, x1: 1600, y: 900 }]),
        quiet: rnd() < .2 ? [{ x: rnd() * 1500, y: rnd() * 850, w: 300, h: 60, hard: rnd() < .5 }] : [] });
      const now = process.hrtime.bigint(); const v = d.step(t, w); worst = Math.max(worst, Number(process.hrtime.bigint() - now) / 1e6);
      check(d, v, w, null); ok(v.next === null || (v.next >= 0 && v.next < 1e9), 'next: ' + v.next);
      t += 1 + rnd() * 120 | 0;
    }
  }
  ok(worst < 60, 'never takes long: ' + worst.toFixed(1) + ' ms');
});
test('beside a pointer that rests he comes to rest too, on edges of every width', () => {
  for (const desk of [false, true]) for (const scale of [1, 1.5, 2, 3]) for (let room = 1; room <= 200; room += scale === 1.5 ? 1 : 7) for (const at of [0, .3, .5, 1]) {
    const lo = 76, hi = lo + room, x0 = lo - 24 * scale, x1 = hi + 24 * scale;
    const d = make({ scale, desk, own: false, seed: 1 + room % 5 }), w = W({ ledges: [{ id: 'floor', x0: 0, x1: 1600, y: 900 }, { id: 'e', x0, x1, y: 576, room: 200 }] });
    let r = run(d, w, 0, 1500, null, true);
    d.pointer(lo + room * at, 556, 1500); let still = 0;
    r = run(d, w, 1500, desk ? 60000 : 16000, null, true);           // on a desktop he takes his time
    run(d, w, r.t, 5000, q => { if (q.mode === 'rest') still++; else still = -1e9; });
    ok(still > 0, `to and fro: ${room} wide, pointer at ${at}, scale ${scale}, desk ${desk}: ${d.mode} ${d.id} ${d.x}`);
  }
});
// ---- on a desktop ----
const top = (id, x, y, w, o) => Object.assign({ id, x0: x, x1: x + w, y, ox: x, room: 300, perch: true, wide: w, ends: 140, busy: false }, o);
const P = (tops, o) => Object.assign({ bounds: { x: 0, y: 0, w: 1600, h: 900 }, quiet: [], ledges: [{ id: 'panel', x0: 0, x1: 1600, y: 856, room: 44 }, { id: 'under', x0: 0, x1: 1600, y: 900, refuge: true, tall: 44 }].concat(tops) }, o);
const cat = (o) => make(Object.assign({ scale: 1, desk: true }, o));
test('desktop: visits a window by himself, walks along it, and leaves it when somebody starts to work there', () => {
  let along = 0;
  for (let seed = 1; seed < 13; seed++) {
    const d = cat({ seed }), w = P([top('a', 300, 400, 900)]); d.pointer(200, 700, 0);
    let steps = 0; let r = run(d, w, 0, 75000, q => { if (q.id === 'a' && q.mode === 'walk') steps++; if (q.id === 'a' && q.mode === 'rest') q.was_there = 1; });
    ok(d.was_there, 'has been there after 75 s, seed ' + seed); if (steps > 60) along++;
    for (let k = 0; k < 60 && !(d.id === 'a' && d.mode === 'rest'); k++) { d.pointer(700 + 200 * (k % 2), 330, r.t); r = run(d, w, r.t, 4000); }
    const b = P([top('a', 300, 400, 900, { busy: true })], { quiet: [{ x: 300, y: 400, w: 900, h: 456 }] });
    r = run(d, b, r.t, 25000); ok(d.id !== 'a' && !d.blocked(d.x, d.y, true, 4), 'gives it back: ' + d.id + ' ' + d.x + ' ' + d.mode + ' ' + (d.goal ? d.goal.kind + d.goal.x : ''));
  }
  ok(along >= 6, 'mostly walks a little on the edge: ' + along);
});
test('desktop: stay means stay, come means come', () => {
  for (let seed = 1; seed < 6; seed++) {
    const d = cat({ seed }), w = P([top('a', 300, 400, 900)]); d.pointer(800, 800, 0); let r = run(d, w, 0, 6000);
    d.keep(true); r = run(d, w, r.t, 3000); const x = d.x, id = d.id;
    r = run(d, w, r.t, 900000, (q, t) => { if (t % 1600 === 0) q.pointer((t / 7) % 1600, (t / 11) % 850, t); });
    ok(d.x === x && d.id === id, 'a quarter of an hour in one place');
    d.pointer(1400, 800, r.t); d.keep(false); d.call(1400, 800, r.t); r = run(d, w, r.t, 20000);
    ok(Math.abs(d.x - 1400) < 60, 'there he is, also out of his sleep: ' + d.x);
  }
});
test('desktop: a maximized window: he keeps to the foot of the screen, without going up and down', () => {
  const d = cat(), w = P([], { quiet: [{ x: 0, y: 0, w: 1600, h: 856 }] }); d.pointer(300, 300, 0);
  let r = run(d, w, 0, 20000), up = 0; ok(d.id === 'under', 'down there: ' + d.id);
  r = run(d, w, r.t, 600000, (q, t) => { if (t % 4000 === 0) q.pointer((t / 3) % 1600, 300, t); if (q.id === 'panel') up++; });
  ok(up === 0, 'and never up on the edge: ' + up);
  d.pointer(d.x, 880, r.t); r = run(d, w, r.t, 200); d.pointer(d.x, 881, r.t); r = run(d, w, r.t, 8000); ok(!d.isOver() || d.phase === 'sleep', 'aside for the pointer in the panel');
  const e = cat(), v = { bounds: w.bounds, ledges: [{ id: 'floor', x0: 0, x1: 1600, y: 900 }], quiet: [{ x: 0, y: 0, w: 1600, h: 900 }] }; let seen = 0;
  run(e, v, 0, 60000, (q, t) => { if (t % 800 === 0) q.pointer(t % 1600, 300, t); if (q.visible) seen++; }); ok(!seen, 'no room at all: not there');
});
test('desktop: he comes along, and calmly: tests/follow.js has the ways of the pointer', () => {
  // Version 0.1 was near 64 to 82 %, 0.2.0 slept through it (36 to 50 %), and 0.2.1 never left the pointer alone: up to 9 hops,
  // 10 starts and 10 turns in a minute. Both ends are guarded here, on every desktop and way of moving.
  const { all } = require('./follow.js');
  for (const lively of [false, true]) {
    const r = all(E, ART, { scale: 1, desk: true, lively }), most = lively ? { hops: 1.2, starts: 7, turns: 1, fast: .17, moving: .5 } : { hops: .8, starts: 4, turns: .7, fast: .1, moving: .35 };
    for (const k in r) {
      for (const q in most) ok(r[k][q] <= most[q], `${lively ? 'lively' : 'calm'}, ${k}: ${q} ${r[k][q].toFixed(2)}, at most ${most[q]}`);
      ok(r[k].near >= (/busy/.test(k) ? .25 : .45), `${lively ? 'lively' : 'calm'}, ${k}: near ${r[k].near.toFixed(2)}`);
    }
  }
});
test('desktop: he also comes to a pointer that has not moved since he appeared, or moved while he was on his way', () => {
  for (let seed = 1; seed < 9; seed++) {
    const d = cat({ seed, own: false }), w = P([]); d.pointer(1400, 700, 0);
    let r = run(d, w, 0, 45000); ok(Math.abs(d.x - 1400) < 130, 'came: ' + d.x);
    d.pointer(700, 700, r.t); for (let k = 0; k < 40 && d.mode !== 'walk'; k++) r = run(d, w, r.t, 500);
    d.pointer(300, 700, r.t); r = run(d, w, r.t, 60000); ok(Math.abs(d.x - 300) < 130, 'came again: ' + d.x);
  }
});
test('desktop: small moves do not matter, he looks before he goes, and rests between two hops', () => {
  for (let seed = 1; seed < 9; seed++) {
    const d = cat({ seed, own: false }), w = P([top('a', 300, 500, 500), top('b', 850, 400, 500)]); d.pointer(700, 700, 0);
    let r = run(d, w, 0, 40000), x = d.x;
    r = run(d, w, r.t, 20000, (q, t) => { if (t % 480 === 0) q.pointer(700 + t % 90, 700 + t % 70, t); });
    ok(d.x === x, 'a pointer that fidgets: he stays');
    if (d.phase === 'sleep') continue; d.pointer(1500, 700, r.t); let looked = 0, went = 0; const from = r.t;
    r = run(d, w, r.t, 12000, (q, t) => { if (!looked && /_alert$/.test(q.frame) && q.anim.name === 'look') looked = t; if (!went && q.mode === 'walk') went = t; });
    ok(looked && went > looked + 300 && went > from + 1300 && went < from + 12000, `looks, then goes: ${looked - from} ${went - from}`);
    let last = -1e9, mode = '', hops = 0;
    run(d, w, r.t, 300000, (q, t) => { if (t % 2400 === 0) q.pointer((t * 7) % 1600, 200 + (t * 3) % 500, t); if (q.mode === 'leap' && mode !== 'leap') { ok(t - last > 20000, 'two hops in ' + (t - last)); last = t; hops++; } mode = q.mode; });
    ok(hops < 8, hops + ' hops in five minutes');
  }
});
test('desktop: asleep he needs no timer', () => {
  for (let seed = 1; seed < 9; seed++) { const d = cat({ seed }); d.pointer(700, 700, 0); const r = run(d, P([top('a', 300, 400, 900)]), 0, 900000, null, true); ok(d.phase === 'sleep' && r.v.next === null, 'seed ' + seed); }
});
test('desktop: anything at all for a long time', () => {
  for (let seed = 1; seed < 50; seed++) {
    let a = seed * 7919; const rnd = () => (a = (a * 48271) % 2147483647) / 2147483647;
    const d = cat({ seed, scale: 1 + seed % 3, pace: .3 }); let t = 0, wins = [1, 2, 3].map(i => ({ id: 'w' + i, x: rnd() * 1300 | 0, y: 130 + rnd() * 600 | 0 })), busy = 0, w;
    for (let k = 0; k < 500; k++) {
      if (rnd() < .05) { const q = wins[rnd() * 3 | 0]; q.x = rnd() * 1300 | 0; q.y = 130 + rnd() * 600 | 0; q.gone = rnd() < .3; }
      if (rnd() < .05) busy = rnd() * 4 | 0;
      if (rnd() < .4) d.pointer(rnd() * 1600, rnd() * 900, t);
      if (rnd() < .02) d.keep(rnd() < .5);
      if (rnd() < .02) d.call(rnd() * 1600, rnd() * 900, t);
      const up = wins.filter(q => !q.gone), act = up.find(q => q.id === 'w' + busy);
      w = P(up.map(q => top(q.id, q.x, q.y, 300, { busy: q === act })), { moves: 1, hidden: rnd() < .01, calm: rnd() < .01, quiet: act ? [{ x: act.x, y: act.y, w: 300, h: 300 }] : [] });
      const v = d.step(t, w); check(d, v, w, null); ok(v.next === null || v.next >= 0 && v.next < 1e9, 'next: ' + v.next);
      t += 1 + rnd() * 150 | 0;
    }
  }
});
// ---- small acts ----
const seenIn = (d, w, t, ms, more) => { const s = { frames: {}, things: {}, modes: {}, gone: 0, fade: 0 }; s.r = run(d, w, t, ms, (q, now) => { if (more) more(q, now); if (!q.visible) { if (!s.gone && now > t + 32) s.gone = now - t; return; } s.frames[q.frame.replace(/\d+$/, '')] = 1; s.modes[q.mode] = 1; if (q.thing) { s.things[q.thing.frame] = 1; s.fade = Math.max(s.fade, q.thing.fade || 0); } }); return s; };
test('leaving: the red point, the wiggle, and off the side of the screen; then not a step until he is called back', () => {
  for (let seed = 1; seed < 20; seed++) for (const scale of [1, 2, 3]) {
    const d = cat({ seed, scale }), w = P([top('a', 300, 420, 900)]); d.pointer(200 + seed * 60, 300, 0); let r = run(d, w, 0, 20000 + seed * 3000);
    d.begin('leave'); const s = seenIn(d, w, r.t, 9000);
    ok(s.gone && s.gone < 6500 && s.things.laser0 && s.things.laser1, `gone after ${s.gone}`);
    ok((s.frames.pouncer || s.frames.pouncel) && (s.frames.runr || s.frames.runl) && s.modes.off, Object.keys(s.frames) + ' ' + Object.keys(s.modes));
    r = run(d, w, s.r.t, 60000, (q, t) => { if (t % 800 === 0) q.pointer(t % 1600, 300, t); ok(!q.visible, 'he stays away'); }); ok(r.v.thing === null, 'nothing left behind');
    d.back(); const b = seenIn(d, w, r.t, 26000, q => ok(!(q.mode === 'in') || !q.blocked(q.to, q.y, true), 'not into the work'));
    ok((b.frames.carryr || b.frames.carryl) && b.frames[b.frames.carryr ? 'proudr' : 'proudl'] && b.fade === 3 && !d.thing && d.visible, 'brings something, shows it, it fades');
    ok(Object.keys(b.things).length === 1, 'one find: ' + Object.keys(b.things));
  }
});
test('leaving and coming back: with less motion, in full screen, twice, and in a maximized window', () => {
  const w = P([]), calm = P([], { calm: true }), full = P([], { hidden: true });
  let d = cat(), r = run(d, calm, 0, 3000); d.begin('leave'); let s = seenIn(d, calm, r.t, 60000); ok(s.gone && !s.things.laser0 && !s.frames.runr && !s.frames.runl, 'with less motion he only walks off');
  d.back(); r = run(d, calm, s.r.t, 500); ok(d.visible && !d.thing && d.phase === 'sleep', 'and is simply there again');
  d = cat(); r = run(d, w, 0, 3000); run(d, full, r.t, 100); d.begin('leave'); r = run(d, full, r.t + 100, 100); ok(!d.visible, 'in full screen he is away at once'); r = run(d, w, r.t, 5000); ok(!d.visible, 'and stays away afterwards');
  d.back(); r = run(d, w, r.t, 200); d.begin('leave'); s = seenIn(d, w, r.t, 30000); ok(s.gone, 'sent away again with something in his mouth');
  const max = P([], { quiet: [{ x: 0, y: 0, w: 1600, h: 856 }] }); d.back(); 
  s = seenIn(d, max, s.r.t, 26000, q => ok(q.mode !== 'rest' || q.id === 'under', 'keeps to the panel')); r = s.r; ok(d.visible && d.id === 'under' && !d.thing && s.fade === 3 && (s.frames.proudr || s.frames.proudl), 'a maximized window: he brings his find along the panel: ' + d.id);
  d = cat({ scale: 2 }); d.back(); s = seenIn(d, max, 0, 20000); ok(!s.modes.in, 'a panel too low for him: no way in there');
  d = cat(); d.back(); r = run(d, max, 0, 26000);
  d.begin('leave'); s = seenIn(d, max, r.t, 12000); ok(s.gone, 'and out from there');
  // The longest way, two screens of 1920 at size 1, in less than the program waits for him (GOING in main.rs).
  const far = { bounds: { x: 0, y: 0, w: 3840, h: 1080 }, quiet: [], ledges: [{ id: 'panel', x0: 0, x1: 3840, y: 1036, room: 44 }] };
  const wait = +/GOING: f64 = ([\d_]+)/.exec(require('fs').readFileSync(__dirname + '/../desktop/dot/src/main.rs', 'utf8'))[1].replace(/_/g, '');
  for (const c of [false, true]) { const q = Object.assign({}, far, { calm: c }); d = cat(); r = run(d, q, 0, 2000); d.stand(d.raw[0], 1900); d.begin('leave'); s = seenIn(d, q, r.t, 60000); ok(s.gone && s.gone < wait * .7, `two screens, less motion ${c}: gone after ${s.gone} of ${wait}`); }
  const finds = {}; for (let k = 1; k < 60; k++) { d = cat({ seed: k }); d.back(); s = seenIn(d, w, 0, 2000); Object.assign(finds, s.things); } ok(Object.keys(finds).length === 6, 'six different finds: ' + Object.keys(finds));
});
test('yarn: he chases and bats it, then it is put away. A treat: he comes, eats, and is happy', () => {
  for (let seed = 1; seed < 20; seed++) for (const scale of [1, 2, 3]) for (const wins of [[], [top('a', 300, 420, 700)]]) {
    const d = cat({ seed, scale }), w = P(wins); d.pointer(seed * 80, 300, 0); let r = run(d, w, 0, 9000 + seed * 9000);
    d.begin('yarn'); let y = seenIn(d, w, r.t, 50000);
    ok((y.frames.batr || y.frames.batl) && !d.thing && !d.bit && d.visible, `yarn: ${Object.keys(y.frames)} ${JSON.stringify(d.thing)}`);
    d.begin('treat'); let t = seenIn(d, w, y.r.t, 34000);
    ok((t.frames.eatr || t.frames.eatl) && t.things.treat_half && !d.thing && t.frames.sit_happy && d.glad > t.r.t, 'treat: ' + Object.keys(t.frames));
  }
  const d = cat(), w = P([]); let r = run(d, w, 0, 9000); d.begin('yarn'); r = run(d, w, r.t, 2000); d.pointer(1200, 700, r.t); d.call(1200, 700, r.t); r = run(d, w, r.t, 25000); ok(!d.thing && Math.abs(d.x - 1200) < 70, 'called away from it, he comes: ' + d.x);
  d.begin('nonsense'); ok(!d.want, 'unknown acts do nothing');
});
test('small acts in any order, in a world that changes all the time', () => {
  for (let seed = 1; seed < 60; seed++) {
    let a = seed * 7919; const rnd = () => (a = (a * 48271) % 2147483647) / 2147483647;
    const d = cat({ seed, scale: 1 + seed % 3, pace: .3 }); let t = 0, wins = [1, 2, 3].map(i => ({ id: 'w' + i, x: rnd() * 1300 | 0, y: 130 + rnd() * 600 | 0 })), w, stuck = 0;
    for (let k = 0; k < 900; k++) {
      if (rnd() < .04) { const q = wins[rnd() * 3 | 0]; q.x = rnd() * 1300 | 0; q.y = 130 + rnd() * 600 | 0; q.gone = rnd() < .3; }
      if (rnd() < .2) d.pointer(rnd() * 1600, rnd() * 900, t);
      if (rnd() < .03) d.begin(['leave', 'yarn', 'treat', 'yarn', 'treat'][rnd() * 5 | 0]);
      if (rnd() < .03) d.back(); if (rnd() < .01) d.call(rnd() * 1600, rnd() * 900, t); if (rnd() < .01) d.keep(rnd() < .5); if (rnd() < .01) d.device({ on: rnd() < .5 }, t); if (rnd() < .01) d.pet();
      const up = wins.filter(q => !q.gone); w = P(up.map(q => top(q.id, q.x, q.y, 300)), { moves: 1, hidden: rnd() < .005, calm: rnd() < .005 }); if (rnd() < .01) w.ledges = w.ledges.slice(2);
      const v = d.step(t, w); check(d, v, w, null); ok(v.next === null || v.next >= 0 && v.next < 1e9, 'next: ' + v.next); if (d.bit) stuck++; else stuck = 0; ok(stuck < 700, 'an act without end');
      if (v.thing) ok(ART.frames[v.thing.frame] && isFinite(v.thing.x + v.thing.y) && v.thing.fade < 4 && Math.abs(v.thing.x) < 4000, JSON.stringify(v.thing));
      t += 1 + rnd() * 110 | 0;
    }
  }
});
console.log(`${n} checks, ${bad} failed`);
process.exit(bad ? 1 : 0);
