//! Pretends to be RPC Studio: cargo run --example say -- connected kind=d2 signal=80
//! The connection stays open for the given seconds (default 20), because hanging up means the device is gone.
use std::io::Write;
fn main() -> std::io::Result<()> {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let stay = match words.first().and_then(|w| w.parse::<u64>().ok()) { Some(n) => { words.remove(0); n } None => 20 };
    if words.is_empty() { words = vec!["connected".into(), "kind=d2".into(), "signal=80".into()]; }
    let mut s = desk::link::talk()?;
    writeln!(s, "DOT/1 {}", words.join(" "))?;
    std::thread::sleep(std::time::Duration::from_secs(stay));
    writeln!(s, "DOT/1 gone kind=d2")
}
