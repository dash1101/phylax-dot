//! engine/dot.js in a small box: no files, no network, no clock of its own, limited memory and time.
use rquickjs::{CatchResultExt, Context, Function, Runtime};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const GLUE: &str = r#"
var dot;
function begin(scale, seed, alone, lively) { dot = new DotEngine.Dot({ art: DOT_ART, scale: scale, seed: seed, alone: alone, desk: true, lively: lively }); }
function lively(on) { dot.lively = on; }
function keep(on) { dot.keep(on); }
function act(what) { dot.begin(what); }
function back() { dot.back(); }
function come(x, y, now) { dot.call(x, y, now); }
var world = null;
function see(json) { world = JSON.parse(json); }
function point(x, y, now) { dot.pointer(x, y, now); }
function pet(now) { dot.pet(now); }
function device(on, signal, now) { dot.device({ on: on, signal: signal }, now); }
function step(now) {
  var v = dot.step(now, world), a = DOT_ART.frames[v.frame], t = v.thing, b = t && DOT_ART.frames[t.frame];
  return [v.frame, v.x - a.ax * dot.s, v.y - a.ay * dot.s, v.visible && !v.veiled ? 1 : 0, v.pettable ? 1 : 0, v.light, v.next === null ? -1 : Math.ceil(v.next), v.phase === "sleep" && v.mode === "rest" || v.mode === "away" ? 0 : 1, v.state].concat(t && !v.veiled ? [t.frame, t.x - b.ax * dot.s, t.y - b.ay * dot.s, t.fade] : []).join(" ");
}
function picture(name, light) {
  var p = DotEngine.colors(DOT_ART, light), out = [];
  for (var k in p) out.push(k + p[k].slice(1));
  return out.join(" ") + "\n" + DotEngine.pixels(DOT_ART, name).join("\n");
}
"#;

#[derive(Clone, Debug, PartialEq)]
pub struct View { pub frame: String, pub x: i32, pub y: i32, pub visible: bool, pub pet: bool, pub light: u8, pub next: Option<Duration>, pub awake: bool, pub state: String,
    /// What lies beside him or hangs from his mouth: its picture, where, and how far it has faded, 0 to 4.
    pub thing: Option<(String, i32, i32, u8)> }
pub struct Image { pub w: i32, pub h: i32, pub px: Vec<u32> }

pub struct Brain { ctx: Context, _rt: Runtime, t0: Instant, until: Arc<AtomicU64>, pictures: HashMap<(String, u8), Image>, scale: i32 }

type R<T> = Result<T, String>;

impl Brain {
    pub fn new(scale: i32, seed: u32, alone: bool, lively: bool) -> R<Brain> {
        let rt = Runtime::new().map_err(|e| e.to_string())?;
        rt.set_memory_limit(24 << 20);
        rt.set_max_stack_size(256 << 10);
        let (t0, until) = (Instant::now(), Arc::new(AtomicU64::new(u64::MAX)));
        let u = until.clone();
        rt.set_interrupt_handler(Some(Box::new(move || t0.elapsed().as_millis() as u64 > u.load(Ordering::Relaxed))));
        let ctx = Context::full(&rt).map_err(|e| e.to_string())?;
        let b = Brain { ctx, _rt: rt, t0, until, pictures: HashMap::new(), scale };
        b.ctx.with(|c| -> R<()> {
            for src in [include_str!("../../../art/dot-art.js"), include_str!("../../../engine/dot.js"), GLUE] {
                c.eval::<(), _>(src).catch(&c).map_err(|e| e.to_string())?;
            }
            Ok(())
        })?;
        b.call::<_, ()>("begin", (scale, seed, alone, lively))?;
        Ok(b)
    }
    fn call<A, T>(&self, name: &str, args: A) -> R<T> where A: for<'js> rquickjs::function::IntoArgs<'js>, T: for<'js> rquickjs::FromJs<'js> {
        self.until.store(self.t0.elapsed().as_millis() as u64 + 1000, Ordering::Relaxed);
        self.ctx.with(|c| {
            let f: Function = c.globals().get(name).map_err(|e| e.to_string())?;
            f.call(args).catch(&c).map_err(|e| e.to_string())
        })
    }
    pub fn see(&self, world: &str) -> R<()> { self.call("see", (world,)) }
    pub fn point(&self, x: i32, y: i32, now: f64) -> R<()> { self.call("point", (x, y, now)) }
    pub fn lively(&self, on: bool) -> R<()> { self.call("lively", (on,)) }
    pub fn keep(&self, on: bool) -> R<()> { self.call("keep", (on,)) }
    pub fn act(&self, what: &str) -> R<()> { self.call("act", (what,)) }
    pub fn back(&self) -> R<()> { self.call("back", ()) }
    pub fn come(&self, x: i32, y: i32, now: f64) -> R<()> { self.call("come", (x, y, now)) }
    pub fn pet(&self, now: f64) -> R<()> { self.call("pet", (now,)) }
    pub fn device(&self, on: bool, signal: Option<u8>, now: f64) -> R<()> { self.call("device", (on, signal.unwrap_or(100) as i32, now)) }
    pub fn step(&self, now: f64) -> R<View> {
        let s: String = self.call("step", (now,))?;
        let w: Vec<&str> = s.split(' ').collect();
        let n = |i: usize| w.get(i).and_then(|v| v.parse::<f64>().ok()).ok_or_else(|| format!("odd answer: {s}"));
        Ok(View { frame: w[0].into(), x: n(1)?.round() as i32, y: n(2)?.round() as i32, visible: n(3)? > 0.0, pet: n(4)? > 0.0, light: n(5)? as u8,
            next: Some(n(6)?).filter(|v| *v >= 0.0).map(|v| Duration::from_millis(v as u64)), awake: n(7)? > 0.0, state: w.get(8).unwrap_or(&"").to_string(),
            thing: match w.get(9) { Some(f) => Some((f.to_string(), n(10)?.round() as i32, n(11)?.round() as i32, n(12)? as u8)), None => None } })
    }
    /// All there is to draw, in one picture, and where it goes.
    pub fn scene(&mut self, v: &View) -> R<(i32, i32, i32, i32, std::borrow::Cow<'_, [u32]>)> {
        let Some((name, tx, ty, fade)) = &v.thing else { let p = self.picture(&v.frame, v.light)?; return Ok((v.x, v.y, p.w, p.h, (&p.px[..]).into())) };
        let (w, h) = { let p = self.picture(&v.frame, v.light)?; (p.w, p.h) };
        let (tw, th) = { let p = self.picture(name, 1)?; (p.w, p.h) };
        let (x, y) = (v.x.min(*tx), v.y.min(*ty));
        let (all, high) = ((v.x + w).max(tx + tw) - x, (v.y + h).max(ty + th) - y);
        if all > 6000 || high > 6000 { let p = self.picture(&v.frame, v.light)?; return Ok((v.x, v.y, p.w, p.h, (&p.px[..]).into())); }
        let mut px = vec![0u32; (all * high) as usize];
        let k = self.scale;
        for (frame, light, at, fade) in [(&v.frame, v.light, (v.x - x, v.y - y), 0), (name, 1, (tx - x, ty - y), *fade as i32)] {
            let p = self.picture(frame, light)?;
            for j in 0..p.h { for i in 0..p.w {
                let c = p.px[(j * p.w + i) as usize];
                // It fades by losing whole pixels of his size, so every pixel stays solid or clear.
                if c != 0 && (i / k + 2 * (j / k)) % 4 >= fade { px[((at.1 + j) * all + at.0 + i) as usize] = c; }
            } }
        }
        Ok((x, y, all, high, px.into()))
    }
    /// One picture, scale times as large, every pixel solid or clear.
    pub fn picture(&mut self, frame: &str, light: u8) -> R<&Image> {
        let key = (frame.to_string(), light);
        if !self.pictures.contains_key(&key) {
            let t: String = self.call("picture", (frame, light as i32))?;
            let (colors, rows) = t.split_once('\n').ok_or("no picture")?;
            let pal: HashMap<u8, u32> = colors.split(' ').filter_map(|c| Some((c.bytes().next()?, 0xff00_0000 | u32::from_str_radix(c.get(1..)?, 16).ok()?))).collect();
            let (k, rows) = (self.scale as usize, rows.lines().map(str::as_bytes).collect::<Vec<_>>());
            let w = rows[0].len();
            let mut px = Vec::with_capacity(w * rows.len() * k * k);
            for r in &rows { for _ in 0..k { for c in *r { let v = pal.get(c).copied().unwrap_or(0); px.extend(std::iter::repeat_n(v, k)); } } }
            if self.pictures.len() > 60 { self.pictures.clear(); }
            self.pictures.insert(key.clone(), Image { w: (w * k) as i32, h: (rows.len() * k) as i32, px });
        }
        Ok(&self.pictures[&key])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use desk::{arrange, Rect, Screen, Seen, Win};
    fn seen() -> Seen {
        Seen { screens: vec![Screen { full: Rect::new(0, 0, 1920, 1080), work: Rect::new(0, 0, 1920, 1036) }], windows: vec![Win { id: 9, at: Rect::new(500, 400, 900, 500), studio: true, ..Default::default() }], ..Default::default() }
    }
    /// Runs him through the same engine as the web page, with edges made from windows.
    fn run(b: &mut Brain, t: &mut f64, ms: f64) -> View {
        let end = *t + ms;
        loop {
            let v = b.step(*t).unwrap();
            if v.visible { let p = b.picture(&v.frame, v.light).unwrap(); assert_eq!(p.px.len() as i32, p.w * p.h); }
            match v.next { Some(n) if *t < end => *t += n.as_millis().max(1) as f64, _ => return v }
        }
    }
    #[test]
    fn follows_goes_to_studio_and_sleeps() {
        let mut b = Brain::new(2, 5, false, false).unwrap();
        b.see(&arrange(&seen(), 2, None).json()).unwrap();
        let mut t = 0.0;
        run(&mut b, &mut t, 1500.0);
        b.point(1700, 1000, t).unwrap();
        let v = run(&mut b, &mut t, 26000.0);
        assert!((1560..1760).contains(&v.x), "came along the panel: {v:?}");
        b.device(true, Some(90), t).unwrap();
        let v = run(&mut b, &mut t, 12000.0);
        let h = b.picture(&v.frame, v.light).unwrap().h;
        assert_eq!((v.y + h, v.light), (400, 4), "on Studio's window, lit: {v:?}");
        b.device(false, None, t).unwrap();
        let v = run(&mut b, &mut t, 400000.0);
        assert!(!v.awake && v.next.is_none(), "asleep without a timer: {v:?}");
    }
    fn win(id: u64, x: i32, y: i32, w: i32, h: i32, active: bool) -> Win { Win { id, at: Rect::new(x, y, w, h), active, ..Default::default() } }
    /// Half an hour of somebody at work: the pointer wanders in the active window, rests while they type, and goes elsewhere at
    /// times. Gives the share of the time he spent on each edge, and how often he came to a window.
    fn work(windows: Vec<Win>, scale: i32, seed: u32) -> (std::collections::BTreeMap<String, f64>, u32) {
        let s = Seen { screens: vec![Screen { full: Rect::new(0, 0, 1920, 1080), work: Rect::new(0, 0, 1920, 1036) }], windows, ..Default::default() };
        let b = Brain::new(scale, seed, false, false).unwrap();
        let w = arrange(&s, scale, None);
        b.see(&w.json()).unwrap();
        let home = s.windows.iter().find(|q| q.active).map_or(Rect::new(0, 0, 1920, 1036), |q| q.at);
        let mut a = seed;
        let mut rnd = move |n: i32| { a = a.wrapping_mul(1664525).wrapping_add(1013904223); ((a >> 8) % n.max(1) as u32) as i32 };
        let (mut t, mut p, mut to, mut still) = (0.0, (900.0, 500.0), (900.0, 500.0), 0.0);
        let (mut spent, mut visits, mut last, mut moved, mut due, mut say, mut shown) = (std::collections::BTreeMap::new(), 0, String::new(), 0.0, 0.0, String::new(), false);
        while t < 1_800_000.0 {
            if t >= still {
                let d: (f64, f64) = (to.0 - p.0, to.1 - p.1);
                let n = (d.0 * d.0 + d.1 * d.1).sqrt();
                if n < 12.0 {
                    let r = if rnd(8) == 0 { Rect::new(0, 0, 1920, 1080) } else { home };
                    to = ((r.x + rnd(r.w)) as f64, (r.y + rnd(r.h)) as f64);
                    still = t + if rnd(3) == 0 { 4000.0 + rnd(40000) as f64 } else { 200.0 + rnd(1500) as f64 };
                } else { p.0 += d.0 / n * 12.0; p.1 += d.1 / n * 12.0; b.point(p.0 as i32, p.1 as i32, t).unwrap(); moved = t; due = t; }
            }
            if t >= due {
            let v = b.step(t).unwrap();
            due = v.next.map_or(1e18, |n| t + n.as_millis() as f64); shown = v.visible;
            say = b.ctx.with(|c| c.eval("[dot.id, dot.mode, dot.x, dot.y, dot.phase].join(' ')").unwrap());
            }
            let q: Vec<&str> = say.split(' ').collect();
            if shown && q[1] == "rest" {
                let (x, y): (f64, f64) = (q[2].parse().unwrap(), q[3].parse().unwrap());
                let k = scale as f64;
                if t - moved > 9000.0 && !q[0].starts_with("under") {
                    for z in &w.quiet { assert!(!(x + 23.0 * k > z.x as f64 && x - 23.0 * k < z.right() as f64 && y > z.y as f64 && y - 41.0 * k < z.bottom() as f64), "in the way: {say} at {t}"); }
                }
                if q[4] == "lie" { let l = w.ledges.iter().find(|l| l.id == q[0]).unwrap(); assert!(!l.busy, "a tail in the window somebody works in: {say}"); }
                if q[0] != last { last = q[0].into(); if last.starts_with('w') { visits += 1; } }
            }
            let at = if !shown { "away" } else if q[1] == "rest" { q[0] } else { "moving" };
            *spent.entry(at.to_string()).or_insert(0.0) += 20.0 / 1_800_000.0;
            t += 20.0;
        }
        (spent, visits)
    }
    #[test]
    fn he_visits_windows_on_ordinary_desktops() {
        let desks: [(&str, Vec<Win>, bool); 6] = [
            ("one large window", vec![win(1, 160, 90, 1600, 860, true)], true),
            ("two side by side", vec![win(1, 0, 60, 955, 976, true), win(2, 965, 60, 955, 976, false)], true),
            ("two side by side from top to bottom", vec![win(1, 0, 0, 960, 1036, true), win(2, 960, 0, 960, 1036, false)], false),
            ("a maximized one and a smaller one on top", vec![win(1, 0, 0, 1920, 1036, false), win(2, 500, 300, 900, 500, true)], true),
            ("a window near the top", vec![win(1, 300, 20, 1000, 500, false), win(2, 700, 600, 900, 380, true)], true),
            ("only a maximized one", vec![win(1, 0, 0, 1920, 1036, true)], false),
        ];
        for (name, w, can) in desks {
            let (mut all, mut no) = (0, 0);
            for seed in 1..3 {
                let (spent, n) = work(w.clone(), 1, seed);
                println!("{name}, {seed}: {n} visits, {:?}", spent.iter().map(|(k, v)| format!("{k} {:.0}%", v * 100.0)).collect::<Vec<_>>());
                assert!(spent.get("moving").copied().unwrap_or(0.0) < 0.4, "he runs about too much");
                assert!(can || n == 0);
                all += n; no += (n == 0) as i32;
            }
            assert!(!can || no == 0 && all >= 2, "{name}: {all} visits in an hour");
        }
    }
    #[test]
    fn what_he_brings_is_drawn_with_him_and_fades() {
        let mut b = Brain::new(2, 5, false, false).unwrap();
        let mut s = seen(); s.windows.clear();
        b.see(&arrange(&s, 2, None).json()).unwrap();
        b.back().unwrap();
        let (mut t, mut wide, mut left) = (0.0, 0, [0usize; 4]);
        while t < 30000.0 {
            let v = b.step(t).unwrap();
            let (x, y, w, h, px) = b.scene(&v).unwrap();
            assert_eq!(px.len() as i32, w * h);
            if let Some((_, tx, ty, fade)) = &v.thing {
                assert!(x <= v.x && y <= v.y && x <= *tx && y <= *ty);
                wide += 1;
                // Its middle, where he does not reach: how much of it is still there.
                left[*fade as usize] = (0..14).flat_map(|j| (0..14).map(move |i| (i, j))).filter(|(i, j)| px.get(((ty - y + j) * w + tx - x + i) as usize).is_some_and(|p| *p != 0)).count();
            }
            t += v.next.map_or(500.0, |n| n.as_millis().clamp(1, 100) as f64);
        }
        assert!(wide > 50 && left[0] > left[1] && left[1] > left[2] && left[2] > left[3] && left[3] > 0, "{wide} {left:?}");
    }
    #[test]
    fn a_loop_without_end_is_stopped() {
        let b = Brain::new(1, 1, false, false).unwrap();
        b.ctx.with(|c| c.eval::<(), _>("function stuck() { for (;;) {} }").unwrap());
        assert!(b.call::<_, ()>("stuck", ()).is_err());
    }
}
