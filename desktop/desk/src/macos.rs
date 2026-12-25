//! macOS. A borderless window above the others that takes no focus and lets clicks through unless he may be petted.
//! The pointer and the places of windows can be asked for without any permission: only titles and contents need one, and he
//! does not ask for those. So there is no request for Accessibility or Screen Recording here.
//! Places are points from the top left of the main screen; AppKit counts from the bottom left, so they are turned over.
use crate::*;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::*;
use objc2_core_graphics::*;
use objc2_foundation::*;
use std::io::Result;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[path = "unix.rs"]
mod unix;
pub use unix::{order, running, seconds_of_day, signal, start_detached, Lock};

/// The words behind the lines of the menu, and those that were chosen.
static WORDS: Mutex<Vec<String>> = Mutex::new(vec![]);
static ORDERS: Mutex<Vec<String>> = Mutex::new(vec![]);

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses, and this one keeps nothing.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    struct Menu;
    impl Menu {
        #[unsafe(method(chosen:))]
        fn chosen(&self, s: Option<&NSMenuItem>) {
            let (Some(s), Ok(w), Ok(mut o)) = (s, WORDS.lock(), ORDERS.lock()) else { return };
            if let Some(w) = w.get(s.tag() as usize) { if o.len() < 20 { o.push(w.clone()); } }
        }
    }
);

pub struct Mac { app: Retained<NSApplication>, win: Retained<NSWindow>, view: Retained<NSImageView>, item: Retained<NSStatusItem>, menu: Retained<Menu>, shown: Vec<Item>,
    main: MainThreadMarker, high: f64, seen: Seen, point: Option<(i32, i32)>, looked: Instant, unix: unix::Unix, up: bool, last: Vec<u32> }

pub fn open() -> Result<Box<dyn Desk>> {
    let main = MainThreadMarker::new().ok_or_else(|| std::io::Error::other("not on the main thread"))?;
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);           // no place in the Dock, no menu bar of its own
    app.finishLaunching();
    let zero = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(10.0, 10.0));
    let win = unsafe { NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(main), zero, NSWindowStyleMask::Borderless, NSBackingStoreType::Buffered, false) };
    unsafe { win.setReleasedWhenClosed(false); }
    win.setOpaque(false);
    win.setBackgroundColor(Some(&NSColor::clearColor()));
    win.setHasShadow(false);
    win.setIgnoresMouseEvents(true);
    win.setLevel(NSStatusWindowLevel);
    win.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle);
    let view = NSImageView::initWithFrame(NSImageView::alloc(main), zero);
    win.setContentView(Some(&view));

    let menu: Retained<Menu> = unsafe { msg_send![Menu::alloc(main), init] };
    let item = NSStatusBar::systemStatusBar().statusItemWithLength(-1.0);
    if let Some(b) = item.button(main) { b.setTitle(&NSString::from_str("Dot")); }

    let old = Instant::now();
    let mut m = Mac { app, win, view, item, menu, shown: vec![], main, high: 0.0, seen: Seen::default(), point: None, looked: old, unix: unix::Unix::new()?, up: false, last: vec![] };
    m.look();
    m.point();
    Ok(Box::new(m))
}

fn number(d: &CFDictionary, key: &CFString) -> Option<f64> {
    let p = unsafe { d.value(key as *const CFString as *const _) } as *const CFNumber;
    let mut v = 0f64;
    (!p.is_null() && unsafe { (*p).value(CFNumberType::DoubleType, &mut v as *mut f64 as *mut _) }).then_some(v)
}

impl Mac {
    fn point(&mut self) -> bool {
        let p = NSEvent::mouseLocation();
        let v = Some((p.x.round() as i32, (self.high - p.y).round() as i32));
        std::mem::replace(&mut self.point, v) != v
    }
    fn look(&mut self) -> bool {
        self.looked = Instant::now();
        let mut s = Seen::default();
        let screens = NSScreen::screens(self.main);
        if let Some(m) = screens.firstObject() { self.high = m.frame().size.height; }   // the first one is the main screen
        let turn = |r: NSRect| Rect::new(r.origin.x.round() as i32, (self.high - r.origin.y - r.size.height).round() as i32, r.size.width.round() as i32, r.size.height.round() as i32);
        for m in screens.iter() { s.screens.push(Screen { full: turn(m.frame()), work: turn(m.visibleFrame()) }); }
        let work = NSWorkspace::sharedWorkspace();
        let front = work.frontmostApplication().map_or(-1, |a| a.processIdentifier());
        let me = std::process::id() as f64;
        if let Some(list) = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements, 0) {
            let mut first = true;
            for i in 0..list.count().min(400) {                     // from the top down
                let p = unsafe { list.value_at_index(i) } as *const CFDictionary;
                if p.is_null() { continue; }
                let d = unsafe { &*p };
                let n = |k: &CFString| number(d, k);
                let (layer, pid, id) = unsafe { (n(kCGWindowLayer), n(kCGWindowOwnerPID), n(kCGWindowNumber)) };
                if layer != Some(0.0) || pid == Some(me) || unsafe { n(kCGWindowAlpha) }.is_some_and(|a| a < 0.1) { continue; }
                let b = unsafe { d.value(kCGWindowBounds as *const CFString as *const _) } as *const CFDictionary;
                let mut r = CGRect::default();
                if b.is_null() || !unsafe { CGRectMakeWithDictionaryRepresentation(Some(&*b), &mut r) } { continue; }
                let at = Rect::new(r.origin.x.round() as i32, r.origin.y.round() as i32, r.size.width.round() as i32, r.size.height.round() as i32);
                if at.w < 40 || at.h < 40 { continue; }
                let name = unsafe { d.value(kCGWindowOwnerName as *const CFString as *const _) } as *const CFString;
                let studio = !name.is_null() && unsafe { (*name).to_string() } == "RPC Studio";
                let active = first && pid == Some(front as f64);
                if active { first = false; }
                s.windows.push(Win { id: id.unwrap_or(0.0) as u64, at, active, full: s.screens.iter().any(|q| q.full == at), studio });
            }
        }
        s.windows.reverse();
        s.calm = NSProcessInfo::processInfo().isLowPowerModeEnabled() || work.accessibilityDisplayShouldReduceMotion();
        let new = s != self.seen;
        self.seen = s;
        new
    }
    fn list(&self, items: &[Item], words: &mut Vec<String>) -> Retained<NSMenu> {
        let list = NSMenu::new(self.main);
        for i in items {
            if i.text.is_empty() { list.addItem(&NSMenuItem::separatorItem(self.main)); continue; }
            let q = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(self.main), &NSString::from_str(&i.text), if i.sub.is_empty() { Some(sel!(chosen:)) } else { None }, &NSString::from_str("")) };
            if i.sub.is_empty() {
                let target: &AnyObject = &self.menu;
                unsafe { q.setTarget(Some(target)); }
                q.setTag(words.len() as isize);
                q.setState(if i.on == Some(true) { NSControlStateValueOn } else { NSControlStateValueOff });
                words.push(i.word.clone());
            } else { q.setSubmenu(Some(&self.list(&i.sub, words))); }
            list.addItem(&q);
        }
        list
    }
    fn image(&self, p: &Picture) -> Option<Retained<NSImage>> {
        // Twice as many pixels as points: exact on a Retina screen, and evenly halved on others.
        let (w, h) = (p.w as usize, p.h as usize);
        let mut b = Vec::with_capacity(w * h * 16);
        for y in 0..h * 2 { for v in &p.px[y / 2 * w..(y / 2 + 1) * w] { for _ in 0..2 { b.extend(v.to_le_bytes()); } } }
        let data = CFData::from_bytes(&b);
        let from = CGDataProvider::with_cf_data(Some(&data))?;
        let space = CGColorSpace::new_device_rgb()?;
        let how = CGBitmapInfo(CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0);
        let i = unsafe { CGImage::new(w * 2, h * 2, 8, 32, w * 8, Some(&space), how, Some(&from), std::ptr::null(), false, CGColorRenderingIntent::RenderingIntentDefault) }?;
        Some(NSImage::initWithCGImage_size(NSImage::alloc(), &i, NSSize::new(p.w as f64, p.h as f64)))
    }
}

impl Desk for Mac {
    fn about(&self) -> String { "macOS: pointer, windows, Dock and full screen, without any permission".into() }
    fn menu(&mut self, _title: &str, items: &[Item]) {
        if self.shown == items { return; }
        self.shown = items.to_vec();
        let mut words = vec![];
        let list = self.list(items, &mut words);
        if let Ok(mut w) = WORDS.lock() { *w = words; }
        self.item.setMenu(Some(&list));
    }
    fn seen(&mut self) -> &Seen { &self.seen }
    fn pointer(&mut self) -> Option<(i32, i32)> { self.point }
    fn show(&mut self, p: Option<&Picture>) {
        autoreleasepool(|_| {
            let Some(p) = p else { if self.up { self.win.orderOut(None); self.up = false; } return };
            if self.last != p.px { if let Some(i) = self.image(p) { self.view.setImage(Some(&i)); } self.last = p.px.to_vec(); }
            let r = NSRect::new(NSPoint::new(p.x as f64, self.high - (p.y + p.h) as f64), NSSize::new(p.w as f64, p.h as f64));
            self.win.setFrame_display(r, true);
            self.win.setIgnoresMouseEvents(!p.pet);
            if !self.up { self.win.orderFrontRegardless(); self.up = true; }
        })
    }
    fn wait(&mut self, time: Option<Duration>, awake: bool) -> News {
        let end = time.map(|t| Instant::now() + t);
        loop {
            let mut n = News::default();
            let left = end.map(|e| e.saturating_duration_since(Instant::now()));
            let slice = Duration::from_millis(if awake { 40 } else { 250 }).min(left.unwrap_or(Duration::MAX));
            autoreleasepool(|_| {
                let mut until = NSDate::dateWithTimeIntervalSinceNow(slice.as_secs_f64());
                while let Some(e) = unsafe { self.app.nextEventMatchingMask_untilDate_inMode_dequeue(NSEventMask::Any, Some(&until), NSDefaultRunLoopMode, true) } {
                    if e.r#type() == NSEventType::LeftMouseDown && e.windowNumber() == self.win.windowNumber() { n.clicked = true; } else { self.app.sendEvent(&e); }
                    until = NSDate::distantPast();
                }
            });
            self.unix.news(&mut n);
            if let Ok(mut o) = ORDERS.lock() { n.orders.append(&mut o); }
            n.moved = self.point();
            if self.looked.elapsed() > Duration::from_millis(if awake { 200 } else { 1000 }) { n.changed = autoreleasepool(|_| self.look()); }
            if n.any() || end.is_some_and(|e| Instant::now() >= e) { return n; }
        }
    }
    fn waker(&self) -> Arc<dyn Fn() + Send + Sync> { self.unix.waker() }                 // seen within a quarter of a second
}
impl Drop for Mac { fn drop(&mut self) { if let Some(p) = link::place() { let _ = std::fs::remove_file(p); } } }
