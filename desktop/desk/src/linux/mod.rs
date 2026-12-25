//! Linux. He is drawn in one X11 window, on X11 and, through XWayland, on Wayland too. A window of this kind is placed by the
//! program itself, never gets the focus and lies on top. Its input shape is empty, so clicks go to what is under it.
//! Where the pointer and the windows are: on X11 the X server says so; on KDE's Wayland a small script inside KWin does
//! (kwin.js); other Wayland desktops tell nobody, and there he keeps to the lower edge of the screen.
use crate::Screen;
use crate::*;
use dbus::{Bus, Get};
use std::io::Result;
use std::os::fd::AsRawFd;
use std::sync::Arc;
use std::time::Instant;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{ConnectionExt as _, *};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

pub mod dbus;
mod tray;
#[path = "../unix.rs"]
mod unix;
pub use unix::{order, running, seconds_of_day, signal, start_detached, Lock};

const NAME: &str = "app.phylaxlabs.Dot";
const SCRIPT: &str = "phylax-dot";
/// The name RPC Studio gives its window (its desktop/src-tauri/src/lib.rs, name_the_program).
const STUDIO: &str = "app.novalabs.rpcstudio";
// He is drawn inside a larger clear window that only moves when he comes near its rim: moving a window and
// changing its picture are two things, and a screen refresh between them would show as a jitter.
const STAGE: (i32, i32) = (900, 640);

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _NET_CLIENT_LIST_STACKING, _NET_ACTIVE_WINDOW, _NET_CURRENT_DESKTOP, _NET_WM_DESKTOP, _NET_WORKAREA, _NET_WM_STATE, _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN, _NET_FRAME_EXTENTS, _GTK_FRAME_EXTENTS, _NET_WM_WINDOW_TYPE, _NET_WM_WINDOW_TYPE_DOCK, _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_NAME, _NET_WM_WINDOW_TYPE_UTILITY, UTF8_STRING, _NET_WM_CM_S0,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum How { X11, Kde, Blind }

pub struct Linux {
    x: RustConnection, root: Window, win: Window, gc: Gcontext, atoms: Atoms,
    solid: bool,                                  // nothing on this X11 can show clear pixels: cut the window to his shape
    stage: Rect, was: Option<Rect>, up: bool, pet: bool, frame: Vec<u32>,
    how: How, bus: Option<Bus>, script: Option<std::path::PathBuf>, power: Option<Bus>, tray: Option<tray::Tray>, dpi: f64, low: bool,
    seen: Seen, point: Option<(i32, i32)>, ratio: f64, virt: (i32, i32),
    looked: Instant, saver: Instant, raised: Instant, unix: unix::Unix, dirty: bool,
}

fn other<E: std::fmt::Display>(e: E) -> std::io::Error { std::io::Error::other(e.to_string()) }

pub fn open() -> Result<Box<dyn Desk>> {
    let (x, n) = x11rb::connect(None).map_err(|e| other(format!("no X11 or XWayland to draw on ({e})")))?;
    let screen = x.setup().roots[n].clone();
    let atoms = Atoms::new(&x).map_err(other)?.reply().map_err(other)?;
    let (visual, depth) = screen.allowed_depths.iter().filter(|d| d.depth == 32).flat_map(|d| d.visuals.iter())
        .find(|v| v.class == VisualClass::TRUE_COLOR && v.red_mask == 0xff0000).map(|v| (v.visual_id, 32)).unwrap_or((screen.root_visual, screen.root_depth));
    let map = x.generate_id().map_err(other)?;
    x.create_colormap(ColormapAlloc::NONE, map, screen.root, visual).map_err(other)?;
    let win = x.generate_id().map_err(other)?;
    let look = CreateWindowAux::new().background_pixel(0).border_pixel(0).colormap(map).override_redirect(1)
        .event_mask(EventMask::EXPOSURE | EventMask::BUTTON_PRESS | EventMask::VISIBILITY_CHANGE);
    x.create_window(depth, win, screen.root, 0, 0, STAGE.0 as u16, STAGE.1 as u16, 0, WindowClass::INPUT_OUTPUT, visual, &look).map_err(other)?;
    let gc = x.generate_id().map_err(other)?;
    x.create_gc(gc, win, &CreateGCAux::new()).map_err(other)?;
    x.change_property8(PropMode::REPLACE, win, atoms._NET_WM_NAME, atoms.UTF8_STRING, b"Dot").map_err(other)?;
    x.change_property8(PropMode::REPLACE, win, AtomEnum::WM_CLASS, AtomEnum::STRING, b"phylax-dot\0phylax-dot\0").map_err(other)?;
    x.change_property32(PropMode::REPLACE, win, atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM, &[atoms._NET_WM_WINDOW_TYPE_UTILITY]).map_err(other)?;
    x.shape_rectangles(shape::SO::SET, shape::SK::INPUT, ClipOrdering::UNSORTED, win, 0, 0, &[]).map_err(other)?;
    x.prefetch_maximum_request_bytes();

    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland");
    let composited = wayland || x.get_selection_owner(atoms._NET_WM_CM_S0).map_err(other)?.reply().map_err(other)?.owner != x11rb::NONE;
    let old = Instant::now().checked_sub(Duration::from_secs(3600)).unwrap_or_else(Instant::now);
    // The size of letters, where a scaled X11 desktop says how much larger things should be.
    let res = x.get_property(false, screen.root, AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING, 0, 16384).map_err(other)?.reply().map(|r| r.value).unwrap_or_default();
    let dpi = String::from_utf8_lossy(&res).lines().find_map(|l| l.strip_prefix("Xft.dpi:")?.trim().parse::<f64>().ok()).map_or(1.0, |v| (v / 96.0).clamp(1.0, 4.0));
    let mut l = Linux {
        root: screen.root, win, gc, atoms, solid: !composited || depth != 32, x,
        stage: Rect::new(0, 0, STAGE.0, STAGE.1), was: None, up: false, pet: false, frame: Vec::new(),
        how: if wayland { How::Blind } else { How::X11 }, bus: None, script: None, power: Bus::system().ok(), tray: tray::Tray::open(), dpi, low: false,
        seen: Seen::default(), point: None, ratio: 1.0, virt: (screen.width_in_pixels as i32, screen.height_in_pixels as i32),
        looked: old, saver: old, raised: old, unix: unix::Unix::new()?, dirty: true,
    };
    if wayland { l.start_kwin(); }
    if l.how == How::X11 {
        l.x.change_window_attributes(l.root, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE)).map_err(other)?;
    }
    l.x.flush().map_err(other)?;
    l.look();
    Ok(Box::new(l))
}

/// Numbers from the script in KWin. Everything is checked: it could be anybody on this bus.
fn read_places(text: &str, seen: &mut Seen, virt: &mut (i32, i32)) -> Option<(i32, i32)> {
    let (mut p, mut screens, mut windows, mut over, mut whole) = (None, Vec::new(), Vec::new(), Vec::new(), false);
    for line in text.lines().take(200) {
        let mut w = line.split(' ');
        let kind = w.next().unwrap_or("");
        let id = if kind == "w" { u64::from_str_radix(w.next().unwrap_or(""), 16).ok() } else { Some(0) };
        let rest: Vec<&str> = w.take(9).collect();
        let n: Vec<i32> = rest.iter().map_while(|q| q.parse::<i32>().ok().filter(|v| v.abs() < 200_000)).collect();
        match (kind, id, &n[..]) {
            ("v", _, [a, b]) if *a > 0 && *b > 0 => { *virt = (*a, *b); whole = true; }
            ("p", _, [a, b]) => p = Some((*a, *b)),
            ("s", _, [a, b, c, d, e, f, g, h]) if *c > 0 && *d > 0 => screens.push(Screen { full: Rect::new(*a, *b, *c, *d), work: Rect::new(*e, *f, *g, *h) }),
            ("w", Some(id), [a, b, c, d]) if *c > 0 && *d > 0 => {
                let f = rest.get(4).unwrap_or(&"");
                windows.push(Win { id, at: Rect::new(*a, *b, *c, *d), active: f.contains('a'), full: f.contains('f'), studio: f.contains('s') });
            }
            ("m", _, [a, b, c, d]) if *c > 0 && *d > 0 => over.push(Rect::new(*a, *b, *c, *d)),
            _ => {}
        }
    }
    if whole { seen.screens = screens; seen.windows = windows; seen.over = over; }
    p
}

impl Linux {
    fn start_kwin(&mut self) {
        let Ok(mut b) = Bus::session() else { return };
        let there = b.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner", &["org.kde.KWin"]).is_ok_and(|m| Get::new(&m.body).u32() == Some(1));
        if !there || !b.own(NAME) { return; }
        let Some(dir) = link::place().and_then(|p| p.parent().map(|d| d.to_path_buf())) else { return };
        let file = dir.join("phylax-dot-kwin.js");
        if std::fs::write(&file, include_str!("kwin.js")).is_err() { return; }
        let on = |b: &mut Bus, m: &str, a: &[&str]| b.call("org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting", m, a);
        let _ = on(&mut b, "unloadScript", &[SCRIPT]);            // left over from a crash
        let id = on(&mut b, "loadScript", &[&file.to_string_lossy(), SCRIPT]).ok().and_then(|m| Get::new(&m.body).u32());
        let Some(id) = id.filter(|n| *n < 1_000_000) else { return };
        // Starting only our own script. KWin gives numbers out again after a script has gone, so check that it really speaks.
        let _ = b.call("org.kde.KWin", &format!("/Scripting/Script{id}"), "org.kde.kwin.Script", "run", &[]);
        self.bus = Some(b); self.how = How::Kde; self.script = Some(file);
        if !self.first_words(1500) {
            if let Some(b) = &mut self.bus { let _ = on(b, "start", &[]); }
            if !self.first_words(1500) { self.stop_kwin(); self.how = How::Blind; }
        }
    }
    fn first_words(&mut self, ms: u64) -> bool {
        let until = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < until {
            self.hear();
            if !self.seen.screens.is_empty() { return true; }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
    fn stop_kwin(&mut self) {
        if let Some(b) = &mut self.bus { let _ = b.call("org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting", "unloadScript", &[SCRIPT]); }
        if let Some(f) = self.script.take() { let _ = std::fs::remove_file(f); }
        self.bus = None;
    }
    /// What the script in KWin has said since the last time.
    fn hear(&mut self) -> News {
        let mut n = News::default();
        let Some(b) = &mut self.bus else { return n };
        let Ok(list) = b.poll() else { self.bus = None; self.how = How::Blind; self.dirty = true; return n };
        for m in list {
            if m.kind != 1 { continue; }
            let _ = b.reply(&m);
            if m.member != "Look" || m.sig != "s" { continue; }
            let Some(text) = Get::new(&m.body).str() else { continue };
            let mut s = Seen { calm: self.seen.calm, ..self.seen.clone() };
            let mut virt = self.virt;
            let p = read_places(&text, &mut s, &mut virt);
            // KWin counts in its own units; XWayland's screen may be larger by the scale of the display.
            let real = self.x.get_geometry(self.root).ok().and_then(|c| c.reply().ok()).map(|g| g.width as f64);
            if virt != self.virt || self.ratio == 1.0 { self.ratio = real.map_or(1.0, |w| (w / virt.0 as f64).clamp(0.5, 4.0)); }
            self.virt = virt;
            let f = self.ratio;
            if s.screens != self.seen.screens || text.starts_with('v') {
                let q = |v: i32| (v as f64 * f).round() as i32;
                let r = |a: Rect| Rect::new(q(a.x), q(a.y), q(a.right()) - q(a.x), q(a.bottom()) - q(a.y));
                for c in &mut s.screens { c.full = r(c.full); c.work = r(c.work); }
                for c in &mut s.windows { c.at = r(c.at); }
                for c in &mut s.over { *c = r(*c); }
                if s != self.seen { self.seen = s; n.changed = true; }
            }
            if let Some((x, y)) = p { let v = Some(((x as f64 * f) as i32, (y as f64 * f) as i32)); if v != self.point { self.point = v; n.moved = true; } }
        }
        n
    }

    fn numbers(&self, w: Window, a: Atom) -> Option<x11rb::cookie::Cookie<'_, RustConnection, GetPropertyReply>> { self.x.get_property(false, w, a, AtomEnum::ANY, 0, 1024).ok() }
    /// Screens, and on X11 the windows too.
    fn look(&mut self) -> bool {
        self.looked = Instant::now();
        self.dirty = false;
        if self.how == How::Kde { return false; }
        let all = |c: Option<x11rb::cookie::Cookie<'_, RustConnection, GetPropertyReply>>| -> Vec<u32> { c.and_then(|c| c.reply().ok()).and_then(|r| r.value32().map(|v| v.collect())).unwrap_or_default() };
        let mut s = Seen { calm: self.seen.calm, ..Default::default() };
        let area = all(self.numbers(self.root, self.atoms._NET_WORKAREA));
        let desk = all(self.numbers(self.root, self.atoms._NET_CURRENT_DESKTOP)).first().copied().unwrap_or(0);
        let screens = self.x.randr_get_monitors(self.root, true).ok().and_then(|c| c.reply().ok()).map(|m| m.monitors).unwrap_or_default();
        let whole = Rect::new(0, 0, self.virt.0, self.virt.1);
        let a = area.get(desk as usize * 4..desk as usize * 4 + 4).or(area.get(..4)).map_or(whole, |a| Rect::new(a[0] as i32, a[1] as i32, a[2] as i32, a[3] as i32));
        let mut fulls: Vec<Rect> = screens.iter().map(|m| Rect::new(m.x as i32, m.y as i32, m.width as i32, m.height as i32)).filter(|r| r.w > 0 && r.h > 0).collect();
        if fulls.is_empty() { fulls.push(whole); }
        for f in fulls {
            let (x0, y0, x1, y1) = (f.x.max(a.x), f.y.max(a.y), f.right().min(a.right()), f.bottom().min(a.bottom()));
            s.screens.push(Screen { full: f, work: if x1 > x0 && y1 > y0 { Rect::new(x0, y0, x1 - x0, y1 - y0) } else { f } });
        }
        if self.how == How::X11 {
            let active = all(self.numbers(self.root, self.atoms._NET_ACTIVE_WINDOW)).first().copied().unwrap_or(0);
            let list = all(self.numbers(self.root, self.atoms._NET_CLIENT_LIST_STACKING));
            let t = &self.atoms;
            // Ask for everything first, then read the answers: one round trip instead of one for each window.
            let asked: Vec<_> = list.iter().rev().take(MANY).rev().map(|&w| (w, self.x.get_geometry(w).ok(), self.x.translate_coordinates(w, self.root, 0, 0).ok(),
                [t._NET_FRAME_EXTENTS, t._GTK_FRAME_EXTENTS, t._NET_WM_STATE, t._NET_WM_DESKTOP, t._NET_WM_WINDOW_TYPE].map(|a| self.numbers(w, a)), self.numbers(w, AtomEnum::WM_CLASS.into()))).collect();
            for (w, g, p, [frame, gtk, state, on, kind], class) in asked {
                let (frame, gtk, state, on, kind) = (all(frame), all(gtk), all(state), all(on), all(kind));
                let class = class.and_then(|c| c.reply().ok()).map(|r| r.value).unwrap_or_default();
                let (Some(g), Some(p)) = (g.and_then(|c| c.reply().ok()), p.and_then(|c| c.reply().ok())) else { continue };
                if state.contains(&t._NET_WM_STATE_HIDDEN) || on.first().is_some_and(|d| *d != desk && *d != u32::MAX) || kind.contains(&t._NET_WM_WINDOW_TYPE_DOCK) || kind.contains(&t._NET_WM_WINDOW_TYPE_DESKTOP) { continue; }
                let mut r = Rect::new(p.dst_x as i32, p.dst_y as i32, g.width as i32, g.height as i32);
                let e = |v: &[u32]| if v.len() == 4 && v.iter().all(|q| *q < 500) { [v[0] as i32, v[1] as i32, v[2] as i32, v[3] as i32] } else { [0; 4] };
                let (f, c) = (e(&frame), e(&gtk));                 // a frame lies around it; a shadow of its own is inside
                r = Rect::new(r.x - f[0] + c[0], r.y - f[2] + c[2], r.w + f[0] + f[1] - c[0] - c[1], r.h + f[2] + f[3] - c[2] - c[3]);
                let full = state.contains(&t._NET_WM_STATE_FULLSCREEN);
                s.windows.push(Win { id: w as u64, at: r, active: w == active, full, studio: class.split(|b| *b == 0).any(|c| c.eq_ignore_ascii_case(STUDIO.as_bytes())) });
            }
        }
        let new = s != self.seen;
        self.seen = s;
        new
    }
    /// Battery saver, or animations switched off.
    fn ask_calm(&mut self) -> bool {
        self.saver = Instant::now();
        let mut saver = false;
        if let Some(b) = &mut self.power {
            let r = b.call("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles", "org.freedesktop.DBus.Properties", "Get", &["net.hadess.PowerProfiles", "ActiveProfile"]);
            saver = r.ok().and_then(|m| { let mut g = Get::new(&m.body); (g.sig()? == "s").then(|| g.str())? }).is_some_and(|p| p == "power-saver");
        }
        let calm = saver || no_animations();
        std::mem::replace(&mut self.seen.calm, calm) != calm
    }
    fn events(&mut self) -> News {
        let mut n = News::default();
        while let Ok(Some(e)) = self.x.poll_for_event() {
            match e {
                Event::ButtonPress(b) if b.detail == 1 => n.clicked = true,
                Event::Expose(e) if e.count == 0 && !self.frame.is_empty() => { let _ = self.paint(Some(Rect::new(0, 0, self.stage.w, self.stage.h))); }
                Event::PropertyNotify(p) if [self.atoms._NET_CLIENT_LIST_STACKING, self.atoms._NET_ACTIVE_WINDOW, self.atoms._NET_CURRENT_DESKTOP, self.atoms._NET_WORKAREA].contains(&p.atom) => self.dirty = true,
                Event::VisibilityNotify(v) if v.state != Visibility::UNOBSCURED && self.up && self.raised.elapsed() > Duration::from_secs(1) => {
                    self.raise();
                }
                _ => {}
            }
        }
        n
    }
    /// On top again, but not over an open menu: those are the windows above him that no window manager looks after.
    fn raise(&mut self) {
        self.raised = Instant::now();
        let Some(tree) = self.x.query_tree(self.root).ok().and_then(|c| c.reply().ok()) else { return };
        let him = self.was.map_or(self.stage, |w| Rect::new(self.stage.x + w.x, self.stage.y + w.y, w.w, w.h));
        self.low = tree.children.iter().rev().take_while(|w| **w != self.win).take(40).any(|w| {
            let (a, g) = (self.x.get_window_attributes(*w), self.x.get_geometry(*w));
            let (Some(a), Some(g)) = (a.ok().and_then(|c| c.reply().ok()), g.ok().and_then(|c| c.reply().ok())) else { return false };
            a.override_redirect && a.map_state == MapState::VIEWABLE && Rect::new(g.x as i32, g.y as i32, g.width as i32, g.height as i32).meets(&him)
        });
        if !self.low { let _ = self.x.configure_window(self.win, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE)); }
    }
    /// Sends a part of the stage: clear, with him in it.
    fn paint(&self, part: Option<Rect>) -> Result<()> {
        let Some(p) = part else { return Ok(()) };
        let (x0, y0) = (p.x.max(0), p.y.max(0));
        let (x1, y1) = (p.right().min(self.stage.w), p.bottom().min(self.stage.h));
        if x1 <= x0 || y1 <= y0 { return Ok(()); }
        let mut b = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
        for y in y0..y1 { for v in &self.frame[(y * self.stage.w + x0) as usize..(y * self.stage.w + x1) as usize] { b.extend(v.to_ne_bytes()); } }
        let depth = if self.x.setup().roots.iter().flat_map(|r| &r.allowed_depths).any(|d| d.depth == 32 && !d.visuals.is_empty()) { 32 } else { 24 };
        self.x.put_image(ImageFormat::Z_PIXMAP, self.win, self.gc, (x1 - x0) as u16, (y1 - y0) as u16, x0 as i16, y0 as i16, 0, depth, &b).map_err(other)?;
        Ok(())
    }
    fn draw(&mut self, p: &Picture) -> Result<()> {
        let mut px: Vec<u32>;
        let all = Rect::new(p.x, p.y, p.w, p.h);
        let mut p = Picture { ..*p };
        if self.seen.over.iter().any(|o| o.meets(&all)) {           // behind an open menu
            px = p.px.to_vec();
            for o in &self.seen.over {
                for y in (o.y - p.y).max(0)..(o.bottom() - p.y).min(p.h) { let (a, b) = ((o.x - p.x).clamp(0, p.w), (o.right() - p.x).clamp(0, p.w)); px[(y * p.w + a) as usize..(y * p.w + b) as usize].fill(0); }
            }
            p.px = &px;
        }
        let p = &p;
        let mut at = Rect::new(p.x - self.stage.x, p.y - self.stage.y, p.w, p.h);
        let fits = at.x >= 0 && at.y >= 0 && at.right() <= self.stage.w && at.bottom() <= self.stage.h;
        let size = Rect::new(0, 0, self.stage.w.max(p.w * 2), self.stage.h.max(p.h * 2));
        let first = self.frame.is_empty() || (size.w, size.h) != (self.stage.w, self.stage.h);
        if first { self.stage.w = size.w; self.stage.h = size.h; self.frame = vec![0; (size.w * size.h) as usize]; self.was = None; }
        if !fits || first {
            if let Some(w) = self.was.take() { self.wipe(w); self.paint(Some(w))?; }
            self.stage.x = p.x + p.w / 2 - self.stage.w / 2; self.stage.y = p.y + p.h / 2 - self.stage.h / 2;
            self.x.configure_window(self.win, &ConfigureWindowAux::new().x(self.stage.x).y(self.stage.y).width(self.stage.w as u32).height(self.stage.h as u32)).map_err(other)?;
            at = Rect::new(p.x - self.stage.x, p.y - self.stage.y, p.w, p.h);
            // What a window gains when it grows is not clear by itself.
            if first && self.up { self.paint(Some(Rect::new(0, 0, self.stage.w, self.stage.h)))?; }
        }
        let old = self.was;
        if let Some(w) = old { self.wipe(w); }
        for y in 0..p.h { let i = ((at.y + y) * self.stage.w + at.x) as usize; self.frame[i..i + p.w as usize].copy_from_slice(&p.px[(y * p.w) as usize..((y + 1) * p.w) as usize]); }
        if self.solid || p.pet || self.pet {
            let shape = if self.solid || p.pet { runs(p, at) } else { vec![] };
            if self.solid { self.x.shape_rectangles(shape::SO::SET, shape::SK::BOUNDING, ClipOrdering::YX_BANDED, self.win, 0, 0, &shape).map_err(other)?; }
            self.x.shape_rectangles(shape::SO::SET, shape::SK::INPUT, ClipOrdering::YX_BANDED, self.win, 0, 0, if p.pet { &shape } else { &[] }).map_err(other)?;
        }
        self.pet = p.pet;
        if !self.up { self.x.map_window(self.win).map_err(other)?; self.x.configure_window(self.win, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE)).map_err(other)?; self.up = true; self.paint(Some(Rect::new(0, 0, self.stage.w, self.stage.h)))?; }
        // Old place and new place in one piece, so there is never a moment with both or with none.
        let r = match old { Some(o) => { let (x, y) = (o.x.min(at.x), o.y.min(at.y)); Rect::new(x, y, o.right().max(at.right()) - x, o.bottom().max(at.bottom()) - y) } None => at };
        self.paint(Some(r))?;
        self.was = Some(at);
        self.x.flush().map_err(other)
    }
    fn wipe(&mut self, r: Rect) { for y in r.y..r.bottom() { let i = (y * self.stage.w + r.x) as usize; self.frame[i..i + r.w as usize].fill(0); } }
}

/// His solid pixels, row by row.
fn runs(p: &Picture, at: Rect) -> Vec<Rectangle> {
    let mut out = Vec::new();
    for y in 0..p.h {
        let row = &p.px[(y * p.w) as usize..((y + 1) * p.w) as usize];
        let mut x = 0;
        while x < row.len() {
            if row[x] == 0 { x += 1; continue; }
            let a = x;
            while x < row.len() && row[x] != 0 { x += 1; }
            out.push(Rectangle { x: (at.x + a as i32) as i16, y: (at.y + y) as i16, width: (x - a) as u16, height: 1 });
        }
    }
    out
}

/// KDE's "Animation speed: instant" is written as a factor of 0; GTK desktops have a switch in settings.ini.
fn no_animations() -> bool {
    let Some(c) = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from).or_else(|| Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join(".config"))) else { return false };
    let has = |file: &str, group: &str, key: &str, off: &dyn Fn(&str) -> bool| {
        let Ok(t) = std::fs::read_to_string(c.join(file)) else { return false };
        let mut here = false;
        t.lines().any(|l| { if l.starts_with('[') { here = l.trim() == group; } here && l.split_once('=').is_some_and(|(k, v)| k.trim() == key && off(v.trim())) })
    };
    has("kdeglobals", "[KDE]", "AnimationDurationFactor", &|v| v.parse::<f64>().is_ok_and(|v| v == 0.0))
        || has("gtk-3.0/settings.ini", "[Settings]", "gtk-enable-animations", &|v| v == "false" || v == "0") && std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| !d.contains("KDE"))
}

impl Desk for Linux {
    fn about(&self) -> String {
        match self.how {
            How::X11 => "X11: pointer, windows and panels".into(),
            How::Kde => format!("KDE on Wayland: pointer, windows and panels from KWin, drawn through XWayland (scale {:.2})", self.ratio),
            How::Blind => "Wayland without KWin: no pointer and no windows, so he keeps to the lower edge of the screen".into(),
        }
    }
    fn ratio(&self) -> f64 { self.ratio }
    fn zoom(&self) -> f64 { if self.how == How::Kde { self.ratio.max(1.0) } else { self.dpi } }
    fn menu(&mut self, title: &str, items: &[Item]) { if let Some(t) = &mut self.tray { t.set(title, items); } }
    fn blind(&self) -> bool { self.how == How::Blind }
    fn seen(&mut self) -> &Seen {
        if self.saver.elapsed() > Duration::from_secs(60) { self.ask_calm(); }
        &self.seen
    }
    fn pointer(&mut self) -> Option<(i32, i32)> { self.point }
    fn show(&mut self, p: Option<&Picture>) {
        match p {
            Some(p) => { let _ = self.draw(p); }
            None if self.up => { let _ = self.x.unmap_window(self.win); let _ = self.x.flush(); self.up = false; if let Some(w) = self.was.take() { self.wipe(w); } }
            None => {}
        }
    }
    fn wait(&mut self, time: Option<Duration>, awake: bool) -> News {
        let end = time.map(|t| Instant::now() + t);
        loop {
            let mut n = self.events();
            if self.low && self.raised.elapsed() > Duration::from_secs(1) { self.raise(); }
            let h = self.hear(); n.moved |= h.moved; n.changed |= h.changed;
            self.unix.news(&mut n);
            if let Some(t) = &mut self.tray { match t.hear() { Ok(o) => n.orders.extend(o), Err(_) => self.tray = None } }
            if self.how != How::Kde {
                if let Some(q) = self.x.query_pointer(self.root).ok().and_then(|c| c.reply().ok()) {
                    let p = Some((q.root_x as i32, q.root_y as i32));
                    // On Wayland X11 only knows the pointer over its own windows: the first answer means nothing.
                    if p != self.point { if self.how == How::X11 || self.point.is_some() { n.moved = true; } self.point = p; }
                }
                if self.dirty || self.looked.elapsed() > Duration::from_millis(match (self.how, awake) { (How::X11, true) => 150, (How::X11, false) => 1000, _ => 5000 }) { n.changed |= self.look(); }
            }
            if self.saver.elapsed() > Duration::from_secs(60) { n.changed |= self.ask_calm(); }
            if n.any() { return n; }
            let now = Instant::now();
            if end.is_some_and(|e| now >= e) { return n; }
            // What tells us by itself needs no looking: with KWin he sleeps until something is said.
            let look = match (self.how, awake) { (How::Kde, _) => 60_000, (How::X11, true) => 40, (How::X11, false) => 250, _ => 1000 };
            let ms = end.map_or(look, |e| (e - now).as_micros().div_ceil(1000).min(look as u128) as i32);
            let _ = self.x.flush();
            if self.bus.as_ref().is_some_and(|b| b.waiting()) || self.tray.as_ref().is_some_and(|t| t.waiting()) { continue; }
            self.unix.sleep(&[Some(self.x.stream().as_raw_fd()), self.bus.as_ref().map(|b| b.as_raw_fd()), self.tray.as_ref().map(|t| t.as_raw_fd())], ms);
        }
    }
    fn waker(&self) -> Arc<dyn Fn() + Send + Sync> { self.unix.waker() }
}
impl Drop for Linux {
    fn drop(&mut self) { self.stop_kwin(); if let Some(p) = link::place() { let _ = std::fs::remove_file(p); } }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_kwin_says() {
        let (mut s, mut v) = (Seen::default(), (1, 1));
        let p = read_places("v 1920 1080\ns 0 0 1920 1080 0 0 1920 1036\nw 3fa9c1 100 200 800 600 as-\nw zz 1 2 3 4 -\nw 1f 0 0 0 0 -\nw 2 0 0 1920 1080 f-\nm 10 20 200 90\nm 1 2 0 4\np 5 6\n", &mut s, &mut v);
        assert_eq!((p, v, s.screens.len(), s.windows.len()), (Some((5, 6)), (1920, 1080), 1, 2));
        assert!(s.windows[0].active && s.windows[0].studio && !s.windows[0].full && s.windows[1].full);
        assert_eq!(s.over, [Rect::new(10, 20, 200, 90)]);
        let before = s.clone();
        assert_eq!(read_places("p 7 8\n", &mut s, &mut v), Some((7, 8)));
        assert_eq!(s, before, "only the pointer moved");
        for t in ["", "p", "p x y", "v 0 0", "v -5 9", "w", "s 1 2", "p 99999999999 1", "p 300000 1"] { read_places(t, &mut s, &mut v); assert_eq!(s, before, "{t}"); }
    }
}
