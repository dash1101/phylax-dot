//! The small cat beside the clock: a StatusNotifierItem with a menu (com.canonical.dbusmenu), which KDE and most other
//! desktops show. GNOME needs an extension for it. Without anybody to show it nothing happens, and every order can be
//! given on the command line too.
use super::dbus::{Bus, Get, Msg, Put};
use crate::Item;
use std::os::fd::{AsRawFd, RawFd};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";
const PROPS: &str = "org.freedesktop.DBus.Properties";

/// One line of the menu with the number it keeps for as long as he runs, so a late click never means something else.
struct Line { id: i32, item: Item, sub: Vec<i32> }
pub struct Tray { bus: Bus, name: String, title: String, lines: Vec<Line>, top: Vec<i32>, known: Vec<String>, version: u32,
    /// Levels of the menu that changed since somebody read them. Plasma keeps each level and reads it again only when told so.
    stale: std::collections::BTreeSet<i32> }

impl Tray {
    pub fn open() -> Option<Tray> {
        let mut bus = Bus::session().ok()?;
        let name = format!("{ITEM}-{}-1", std::process::id());
        if !bus.own(&name) { return None; }
        let rule = format!("type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{WATCHER}'");
        let _ = bus.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch", &[&rule]);
        let mut t = Tray { bus, name, title: String::new(), lines: vec![], top: vec![], known: vec![], version: 0, stale: Default::default() };
        t.register();
        Some(t)
    }
    fn register(&mut self) { let n = self.name.clone(); let _ = self.bus.send(WATCHER, "/StatusNotifierWatcher", WATCHER, "RegisterStatusNotifierItem", &[&n]); }

    pub fn set(&mut self, title: &str, items: &[Item]) {
        if self.title != title { self.title = title.into(); let _ = self.bus.signal("/StatusNotifierItem", ITEM, "NewTitle", "", &Put::default()); }
        let old: Vec<Item> = self.top.iter().filter_map(|i| self.line(*i)).map(|l| l.item.clone()).collect();
        if old == items { return; }
        let was = std::mem::take(&mut self.lines);
        let top = std::mem::take(&mut self.top);
        self.top = self.add(items, "");
        self.version += 1;
        // A mark that only moved is told by itself; trays show that at once, also in a menu that is open.
        let moved: Vec<(i32, bool)> = self.lines.iter().filter_map(|l| { let o = was.iter().find(|o| o.id == l.id)?; if o.item.on == l.item.on { return None; } Some((l.id, l.item.on?)) }).collect();
        if !moved.is_empty() {
            let mut b = Put::default();
            b.array(8, |b| for (id, on) in &moved { b.align(8); b.i32(*id); b.array(8, |b| { b.align(8); b.str("toggle-state"); b.sig("i"); b.i32(*on as i32); }); });
            b.array(8, |_| ());
            let _ = self.bus.signal("/Menu", MENU, "ItemsPropertiesUpdated", "a(ia{sv})a(ias)", &b);
        }
        // Every level that changed, by its own number: telling only of the top leaves the old marks standing further down.
        let shown = |lines: &[Line], ids: &[i32]| -> Vec<(i32, String, Option<bool>)> { ids.iter().filter_map(|i| lines.iter().find(|l| l.id == *i)).map(|l| (l.id, l.item.text.clone(), l.item.on)).collect() };
        let mut levels = vec![];
        if shown(&was, &top) != shown(&self.lines, &self.top) { levels.push(0); }
        for l in self.lines.iter().filter(|l| !l.sub.is_empty()) {
            if was.iter().find(|o| o.id == l.id).is_none_or(|o| shown(&was, &o.sub) != shown(&self.lines, &l.sub)) { levels.push(l.id); }
        }
        for id in levels {
            self.stale.insert(id);
            let mut b = Put::default(); b.u32(self.version); b.i32(id);
            let _ = self.bus.signal("/Menu", MENU, "LayoutUpdated", "ui", &b);
        }
    }
    fn add(&mut self, items: &[Item], above: &str) -> Vec<i32> {
        items.iter().enumerate().map(|(n, i)| {
            let key = if i.word.is_empty() { format!("{above}/{}{}", i.text, if i.text.is_empty() { n.to_string() } else { String::new() }) } else { i.word.clone() };
            let id = match self.known.iter().position(|k| *k == key) { Some(p) => p, None => { self.known.push(key.clone()); self.known.len() - 1 } } as i32 + 1;
            let sub = self.add(&i.sub, &key);
            self.lines.push(Line { id, item: i.clone(), sub });
            id
        }).collect()
    }
    fn line(&self, id: i32) -> Option<&Line> { self.lines.iter().find(|l| l.id == id) }

    /// Answers whoever asks; gives back the words that were chosen.
    pub fn hear(&mut self) -> std::io::Result<Vec<String>> {
        let mut out = vec![];
        for m in self.bus.poll()? {
            if m.kind == 4 && m.member == "NameOwnerChanged" {
                let mut g = Get::new(&m.body);
                if let (Some(n), Some(_), Some(new)) = (g.str(), g.str(), g.str()) { if n == WATCHER && !new.is_empty() { self.register(); } }
            }
            if m.kind == 1 { self.answer(&m, &mut out)?; }
        }
        Ok(out)
    }
    fn answer(&mut self, m: &Msg, out: &mut Vec<String>) -> std::io::Result<()> {
        let mut g = Get::new(&m.body);
        let mut b = Put::default();
        let menu = m.path == "/Menu";
        let sig = match (m.iface.as_str(), m.member.as_str()) {
            (PROPS, "Get") => {
                let (_, name) = (g.str(), g.str().unwrap_or_default());
                if !self.property(menu, &name, &mut b) { return self.bus.refuse(m, "org.freedesktop.DBus.Error.UnknownProperty"); }
                "v"
            }
            (PROPS, "GetAll") => {
                let names: &[&str] = if menu { &["Version", "TextDirection", "Status", "IconThemePath"] } else { &["Category", "Id", "Title", "Status", "WindowId", "IconName", "IconPixmap", "OverlayIconName", "AttentionIconName", "ToolTip", "ItemIsMenu", "Menu"] };
                b.array(8, |b| for n in names { b.align(8); b.str(n); self.property(menu, n, b); });
                "a{sv}"
            }
            ("org.freedesktop.DBus.Introspectable", "Introspect") => { b.str(if menu { ABOUT_MENU } else { ABOUT_ITEM }); "s" }
            ("org.freedesktop.DBus.Peer", "Ping") => "",
            (ITEM, "Activate") => { out.push("come".into()); "" }
            (ITEM, "SecondaryActivate" | "ContextMenu" | "Scroll" | "ProvideXdgActivationToken") => "",
            (MENU, "GetLayout") => {
                let (id, deep) = (g.i32().unwrap_or(0), g.i32().unwrap_or(-1));
                if id != 0 && self.line(id).is_none() { return self.bus.refuse(m, "org.freedesktop.DBus.Error.InvalidArgs"); }
                b.u32(self.version); self.layout(id, if deep < 0 { 9 } else { deep }, &mut b);
                if deep < 0 { self.stale.clear(); } else { self.stale.remove(&id); }
                "u(ia{sv}av)"
            }
            (MENU, "GetGroupProperties") => {
                let mut ids = g.ints(200);
                if ids.is_empty() { ids = std::iter::once(0).chain(self.lines.iter().map(|l| l.id)).collect(); }
                b.array(8, |b| for id in ids { if id == 0 || self.line(id).is_some() { b.align(8); b.i32(id); self.looks(id, b); } });
                "a(ia{sv})"
            }
            (MENU, "GetProperty") => {
                let (id, name) = (g.i32().unwrap_or(0), g.str().unwrap_or_default());
                match (self.line(id), name.as_str()) { (Some(l), "label") => { b.sig("s"); b.str(&label(&l.item)); } _ => { b.sig("s"); b.str(""); } }
                "v"
            }
            (MENU, "Event") => { let (id, what) = (g.i32().unwrap_or(0), g.str().unwrap_or_default()); self.chosen(id, &what, out); "" }
            (MENU, "EventGroup") => {
                // a(isvu): the value in the middle may be anything, so only a group of one is read.
                g.u32(); g.eight();
                let (id, what) = (g.i32().unwrap_or(0), g.str().unwrap_or_default());
                self.chosen(id, &what, out);
                b.array(4, |_| ()); "ai"
            }
            (MENU, "AboutToShow") => { let id = g.i32().unwrap_or(0); b.u32(self.stale.contains(&id) as u32); "b" }
            (MENU, "AboutToShowGroup") => { b.array(4, |_| ()); b.array(4, |_| ()); "aiai" }
            _ => return self.bus.refuse(m, "org.freedesktop.DBus.Error.UnknownMethod"),
        };
        self.bus.answer_with(m, sig, &b)
    }
    fn chosen(&self, id: i32, what: &str, out: &mut Vec<String>) {
        if what == "clicked" { if let Some(l) = self.line(id) { if !l.item.word.is_empty() { out.push(l.item.word.clone()); } } }
    }
    fn layout(&self, id: i32, deep: i32, b: &mut Put) {
        b.align(8); b.i32(id); self.looks(id, b);
        let sub = if id == 0 { &self.top } else { &self.line(id).expect("asked before").sub };
        b.array(1, |b| if deep > 0 { for s in sub { b.sig("(ia{sv}av)"); self.layout(*s, deep - 1, b); } });
    }
    fn looks(&self, id: i32, b: &mut Put) {
        let entry = |b: &mut Put, k: &str, v: &str| { b.align(8); b.str(k); b.sig("s"); b.str(v); };
        b.array(8, |b| {
            let Some(l) = self.line(id) else { entry(b, "children-display", "submenu"); return };
            if l.item.text.is_empty() { entry(b, "type", "separator"); return; }
            entry(b, "label", &label(&l.item));
            if !l.sub.is_empty() { entry(b, "children-display", "submenu"); }
            if let Some(on) = l.item.on { entry(b, "toggle-type", if l.item.one_of { "radio" } else { "checkmark" }); b.align(8); b.str("toggle-state"); b.sig("i"); b.i32(on as i32); }
        });
    }
    fn property(&self, menu: bool, name: &str, b: &mut Put) -> bool {
        let text = |b: &mut Put, v: &str| { b.sig("s"); b.str(v); };
        match (menu, name) {
            (true, "Version") => { b.sig("u"); b.u32(3); }
            (true, "TextDirection") => text(b, "ltr"),
            (true, "Status") => text(b, "normal"),
            (true, "IconThemePath") => { b.sig("as"); b.array(4, |_| ()); }
            (false, "Category") => text(b, "ApplicationStatus"),
            (false, "Id") => text(b, "phylax-dot"),
            (false, "Title") => text(b, &self.title),
            (false, "Status") => text(b, "Active"),
            (false, "WindowId") => { b.sig("i"); b.i32(0); }
            (false, "IconName" | "OverlayIconName" | "AttentionIconName") => text(b, ""),
            (false, "IconPixmap") => { b.sig("a(iiay)"); pictures(b); }
            (false, "ToolTip") => { b.sig("(sa(iiay)ss)"); b.align(8); b.str(""); b.array(8, |_| ()); b.str(&self.title); b.str(""); }
            (false, "ItemIsMenu") => { b.sig("b"); b.u32(1); }
            (false, "Menu") => { b.sig("o"); b.str("/Menu"); }
            _ => return false,
        }
        true
    }
}
impl Tray { pub fn waiting(&self) -> bool { self.bus.waiting() } }
impl AsRawFd for Tray { fn as_raw_fd(&self) -> RawFd { self.bus.as_raw_fd() } }

/// An underscore marks a key in these menus; two make one.
fn label(i: &Item) -> String { i.text.replace('_', "__") }
fn pictures(b: &mut Put) {
    b.array(8, |b| for (n, px) in crate::tray_icons() { b.align(8); b.i32(n as i32); b.i32(n as i32); b.bytes(px); });
}

const ABOUT_ITEM: &str = r#"<node><interface name="org.kde.StatusNotifierItem"><property name="Category" type="s" access="read"/><property name="Id" type="s" access="read"/><property name="Title" type="s" access="read"/><property name="Status" type="s" access="read"/><property name="WindowId" type="i" access="read"/><property name="IconName" type="s" access="read"/><property name="IconPixmap" type="a(iiay)" access="read"/><property name="ToolTip" type="(sa(iiay)ss)" access="read"/><property name="ItemIsMenu" type="b" access="read"/><property name="Menu" type="o" access="read"/><method name="Activate"><arg type="i" direction="in"/><arg type="i" direction="in"/></method><method name="ContextMenu"><arg type="i" direction="in"/><arg type="i" direction="in"/></method><signal name="NewTitle"/></interface></node>"#;
const ABOUT_MENU: &str = r#"<node><interface name="com.canonical.dbusmenu"><property name="Version" type="u" access="read"/><property name="Status" type="s" access="read"/><property name="TextDirection" type="s" access="read"/><method name="GetLayout"><arg type="i" direction="in"/><arg type="i" direction="in"/><arg type="as" direction="in"/><arg type="u" direction="out"/><arg type="(ia{sv}av)" direction="out"/></method><method name="GetGroupProperties"><arg type="ai" direction="in"/><arg type="as" direction="in"/><arg type="a(ia{sv})" direction="out"/></method><method name="Event"><arg type="i" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="in"/><arg type="u" direction="in"/></method><method name="AboutToShow"><arg type="i" direction="in"/><arg type="b" direction="out"/></method><signal name="ItemsPropertiesUpdated"><arg type="a(ia{sv})"/><arg type="a(ias)"/></signal><signal name="LayoutUpdated"><arg type="u"/><arg type="i"/></signal></interface></node>"#;
