//! Windows. A layered window that is always on top, takes no focus, and lets clicks through unless he may be petted.
//! Pointer, windows, battery saver and full screen can be asked for by any program, without special rights.
use crate::link::{listen_to, Message, TALKERS};
use crate::*;
use std::collections::HashMap;
use std::io::{Error, Result};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::sync::{mpsc::Sender, Arc, Mutex};
use std::time::Instant;
use windows_sys::core::{w, BOOL};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::{Dwm::*, Gdi::*};
use windows_sys::Win32::Security::{Authorization::*, *};
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Pipes::*, Power::*, Registry::*, Threading::*};
use windows_sys::Win32::UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*};

const CLASS: *const u16 = w!("PhylaxDot");
const QUIT: u32 = WM_APP + 1;
const RELOAD: u32 = WM_APP + 2;
const LINK: u32 = WM_APP + 3;
const TRAY: u32 = WM_APP + 4;
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static CLICK: AtomicBool = AtomicBool::new(false);
static GO: AtomicBool = AtomicBool::new(false);
static AGAIN: AtomicBool = AtomicBool::new(false);
static LINKED: AtomicBool = AtomicBool::new(false);
static MENU: Mutex<Vec<Item>> = Mutex::new(vec![]);
static ORDERS: Mutex<Vec<String>> = Mutex::new(vec![]);
/// Marks a word from the command line (order) in WM_COPYDATA.
const WORD: usize = 0xD07;

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// Started from a terminal he may write into it.
pub fn console() { unsafe { windows_sys::Win32::System::Console::AttachConsole(u32::MAX); } }

unsafe extern "system" fn on_message(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_LBUTTONDOWN => { CLICK.store(true, Ordering::SeqCst); 0 }
            WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
            QUIT | WM_CLOSE | WM_ENDSESSION => { GO.store(true, Ordering::SeqCst); 0 }
            RELOAD => { AGAIN.store(true, Ordering::SeqCst); 0 }
            LINK => { LINKED.store(true, Ordering::SeqCst); 0 }
            WM_COPYDATA => {
                let c = b as *const COPYDATASTRUCT;
                if !c.is_null() && (*c).dwData == WORD && !(*c).lpData.is_null() && (*c).cbData <= 64 {
                    if let Ok(w) = std::str::from_utf8(std::slice::from_raw_parts((*c).lpData as *const u8, (*c).cbData as usize)) { say(w); }
                }
                1
            }
            TRAY if b as u32 == WM_RBUTTONUP || b as u32 == WM_LBUTTONUP => { menu(h); 0 }
            _ => DefWindowProcW(h, m, a, b),
        }
    }
}
/// The menu beside the clock, as main wrote it. Numbers are places in the list of words.
unsafe fn menu(h: HWND) {
    unsafe fn fill(m: HMENU, items: &[Item], words: &mut Vec<String>) {
        unsafe {
            for i in items {
                let t = wide(&i.text.replace('&', "&&"));
                if i.text.is_empty() { AppendMenuW(m, MF_SEPARATOR, 0, null()); }
                else if !i.sub.is_empty() { let s = CreatePopupMenu(); fill(s, &i.sub, words); AppendMenuW(m, MF_POPUP, s as usize, t.as_ptr()); }
                else {
                    words.push(i.word.clone()); AppendMenuW(m, MF_STRING | if i.on == Some(true) { MF_CHECKED } else { 0 }, words.len(), t.as_ptr());
                    if i.one_of && i.on == Some(true) { let n = words.len() as u32; CheckMenuRadioItem(m, n, n, n, MF_BYCOMMAND); }
                }
            }
        }
    }
    unsafe {
        let items = MENU.lock().map(|m| m.clone()).unwrap_or_default();
        let (m, mut words) = (CreatePopupMenu(), vec![]);
        fill(m, &items, &mut words);
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(h);                                    // otherwise the menu does not close; only after a click on the icon
        let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, 0, h, null());
        if let Some(w) = words.get((n as usize).wrapping_sub(1)) { say(w); }
        DestroyMenu(m);                                            // the smaller ones go with it
    }
}
fn say(w: &str) { if let Ok(mut o) = ORDERS.lock() { if o.len() < 20 { o.push(w.into()); } } }

pub struct Windows { h: HWND, seen: Seen, point: Option<(i32, i32)>, looked: Instant, studio: HashMap<isize, bool>, through: bool, up: bool }

pub fn open() -> Result<Box<dyn Desk>> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let i = GetModuleHandleW(null());
        let c = WNDCLASSW { lpfnWndProc: Some(on_message), hInstance: i, lpszClassName: CLASS, hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..std::mem::zeroed() };
        RegisterClassW(&c);
        let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASS, w!("Dot"), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), i, null());
        if h.is_null() { return Err(Error::last_os_error()); }
        WINDOW.store(h as isize, Ordering::SeqCst);
        let mut n: NOTIFYICONDATAW = std::mem::zeroed();
        n.cbSize = size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = h; n.uID = 1; n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP; n.uCallbackMessage = TRAY;
        let png = include_bytes!("../../../art/icon.png");
        n.hIcon = CreateIconFromResourceEx(png.as_ptr(), png.len() as u32, 1, 0x30000, 32, 32, LR_DEFAULTCOLOR);
        for (a, b) in n.szTip.iter_mut().zip(wide("Dot")) { *a = b; }
        Shell_NotifyIconW(NIM_ADD, &n);
        let mut d = Windows { h, seen: Seen::default(), point: None, looked: Instant::now(), studio: HashMap::new(), through: true, up: false };
        d.point(); d.look();
        Ok(Box::new(d))
    }
}

struct Found { list: Vec<HWND>, me: HWND }
unsafe extern "system" fn each_window(h: HWND, p: LPARAM) -> BOOL { unsafe { let f = &mut *(p as *mut Found); if h != f.me { f.list.push(h); } (f.list.len() < 500) as BOOL } }
unsafe extern "system" fn each_screen(m: HMONITOR, _: HDC, _: *mut RECT, p: LPARAM) -> BOOL {
    unsafe {
        let mut i: MONITORINFO = std::mem::zeroed();
        i.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(m, &mut i) != 0 { (*(p as *mut Vec<Screen>)).push(Screen { full: rect(i.rcMonitor), work: rect(i.rcWork) }); }
        1
    }
}
fn rect(r: RECT) -> Rect { Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top) }

impl Windows {
    fn point(&mut self) -> bool {
        let mut p = POINT { x: 0, y: 0 };
        let v = (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y));
        std::mem::replace(&mut self.point, v) != v
    }
    /// Only yes or no is kept: is this window's program rpc-studio.exe.
    fn is_studio(&mut self, h: HWND) -> bool {
        if self.studio.len() > 400 { self.studio.clear(); }
        *self.studio.entry(h as isize).or_insert_with(|| unsafe {
            let (mut pid, mut name, mut n) = (0, [0u16; 1024], 1024);
            GetWindowThreadProcessId(h, &mut pid);
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() { return false; }
            let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, name.as_mut_ptr(), &mut n);
            CloseHandle(p);
            ok != 0 && String::from_utf16_lossy(&name[..n as usize]).rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case("rpc-studio.exe"))
        })
    }
    fn look(&mut self) -> bool {
        self.looked = Instant::now();
        let mut s = Seen::default();
        unsafe {
            EnumDisplayMonitors(null_mut(), null(), Some(each_screen), &mut s.screens as *mut _ as LPARAM);
            let mut f = Found { list: vec![], me: self.h };
            EnumWindows(Some(each_window), &mut f as *mut _ as LPARAM);
            let front = GetForegroundWindow();
            for &h in f.list.iter().rev() {                         // they come from the top down
                if IsWindowVisible(h) == 0 || IsIconic(h) != 0 || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 { continue; }
                let mut cloaked = 0u32;                              // on another desktop, or an app that only seems to be there
                DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as *mut _, 4);
                let mut name = [0u16; 64];
                let n = GetClassNameW(h, name.as_mut_ptr(), 64).max(0) as usize;
                if cloaked != 0 || ["Progman", "WorkerW", "Shell_TrayWnd"].contains(&String::from_utf16_lossy(&name[..n]).as_str()) { continue; }
                let mut r: RECT = std::mem::zeroed();
                if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut r as *mut _ as *mut _, size_of::<RECT>() as u32) != 0 && GetWindowRect(h, &mut r) == 0 { continue; }
                let at = rect(r);
                if at.w < 40 || at.h < 40 { continue; }
                let full = IsZoomed(h) == 0 && s.screens.iter().any(|m| m.full == at);
                s.windows.push(Win { id: h as usize as u64, at, active: h == front, full, studio: self.is_studio(h) });
            }
            let mut q = 0;
            if SHQueryUserNotificationState(&mut q) == 0 && q == QUNS_RUNNING_D3D_FULL_SCREEN {
                for m in s.screens.clone() { s.windows.push(Win { id: 1, at: m.full, full: true, ..Default::default() }); }
            }
            let mut p: SYSTEM_POWER_STATUS = std::mem::zeroed();
            let mut moving: BOOL = 1;
            GetSystemPowerStatus(&mut p);
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut moving as *mut _ as *mut _, 0);
            s.calm = p.SystemStatusFlag == 1 || moving == 0;
        }
        let new = s != self.seen;
        self.seen = s;
        new
    }
}

impl Desk for Windows {
    fn about(&self) -> String { "Windows: pointer, windows, taskbar and full screen".into() }
    fn zoom(&self) -> f64 { (unsafe { GetDpiForSystem() } as f64 / 96.0).clamp(1.0, 4.0) }
    fn menu(&mut self, _title: &str, items: &[Item]) { if let Ok(mut m) = MENU.lock() { *m = items.to_vec(); } }
    fn seen(&mut self) -> &Seen { &self.seen }
    fn pointer(&mut self) -> Option<(i32, i32)> { self.point }
    fn show(&mut self, p: Option<&Picture>) {
        unsafe {
            let Some(p) = p else { if self.up { ShowWindow(self.h, SW_HIDE); self.up = false; } return };
            if self.through == p.pet {
                let s = GetWindowLongPtrW(self.h, GWL_EXSTYLE) as u32;
                SetWindowLongPtrW(self.h, GWL_EXSTYLE, if p.pet { s & !WS_EX_TRANSPARENT } else { s | WS_EX_TRANSPARENT } as isize);
                self.through = !p.pet;
            }
            let screen = GetDC(null_mut());
            let dc = CreateCompatibleDC(screen);
            let mut i: BITMAPINFO = std::mem::zeroed();
            i.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: p.w, biHeight: -p.h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
            let mut bits = null_mut();
            let b = CreateDIBSection(dc, &i, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if !b.is_null() && !bits.is_null() {
                std::ptr::copy_nonoverlapping(p.px.as_ptr(), bits as *mut u32, (p.w * p.h) as usize);
                let old = SelectObject(dc, b);
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
                // Place and picture change in one step here, so nothing can jitter.
                UpdateLayeredWindow(self.h, screen, &POINT { x: p.x, y: p.y }, &SIZE_ { cx: p.w, cy: p.h }, dc, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA);
                SelectObject(dc, old); DeleteObject(b);
            }
            DeleteDC(dc); ReleaseDC(null_mut(), screen);
            if !self.up { ShowWindow(self.h, SW_SHOWNOACTIVATE); self.up = true; }
        }
    }
    fn wait(&mut self, time: Option<Duration>, awake: bool) -> News {
        let end = time.map(|t| Instant::now() + t);
        loop {
            unsafe { let mut m: MSG = std::mem::zeroed(); while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 { TranslateMessage(&m); DispatchMessageW(&m); } }
            let take = |b: &AtomicBool| b.swap(false, Ordering::SeqCst);
            let mut n = News { clicked: take(&CLICK), quit: take(&GO), reload: take(&AGAIN), linked: take(&LINKED), orders: ORDERS.lock().map(|mut o| std::mem::take(&mut *o)).unwrap_or_default(), ..Default::default() };
            n.moved = self.point();
            if self.looked.elapsed() > Duration::from_millis(if awake { 150 } else { 1000 }) {
                n.changed = self.look();
                // Not over an open menu; #32768 is the class of all of Windows' own.
                let menu = unsafe { FindWindowW(w!("#32768"), null()) };
                if self.up && (menu.is_null() || unsafe { IsWindowVisible(menu) } == 0) { unsafe { SetWindowPos(self.h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
            }
            let now = Instant::now();
            if n.any() || end.is_some_and(|e| now >= e) { return n; }
            let look: u128 = if awake { 40 } else { 250 };
            let ms = end.map_or(look, |e| (e - now).as_micros().div_ceil(1000).min(look)) as u32;
            unsafe { MsgWaitForMultipleObjectsEx(0, null(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE); }
        }
    }
    fn waker(&self) -> Arc<dyn Fn() + Send + Sync> { let h = self.h as isize; Arc::new(move || unsafe { PostMessageW(h as HWND, LINK, 0, 0); }) }
}
use windows_sys::Win32::Foundation::SIZE as SIZE_;
impl Drop for Windows {
    fn drop(&mut self) {
        unsafe {
            let mut n: NOTIFYICONDATAW = std::mem::zeroed();
            n.cbSize = size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = self.h; n.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &n);
            DestroyWindow(self.h);
        }
    }
}

pub struct Lock(HANDLE);
impl Lock {
    pub fn take() -> Option<Lock> {
        unsafe {
            let m = CreateMutexW(null(), 1, w!("Local\\phylax-dot"));
            if m.is_null() { return None; }
            if GetLastError() == ERROR_ALREADY_EXISTS { CloseHandle(m); return None; }
            Some(Lock(m))
        }
    }
}
impl Drop for Lock { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
pub fn running() -> Option<u32> {
    unsafe { let h = FindWindowW(CLASS, null()); if h.is_null() { return None; } let mut p = 0; GetWindowThreadProcessId(h, &mut p); (p != 0).then_some(p) }
}
pub fn signal(quit: bool) -> bool { unsafe { let h = FindWindowW(CLASS, null()); !h.is_null() && PostMessageW(h, if quit { QUIT } else { RELOAD }, 0, 0) != 0 } }
/// A word for the one who runs, from the command line.
pub fn order(word: &str) -> bool {
    unsafe {
        let h = FindWindowW(CLASS, null());
        let c = COPYDATASTRUCT { dwData: WORD, cbData: word.len() as u32, lpData: word.as_ptr() as *mut _ };
        !h.is_null() && word.len() <= 64 && SendMessageTimeoutW(h, WM_COPYDATA, 0, &c as *const _ as LPARAM, SMTO_ABORTIFHUNG, 2000, null_mut()) != 0
    }
}
/// Seconds since midnight on the clock on the wall.
pub fn seconds_of_day() -> u64 {
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t); }
    t.wHour as u64 * 3600 + t.wMinute as u64 * 60 + t.wSecond as u64
}
/// Is there a line of ours under Run?
pub fn autostarts() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), w!("Phylax Dot"), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 }
}
pub fn start_detached(exe: &std::path::Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    // Whoever reads what this command says (an installer) must not wait until Dot himself goes: he gets none of its pipes.
    use windows_sys::Win32::System::Console::*;
    for n in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] { unsafe { SetHandleInformation(GetStdHandle(n), HANDLE_FLAG_INHERIT, 0); } }
    let none = std::process::Stdio::null;
    std::process::Command::new(exe).arg("run").stdin(none()).stdout(none()).stderr(none()).creation_flags(DETACHED_PROCESS).spawn().map(|_| ())
}
/// The line in the registry under Run, for this person only.
pub fn autostart(command: Option<&str>) -> Result<()> {
    let (key, name) = (w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), w!("Phylax Dot"));
    let e = unsafe {
        match command {
            Some(c) => { let c = wide(c); RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ, c.as_ptr().cast(), (c.len() * 2) as u32) }
            None => match RegDeleteKeyValueW(HKEY_CURRENT_USER, key, name) { ERROR_FILE_NOT_FOUND => 0, e => e },
        }
    };
    if e == 0 { Ok(()) } else { Err(Error::from_raw_os_error(e as i32)) }
}

// ---- the link: a named pipe that belongs to this person (PROTOCOL.md) ----

fn sid() -> Option<String> {
    unsafe {
        let mut t = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t) == 0 { return None; }
        let (mut b, mut n) = ([0u64; 64], 0);
        let ok = GetTokenInformation(t, TokenUser, b.as_mut_ptr().cast(), 512, &mut n);
        CloseHandle(t);
        let mut s = null_mut();
        if ok == 0 || ConvertSidToStringSidW((*(b.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s) == 0 { return None; }
        let len = (0..200).take_while(|i| *s.add(*i) != 0).count();
        let v = String::from_utf16_lossy(std::slice::from_raw_parts(s, len));
        LocalFree(s.cast());
        Some(v)
    }
}
pub fn place() -> Option<std::path::PathBuf> { Some(format!(r"\\.\pipe\phylax-dot-{}", sid()?).into()) }

struct Pipe(isize);
impl std::io::Read for Pipe {
    fn read(&mut self, b: &mut [u8]) -> Result<usize> {
        let mut n = 0;
        if unsafe { ReadFile(self.0 as HANDLE, b.as_mut_ptr(), b.len() as u32, &mut n, null_mut()) } == 0 { return Err(Error::last_os_error()); }
        Ok(n as usize)
    }
}
impl Drop for Pipe { fn drop(&mut self) { unsafe { DisconnectNamedPipe(self.0 as HANDLE); CloseHandle(self.0 as HANDLE); } } }

pub fn listen(out: Sender<(u32, Message)>, wake: Arc<dyn Fn() + Send + Sync>) -> Result<()> {
    let id = sid().ok_or_else(Error::last_os_error)?;
    let name = wide(&format!(r"\\.\pipe\phylax-dot-{id}"));
    let rule = wide(&format!("D:P(A;;GA;;;{id})"));
    let make = move |first: bool| -> Result<Pipe> {
        unsafe {
            let mut d = null_mut();
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(rule.as_ptr(), SDDL_REVISION_1, &mut d, null_mut()) == 0 { return Err(Error::last_os_error()); }
            let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d, bInheritHandle: 0 };
            let p = CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_INBOUND | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 }, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                TALKERS as u32 + 1, 0, 1024, 0, &a);
            let e = Error::last_os_error();
            LocalFree(d);
            if p == INVALID_HANDLE_VALUE { Err(e) } else { Ok(Pipe(p as isize)) }
        }
    };
    let mut next = Some(make(true)?);
    std::thread::Builder::new().name("link".into()).spawn(move || {
        let (busy, mut id) = (Arc::new(AtomicUsize::new(0)), 0);
        loop {
            let Some(p) = next.take().or_else(|| make(false).ok()) else { std::thread::sleep(Duration::from_secs(1)); continue };
            let ok = unsafe { ConnectNamedPipe(p.0 as HANDLE, null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED };
            next = make(false).ok();                                // somebody always listens, so the name stays ours
            if !ok || busy.load(Ordering::SeqCst) >= TALKERS { continue; }
            id += 1;
            busy.fetch_add(1, Ordering::SeqCst);
            let (o, w, b) = (out.clone(), wake.clone(), busy.clone());
            if std::thread::Builder::new().spawn(move || { listen_to(p, id, &o, &w); b.fetch_sub(1, Ordering::SeqCst); }).is_err() { busy.fetch_sub(1, Ordering::SeqCst); }
        }
    })?;
    Ok(())
}
pub fn talk() -> Result<impl std::io::Write> {
    use std::os::windows::fs::OpenOptionsExt;
    std::fs::OpenOptions::new().access_mode(GENERIC_WRITE | FILE_READ_ATTRIBUTES).security_qos_flags(SECURITY_ANONYMOUS).write(true).open(place().ok_or(std::io::ErrorKind::NotFound)?)
}
