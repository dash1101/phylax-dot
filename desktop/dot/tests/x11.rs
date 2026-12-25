//! The whole program on a real X server without a screen (Xvfb): cargo test -p phylax-dot --test x11. Skipped, loudly, where
//! Xvfb is missing. The test plays the window manager: it makes windows and writes down where they are, as one would.
#![cfg(target_os = "linux")]
use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::{shape::ConnectionExt as _, xtest::ConnectionExt as _, Event};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

const PANEL: i16 = 756;                                // the screen is 1280 x 800, the panel takes the last 44
struct Stage { x: RustConnection, root: Window, xvfb: Child, dot: Option<Child>, dir: PathBuf, display: String, wins: Vec<Window> }
impl Drop for Stage {
    fn drop(&mut self) {
        if let Some(d) = &mut self.dot { let _ = d.kill(); let _ = d.wait(); }
        let _ = self.xvfb.kill(); let _ = self.xvfb.wait(); let _ = std::fs::remove_dir_all(&self.dir);
    }
}
impl Stage {
    fn new(n: u32) -> Option<Stage> {
        let display = format!(":{}", 700 + n + std::process::id() % 200 * 10);
        let xvfb = match Command::new("Xvfb").args([&display, "-screen", "0", "1280x800x24", "-nolisten", "tcp"]).stderr(Stdio::null()).spawn() {
            Ok(c) => c, Err(_) => { eprintln!("SKIPPED: Xvfb is not installed"); return None; }
        };
        let dir = std::env::temp_dir().join(format!("dot-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(dir.join("home")).unwrap();
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(50));
            if let Ok((x, s)) = x11rb::connect(Some(&display)) {
                let root = x.setup().roots[s].root;
                return Some(Stage { x, root, xvfb, dot: None, dir, display, wins: vec![] });
            }
        }
        panic!("Xvfb does not answer");
    }
    fn atom(&self, n: &str) -> Atom { self.x.intern_atom(false, n.as_bytes()).unwrap().reply().unwrap().atom }
    fn put(&self, w: Window, name: &str, kind: AtomEnum, v: &[u32]) { self.x.change_property32(PropMode::REPLACE, w, self.atom(name), kind, v).unwrap(); }
    fn window(&mut self, x: i16, y: i16, w: u16, h: u16, class: &str) -> Window {
        let id = self.x.generate_id().unwrap();
        self.x.create_window(24, id, self.root, x, y, w, h, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new().background_pixel(0x335577).event_mask(EventMask::BUTTON_PRESS)).unwrap();
        self.x.change_property8(PropMode::REPLACE, id, AtomEnum::WM_CLASS, AtomEnum::STRING, class.as_bytes()).unwrap();
        self.x.map_window(id).unwrap();
        self.wins.push(id); self.tell(); id
    }
    fn tell(&self) {
        self.put(self.root, "_NET_CLIENT_LIST_STACKING", AtomEnum::WINDOW, &self.wins);
        self.put(self.root, "_NET_WORKAREA", AtomEnum::CARDINAL, &[0, 0, 1280, PANEL as u32]);
        self.x.sync().unwrap();
    }
    fn run(&mut self, bus: Option<&str>) {
        let mut c = Command::new(env!("CARGO_BIN_EXE_phylax-dot"));
        c.args(["run", "--say"]).env_clear().env("DISPLAY", &self.display).env("HOME", self.dir.join("home")).env("XDG_RUNTIME_DIR", &self.dir).stdout(std::fs::File::create(self.dir.join("says")).unwrap());
        if let Some(b) = bus { c.env("DBUS_SESSION_BUS_ADDRESS", b).env("WAYLAND_DISPLAY", "wayland-test").env("XDG_SESSION_TYPE", "wayland"); }
        self.dot = Some(c.spawn().unwrap());
    }
    fn says(&self) -> String { std::fs::read_to_string(self.dir.join("says")).unwrap_or_default() }
    /// His window, when it is shown.
    fn him(&self) -> Option<Window> {
        self.x.query_tree(self.root).unwrap().reply().unwrap().children.into_iter().rev().find(|w| {
            let c = self.x.get_property(false, *w, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64).unwrap().reply();
            c.is_ok_and(|c| c.value.starts_with(b"phylax-dot")) && self.x.get_window_attributes(*w).unwrap().reply().is_ok_and(|a| a.map_state == MapState::VIEWABLE)
        })
    }
    /// Where he really is: the solid pixels of his window. left, top, right, bottom.
    fn seen(&self) -> Option<(i32, i32, i32, i32)> {
        let w = self.him()?;
        let g = self.x.get_geometry(w).ok()?.reply().ok()?;
        let r = self.x.shape_get_rectangles(w, x11rb::protocol::shape::SK::BOUNDING).ok()?.reply().ok()?.rectangles;
        let (mut a, mut b, mut c, mut d) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for q in r { let (x, y) = (g.x as i32 + q.x as i32, g.y as i32 + q.y as i32); a = a.min(x); b = b.min(y); c = c.max(x + q.width as i32); d = d.max(y + q.height as i32); }
        (c > a).then_some((a, b, c, d))
    }
    fn until(&self, what: &str, secs: u64, f: impl Fn(&Stage) -> bool) {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(secs) { if f(self) { return; } std::thread::sleep(Duration::from_millis(40)); }
        panic!("not in {secs} s: {what}. He is at {:?} and said:\n{}", self.seen(), self.says());
    }
    fn state(&self) -> String { self.says().lines().last().unwrap_or("").split_whitespace().nth(1).unwrap_or("").to_string() }
    fn point(&self, x: i16, y: i16) { self.x.xtest_fake_input(MOTION_NOTIFY_EVENT, 0, 0, self.root, x, y, 0).unwrap(); self.x.sync().unwrap(); }
    fn click(&self) { for k in [BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT] { self.x.xtest_fake_input(k, 1, 0, self.root, 0, 0, 0).unwrap(); } self.x.sync().unwrap(); }
    fn clicked(&self) -> Option<Window> { std::thread::sleep(Duration::from_millis(60)); let mut w = None; while let Some(e) = self.x.poll_for_event().unwrap() { if let Event::ButtonPress(b) = e { w = Some(b.event); } } w }
    fn picture(&self, name: &str) {                    // for a person to look at: DOT_TEST_PICTURES=folder
        let Some(d) = std::env::var_os("DOT_TEST_PICTURES") else { return };
        let i = self.x.get_image(ImageFormat::Z_PIXMAP, self.root, 0, 0, 1280, 800, !0).unwrap().reply().unwrap();
        let mut out = b"P6 1280 800 255\n".to_vec();
        for p in i.data.chunks(4) { out.extend([p[2], p[1], p[0]]); }
        std::fs::write(PathBuf::from(d).join(name), out).unwrap();
    }
    /// Seconds of processor time he has used.
    fn cost(&self) -> f64 {
        let s = std::fs::read_to_string(format!("/proc/{}/stat", self.dot.as_ref().unwrap().id())).unwrap();
        let f: Vec<&str> = s.rsplit(')').next().unwrap().split_whitespace().collect();
        (f[11].parse::<f64>().unwrap() + f[12].parse::<f64>().unwrap()) / unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64
    }
}

#[test]
fn on_x11() {
    let Some(mut s) = Stage::new(1) else { return };
    let back = s.window(0, 0, 1280, PANEL as u16, "editor\0Editor\0");           // everything behind him
    s.wins.clear(); s.tell();                                                       // but not in his way
    s.point(1000, 700);
    s.run(None);
    // Within 120 of the place beside the pointer he stays where he is, on purpose: so up to about 230 away.
    s.until("he sits on the panel beside the pointer", 45, |s| s.seen().is_some_and(|r| r.3 == PANEL as i32 && r.0 > 770 && r.2 < 1230) && s.state() == "sit");
    s.picture("1-panel.ppm");

    // Clicks go through him to the window behind, and nobody loses the focus.
    s.x.set_input_focus(InputFocus::PARENT, back, x11rb::CURRENT_TIME).unwrap();
    let r = s.seen().unwrap();
    s.point(((r.0 + r.2) / 2 - 6) as i16, (r.3 - 24) as i16); s.click();
    assert_eq!(s.clicked(), Some(back), "a quick click goes through him");
    std::thread::sleep(Duration::from_millis(700)); s.point(((r.0 + r.2) / 2 - 7) as i16, (r.3 - 24) as i16); s.click();
    assert_eq!(s.clicked(), None, "after a moment a click is for him");
    s.until("he likes it", 2, |s| s.says().contains(" pet"));
    assert_eq!(s.x.get_input_focus().unwrap().reply().unwrap().focus, back, "the focus stays");

    // A window: he visits it by himself after a while. It moves: he rides along. It goes: he drops.
    let w = s.window(300, 420, 500, 250, "a\0A\0");
    s.point(480, 330);
    s.until("he is on the window", 120, |s| s.seen().is_some_and(|r| r.3 == 420) && ["sit", "wag", "blink", "ears", "loaf", "lie"].contains(&s.state().as_str()));
    s.picture("2-window.ppm");
    let x = s.seen().unwrap().0;
    s.x.configure_window(w, &ConfigureWindowAux::new().x(350).y(460)).unwrap(); s.x.sync().unwrap();
    s.until("he rides along", 2, |s| s.seen().is_some_and(|r| r.3 == 460 && (r.0 - x - 50).abs() < 30));
    s.x.destroy_window(w).unwrap(); s.wins.pop(); s.tell();
    s.until("he drops to the panel", 4, |s| s.seen().is_some_and(|r| r.3 == PANEL as i32));

    // Studio says a device is there, and he goes to its window.
    s.window(700, 400, 480, 300, "app.novalabs.rpcstudio\0App.novalabs.rpcstudio\0");
    let mut u = UnixStream::connect(s.dir.join("phylax-dot.sock")).unwrap();
    writeln!(u, "DOT/1 connected kind=d2 signal=90").unwrap();
    s.until("he charges up", 6, |s| s.says().contains(" charge"));
    s.until("he is on Studio's window", 40, |s| s.seen().is_some_and(|r| r.3 == 400) && ["listen", "sit"].contains(&s.state().as_str()));
    s.picture("3-studio.ppm");
    drop(u);

    // Full screen: away at once. And back.
    let f = s.window(0, 0, 1280, 800, "film\0Film\0");
    s.x.change_property32(PropMode::REPLACE, f, s.atom("_NET_WM_STATE"), AtomEnum::ATOM, &[s.atom("_NET_WM_STATE_FULLSCREEN")]).unwrap(); s.tell();
    s.until("he is away in full screen", 2, |s| s.him().is_none());
    s.x.destroy_window(f).unwrap(); s.wins.pop(); s.tell();
    s.until("he is back", 4, |s| s.him().is_some());

    // Stopped politely he leaves nothing behind.
    let p = s.dot.as_ref().unwrap().id();
    unsafe { libc::kill(p as i32, libc::SIGTERM); }
    let end = s.dot.as_mut().unwrap().wait().unwrap();
    assert!(end.success(), "{end:?}");
    assert!(!s.dir.join("phylax-dot.sock").exists(), "the socket is gone");
}

/// How little he costs. Takes up to three minutes, so it is asked for: cargo test --release --test x11 -- --ignored
#[test]
#[ignore]
fn asleep_he_costs_next_to_nothing() {
    let Some(mut s) = Stage::new(2) else { return };
    s.tell(); s.point(600, 700); s.run(None);
    s.until("he sleeps", 170, |s| s.says().contains(" sleep without a timer"));
    std::thread::sleep(Duration::from_secs(2));
    let a = s.cost(); std::thread::sleep(Duration::from_secs(20)); let b = s.cost();
    println!("asleep on X11: {:.3} % of a core", (b - a) / 20.0 * 100.0);
    assert!((b - a) / 20.0 < 0.005);
    let m = std::fs::read_to_string(format!("/proc/{}/status", s.dot.as_ref().unwrap().id())).unwrap();
    println!("memory: {}", m.lines().find(|l| l.starts_with("VmRSS")).unwrap());
    let a = s.cost(); let t = Instant::now();
    while t.elapsed() < Duration::from_secs(12) { let k = (t.elapsed().as_secs() / 4 % 2) as i16; s.point(100 + 1050 * k, 700); std::thread::sleep(Duration::from_millis(100)); }
    println!("running back and forth: {:.2} % of a core", (s.cost() - a) / 12.0 * 100.0);
}
