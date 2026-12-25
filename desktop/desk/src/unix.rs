//! What Linux and macOS share: signals, one Dot at a time, sleeping until something happens.
use crate::News;
use std::fs::File;
use std::io::{Read, Result, Seek, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;

static QUIT: AtomicBool = AtomicBool::new(false);
static RELOAD: AtomicBool = AtomicBool::new(false);
static PIPE: AtomicI32 = AtomicI32::new(-1);

extern "C" fn caught(n: libc::c_int) {
    if n == libc::SIGHUP { RELOAD.store(true, Ordering::SeqCst); } else { QUIT.store(true, Ordering::SeqCst); }
    unsafe { libc::write(PIPE.load(Ordering::SeqCst), b"x".as_ptr().cast(), 1); }
}

pub struct Unix { r: OwnedFd, w: Arc<OwnedFd> }
impl Unix {
    pub fn new() -> Result<Unix> {
        let mut p = [0; 2];
        if unsafe { libc::pipe(p.as_mut_ptr()) } != 0 { return Err(std::io::Error::last_os_error()); }
        for f in p { unsafe { libc::fcntl(f, libc::F_SETFL, libc::O_NONBLOCK); libc::fcntl(f, libc::F_SETFD, libc::FD_CLOEXEC); } }
        let u = unsafe { Unix { r: OwnedFd::from_raw_fd(p[0]), w: Arc::new(OwnedFd::from_raw_fd(p[1])) } };
        PIPE.store(p[1], Ordering::SeqCst);
        for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] { unsafe { libc::signal(s, caught as extern "C" fn(libc::c_int) as libc::sighandler_t); } }
        Ok(u)
    }
    pub fn news(&self, n: &mut News) {
        let mut b = [0u8; 64];
        let k = unsafe { libc::read(self.r.as_raw_fd(), b.as_mut_ptr().cast(), b.len()) };
        if k > 0 && b[..k as usize].contains(&b'l') { n.linked = true; }
        n.quit |= QUIT.load(Ordering::SeqCst);
        n.reload |= RELOAD.swap(false, Ordering::SeqCst);
    }
    pub fn waker(&self) -> Arc<dyn Fn() + Send + Sync> {
        let w = self.w.clone();
        Arc::new(move || unsafe { libc::write(w.as_raw_fd(), b"l".as_ptr().cast(), 1); })
    }
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn sleep(&self, also: &[Option<RawFd>], ms: i32) {
        let mut f: Vec<libc::pollfd> = also.iter().flatten().copied().chain([self.r.as_raw_fd()]).map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 }).collect();
        unsafe { libc::poll(f.as_mut_ptr(), f.len() as _, ms); }
        if f.iter().any(|p| p.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0) { QUIT.store(true, Ordering::SeqCst); }   // the desktop has gone
    }
}

fn file() -> Option<PathBuf> { Some(crate::link::place()?.with_extension("lock")) }

/// Held by the one Dot that runs.
pub struct Lock(#[allow(dead_code)] File);
impl Lock {
    pub fn take() -> Option<Lock> {
        let mut f = File::options().read(true).write(true).create(true).truncate(false).open(file()?).ok()?;
        // Somebody who only asks whether he is here holds it for a moment too, so one refusal says nothing.
        let mut tries = 0;
        while unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            tries += 1;
            if tries > 30 { return None; }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        f.set_len(0).ok()?; f.rewind().ok()?; write!(f, "{}", std::process::id()).ok()?;
        Some(Lock(f))
    }
}
/// The number of the running Dot. Only believed while the lock is held.
pub fn running() -> Option<u32> {
    let mut f = File::open(file()?).ok()?;
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } == 0 { return None; }
    let mut s = String::new(); f.read_to_string(&mut s).ok()?;
    s.trim().parse().ok().filter(|n| *n > 1)
}
/// quit, or read the settings again.
pub fn signal(quit: bool) -> bool {
    running().is_some_and(|p| unsafe { libc::kill(p as i32, if quit { libc::SIGTERM } else { libc::SIGHUP }) == 0 })
}
pub fn start_detached(exe: &std::path::Path) -> Result<()> {
    use std::os::unix::process::CommandExt;
    let mut c = std::process::Command::new(exe);
    c.arg("run").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).current_dir("/");
    unsafe { c.pre_exec(|| { libc::setsid(); Ok(()) }); }
    c.spawn().map(|_| ())
}
