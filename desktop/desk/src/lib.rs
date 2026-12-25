//! What a desktop looks like to a cat, and the one window he is drawn in. One file for each system, one shape for all.
use std::collections::BTreeMap;
use std::time::Duration;

pub mod link;
#[cfg(target_os = "linux")]
#[path = "linux/mod.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
pub use system::{open, order, running, seconds_of_day, signal, start_detached, Lock};
#[cfg(windows)]
pub use system::{autostart, autostarts, console};
#[cfg(target_os = "linux")]
pub use system::dbus;

/// How high he is and how far he needs an edge to reach, in his own pixels. The same numbers as in the engine.
pub const TALL: i32 = 41;
pub const WIDE: i32 = 48;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self { Rect { x, y, w, h } }
    pub fn right(&self) -> i32 { self.x + self.w }
    pub fn bottom(&self) -> i32 { self.y + self.h }
    pub fn has(&self, x: i32, y: i32) -> bool { x >= self.x && x < self.right() && y >= self.y && y < self.bottom() }
    pub fn meets(&self, o: &Rect) -> bool { self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom() }
}

/// A screen, and the part of it that panels and docks leave free.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Screen { pub full: Rect, pub work: Rect }

/// A window that can be seen. Only its place: no title, no program name ever gets this far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Win { pub id: u64, pub at: Rect, pub active: bool, pub full: bool, pub studio: bool }

/// What the system told us. Windows from the lowest to the highest. over: open menus and the like; he is drawn behind them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen { pub screens: Vec<Screen>, pub windows: Vec<Win>, pub calm: bool, pub over: Vec<Rect> }

#[derive(Clone, Debug, PartialEq)]
pub struct Ledge { pub id: String, pub x0: i32, pub x1: i32, pub y: i32, pub ox: i32, pub room: i32, pub refuge: bool, pub tall: i32,
    /// The top of a window, how wide the whole window is, and whether somebody works in it.
    pub wide: i32, pub busy: bool }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct World { pub bounds: Rect, pub ledges: Vec<Ledge>, pub quiet: Vec<Rect>, pub home: Option<String>, pub hidden: bool, pub calm: bool }

/// A picture to show: 0xAARRGGBB, fully clear or fully solid.
pub struct Picture<'a> { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub px: &'a [u32], pub pet: bool }

/// One line of the menu beside the clock. word: what is ordered when it is chosen, the same as on the command line; without
/// text it is a line between groups; on: a mark, or room for one; one_of: a round mark, for one choice out of several.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item { pub word: String, pub text: String, pub on: Option<bool>, pub one_of: bool, pub sub: Vec<Item> }

/// His head for the place beside the clock: width and pixels, alpha first.
#[cfg(target_os = "linux")]
pub(crate) fn tray_icons() -> impl Iterator<Item = (usize, &'static [u8])> {
    static ALL: &[u8] = include_bytes!("../../../art/tray.bin");
    let mut at = 0;
    [22usize, 32, 44, 64].into_iter().map(move |n| { let p = &ALL[at..at + n * n * 4]; at += n * n * 4; (n, p) })
}

/// What happened while waiting. orders: words from the menu or the command line, as they came.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct News { pub moved: bool, pub changed: bool, pub clicked: bool, pub linked: bool, pub quit: bool, pub reload: bool, pub orders: Vec<String> }
impl News {
    pub fn any(&self) -> bool { *self != News::default() }
}

pub trait Desk {
    /// One line about what this system allows, for `look`.
    fn about(&self) -> String;
    /// Pixels of the surface for one pixel of his at size 1.
    fn ratio(&self) -> f64 { 1.0 }
    /// How much larger this screen shows things than a plain one: 1.0 without scaling.
    fn zoom(&self) -> f64 { 1.0 }
    /// The menu beside the clock. May be called as often as one likes.
    fn menu(&mut self, _title: &str, _items: &[Item]) {}
    fn seen(&mut self) -> &Seen;
    fn pointer(&mut self) -> Option<(i32, i32)>;
    /// This system never tells where the pointer is.
    fn blind(&self) -> bool { false }
    /// None: he is not to be seen.
    fn show(&mut self, p: Option<&Picture>);
    /// Sleeps until something happens or the time is over. awake: how often to look at what the system does not report by itself.
    fn wait(&mut self, time: Option<Duration>, awake: bool) -> News;
    /// Wakes wait() from another thread.
    fn waker(&self) -> std::sync::Arc<dyn Fn() + Send + Sync>;
}

const MANY: usize = 60;
/// How far from the corners of a window its buttons may reach: no tail hangs there.
const BUTTONS: i32 = 140;

/// The free pieces of a window's upper edge, or why there are none.
fn top(wins: &[Win], n: usize, s: &Screen, scale: i32) -> Result<Vec<(i32, i32)>, String> {
    let (q, y, high) = (&wins[n], wins[n].at.y, TALL * scale);
    if y > s.work.bottom() - 8 * scale { return Err("its top is down at the panel".into()); }
    if y - high < s.full.y { return Err(format!("no room above it: {} of {high} pixels", (y - s.full.y).max(0))); }
    let round = 9 * scale.min(2);                                 // round corners carry nobody
    let mut parts = vec![((q.at.x + round).max(s.full.x), (q.at.right() - round).min(s.full.right()))];
    let wide = |p: &(i32, i32)| p.1 - p.0 >= WIDE * scale;
    if !parts.iter().any(wide) { return Err("too narrow".into()); }
    for over in &wins[n + 1..] {                                  // what lies over this edge takes it away
        if over.at.y < y && over.at.bottom() > y || over.at.y == y && over.at.h > 0 {
            parts = parts.into_iter().flat_map(|(a, b)| [(a, b.min(over.at.x)), (a.max(over.at.right()), b)]).filter(|(a, b)| b > a).collect();
        }
    }
    parts.retain(wide);
    if parts.is_empty() { return Err("other windows cover its top".into()); }
    Ok(parts)
}

/// For `look`: what he thinks of each window, from the highest to the lowest. Places and sizes only.
pub fn judge(seen: &Seen, scale: i32) -> Vec<String> {
    let wins = &seen.windows[seen.windows.len().saturating_sub(MANY)..];
    let active = wins.iter().position(|q| q.active);
    (0..wins.len()).rev().map(|n| {
        let q = &wins[n];
        let on: Vec<&Screen> = seen.screens.iter().filter(|s| q.at.meets(&s.full)).collect();
        let say = if q.full { "full screen: he keeps away from that screen".into() } else if on.is_empty() { "outside of every screen".into() } else {
            let tops: Vec<_> = on.iter().map(|s| top(wins, n, s, scale)).collect();
            let free: Vec<(i32, i32)> = tops.iter().flatten().flatten().copied().collect();
            // He never covers the inside of the window somebody works in.
            let inside = active.filter(|a| *a != n).map(|a| wins[a].at).is_some_and(|a| q.at.y > a.y && q.at.y - TALL * scale < a.bottom()
                && free.iter().all(|(x0, x1)| *x0 + 3 * scale >= a.x - 24 * scale && *x1 - 3 * scale <= a.right() + 24 * scale));
            if free.is_empty() { format!("no: {}", tops.into_iter().find_map(|t| t.err()).unwrap_or_default()) }
            else if inside { "no: he would stand in the window you work in".into() }
            else { format!("yes{}: {}", if q.active { ", for a shorter visit, because you work in it" } else { "" }, free.iter().map(|(a, b)| format!("from {a} to {b}")).collect::<Vec<_>>().join(", ")) }
        };
        format!("{} x {} at {}, {}{}: {say}", q.at.w, q.at.h, q.at.x, q.at.y, if q.active { ", active" } else { "" })
    }).collect()
}

/// From screens and windows to edges he can stand on. given: the place Studio told us, if it did.
pub fn arrange(seen: &Seen, scale: i32, given: Option<Rect>) -> World {
    let high = TALL * scale;
    let mut w = World { calm: seen.calm, ..Default::default() };
    let wins = &seen.windows[seen.windows.len().saturating_sub(MANY)..];
    // A window in full screen, or one without a frame that covers a screen: he keeps away from that screen.
    let free: Vec<(usize, &Screen)> = seen.screens.iter().enumerate()
        .filter(|(_, s)| s.full.w > 0 && s.full.h > 0 && !wins.iter().any(|q| q.at.meets(&s.full) && q.full)).collect();
    if free.is_empty() { w.hidden = true; }
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for (_, s) in &free {
        x0 = x0.min(s.full.x); y0 = y0.min(s.full.y); x1 = x1.max(s.full.right()); y1 = y1.max(s.full.bottom());
    }
    if x1 > x0 { w.bounds = Rect::new(x0, y0, x1 - x0, y1 - y0); }

    for (i, s) in &free {
        let panel = s.full.bottom() - s.work.bottom();
        let on = |id: String, y, room, refuge, tall| Ledge { id, x0: s.full.x, x1: s.full.right(), y, ox: s.full.x, room, refuge, tall, wide: 0, busy: false };
        if panel > 0 && panel < s.full.h / 3 {
            w.ledges.push(on(format!("panel{i}"), s.work.bottom(), panel, false, i32::MAX));
            w.ledges.push(on(format!("under{i}"), s.full.bottom(), 0, true, panel));
        } else {
            w.ledges.push(on(format!("floor{i}"), s.full.bottom(), 0, false, i32::MAX));
        }
    }
    for (n, q) in wins.iter().enumerate() {
        for (_, s) in &free {
            if !q.at.meets(&s.full) { continue; }
            for (a, b) in top(wins, n, s, scale).unwrap_or_default() {
                w.ledges.push(Ledge { id: format!("w{}", q.id), x0: a, x1: b, y: q.at.y, ox: q.at.x, room: q.at.h.min(s.full.bottom() - q.at.y), refuge: false, tall: i32::MAX, wide: q.at.w, busy: q.active });
            }
        }
        // The window somebody works in. We cannot see where the text is, so he keeps off all of it once the pointer rests.
        if q.active { w.quiet.push(q.at); }
        if q.studio { w.home = Some(format!("w{}", q.id)); }
    }
    if w.home.is_none() {
        if let Some(r) = given {
            let near = |q: &&Win| (q.at.x - r.x).abs() < 40 && (q.at.right() - r.right()).abs() < 40 && (q.at.y - r.y).abs() < 60;
            if let Some(q) = wins.iter().rev().find(near) { w.home = Some(format!("w{}", q.id)); }
            else if wins.is_empty() {
                if let Some((_, s)) = free.iter().find(|(_, s)| r.meets(&s.full)) {
                    if r.y - high >= s.full.y && r.y < s.work.bottom() {
                        w.ledges.push(Ledge { id: "studio".into(), x0: r.x.max(s.full.x), x1: r.right().min(s.full.right()), y: r.y, ox: r.x, room: r.h, refuge: false, tall: i32::MAX, wide: r.w, busy: false });
                        w.home = Some("studio".into());
                    }
                }
            }
        }
    }
    w
}

impl World {
    /// The engine takes it as JSON. Everything in it is a number or an id made here, so nothing needs escaping.
    pub fn json(&self) -> String {
        use std::fmt::Write;
        let mut s = String::with_capacity(256 + self.ledges.len() * 90);
        let b = self.bounds;
        let _ = write!(s, r#"{{"bounds":{{"x":{},"y":{},"w":{},"h":{}}},"hidden":{},"calm":{},"ledges":["#, b.x, b.y, b.w, b.h, self.hidden, self.calm);
        for (i, l) in self.ledges.iter().enumerate() {
            let _ = write!(s, r#"{}{{"id":"{}","x0":{},"x1":{},"y":{},"ox":{},"room":{},"refuge":{},"tall":{}{}}}"#, if i > 0 { "," } else { "" }, l.id, l.x0, l.x1, l.y, l.ox, l.room, l.refuge, l.tall,
                if l.wide > 0 { format!(r#","perch":true,"busy":{},"wide":{},"ends":{BUTTONS}"#, l.busy, l.wide) } else { String::new() });
        }
        s.push_str(r#"],"quiet":["#);
        for (i, q) in self.quiet.iter().enumerate() {
            let _ = write!(s, r#"{}{{"x":{},"y":{},"w":{},"h":{}}}"#, if i > 0 { "," } else { "" }, q.x, q.y, q.w, q.h);
        }
        s.push(']');
        if let Some(h) = &self.home { let _ = write!(s, r#","home":"{h}""#); }
        s.push('}');
        s
    }
}

/// The devices one or more Studios have told us about: one for each connection.
#[derive(Default)]
pub struct Devices { on: BTreeMap<u32, link::Kind>, pub signal: Option<u8>, pub window: Option<Rect> }
impl Devices {
    pub fn take(&mut self, from: u32, m: link::Message) {
        use link::Message::*;
        match m {
            Connected { kind, signal, window } => { self.on.insert(from, kind); self.signal = signal; self.window = window; }
            Update { signal, window } if self.on.contains_key(&from) => { self.signal = signal.or(self.signal); self.window = window.or(self.window); }
            Update { .. } => {}
            Gone | Closed => { self.on.remove(&from); }
        }
        if self.on.is_empty() { self.signal = None; self.window = None; }
    }
    pub fn any(&self) -> bool { !self.on.is_empty() }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn seen(windows: Vec<Win>) -> Seen {
        Seen { screens: vec![Screen { full: Rect::new(0, 0, 1920, 1080), work: Rect::new(0, 0, 1920, 1036) }], windows, ..Default::default() }
    }
    fn win(id: u64, x: i32, y: i32, w: i32, h: i32) -> Win { Win { id, at: Rect::new(x, y, w, h), ..Default::default() } }
    fn edges(w: &World, id: &str) -> Vec<(i32, i32)> { w.ledges.iter().filter(|l| l.id == id).map(|l| (l.x0, l.x1)).collect() }

    #[test]
    fn panel_and_window_tops() {
        let w = arrange(&seen(vec![win(1, 100, 300, 800, 500)]), 2, None);
        assert_eq!(edges(&w, "panel0"), [(0, 1920)]);
        assert_eq!(edges(&w, "w1"), [(118, 882)]);
        let under = w.ledges.iter().find(|l| l.id == "under0").unwrap();
        assert!(under.refuge && under.tall == 44 && under.y == 1080);
    }
    #[test]
    fn a_window_above_takes_the_edge_away() {
        let w = arrange(&seen(vec![win(1, 100, 300, 800, 500), win(2, 400, 200, 200, 300)]), 2, None);
        assert_eq!(edges(&w, "w1"), [(118, 400), (600, 882)]);
        assert_eq!(edges(&w, "w2"), [(418, 582)]);
        let w = arrange(&seen(vec![win(2, 400, 200, 200, 300), win(1, 100, 300, 800, 500)]), 2, None);
        assert_eq!(edges(&w, "w1"), [(118, 882)], "the lower window does not");
    }
    #[test]
    fn no_room_above_a_maximized_window() {
        let mut m = win(1, 0, 0, 1920, 1036); m.active = true;
        let w = arrange(&seen(vec![m]), 2, None);
        assert!(edges(&w, "w1").is_empty());
        assert_eq!(w.quiet, [m.at]);
    }
    #[test]
    fn full_screen_sends_him_to_the_other_screen_or_away() {
        let mut f = win(1, 0, 0, 1920, 1080); f.full = true;
        let mut s = seen(vec![f]);
        assert!(arrange(&s, 2, None).hidden);
        s.screens.push(Screen { full: Rect::new(1920, 0, 1280, 1024), work: Rect::new(1920, 0, 1280, 1024) });
        let w = arrange(&s, 2, None);
        assert!(!w.hidden && w.ledges.iter().all(|l| l.x0 >= 1920) && w.bounds.x == 1920);
    }
    #[test]
    fn studio_by_its_window_or_by_what_it_says() {
        let mut s = win(7, 300, 300, 900, 600); s.studio = true;
        assert_eq!(arrange(&seen(vec![s]), 2, None).home.as_deref(), Some("w7"));
        assert_eq!(arrange(&seen(vec![win(7, 300, 300, 900, 600)]), 2, Some(Rect::new(302, 310, 896, 590))).home.as_deref(), Some("w7"));
        assert_eq!(arrange(&seen(vec![win(7, 300, 300, 900, 600)]), 2, Some(Rect::new(900, 310, 896, 590))).home, None);
        assert_eq!(arrange(&seen(vec![]), 2, Some(Rect::new(302, 310, 896, 590))).home.as_deref(), Some("studio"));
    }
    #[test]
    fn devices_count() {
        use link::{Kind, Message::*};
        let mut d = Devices::default();
        d.take(3, Closed); assert!(!d.any(), "somebody only looked whether he is there");
        d.take(1, Update { signal: Some(5), window: None }); assert!(!d.any() && d.signal.is_none(), "no device, nothing to update");
        d.take(1, Connected { kind: Kind::Other, signal: Some(50), window: None });
        d.take(1, Connected { kind: Kind::D2, signal: None, window: None });
        assert!(d.any() && d.signal.is_none(), "the second takes the place of the first");
        d.take(2, Closed); assert!(d.any(), "somebody else hung up");
        d.take(1, Gone); assert!(!d.any());
        d.take(1, Connected { kind: Kind::D1, signal: None, window: None });
        d.take(2, Connected { kind: Kind::D2, signal: None, window: None });
        d.take(2, Gone); assert!(d.any(), "one is left");
        d.take(1, Closed); assert!(!d.any(), "Studio hung up without saying goodbye");
    }
    #[test]
    fn json_is_plain() {
        let j = arrange(&seen(vec![win(1, 100, 300, 800, 500)]), 2, None).json();
        assert!(j.starts_with(r#"{"bounds":{"x":0,"y":0,"w":1920,"h":1080},"hidden":false"#) && j.ends_with("]}"), "{j}");
    }
}
