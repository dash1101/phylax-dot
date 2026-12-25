//! Just enough D-Bus: the session bus of this computer, strings and numbers. Written here because the whole of it is smaller
//! than what a library would bring along. No message ever leaves the computer.
use std::collections::VecDeque;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};
use std::time::{Duration, Instant};

const MOST: usize = 256 * 1024;

#[derive(Default, Debug, Clone)]
pub struct Msg { pub kind: u8, pub serial: u32, pub reply_to: u32, pub path: String, pub member: String, pub iface: String, pub sender: String, pub sig: String, pub body: Vec<u8> }

/// Reads values in the order of the signature; None when it does not fit.
pub struct Get<'a> { b: &'a [u8], at: usize }
impl<'a> Get<'a> {
    pub fn new(b: &'a [u8]) -> Self { Get { b, at: 0 } }
    fn align(&mut self, n: usize) { self.at = self.at.div_ceil(n) * n; }
    pub fn u8(&mut self) -> Option<u8> { let v = *self.b.get(self.at)?; self.at += 1; Some(v) }
    pub fn u32(&mut self) -> Option<u32> { self.align(4); let v = self.b.get(self.at..self.at.checked_add(4)?)?; self.at += 4; Some(u32::from_le_bytes(v.try_into().ok()?)) }
    pub fn i32(&mut self) -> Option<i32> { self.u32().map(|v| v as i32) }
    pub fn eight(&mut self) { self.align(8); }
    /// A list of numbers, no more than most.
    pub fn ints(&mut self, most: usize) -> Vec<i32> { let n = self.u32().unwrap_or(0) as usize / 4; (0..n.min(most)).map_while(|_| self.i32()).collect() }
    fn text(&mut self, n: usize) -> Option<String> { let v = self.b.get(self.at..self.at.checked_add(n)?)?; self.at += n + 1; String::from_utf8(v.to_vec()).ok() }
    pub fn str(&mut self) -> Option<String> { let n = self.u32()? as usize; self.text(n) }
    pub fn sig(&mut self) -> Option<String> { let n = self.u8()? as usize; self.text(n) }
}
/// Writes values one after the other; the caller keeps to the signature.
#[derive(Default)]
pub struct Put(Vec<u8>);
impl Put {
    pub fn align(&mut self, n: usize) { while self.0.len() % n != 0 { self.0.push(0); } }
    pub fn u32(&mut self, v: u32) { self.align(4); self.0.extend(v.to_le_bytes()); }
    pub fn i32(&mut self, v: i32) { self.u32(v as u32); }
    pub fn bytes(&mut self, v: &[u8]) { self.u32(v.len() as u32); self.0.extend(v); }
    /// align: that of the first thing in it; the length does not count the gap before it.
    pub fn array(&mut self, align: usize, f: impl FnOnce(&mut Put)) {
        self.u32(0);
        let at = self.0.len() - 4;
        self.align(align);
        let from = self.0.len();
        f(self);
        let n = (self.0.len() - from) as u32;
        self.0[at..at + 4].copy_from_slice(&n.to_le_bytes());
    }
    pub fn str(&mut self, s: &str) { self.u32(s.len() as u32); self.0.extend(s.as_bytes()); self.0.push(0); }
    pub fn sig(&mut self, s: &str) { self.0.push(s.len() as u8); self.0.extend(s.as_bytes()); self.0.push(0); }
}

pub struct Bus { s: UnixStream, serial: u32, buf: Vec<u8>, inbox: VecDeque<Msg> }
impl AsRawFd for Bus { fn as_raw_fd(&self) -> RawFd { self.s.as_raw_fd() } }

fn bad(s: &str) -> Error { Error::new(ErrorKind::InvalidData, s) }

fn message(kind: u8, serial: u32, fields: &[(u8, &str, &str)], reply_to: u32, args: &[&str]) -> Vec<u8> {
    let mut body = Put::default();
    for a in args { body.str(a); }
    whole(kind, serial, fields, reply_to, &"s".repeat(args.len()), &body)
}
fn whole(kind: u8, serial: u32, fields: &[(u8, &str, &str)], reply_to: u32, sig: &str, body: &Put) -> Vec<u8> {
    let mut f = Put::default();
    for (code, kind, v) in fields {
        f.align(8); f.0.push(*code); f.sig(kind);
        if *kind == "g" { f.sig(v) } else { f.str(v) }
    }
    if reply_to != 0 { f.align(8); f.0.push(5); f.sig("u"); f.u32(reply_to); }
    if !sig.is_empty() { f.align(8); f.0.push(8); f.sig("g"); f.sig(sig); }
    let mut m = Put(vec![b'l', kind, 0, 1]);
    m.u32(body.0.len() as u32); m.u32(serial); m.u32(f.0.len() as u32);
    m.0.extend(&f.0); m.align(8); m.0.extend(&body.0);
    m.0
}

/// One whole message from the front of the buffer, and how long it was.
pub fn cut(b: &[u8]) -> Result<Option<(Msg, usize)>> {
    if b.len() < 16 { return Ok(None); }
    if b[0] != b'l' || b[3] != 1 { return Err(bad("not a message we can read")); }
    let mut g = Get { b, at: 4 };
    let (body, serial, fields) = (g.u32().unwrap() as usize, g.u32().unwrap(), g.u32().unwrap() as usize);
    if body > MOST || fields > MOST { return Err(bad("message too long")); }
    let start = (16 + fields).div_ceil(8) * 8;
    if b.len() < start + body { return Ok(None); }
    let mut m = Msg { kind: b[1], serial, body: b[start..start + body].to_vec(), ..Default::default() };
    let mut g = Get { b: &b[..16 + fields], at: 16 };
    while g.at < 16 + fields {
        g.align(8);
        let Some(code) = g.u8() else { break };
        let v = match g.sig().ok_or_else(|| bad("header"))?.as_str() {
            "s" | "o" => g.str(), "g" => g.sig(),
            "u" => { let n = g.u32().ok_or_else(|| bad("header"))?; if code == 5 { m.reply_to = n; } Some(String::new()) }
            _ => return Err(bad("header")),
        }.ok_or_else(|| bad("header"))?;
        match code { 1 => m.path = v, 2 => m.iface = v, 3 => m.member = v, 7 => m.sender = v, 8 => m.sig = v, _ => {} }
    }
    Ok(Some((m, start + body)))
}

impl Bus {
    pub fn session() -> Result<Bus> {
        match std::env::var("DBUS_SESSION_BUS_ADDRESS") {
            Ok(a) if !a.is_empty() => Bus::open(&a),
            _ => Bus::open(&format!("unix:path=/run/user/{}/bus", unsafe { libc::getuid() })),
        }
    }
    pub fn system() -> Result<Bus> { Bus::open("unix:path=/run/dbus/system_bus_socket") }
    pub fn open(address: &str) -> Result<Bus> {
        for a in address.split(';') {
            let Some(rest) = a.strip_prefix("unix:") else { continue };
            for kv in rest.split(',') {
                let s = match kv.split_once('=') {
                    Some(("path", p)) => UnixStream::connect(p),
                    Some(("abstract", p)) => SocketAddr::from_abstract_name(p).and_then(|a| UnixStream::connect_addr(&a)),
                    _ => continue,
                };
                if let Ok(s) = s { return Bus::greet(s); }
            }
        }
        Err(ErrorKind::NotFound.into())
    }
    fn greet(mut s: UnixStream) -> Result<Bus> {
        s.set_read_timeout(Some(Duration::from_secs(2)))?;
        s.set_write_timeout(Some(Duration::from_secs(2)))?;
        let uid: String = unsafe { libc::getuid() }.to_string().bytes().map(|b| format!("{b:02x}")).collect();
        write!(s, "\0AUTH EXTERNAL {uid}\r\n")?;
        let (mut line, mut b) = (Vec::new(), [0u8]);
        while !line.ends_with(b"\r\n") && line.len() < 500 { if s.read(&mut b)? == 0 { return Err(bad("closed")); } line.push(b[0]); }
        if !line.starts_with(b"OK ") { return Err(bad("refused")); }
        s.write_all(b"BEGIN\r\n")?;
        let mut bus = Bus { s, serial: 0, buf: Vec::new(), inbox: VecDeque::new() };
        bus.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "Hello", &[])?;
        Ok(bus)
    }
    /// True when the name is ours alone.
    pub fn own(&mut self, name: &str) -> bool {
        // RequestName(s, u): the one call here that needs a number.
        self.serial += 1;
        let serial = self.serial;
        let mut body = Put::default(); body.str(name); body.u32(4);
        let m = whole(1, serial, &[(1, "o", "/org/freedesktop/DBus"), (2, "s", "org.freedesktop.DBus"), (3, "s", "RequestName"), (6, "s", "org.freedesktop.DBus")], 0, "su", &body);
        self.s.write_all(&m).and_then(|_| self.answer(serial)).ok().and_then(|m| Get::new(&m.body).u32()) == Some(1)
    }
    /// A call with strings for arguments; waits at most two seconds for the answer.
    pub fn call(&mut self, dest: &str, path: &str, iface: &str, member: &str, args: &[&str]) -> Result<Msg> {
        let n = self.send(dest, path, iface, member, args)?;
        self.answer(n)
    }
    /// The same without waiting; the answer comes with poll().
    pub fn send(&mut self, dest: &str, path: &str, iface: &str, member: &str, args: &[&str]) -> Result<u32> {
        self.serial += 1;
        self.s.write_all(&message(1, self.serial, &[(1, "o", path), (2, "s", iface), (3, "s", member), (6, "s", dest)], 0, args))?;
        Ok(self.serial)
    }
    fn answer(&mut self, serial: u32) -> Result<Msg> {
        let until = Instant::now() + Duration::from_secs(2);
        let mut aside = VecDeque::new();
        let r = loop {
            match self.next() {
                Err(e) => break Err(e),
                Ok(Some(m)) if m.reply_to == serial && m.kind == 2 => break Ok(m),
                Ok(Some(m)) if m.reply_to == serial && m.kind == 3 => break Err(Error::other(Get::new(&m.body).str().unwrap_or_default())),
                Ok(Some(m)) => aside.push_back(m),
                Ok(None) => { let left = until.saturating_duration_since(Instant::now()); if left.is_zero() { break Err(ErrorKind::TimedOut.into()); } self.fill(Some(left))?; }
            }
        };
        aside.append(&mut self.inbox); self.inbox = aside;
        r
    }
    pub fn reply(&mut self, m: &Msg) -> Result<()> {
        self.serial += 1;
        let n = self.serial;
        self.s.write_all(&message(2, n, &[(6, "s", &m.sender)], m.serial, &["ok"]))
    }
    /// An answer to m with the values in body.
    pub fn answer_with(&mut self, m: &Msg, sig: &str, body: &Put) -> Result<()> {
        self.serial += 1;
        self.s.write_all(&whole(2, self.serial, &[(6, "s", &m.sender)], m.serial, sig, body))
    }
    pub fn refuse(&mut self, m: &Msg, name: &str) -> Result<()> {
        self.serial += 1;
        self.s.write_all(&message(3, self.serial, &[(4, "s", name), (6, "s", &m.sender)], m.serial, &[name]))
    }
    /// A word to everybody who listens for it.
    pub fn signal(&mut self, path: &str, iface: &str, member: &str, sig: &str, body: &Put) -> Result<()> {
        self.serial += 1;
        self.s.write_all(&whole(4, self.serial, &[(1, "o", path), (2, "s", iface), (3, "s", member)], 0, sig, body))
    }
    /// An answer with one number: only the stand-in for KWin in the tests needs it.
    #[doc(hidden)]
    pub fn reply_number(&mut self, m: &Msg, v: i32) -> Result<()> {
        self.serial += 1;
        let mut b = message(2, self.serial, &[(6, "s", &m.sender), (8, "g", "i")], m.serial, &[]);
        b[4..8].copy_from_slice(&4u32.to_le_bytes());
        b.extend(v.to_le_bytes());
        self.s.write_all(&b)
    }
    fn fill(&mut self, wait: Option<Duration>) -> Result<()> {
        let mut b = [0u8; 8192];
        let r = match wait {
            Some(t) => { self.s.set_read_timeout(Some(t.max(Duration::from_millis(1))))?; self.s.read(&mut b) }
            None => { self.s.set_nonblocking(true)?; let r = self.s.read(&mut b); self.s.set_nonblocking(false)?; r }
        };
        match r {
            Ok(0) => Err(ErrorKind::ConnectionAborted.into()),
            Ok(n) => { self.buf.extend(&b[..n]); if self.buf.len() > 2 * MOST { return Err(bad("too much")); } Ok(()) }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => Ok(()),
            Err(e) => Err(e),
        }
    }
    fn next(&mut self) -> Result<Option<Msg>> {
        Ok(cut(&self.buf)?.map(|(m, n)| { self.buf.drain(..n); m }))
    }
    /// What has arrived, without waiting.
    pub fn poll(&mut self) -> Result<Vec<Msg>> {
        self.fill(None)?;
        while let Some(m) = self.next()? { self.inbox.push_back(m); }
        Ok(self.inbox.drain(..).collect())
    }
    pub fn waiting(&self) -> bool { !self.inbox.is_empty() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let b = message(1, 7, &[(1, "o", "/Dot"), (2, "s", "a.b"), (3, "s", "Look"), (6, "s", "x.y")], 0, &["hello", "you"]);
        let (m, n) = cut(&b).unwrap().unwrap();
        assert_eq!((n, m.serial, m.path.as_str(), m.member.as_str(), m.sig.as_str()), (b.len(), 7, "/Dot", "Look", "ss"));
        let mut g = Get::new(&m.body);
        assert_eq!((g.str().as_deref(), g.str().as_deref(), g.str()), (Some("hello"), Some("you"), None));
        assert!(cut(&b[..b.len() - 1]).unwrap().is_none());
    }
    #[test]
    fn broken_messages_do_no_harm() {
        let good = message(1, 7, &[(1, "o", "/Dot"), (3, "s", "Look")], 0, &["hello"]);
        let mut a = 9u32;
        for _ in 0..20000 {
            let mut b = good.clone();
            for _ in 0..3 { a = a.wrapping_mul(1664525).wrapping_add(1013904223); let i = (a >> 8) as usize % b.len(); b[i] = (a >> 24) as u8; }
            if let Ok(Some((m, _))) = cut(&b) { let mut g = Get::new(&m.body); while g.str().is_some() {} }
        }
    }
}
