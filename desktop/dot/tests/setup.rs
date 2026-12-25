//! Install, start, size, stop and uninstall in a made-up home: afterwards nothing may be left.
#![cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

fn files(d: &Path, out: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).unwrap().flatten() { if e.path().is_dir() { files(&e.path(), out) } else { out.push(e.path()) } } }

/// Ends what the test started, also when it fails half way.
struct End(std::process::Child, PathBuf, PathBuf);
impl Drop for End {
    fn drop(&mut self) {
        let _ = Command::new(env!("CARGO_BIN_EXE_phylax-dot")).arg("stop").env("XDG_RUNTIME_DIR", &self.2).env("HOME", &self.1).stdout(Stdio::null()).status();
        let _ = self.0.kill(); let _ = self.0.wait(); let _ = std::fs::remove_dir_all(&self.1);
    }
}

#[test]
fn comes_and_goes_without_a_trace() {
    let dir = std::env::temp_dir().join(format!("dot-setup-{}", std::process::id()));
    let (home, run) = (dir.join("home with space"), dir.join("run"));
    std::fs::create_dir_all(&home).unwrap(); std::fs::create_dir_all(&run).unwrap();
    let display = format!(":{}", 6100 + std::process::id() % 1000);
    let Ok(x) = Command::new("Xvfb").args([&display, "-screen", "0", "800x600x24", "-nolisten", "tcp"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { eprintln!("SKIPPED: Xvfb is not installed"); return };
    let _end = End(x, dir.clone(), run.clone());
    std::thread::sleep(Duration::from_secs(1));
    let say = |p: &Path, a: &[&str]| { let o = Command::new(p).args(a).env_clear().env("HOME", &home).env("XDG_RUNTIME_DIR", &run).env("DISPLAY", &display).output().unwrap(); (o.status.success(), String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr)) };
    let me = Path::new(env!("CARGO_BIN_EXE_phylax-dot"));
    let (ok, t) = say(me, &["install"]); assert!(ok, "{t}");
    let p = home.join(".local/bin/phylax-dot");
    assert!(p.exists() && !home.join(".config/autostart").exists(), "no autostart unless asked for");
    assert!(say(&p, &["status"]).1.contains("away"));
    let (ok, t) = say(&p, &["start"]); assert!(ok && t.contains("is here"), "{t}");
    assert!(say(&p, &["start"]).1.contains("already"));
    assert!(say(&p, &["name", "Mia"]).0 && say(&p, &["status"]).1 == "Mia is here.\n");
    assert!(say(&p, &["size", "3"]).0 && !say(&p, &["size", "7"]).0);
    std::thread::sleep(Duration::from_millis(500));
    assert!(say(&p, &["status"]).1.contains("here"), "still here after a new size");
    for _ in 0..8 {                                    // a word in the moment he starts must not end him
        assert!(say(&p, &["stop"]).0);
        let mut him = Command::new(&p).arg("run").env_clear().env("HOME", &home).env("XDG_RUNTIME_DIR", &run).env("DISPLAY", &display).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        while !say(&p, &["stay"]).0 { assert!(him.try_wait().unwrap().is_none(), "ended while starting"); }
        std::thread::sleep(Duration::from_millis(150));
        assert!(him.try_wait().unwrap().is_none(), "ended by a word while starting");
        std::thread::spawn(move || him.wait());
    }
    let (ok, t) = say(me, &["install"]); assert!(ok, "over a running one: {t}");
    assert!(say(&p, &["autostart", "on"]).0 && home.join(".config/autostart/app.phylaxlabs.Dot.desktop").exists());
    assert!(say(&p, &["look"]).1.contains("X11"), "the running one answers");
    assert!(say(&p, &["stop"]).0 && say(&p, &["look"]).1.contains("X11"));
    assert!(say(&p, &["start"]).0);
    let (ok, t) = say(&p, &["uninstall"]); assert!(ok, "{t}");
    let mut left = vec![]; files(&dir, &mut left);
    assert!(left.is_empty(), "left behind: {left:?}");
}
