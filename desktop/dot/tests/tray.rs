//! The cat beside the clock, asked by somebody who is not from here: gdbus, from GLib, reads every answer by its signature
//! and refuses a wrong one. A stand-in takes the place of the desktop's list of such icons. Also the words of the command
//! line that reach a running Dot.
#![cfg(target_os = "linux")]
use desk::dbus::{Bus, Get};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Kids(Vec<Child>, std::path::PathBuf);
impl Drop for Kids { fn drop(&mut self) { for c in self.0.iter_mut().rev() { let _ = c.kill(); let _ = c.wait(); } let _ = std::fs::remove_dir_all(&self.1); } }

#[test]
fn menu_and_words() {
    if Command::new("gdbus").arg("help").output().is_err() { eprintln!("SKIPPED: gdbus is not installed"); return; }
    let dir = std::env::temp_dir().join(format!("dot-tray-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("home")).unwrap();
    let mut kids = Kids(vec![], dir.clone());
    let display = format!(":{}", 7200 + std::process::id() % 1000);
    let (Ok(x), Ok(mut d)) = (Command::new("Xvfb").args([&display, "-screen", "0", "1280x800x24", "-nolisten", "tcp"]).stderr(Stdio::null()).spawn(),
        Command::new("dbus-daemon").args(["--session", "--nofork", "--print-address"]).stdout(Stdio::piped()).spawn()) else { eprintln!("SKIPPED: Xvfb or dbus-daemon is not installed"); return };
    let mut address = String::new();
    BufReader::new(d.stdout.take().unwrap()).read_line(&mut address).unwrap();
    kids.0.push(x); kids.0.push(d);
    let address = address.trim().to_string();
    let mut list = Bus::open(&address).unwrap();
    assert!(list.own("org.kde.StatusNotifierWatcher"));
    std::thread::sleep(Duration::from_secs(1));
    let him = || { let mut c = Command::new(env!("CARGO_BIN_EXE_phylax-dot")); c.env_clear().env("DISPLAY", &display).env("HOME", dir.join("home")).env("XDG_RUNTIME_DIR", &dir).env("DBUS_SESSION_BUS_ADDRESS", &address); c };
    let says = dir.join("says");
    kids.0.push(him().args(["run", "--say"]).stdout(std::fs::File::create(&says).unwrap()).spawn().unwrap());
    let pid = kids.0.last().unwrap().id();
    let asked = |list: &mut Bus| { let t = Instant::now(); loop {
        if let Some(m) = list.poll().unwrap().into_iter().find(|m| m.member == "RegisterStatusNotifierItem") { let n = Get::new(&m.body).str(); list.reply(&m).unwrap(); break n.unwrap(); }
        assert!(t.elapsed() < Duration::from_secs(5), "he did not ask for a place"); std::thread::sleep(Duration::from_millis(20));
    } };
    let name = asked(&mut list);
    assert_eq!(name, format!("org.kde.StatusNotifierItem-{pid}-1"));
    let g = |path: &str, method: &str, args: &[&str]| -> String {
        let o = Command::new("gdbus").args(["call", "--session", "-d", &name, "-o", path, "-m", method, "--"]).args(args).env("DBUS_SESSION_BUS_ADDRESS", &address).output().unwrap();
        assert!(o.status.success(), "{method}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap()
    };
    let item = g("/StatusNotifierItem", "org.freedesktop.DBus.Properties.GetAll", &["org.kde.StatusNotifierItem"]);
    assert!(item.contains("'Menu': <objectpath '/Menu'>") && item.contains("'Title': <'Dot'>") && item.contains("[(22, 22, [byte"), "{}", &item[..300]);
    let menu = || g("/Menu", "com.canonical.dbusmenu.GetLayout", &["0", "-1", "[]"]);
    let id = |text: &str| -> String { let m = menu(); let at = m.find(&format!("{{'label': <'{text}'>")).unwrap_or_else(|| panic!("no {text} in {m}")); m[..at].rsplit('(').next().unwrap().trim_end_matches([',', ' ']).to_string() };
    let choose = |text: &str| { g("/Menu", "com.canonical.dbusmenu.Event", &[&id(text), "clicked", "<0>", "0"]); std::thread::sleep(Duration::from_millis(300)); };
    let checked = |text: &str| { let m = menu(); m.split(&format!("'{text}'>")).nth(1).unwrap().split('}').next().unwrap().contains("'toggle-state': <1>") };
    let say = |a: &[&str]| { let o = him().args(a).output().unwrap(); String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr) };
    let log = || std::fs::read_to_string(&says).unwrap();
    let kept = || std::fs::read_to_string(dir.join("home/.config/phylax-dot/settings")).unwrap_or_default();

    std::thread::sleep(Duration::from_secs(2));
    choose("Stay here"); assert!(checked("Stay here"));
    say(&["stay"]); std::thread::sleep(Duration::from_millis(200)); assert!(checked("Stay here"), "said twice it still holds");
    choose("Stay here"); assert!(!checked("Stay here"));
    say(&["stay"]); std::thread::sleep(Duration::from_millis(200)); choose("Come along"); assert!(!checked("Stay here"));
    assert!(checked("Small")); choose("Large"); assert!(checked("Large") && kept().contains("size = 3"));
    assert!(say(&["size", "auto"]).is_empty()); std::thread::sleep(Duration::from_millis(400)); assert!(checked("Small") && !kept().contains("size"));
    let m = menu(); let sizes = &m[m.find("'Small'").unwrap()..m.find("'Large'").unwrap() + 90];
    assert_eq!((sizes.matches("'radio'").count(), sizes.matches("'toggle-state': <1>").count()), (3, 1), "round marks, one of them set: {sizes}");
    choose("Now and then"); assert!(checked("Now and then") && !checked("A lot") && kept().contains("follow = seldom"));
    choose("A lot"); assert!(checked("A lot") && !kept().contains("follow"));
    let auto = dir.join("home/.config/autostart/app.phylaxlabs.Dot.desktop");
    choose("Start with the computer"); assert!(checked("Start with the computer") && std::fs::read_to_string(&auto).unwrap().contains("phylax-dot"), "not installed: this very file");
    choose("Start with the computer"); assert!(!checked("Start with the computer") && !auto.exists());

    std::thread::sleep(Duration::from_secs(2));
    choose("In an hour");
    std::thread::sleep(Duration::from_secs(2));
    assert!(log().trim_end().ends_with("without a timer") && log().contains(" away at"), "{}", log());
    assert_eq!(say(&["status"]), "Dot comes back in 60 minutes.\n");
    assert!(kept().contains("away = "), "also after the computer was off");
    choose("Come back now"); assert_eq!(say(&["status"]), "Dot is here.\n");
    say(&["later", "tomorrow"]); std::thread::sleep(Duration::from_millis(300));
    let m: u32 = say(&["status"]).split(' ').nth(4).unwrap().parse().unwrap(); assert!((1..=1440).contains(&m));
    assert_eq!(say(&["start"]), "Dot comes back.\n"); assert_eq!(say(&["status"]), "Dot is here.\n");
    // The hour is over: he comes by himself.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    std::fs::write(dir.join("home/.config/phylax-dot/settings"), format!("away = {}\n", now + 3)).unwrap();
    unsafe { libc::kill(pid as i32, libc::SIGHUP); }
    std::thread::sleep(Duration::from_millis(700)); assert!(say(&["status"]).contains("comes back in 1"));
    std::thread::sleep(Duration::from_secs(4)); assert_eq!(say(&["status"]), "Dot is here.\n"); assert!(!kept().contains("away"));
    say(&["later", "60"]); std::thread::sleep(Duration::from_millis(400));
    let v = env!("CARGO_PKG_VERSION");
    assert_eq!(say(&["settings"]), format!("version = {v}\nstate = later\nminutes = 60\nname = Dot\nfollow = often\nsize = auto\nautostart = off\n"));
    say(&["come"]); std::thread::sleep(Duration::from_millis(300)); assert!(say(&["settings"]).contains("state = here\n"));
    assert!(say(&["look"]).contains("whether he can sit on them") && !dir.join("phylax-dot.look").exists(), "he says what he sees while he runs");

    // The list starts again: he asks for his place again.
    drop(list); std::thread::sleep(Duration::from_millis(200));
    let mut list = Bus::open(&address).unwrap(); assert!(list.own("org.kde.StatusNotifierWatcher"));
    assert_eq!(asked(&mut list), name);
    // Nonsense does no harm.
    for w in ["", "size 99", "later 5", "rm -rf /", "../../x", &"x".repeat(5000)] { std::fs::write(dir.join("phylax-dot.order"), w).unwrap(); unsafe { libc::kill(pid as i32, libc::SIGHUP); } std::thread::sleep(Duration::from_millis(150)); }
    assert!(!Command::new("gdbus").args(["call", "--session", "-d", &name, "-o", "/Menu", "-m", "com.canonical.dbusmenu.GetLayout", "777", "1", "[]"]).env("DBUS_SESSION_BUS_ADDRESS", &address).output().unwrap().status.success());
    choose("Send Dot away");
    let mut c = kids.0.pop().unwrap(); assert!(c.wait().unwrap().success());
}
