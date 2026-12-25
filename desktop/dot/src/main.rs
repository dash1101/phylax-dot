#![cfg_attr(windows, windows_subsystem = "windows")]
//! Dot on the desktop. The brain is engine/dot.js, the eyes and hands are the desk crate, this ties them together.
mod brain;
mod setup;
use std::time::Instant;

const HELP: &str = "\
phylax-dot start            let him out, or call him back
phylax-dot stop             send him away
phylax-dot status           is he here
phylax-dot stay             stay where you are
phylax-dot come             come along again
phylax-dot yarn             throw him a ball
phylax-dot treat            give him a treat
phylax-dot later 30|60|tomorrow   come back later: in so many minutes, or tomorrow morning
phylax-dot size 1|1.5|2     how large (always whole pixels of the screen); auto: as large as the display wants
phylax-dot follow often|seldom   how much he comes along with the pointer
phylax-dot name NAME        what he is called
phylax-dot autostart on|off start with the computer (off unless you ask)
phylax-dot install          copy the program into your own folder
phylax-dot uninstall        take everything away again
phylax-dot settings         all of them, one on a line, for other programs
phylax-dot look             what this system lets him see, and which windows he can use; no titles
phylax-dot run              like start, but stay in this terminal (--say: tell what he does)
Most of it is in the menu of the small cat beside the clock, too.";

fn main() {
    #[cfg(windows)]
    desk::console();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    if let Err(e) = go(&a) { eprintln!("phylax-dot: {e}"); std::process::exit(1); }
}

fn go(a: &[&str]) -> Result<(), String> {
    let text = |e: std::io::Error| e.to_string();
    let mut s = setup::Settings::read();
    match a {
        ["run"] | ["run", "--say"] => run(a.len() > 1),
        ["start"] | [] => {
            if desk::running().is_some() {
                if s.left().is_some() { desk::order("come"); println!("{} comes back.", s.name);
                    for _ in 0..20 { std::thread::sleep(std::time::Duration::from_millis(50)); if setup::Settings::read().away.is_none() { break; } } } else { desk::order("come"); println!("{} is here already.", s.name); }          // also when he was just leaving
                return Ok(());
            }
            if s.away.take().is_some() { s.write().map_err(text)?; }
            desk::start_detached(&std::env::current_exe().map_err(text)?).map_err(text)?;
            for _ in 0..50 { std::thread::sleep(std::time::Duration::from_millis(100)); if desk::running().is_some() { println!("{} is here.", s.name); return Ok(()); } }
            Err("he did not start. Try: phylax-dot run".into())
        }
        ["stop"] => { leave(); println!("{} is away.", s.name); Ok(()) }
        ["status"] => {
            match (desk::running(), s.left()) {
                (Some(_), Some(t)) => println!("{} comes back in {} minutes.", s.name, t.div_ceil(60)),
                (h, _) => println!("{} is {}.", s.name, if h.is_some() { "here" } else { "away" }),
            }
            Ok(())
        }
        ["stay" | "come" | "yarn" | "treat"] | ["later", "30" | "60" | "tomorrow"] => {
            if desk::order(&a.join(" ")) { Ok(()) } else { Err(format!("{} is away. Let him out with: phylax-dot start", s.name)) }
        }
        ["size", v] => { s.size = if *v == "auto" { None } else { Some(setup::size(v).ok_or("sizes are 1, 1.5, 2 and auto")?) }; s.write().map_err(text)?; desk::signal(false); Ok(()) }
        ["follow", v @ ("often" | "seldom")] => { s.often = *v == "often"; s.write().map_err(text)?; desk::signal(false); Ok(()) }
        ["settings"] => {
            let (here, left) = (desk::running().is_some(), s.left());
            println!("version = {}\nstate = {}", env!("CARGO_PKG_VERSION"), if !here { "away" } else if left.is_some() { "later" } else { "here" });
            if let (true, Some(t)) = (here, left) { println!("minutes = {}", t.div_ceil(60)); }
            println!("name = {}\nfollow = {}\nsize = {}\nautostart = {}", s.name, if s.often { "often" } else { "seldom" }, s.size.map_or("auto".into(), |n| n.to_string()), if setup::autostarts() { "on" } else { "off" });
            Ok(())
        }
        ["name", v @ ..] if !v.is_empty() => { s.name = setup::name(&v.join(" ")).ok_or("he needs a name")?; s.write().map_err(text)?; desk::signal(false); Ok(()) }
        ["autostart", v @ ("on" | "off")] => { setup::autostart(*v == "on").map_err(text)?; println!("Start with the computer: {v}"); Ok(()) }
        ["install"] => {
            let was = desk::running().is_some();
            stop();
            let p = setup::install().map_err(text)?;
            if was { desk::start_detached(&p).map_err(text)?; }
            println!("Done. Let him out with: {} start\nTake it all away with: {} uninstall", p.display(), p.display());
            Ok(())
        }
        ["uninstall"] => { stop(); setup::uninstall().map_err(text) }
        ["look"] => {
            if desk::running().is_some() { print!("{}", ask_him().ok_or("he does not answer. Stop him first: phylax-dot stop")?); return Ok(()); }
            let mut d = desk::open().map_err(text)?;
            d.wait(Some(std::time::Duration::from_millis(300)), true);
            let k = pixels(&s, &*d);
            print!("{}", look(&mut *d, k));
            Ok(())
        }
        ["--version" | "version"] => { println!("phylax-dot {}", env!("CARGO_PKG_VERSION")); Ok(()) }
        _ => { println!("{HELP}"); Ok(()) }
    }
}

/// Sends him away in his own time: he runs off the screen, that takes some seconds. If he does not, he is stopped.
fn leave() {
    if desk::order("stop") { let t = Instant::now(); while t.elapsed().as_millis() < GOING as u128 + 2000 { if desk::running().is_none() { return; } std::thread::sleep(std::time::Duration::from_millis(60)); } }
    stop();
}
fn stop() {
    if desk::signal(true) { for _ in 0..50 { if desk::running().is_none() { break; } std::thread::sleep(std::time::Duration::from_millis(60)); } }
}

/// So many pixels of the screen for one of his.
fn pixels(s: &setup::Settings, d: &dyn desk::Desk) -> i32 { drawn(s.size.unwrap_or(1.0), d.zoom()) }
fn drawn(size: f64, zoom: f64) -> i32 { ((size * zoom).round() as i32).max(1) }

fn look(d: &mut dyn desk::Desk, k: i32) -> String {
    use std::fmt::Write;
    let mut o = String::new();
    let _ = writeln!(o, "{}", d.about());
    let _ = writeln!(o, "one of his pixels: {k} of the screen; this display enlarges {:.2} times", d.zoom());
    let p = d.pointer();
    let v = d.seen();
    let _ = writeln!(o, "pointer: {}", p.map_or("not known".into(), |(x, y)| format!("{x}, {y}")));
    let _ = writeln!(o, "battery saver or less motion: {}", if v.calm { "yes, so he sleeps" } else { "no" });
    for q in &v.screens { let _ = writeln!(o, "screen: {} x {} at {}, {}; free of panels: {} x {} at {}, {}", q.full.w, q.full.h, q.full.x, q.full.y, q.work.w, q.work.h, q.work.x, q.work.y); }
    let _ = writeln!(o, "windows, from the front to the back, and whether he can sit on them:");
    for l in desk::judge(v, k) { let _ = writeln!(o, "  {l}"); }
    if v.windows.is_empty() { let _ = writeln!(o, "  none that he can see"); }
    if desk::arrange(v, k, None).hidden { let _ = writeln!(o, "something is in full screen: he keeps away"); }
    o
}
/// The running Dot holds the only pair of eyes, so he writes down what he sees.
fn ask_him() -> Option<String> {
    let f = answer_file()?;
    let _ = std::fs::remove_file(&f);
    if !desk::order("look") { return None; }
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        if let Ok(t) = std::fs::read_to_string(&f) { if t.ends_with("end\n") { let _ = std::fs::remove_file(&f); return Some(t[..t.len() - 4].into()); } }
    }
    None
}
fn answer_file() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    return Some(std::env::temp_dir().join("phylax-dot.look"));
    #[cfg(not(windows))]
    Some(desk::link::place()?.with_extension("look"))
}

fn menu(s: &setup::Settings, kept: bool, zoom: f64) -> Vec<desk::Item> {
    let one = |word: &str, text: &str, on: Option<bool>| desk::Item { word: word.into(), text: text.into(), on, ..Default::default() };
    let pick = |word: &str, text: &str, on: bool| desk::Item { one_of: true, ..one(word, text, Some(on)) };
    let more = |text: &str, sub: Vec<desk::Item>| desk::Item { text: text.into(), sub, ..Default::default() };
    let line = desk::Item::default;
    let mut m = vec![];
    if s.left().is_some() { m.push(one("come", "Come back now", None)); }
    else { m.extend([one(if kept { "roam" } else { "stay" }, "Stay here", Some(kept)), one("come", "Come along", None), line(), one("yarn", "Throw yarn", None), one("treat", "Give a treat", None), line()]); }
    m.push(more("Come back later", vec![one("later 30", "In 30 minutes", None), one("later 60", "In an hour", None), one("later tomorrow", "Tomorrow", None)]));
    m.push(line());
    // Whole pixels of the screen for each of his. Between small and large there is something only where the display enlarges.
    let [small, middle, large] = [1.0, 1.5, 2.0].map(|n| drawn(n, zoom));
    let now = drawn(s.size.unwrap_or(1.0), zoom);
    let mut sizes = vec![pick("size 1", "Small", now == small)];
    if small < middle && middle < large { sizes.push(pick("size 1.5", "Medium", now == middle)); }
    sizes.push(pick("size 2", "Large", now == large));
    m.push(more("Follows me", vec![pick("follow often", "A lot", s.often), pick("follow seldom", "Now and then", !s.often)]));
    m.push(more("Size", sizes));
    let auto = setup::autostarts();
    m.push(one(if auto { "autostart off" } else { "autostart on" }, "Start with the computer", Some(auto)));
    m.push(line());
    m.push(one("stop", &format!("Send {} away", s.name), None));
    m
}

/// The longest he may take to go, in milliseconds: with less motion he walks, and on two wide screens that is a way.
const GOING: f64 = 40_000.0;
const NOWHERE: &str = r#"{"bounds":{"x":0,"y":0,"w":0,"h":0},"hidden":true,"calm":false,"ledges":[],"quiet":[]}"#;

fn run(say: bool) -> Result<(), String> {
    let _lock = desk::Lock::take().ok_or("he is here already")?;
    let mut d = desk::open().map_err(|e| e.to_string())?;
    let (out, heard) = std::sync::mpsc::channel();
    if let Err(e) = desk::link::listen(out, d.waker()) { if say { println!("no link to RPC Studio: {e}"); } }
    if say { println!("{}", d.about()); }
    let (t0, mut devices, mut lit, mut kept) = (Instant::now(), desk::Devices::default(), (false, None), false);
    let mut first = true;
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos() ^ t.as_secs() as u32);
    'again: loop {
        let mut s = setup::Settings::read();
        let (ratio, zoom) = (d.ratio(), d.zoom());
        let k = pixels(&s, &*d);
        let mut b = brain::Brain::new(k, seed, d.blind(), s.often)?;
        let now = || t0.elapsed().as_micros() as f64 / 1000.0;
        if devices.any() { b.device(true, devices.signal, now())?; }
        if kept { b.keep(true)?; }
        d.menu(&s.name, &menu(&s, kept, zoom));
        if std::mem::take(&mut first) { b.back()?; }                // not after a new size: then he is simply there again
        let mut going: Option<f64> = None;                          // on his way out, since then
        let mut last = false;                                       // and not to come back
        let (mut world, mut news, mut state, mut timed) = (String::new(), desk::News { moved: true, ..Default::default() }, String::new(), true);
        loop {
            let t = now();
            let left = s.left();
            if left.is_none() && s.away.take().is_some() { let _ = s.write(); world.clear(); if going.is_none() { b.back()?; } d.menu(&s.name, &menu(&s, kept, zoom)); }
            if left.is_some() && going.is_none() && world != NOWHERE { b.see(NOWHERE)?; world = NOWHERE.into(); }
            let given = devices.window.map(|r| { let q = |v: i32| (v as f64 * ratio) as i32; desk::Rect::new(q(r.x), q(r.y), q(r.w), q(r.h)) });
            if (left.is_none() || going.is_some()) && (news.changed || news.linked || world.is_empty()) {
                let w = desk::arrange(d.seen(), k, given).json();
                if w != world { b.see(&w)?; world = w; }
            }
            if news.moved { if let Some((x, y)) = d.pointer() { b.point(x, y, t)?; } }
            if news.clicked { b.pet(t)?; }
            let v = b.step(t)?;
            if say && v.state != state { state = v.state.clone(); println!("{:8.1} {} at {}, {}", t / 1000.0, state, v.x, v.y); }
            if say && timed && v.next.is_none() { println!("{:8.1} {state} without a timer", t / 1000.0); }
            timed = v.next.is_some();
            if going.is_some_and(|g| !v.visible || t - g > GOING) {
                if last { d.show(None); return Ok(()); }
                going = None; news = desk::News::default();
                if s.away.is_none() { b.back()?; }                  // called back while he ran
                continue;
            }
            if v.visible {
                let (x, y, w, h, px) = b.scene(&v)?;
                d.show(Some(&desk::Picture { x, y, w, h, px: &px, pet: v.pet }));
            } else { d.show(None); }
            // The time his thinking took is part of the wait, so his steps stay even.
            let used = std::time::Duration::from_micros(((now() - t) * 1000.0) as u64);
            // While he is away he looks at the clock now and then: a computer that slept does not count its own time.
            let wait = match left.filter(|_| going.is_none()) { Some(n) => Some(std::time::Duration::from_secs(n.clamp(1, 300))), None => v.next.map(|n| n.saturating_sub(used)) };
            news = d.wait(wait, v.awake && left.is_none());
            for o in std::mem::take(&mut news.orders) {
                if say { println!("{:8.1} told: {}", now() / 1000.0, o.chars().filter(|c| !c.is_control()).take(40).collect::<String>()); }
                let mut save = true;
                match o.split(' ').collect::<Vec<_>>()[..] {
                    // Away already, or told twice: at once. Signals and the end of the session never come this way.
                    ["stop"] => { if last || world == NOWHERE { news.quit = true; } else { b.act("leave")?; going = going.or(Some(now())); last = true; } save = false; }
                    [w @ ("yarn" | "treat")] => { if going.is_none() && s.away.is_none() { b.act(w)?; } save = false; }
                    [w @ ("stay" | "roam")] => { kept = w == "stay"; b.keep(kept)?; save = false; }
                    ["come"] => {
                        kept = false; b.keep(false)?;
                        save = s.away.take().is_some();
                        last = false;
                        if going.is_some() {}                       // he turns round outside
                        else if save { world.clear(); news.moved = true; b.back()?; }
                        else if let Some((x, y)) = d.pointer() { b.come(x, y, now())?; }
                    }
                    ["later", v] => match v { "30" => s.leave(1800), "60" => s.leave(3600), "tomorrow" => s.leave(setup::to_morning(desk::seconds_of_day())), _ => save = false }
                    ["size", v] => { if let Some(n) = setup::size(v) { s.size = Some(n); let _ = s.write(); continue 'again; } save = false; }
                    ["follow", v @ ("often" | "seldom")] => { s.often = v == "often"; b.lively(s.often)?; let _ = s.write(); save = false; }
                    ["autostart", v @ ("on" | "off")] => { if let Err(e) = setup::autostart(v == "on") { eprintln!("phylax-dot: {e}"); } save = false; }
                    ["look"] => { let t = look(&mut *d, k) + "end\n"; if let Some(f) = answer_file() { let _ = std::fs::write(f, t); } save = false; }
                    _ => save = false,                          // unknown words do nothing
                }
                if save { let _ = s.write(); if s.away.is_some() && world != NOWHERE { b.act("leave")?; going = going.or(Some(now())); } }
                d.menu(&s.name, &menu(&s, kept, zoom));
            }
            if news.quit { d.show(None); return Ok(()); }
            if news.reload || (d.ratio() - ratio).abs() > 0.01 || (d.zoom() - zoom).abs() > 0.01 { continue 'again; }
            if news.linked {
                while let Ok((from, m)) = heard.try_recv() { devices.take(from, m); }
                let l = (devices.any(), devices.signal);
                if l != lit { lit = l; b.device(l.0, l.1, now())?; }
            }
        }
    }
}
