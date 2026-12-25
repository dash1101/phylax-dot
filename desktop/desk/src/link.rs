//! What RPC Studio may tell him. One way, on this computer only, readable only by the same person: a socket file on Linux and
//! macOS, a named pipe on Windows. Everything that arrives is treated as untrusted: short lines, fixed words, numbers in a
//! range. There are no paths, no names, no commands in it, and he never answers. The protocol is written down in PROTOCOL.md.
use crate::Rect;
use std::io::Read;
use std::sync::{mpsc::Sender, Arc};
use std::time::{Duration, Instant};

pub const LINE: usize = 200;                    // a longer line ends the connection
pub const TALKERS: usize = 4;                   // that many connections at a time
pub const A_SECOND: u32 = 20;                   // more messages than that in a second are dropped

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind { D1, D2, RPCortex, Other }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    Connected { kind: Kind, signal: Option<u8>, window: Option<Rect> },
    Update { signal: Option<u8>, window: Option<Rect> },
    Gone,
    /// The other side hung up: its devices are gone too.
    Closed,
}

/// `DOT/1 connected kind=d2 signal=80 window=100,60,1200,800`. None: not for us, or not understood.
pub fn parse(line: &str) -> Option<Message> {
    if line.len() > LINE { return None; }
    let mut words = line.trim_end_matches('\r').split(' ').filter(|w| !w.is_empty());
    if words.next()? != "DOT/1" { return None; }
    let what = words.next()?;
    let (mut kind, mut signal, mut window) = (Kind::Other, None, None);
    for w in words.take(12) {
        match w.split_once('=') {
            Some(("kind", v)) => kind = match v { "d1" => Kind::D1, "d2" => Kind::D2, "rpcortex" => Kind::RPCortex, _ => Kind::Other },
            Some(("signal", v)) => signal = v.parse::<u8>().ok().filter(|v| *v <= 100),
            Some(("window", v)) => {
                let n: Vec<i32> = v.split(',').take(5).map(|q| q.parse().unwrap_or(i32::MIN)).collect();
                if let [x, y, w, h] = n[..] {
                    if [x, y].iter().all(|v| (-99_999..100_000).contains(v)) && (1..100_000).contains(&w) && (1..100_000).contains(&h) { window = Some(Rect::new(x, y, w, h)); }
                }
            }
            _ => {}                               // words we do not know yet
        }
    }
    match what {
        "connected" => Some(Message::Connected { kind, signal, window }),
        "update" => Some(Message::Update { signal, window }),
        "gone" => Some(Message::Gone),
        _ => None,
    }
}

/// Reads lines until the other side hangs up or talks too long.
pub fn listen_to(mut from: impl Read, id: u32, out: &Sender<(u32, Message)>, wake: &Arc<dyn Fn() + Send + Sync>) {
    let (mut line, mut buf) = (Vec::new(), [0u8; 256]);
    let (mut since, mut count) = (Instant::now(), 0);
    'talk: while let Ok(n) = from.read(&mut buf) {
        if n == 0 { break; }
        for &b in &buf[..n] {
            if b != b'\n' {
                line.push(b);
                if line.len() > LINE { break 'talk; }
                continue;
            }
            if since.elapsed() > Duration::from_secs(1) { since = Instant::now(); count = 0; }
            count += 1;
            if count <= A_SECOND {
                if let Some(m) = std::str::from_utf8(&line).ok().and_then(parse) {
                    if out.send((id, m)).is_err() { return; }
                    wake();
                }
            } else if count > A_SECOND * 50 { break 'talk; }
            line.clear();
        }
    }
    let _ = out.send((id, Message::Closed));
    wake();
}

#[cfg(unix)]
mod socket {
    use super::*;
    use std::os::fd::AsRawFd;
    use std::os::unix::{fs::{DirBuilderExt, PermissionsExt}, net::{UnixListener, UnixStream}};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A folder only this person can open.
    pub fn place() -> Option<PathBuf> {
        #[cfg(not(target_os = "macos"))]
        let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty())?);
        #[cfg(target_os = "macos")]
        let dir = PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/Phylax Dot");
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).ok()?;
        Some(dir.join("phylax-dot.sock"))
    }
    fn same_person(s: &UnixStream) -> bool {
        #[cfg(target_os = "linux")]
        unsafe {
            let mut c: libc::ucred = std::mem::zeroed();
            let mut n = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
            libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, &mut c as *mut _ as *mut _, &mut n) == 0 && c.uid == libc::getuid()
        }
        #[cfg(not(target_os = "linux"))]
        unsafe {
            let (mut u, mut g) = (0, 0);
            libc::getpeereid(s.as_raw_fd(), &mut u, &mut g) == 0 && u == libc::getuid()
        }
    }
    pub fn listen(out: Sender<(u32, Message)>, wake: Arc<dyn Fn() + Send + Sync>) -> std::io::Result<()> {
        let path = place().ok_or(std::io::ErrorKind::NotFound)?;
        if UnixStream::connect(&path).is_err() { let _ = std::fs::remove_file(&path); }     // left over from before
        let l = UnixListener::bind(&path)?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        std::thread::Builder::new().name("link".into()).stack_size(128 * 1024).spawn(move || {
            let (busy, mut id) = (Arc::new(AtomicUsize::new(0)), 0);
            for s in l.incoming() {
                let Ok(s) = s else { std::thread::sleep(Duration::from_secs(1)); continue };
                if !same_person(&s) || busy.load(Ordering::SeqCst) >= TALKERS { continue; }
                id += 1;
                busy.fetch_add(1, Ordering::SeqCst);
                let (o, w, b) = (out.clone(), wake.clone(), busy.clone());
                let t = std::thread::Builder::new().stack_size(128 * 1024).spawn(move || { listen_to(s, id, &o, &w); b.fetch_sub(1, Ordering::SeqCst); });
                if t.is_err() { busy.fetch_sub(1, Ordering::SeqCst); }
            }
        })?;
        Ok(())
    }
    /// The other side, for the test sender.
    pub fn talk() -> std::io::Result<impl std::io::Write> { UnixStream::connect(place().ok_or(std::io::ErrorKind::NotFound)?) }
}
#[cfg(unix)]
pub use socket::{listen, place, talk};
#[cfg(windows)]
pub use crate::system::{listen, place, talk};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words() {
        assert_eq!(parse("DOT/1 connected kind=d2 signal=80 window=10,-20,1200,800"),
            Some(Message::Connected { kind: Kind::D2, signal: Some(80), window: Some(Rect::new(10, -20, 1200, 800)) }));
        assert_eq!(parse("DOT/1 connected kind=toaster serial=123 signal=300\r"), Some(Message::Connected { kind: Kind::Other, signal: None, window: None }));
        assert_eq!(parse("DOT/1 update signal=5"), Some(Message::Update { signal: Some(5), window: None }));
        assert_eq!(parse("DOT/1 gone kind=d1"), Some(Message::Gone));
        for bad in ["", "DOT/2 connected", "DOT/1", "DOT/1 open file=/etc/passwd", "hello", "DOT/1connected"] { assert_eq!(parse(bad), None, "{bad}"); }
        for w in ["1,2,3", "1,2,3,4,5", "1,x,2,3,4", "1,2,0,4", "a,b,c,d", "999999999,0,1,1", "99999999999999,0,1,1"] {
            assert_eq!(parse(&format!("DOT/1 update window={w}")), Some(Message::Update { signal: None, window: None }), "{w}");
        }
        assert_eq!(parse(&format!("DOT/1 update {}", "x".repeat(300))), None);
    }
    fn heard(bytes: &[u8]) -> Vec<Message> {
        let (o, i) = std::sync::mpsc::channel();
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        listen_to(bytes, 1, &o, &wake);
        drop(o);
        i.iter().map(|m| m.1).collect()
    }
    #[test]
    fn lines_and_limits() {
        assert_eq!(heard(b"DOT/1 gone kind=d2\nnonsense\n\xff\xfe\nDOT/1 update signal=1\nDOT/1 gone").len(), 3, "two messages and the end; half a line does not count");
        assert_eq!(heard(&[b'x'; 5000]), [Message::Closed]);
        let many = b"DOT/1 update signal=1\n".repeat(500);
        assert!(heard(&many).len() <= A_SECOND as usize + 1, "no flood");
    }
    #[test]
    fn any_bytes() {
        let mut a = 1u32;
        for _ in 0..3000 {
            let b: Vec<u8> = (0..60).map(|_| { a = a.wrapping_mul(1664525).wrapping_add(1013904223); (a >> 24) as u8 }).collect();
            let mut l = b"DOT/1 connected window=".to_vec(); l.extend(&b); l.push(b'\n');
            heard(&l);
        }
    }
}
