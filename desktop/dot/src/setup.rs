//! Settings, coming and going. Everything stays in the person's own folders, and every file written is written down here.
use std::fs;
use std::io::Result;
use std::path::{Path, PathBuf};

fn var(n: &str) -> Option<PathBuf> { std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from) }
#[cfg(not(windows))]
fn home() -> PathBuf { var("HOME").unwrap_or_else(|| "/nonexistent".into()) }

fn settings_file() -> PathBuf {
    #[cfg(target_os = "linux")]
    return var("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config")).join("phylax-dot/settings");
    #[cfg(target_os = "macos")]
    return home().join("Library/Application Support/Phylax Dot/settings");
    #[cfg(windows)]
    return var("APPDATA").unwrap_or_default().join("Phylax Dot").join("settings");
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings { pub name: String, pub size: f64 }
impl Default for Settings { fn default() -> Self { Settings { name: "Dot".into(), size: 2.0 } } }
impl Settings {
    pub fn read() -> Settings { Settings::from(&fs::read_to_string(settings_file()).unwrap_or_default()) }
    pub fn from(text: &str) -> Settings {
        let mut s = Settings::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())) {
            match k {
                "name" => if let Some(n) = name(v) { s.name = n; },
                "size" => if let Some(n) = size(v) { s.size = n; },
                _ => {}
            }
        }
        s
    }
    pub fn write(&self) -> Result<()> {
        let f = settings_file();
        fs::create_dir_all(f.parent().unwrap())?;
        fs::write(f, format!("name = {}\nsize = {}\n", self.name, self.size))
    }
}
pub fn name(v: &str) -> Option<String> {
    let n: String = v.trim().chars().filter(|c| !c.is_control()).take(24).collect();
    (!n.is_empty()).then_some(n)
}
pub fn size(v: &str) -> Option<f64> { v.trim().trim_start_matches('x').parse().ok().filter(|n| [1.0, 1.5, 2.0, 3.0].contains(n)) }

#[cfg_attr(windows, allow(dead_code))]
struct Places { program: PathBuf, autostart: Option<PathBuf>, files: Vec<(PathBuf, Vec<u8>)>, folders: Vec<PathBuf> }

#[cfg(target_os = "linux")]
fn places() -> Places {
    let data = var("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share"));
    let program = home().join(".local/bin/phylax-dot");
    let p = program.display();
    let entry = format!("[Desktop Entry]\nType=Application\nName=Dot\nComment=A small cat for your desktop\nExec=\"{p}\" start\nIcon=app.phylaxlabs.Dot\nCategories=Utility;Amusement;\nActions=stop;small;middle;large;\n\n\
        [Desktop Action stop]\nName=Send Dot away\nExec=\"{p}\" stop\n\n[Desktop Action small]\nName=Small\nExec=\"{p}\" size 1\n\n[Desktop Action middle]\nName=Middle\nExec=\"{p}\" size 2\n\n[Desktop Action large]\nName=Large\nExec=\"{p}\" size 3\n");
    Places {
        autostart: Some(var("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config")).join("autostart/app.phylaxlabs.Dot.desktop")),
        files: vec![(data.join("applications/app.phylaxlabs.Dot.desktop"), entry.into_bytes()), (data.join("icons/hicolor/128x128/apps/app.phylaxlabs.Dot.png"), include_bytes!("../../../art/icon.png").to_vec())],
        folders: vec![], program,
    }
}
#[cfg(target_os = "macos")]
fn places() -> Places {
    let app = home().join("Applications/Dot.app");
    let plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>app.phylaxlabs.dot</string><key>CFBundleName</key><string>Dot</string>
<key>CFBundleExecutable</key><string>phylax-dot</string><key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string><key>LSUIElement</key><true/><key>NSHighResolutionCapable</key><true/>
</dict></plist>
"#;
    Places {
        program: app.join("Contents/MacOS/phylax-dot"), autostart: Some(home().join("Library/LaunchAgents/app.phylaxlabs.dot.plist")),
        files: vec![(app.join("Contents/Info.plist"), plist.as_bytes().to_vec())], folders: vec![app],
    }
}
#[cfg(windows)]
fn places() -> Places {
    let dir = var("LOCALAPPDATA").unwrap_or_default().join("Programs").join("Phylax Dot");
    Places { program: dir.join("phylax-dot.exe"), autostart: None, files: vec![], folders: vec![dir] }
}

fn put(f: &Path, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(f.parent().unwrap())?;
    fs::write(f, bytes)?;
    println!("  {}", f.display());
    Ok(())
}
/// Copies this very program into the person's own folder. No administrator, no download, no start with the computer.
pub fn install() -> Result<PathBuf> {
    let p = places();
    let me = std::env::current_exe()?;
    println!("Writing:");
    if fs::canonicalize(&me).ok() != fs::canonicalize(&p.program).ok() || !p.program.exists() {
        fs::create_dir_all(p.program.parent().unwrap())?;
        let new = p.program.with_extension("new");             // first beside it, then in its place: a running one is not disturbed
        fs::copy(&me, &new)?;
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt; fs::set_permissions(&new, fs::Permissions::from_mode(0o755))?; }
        fs::rename(&new, &p.program)?;
    }
    println!("  {}", p.program.display());
    for (f, b) in &p.files { put(f, b)?; }
    Ok(p.program)
}
pub fn uninstall() -> Result<()> {
    let _ = autostart(false);
    let p = places();
    println!("Taking away:");
    let s = settings_file();
    for f in p.files.iter().map(|(f, _)| f).chain([&s]) { if fs::remove_file(f).is_ok() { println!("  {}", f.display()); } }
    #[cfg(not(target_os = "macos"))]
    if let Some(d) = s.parent() { let _ = fs::remove_dir(d); }                              // only when it is empty
    #[cfg(target_os = "macos")]
    if let Some(d) = s.parent() { for n in ["phylax-dot.sock", "phylax-dot.lock"] { let _ = fs::remove_file(d.join(n)); } let _ = fs::remove_dir(d); }
    #[cfg(target_os = "linux")]
    if let Some(l) = desk::link::place() { let _ = fs::remove_file(l.with_extension("lock")); let _ = fs::remove_file(l); }
    #[cfg(unix)]
    if fs::remove_file(&p.program).is_ok() { println!("  {}", p.program.display()); }
    #[cfg(windows)]
    if p.program.exists() { println!("Windows cannot take away a running program. Please delete this folder yourself:\n  {}", p.program.parent().unwrap().display()); }
    #[cfg(target_os = "macos")]
    for d in &p.folders { let _ = fs::remove_dir_all(d); }
    let _ = &p.folders;
    Ok(())
}
/// Starts with the computer only after somebody asked for it.
pub fn autostart(on: bool) -> Result<()> {
    let p = places();
    #[cfg(windows)]
    return desk::autostart(on.then(|| format!("\"{}\" run", p.program.display())).as_deref());
    #[cfg(not(windows))]
    {
        let f = p.autostart.unwrap();
        if !on { return if f.exists() { fs::remove_file(f) } else { Ok(()) }; }
        #[cfg(target_os = "linux")]
        let text = format!("[Desktop Entry]\nType=Application\nName=Dot\nExec=\"{}\" run\nIcon=app.phylaxlabs.Dot\n", p.program.display());
        #[cfg(target_os = "macos")]
        let text = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>app.phylaxlabs.dot</string><key>ProgramArguments</key><array><string>{}</string><string>run</string></array><key>RunAtLoad</key><true/></dict></plist>\n", p.program.display());
        fs::create_dir_all(f.parent().unwrap())?;
        fs::write(f, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings() {
        assert_eq!(Settings::from(""), Settings::default());
        assert_eq!(Settings::from("size = 3\nname = Mia\nwhat = 1\n"), Settings { name: "Mia".into(), size: 3.0 });
        assert_eq!(Settings::from("size = 99\nname =\n"), Settings::default());
        assert_eq!((size("x1.5"), size("2"), size("nan"), size("-1")), (Some(1.5), Some(2.0), None, None));
    }
}
