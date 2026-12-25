//! KDE on Wayland without KDE: the real program and the real script for KWin (desk/src/linux/kwin.js), a real D-Bus and a real
//! X server without a screen, and between them a stand-in for KWin that runs the script and has windows made up here.
//! It shows that the two fit together. It cannot show that KWin itself does what its source says.
#![cfg(target_os = "linux")]
use desk::dbus::{Bus, Get};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::{composite::{self, ConnectionExt as _}, xproto::*};

const WORLD: &str = r#"
var KWin = { MaximizeArea: 2 }, timers = [], calls = [], waiting = {};
function QTimer() { var me = this; this.interval = 0; this.on = false; this.timeout = { connect: function (f) { me.f = f; } }; this.start = function () { me.on = true; }; this.stop = function () { me.on = false; }; timers.push(this); }
function callDBus() { var a = Array.prototype.slice.call(arguments); calls.push(a); }
var desktop = { name: "one" }, screen = { geometry: { x: 0, y: 0, width: 1280, height: 800 } };
function win(id, x, y, w, h, more) { var q = { internalId: "{" + id + "-aaaa}", managed: true, normalWindow: true, frameGeometry: { x: x, y: y, width: w, height: h }, onAllDesktops: false, desktops: [desktop], activities: [], desktopFileName: "x", resourceClass: "x", resourceName: "x" }; for (var k in more) q[k] = more[k]; return q; }
var workspace = { virtualScreenSize: { width: 1280, height: 800 }, currentDesktop: desktop, currentActivity: "a", screens: [screen], cursorPos: { x: 1100, y: 700 }, stackingOrder: [],
  clientArea: function (o, s, d) { if (o !== 2 || s !== screen || d !== desktop) throw new Error("wrong area"); return { x: 0, y: 0, width: 1280, height: 756 }; } };
function ring(ms) { timers.forEach(function (t) { t.left = (t.left || 0) - ms; if (t.on && t.left <= 0) { t.left = t.interval; t.f(); } }); }
function next() { var c = calls.shift(); if (!c) return ""; waiting.f = c.pop(); return c.join("\u0001"); }
function answered() { if (waiting.f) waiting.f("ok"); }
"#;

struct Kwin { bus: Bus, orders: Arc<Mutex<Vec<String>>>, log: Arc<Mutex<Vec<String>>> }
/// The stand-in: answers /Scripting, runs what it is given.
fn kwin(mut k: Kwin) {
    let rt = rquickjs::Runtime::new().unwrap();
    let mut ctx: Option<rquickjs::Context> = None;
    let mut file = String::new();
    let run = |c: &Option<rquickjs::Context>, s: &str| -> String {
        let Some(c) = c else { return String::new() };
        c.with(|c| match c.eval::<rquickjs::Value, _>(s) { Ok(v) => v.as_string().map(|s| s.to_string().unwrap()).unwrap_or_default(), Err(_) => panic!("{s}: {:?}", c.catch()) })
    };
    let mut last = Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(10));
        for m in k.bus.poll().unwrap() {
            if m.kind == 2 { run(&ctx, "answered()"); continue; }
            if m.kind != 1 { continue; }
            k.log.lock().unwrap().push(m.member.clone());
            match m.member.as_str() {
                "loadScript" => { let mut g = Get::new(&m.body); file = g.str().unwrap(); assert_eq!(g.str().as_deref(), Some("phylax-dot")); k.bus.reply_number(&m, 3).unwrap(); }
                "run" => {
                    assert_eq!(m.path, "/Scripting/Script3");
                    ctx = Some(rquickjs::Context::full(&rt).unwrap());
                    run(&ctx, WORLD); run(&ctx, &std::fs::read_to_string(&file).unwrap());
                    k.bus.reply(&m).unwrap();
                }
                "unloadScript" => { ctx = None; k.bus.reply(&m).unwrap(); }
                o => panic!("asked for {o}"),
            }
        }
        for o in k.orders.lock().unwrap().drain(..) { run(&ctx, &o); }
        run(&ctx, &format!("ring({})", last.elapsed().as_millis())); last = Instant::now();
        loop {
            let c = run(&ctx, "next()");
            if c.is_empty() { break; }
            let c: Vec<&str> = c.split('\u{1}').collect();
            k.log.lock().unwrap().push(format!("sent {}", c[4].lines().count()));
            k.bus.send(c[0], c[1], c[2], c[3], &c[4..]).unwrap();
        }
    }
}

struct Kids(Vec<Child>, std::path::PathBuf);
impl Drop for Kids { fn drop(&mut self) { for c in self.0.iter_mut().rev() { let _ = c.kill(); let _ = c.wait(); } let _ = std::fs::remove_dir_all(&self.1); } }

#[test]
fn on_a_stand_in_for_kde() {
    let dir = std::env::temp_dir().join(format!("dot-kwin-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("home")).unwrap();
    let mut kids = Kids(vec![], dir.clone());
    let display = format!(":{}", 5000 + std::process::id() % 1000);
    let (Ok(x), Ok(mut d)) = (Command::new("Xvfb").args([&display, "-screen", "0", "1920x1200x24", "-nolisten", "tcp"]).stderr(Stdio::null()).spawn(),
        Command::new("dbus-daemon").args(["--session", "--nofork", "--print-address"]).stdout(Stdio::piped()).spawn()) else { eprintln!("SKIPPED: Xvfb or dbus-daemon is not installed"); return };
    let mut address = String::new();
    BufReader::new(d.stdout.take().unwrap()).read_line(&mut address).unwrap();
    kids.0.push(x); kids.0.push(d);
    let address = address.trim().to_string();
    let mut bus = Bus::open(&address).unwrap();
    assert!(bus.own("org.kde.KWin"));
    let (orders, log) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(vec![])));
    let k = Kwin { bus, orders: orders.clone(), log: log.clone() };
    std::thread::spawn(move || kwin(k));
    let order = |s: &str| orders.lock().unwrap().push(s.to_string());

    let x = (0..100).find_map(|_| { std::thread::sleep(Duration::from_millis(50)); x11rb::connect(Some(&display)).ok() }).expect("Xvfb").0;
    let root = x.setup().roots[0].root;
    let says = dir.join("says");
    kids.0.push(Command::new(env!("CARGO_BIN_EXE_phylax-dot")).args(["run", "--say"]).env_clear().env("DISPLAY", &display).env("HOME", dir.join("home")).env("XDG_RUNTIME_DIR", &dir)
        .env("DBUS_SESSION_BUS_ADDRESS", &address).env("WAYLAND_DISPLAY", "wayland-0").stdout(std::fs::File::create(&says).unwrap()).spawn().unwrap());
    // His pixels in the clear window, on the screen of X: that is 1.5 times KWin's.
    let seen = || -> Option<(i32, i32, i32, i32)> {
        let w = x.query_tree(root).ok()?.reply().ok()?.children.into_iter().rev().find(|w| x.get_property(false, *w, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64).unwrap().reply().is_ok_and(|c| c.value.starts_with(b"phylax-dot")))?;
        if x.get_window_attributes(w).ok()?.reply().ok()?.map_state != MapState::VIEWABLE { return None; }
        let g = x.get_geometry(w).ok()?.reply().ok()?;
        let p = x.generate_id().ok()?;
        let _ = x.composite_redirect_window(w, composite::Redirect::AUTOMATIC).ok()?.check();
        x.composite_name_window_pixmap(w, p).ok()?.check().ok()?;
        let i = x.get_image(ImageFormat::Z_PIXMAP, p, 0, 0, g.width, g.height, !0).ok()?.reply().ok()?;
        x.free_pixmap(p).ok()?;
        assert_eq!(i.depth, 32, "a window with clear pixels");
        let (mut a, mut b, mut c, mut d) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for (n, q) in i.data.chunks(4).enumerate() { if q[3] != 0 { let (px, py) = ((n % g.width as usize) as i32 + g.x as i32, (n / g.width as usize) as i32 + g.y as i32); a = a.min(px); b = b.min(py); c = c.max(px + 1); d = d.max(py + 1); } }
        (c > a).then_some((a, b, c, d))
    };
    let until = |what: &str, secs: u64, f: &dyn Fn() -> bool| {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(secs) { if f() { return; } std::thread::sleep(Duration::from_millis(50)); }
        panic!("not in {secs} s: {what}. {:?}\n{}\n{:?}", seen(), std::fs::read_to_string(&says).unwrap(), log.lock().unwrap().iter().rev().take(9).collect::<Vec<_>>());
    };
    let text = || std::fs::read_to_string(&says).unwrap();
    until("he found KWin and its scale", 6, &|| text().contains("KDE on Wayland") && text().contains("scale 1.50"));
    until("he sits on the panel by the pointer", 45, &|| seen().is_some_and(|r| r.3 == 1134 && r.0 > 1400 && r.2 < 1800));
    order("workspace.stackingOrder = [win('0b', 200, 400, 500, 300, { active: true })]; workspace.cursorPos = { x: 420, y: 330 };");
    until("he is on the window", 90, &|| seen().is_some_and(|r| r.3 == 600));
    order("workspace.stackingOrder[0].frameGeometry = { x: 240, y: 440, width: 500, height: 300 };");
    until("he rides along", 2, &|| seen().is_some_and(|r| r.3 == 660));
    // He stalls for a while with the pointer moving all the time. Afterwards the two must find each other again.
    let him = kids.0.last().unwrap().id() as i32;
    unsafe { libc::kill(him, libc::SIGSTOP); }
    for n in 0..40 { order(&format!("workspace.cursorPos = {{ x: {}, y: 360 }};", 450 + n % 2 * 9)); std::thread::sleep(Duration::from_millis(50)); }
    unsafe { libc::kill(him, libc::SIGCONT); }
    std::thread::sleep(Duration::from_millis(1200));
    order("workspace.stackingOrder[0].frameGeometry = { x: 240, y: 480, width: 500, height: 260 };");
    until("he still follows after a stall", 3, &|| seen().is_some_and(|r| r.3 == 720));
    // A menu opens over him: he is behind it, and whole again when it closes. All in KWin's units, his are 1.5 times as many.
    let whole = seen().unwrap();
    order(&format!("workspace.stackingOrder.push({{ popupWindow: true, managed: true, frameGeometry: {{ x: {}, y: 300, width: 300, height: 400 }} }});", (whole.0 + whole.2) / 3));
    until("behind the menu", 3, &|| seen().is_some_and(|r| r.2 <= (whole.0 + whole.2) / 2 + 2));
    order("workspace.stackingOrder.pop();");
    until("the menu is closed", 5, &|| seen().is_some_and(|r| r.2 - r.0 > 24));
    order("workspace.stackingOrder[0].desktops = [{}];");
    until("another desktop: he drops", 5, &|| seen().is_some_and(|r| r.3 == 1134));
    order("workspace.stackingOrder = [win('0c', 0, 0, 1280, 800, { fullScreen: true, active: true })];");
    until("full screen: he is away", 2, &|| seen().is_none());
    order("workspace.stackingOrder = [win('0d', 0, 0, 1280, 756, { active: true })];");
    until("a window fills the screen: he sleeps down on the panel", 60, &|| seen().is_some_and(|r| r.3 == 1200) && text().lines().last().unwrap().contains(" sleep") | text().contains(" breath"));
    // Large, with the yarn far away from him: his window grows. Nothing but him and the ball may be in it: clear pixels all
    // around. A picture is never higher than the jump of the ball, and never has more solid pixels than the two together.
    order("workspace.stackingOrder = []; workspace.cursorPos = { x: 640, y: 300 };");
    std::fs::write(dir.join("phylax-dot.order"), "size 2\n").unwrap(); unsafe { libc::kill(him, libc::SIGHUP); }
    let solid = || -> Option<(u16, usize)> {
        let w = x.query_tree(root).ok()?.reply().ok()?.children.into_iter().rev().find(|w| x.get_property(false, *w, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64).unwrap().reply().is_ok_and(|c| c.value.starts_with(b"phylax-dot")))?;
        let g = x.get_geometry(w).ok()?.reply().ok()?;
        let p = x.generate_id().ok()?;
        x.composite_name_window_pixmap(w, p).ok()?.check().ok()?;
        let i = x.get_image(ImageFormat::Z_PIXMAP, p, 0, 0, g.width, g.height, !0).ok()?.reply().ok()?;
        x.free_pixmap(p).ok()?;
        Some((g.width, i.data.chunks(4).filter(|q| q[3] != 0).count()))
    };
    std::thread::sleep(Duration::from_secs(4));
    let (mut widest, mut most) = (0, 0);
    for _ in 0..4 {
        std::fs::write(dir.join("phylax-dot.order"), "yarn\n").unwrap(); unsafe { libc::kill(him, libc::SIGHUP); }
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(14) { if let Some((w, n)) = solid() { widest = widest.max(w); most = most.max(n); } std::thread::sleep(Duration::from_millis(30)); }
        if widest > 900 { break; }
    }
    println!("widest {widest}, most solid pixels {most}");
    assert!(widest > 900, "the window never grew: {widest}");
    assert!(most < 1500 * 9 * 2, "something else is drawn: {most} pixels");
    // Nothing moves: nothing is sent.
    until("he rests again", 60, &|| text().trim_end().ends_with("without a timer") || text().lines().last().unwrap().contains(" sit"));
    order("workspace.stackingOrder = [win('0e', 0, 0, 1280, 756, { active: true })];");
    std::thread::sleep(Duration::from_secs(3));
    let n = log.lock().unwrap().len(); std::thread::sleep(Duration::from_secs(3));
    assert_eq!(log.lock().unwrap().len(), n, "silence on the bus");
    let mut dot = kids.0.pop().unwrap();
    unsafe { libc::kill(dot.id() as i32, libc::SIGTERM); }
    assert!(dot.wait().unwrap().success());
    let all = log.lock().unwrap().join(" ");
    assert!(all.starts_with("unloadScript loadScript run") && all.ends_with("unloadScript"), "in and out again: {all}");
    assert!(!dir.join("phylax-dot-kwin.js").exists());
}
