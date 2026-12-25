#![cfg_attr(windows, windows_subsystem = "windows")]
//! Dot on the desktop. The brain is engine/dot.js, the eyes and hands are the desk crate, this ties them together.
mod brain;
mod setup;
use std::time::Instant;

const HELP: &str = "\
phylax-dot start            let him out
phylax-dot stop             send him away
phylax-dot status           is he here
phylax-dot size 1|1.5|2|3   how large (always whole pixels of the screen)
phylax-dot name NAME        what he is called
phylax-dot autostart on|off start with the computer (off unless you ask)
phylax-dot install          copy the program into your own folder
phylax-dot uninstall        take everything away again
phylax-dot look             what this system lets him see; starts nothing
phylax-dot run              like start, but stay in this terminal (--say: tell what he does)";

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
            if desk::running().is_some() { println!("{} is here already.", s.name); return Ok(()); }
            desk::start_detached(&std::env::current_exe().map_err(text)?).map_err(text)?;
            for _ in 0..50 { std::thread::sleep(std::time::Duration::from_millis(100)); if desk::running().is_some() { println!("{} is here.", s.name); return Ok(()); } }
            Err("he did not start. Try: phylax-dot run".into())
        }
        ["stop"] => { stop(); println!("{} is away.", s.name); Ok(()) }
        ["status"] => { println!("{} is {}.", s.name, if desk::running().is_some() { "here" } else { "away" }); Ok(()) }
        ["size", v] => { s.size = setup::size(v).ok_or("sizes are 1, 1.5, 2 and 3")?; s.write().map_err(text)?; desk::signal(false); Ok(()) }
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
            if desk::running().is_some() { return Err(format!("{} is out and holds the only pair of eyes. Stop him first: phylax-dot stop", s.name)); }
            let mut d = desk::open().map_err(text)?;
            d.wait(Some(std::time::Duration::from_millis(300)), true);
            println!("{}", d.about());
            let p = d.pointer();
            let v = d.seen();
            println!("pointer: {}", p.map_or("not known".into(), |(x, y)| format!("{x}, {y}")));
            println!("battery saver or less motion: {}", if v.calm { "yes, so he sleeps" } else { "no" });
            for q in &v.screens { println!("screen: {:?}\n  free of panels: {:?}", q.full, q.work); }
            println!("windows he could use: {}", v.windows.len());
            let w = desk::arrange(v, 2, None);
            println!("edges: {}{}", w.ledges.iter().filter(|l| !l.refuge).count(), if w.hidden { ", but something is in full screen: he keeps away" } else { "" });
            Ok(())
        }
        ["--version" | "version"] => { println!("phylax-dot {}", env!("CARGO_PKG_VERSION")); Ok(()) }
        _ => { println!("{HELP}"); Ok(()) }
    }
}

fn stop() {
    if desk::signal(true) { for _ in 0..50 { if desk::running().is_none() { break; } std::thread::sleep(std::time::Duration::from_millis(60)); } }
}

fn run(say: bool) -> Result<(), String> {
    let _lock = desk::Lock::take().ok_or("he is here already")?;
    let mut d = desk::open().map_err(|e| e.to_string())?;
    let (out, heard) = std::sync::mpsc::channel();
    if let Err(e) = desk::link::listen(out, d.waker()) { if say { println!("no link to RPC Studio: {e}"); } }
    if say { println!("{}", d.about()); }
    let (t0, mut devices, mut lit) = (Instant::now(), desk::Devices::default(), (false, None));
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |t| t.subsec_nanos() ^ t.as_secs() as u32);
    'again: loop {
        let mut s = setup::Settings::read();
        let ratio = d.ratio();
        let k = ((s.size * ratio).round() as i32).max(1);
        let mut b = brain::Brain::new(k, seed, d.blind())?;
        let now = || t0.elapsed().as_micros() as f64 / 1000.0;
        if devices.any() { b.device(true, devices.signal, now())?; }
        let (mut world, mut news, mut state, mut timed) = (String::new(), desk::News { moved: true, ..Default::default() }, String::new(), true);
        loop {
            let given = devices.window.map(|r| { let q = |v: i32| (v as f64 * ratio) as i32; desk::Rect::new(q(r.x), q(r.y), q(r.w), q(r.h)) });
            if news.changed || news.linked || world.is_empty() {
                let w = desk::arrange(d.seen(), k, given).json();
                if w != world { b.see(&w)?; world = w; }
            }
            let t = now();
            if news.moved { if let Some((x, y)) = d.pointer() { b.point(x, y, t)?; } }
            if news.clicked { b.pet(t)?; }
            let v = b.step(t)?;
            if say && v.state != state { state = v.state.clone(); println!("{:8.1} {} at {}, {}", t / 1000.0, state, v.x, v.y); }
            if say && timed && v.next.is_none() { println!("{:8.1} {state} without a timer", t / 1000.0); }
            timed = v.next.is_some();
            if v.visible {
                let p = b.picture(&v.frame, v.light)?;
                d.show(Some(&desk::Picture { x: v.x, y: v.y, w: p.w, h: p.h, px: &p.px, pet: v.pet }));
            } else { d.show(None); }
            // The time his thinking took is part of the wait, so his steps stay even.
            let used = std::time::Duration::from_micros(((now() - t) * 1000.0) as u64);
            news = d.wait(v.next.map(|n| n.saturating_sub(used)), v.awake);
            if news.quit { d.show(None); return Ok(()); }
            if let Some(n) = news.size { s.size = n as f64; let _ = s.write(); continue 'again; }
            if news.reload || (d.ratio() - ratio).abs() > 0.01 { continue 'again; }
            if news.linked {
                while let Ok((from, m)) = heard.try_recv() { devices.take(from, m); }
                let l = (devices.any(), devices.signal);
                if l != lit { lit = l; b.device(l.0, l.1, now())?; }
            }
        }
    }
}
