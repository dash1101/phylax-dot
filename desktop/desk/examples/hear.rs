//! Listens where Dot listens, with the same code, and prints what arrives: cargo run -p desk --example hear
fn main() -> std::io::Result<()> {
    let (out, heard) = std::sync::mpsc::channel();
    desk::link::listen(out, std::sync::Arc::new(|| {}))?;
    println!("listening at {}", desk::link::place().map(|p| p.display().to_string()).unwrap_or_default());
    let mut d = desk::Devices::default();
    for (from, m) in heard {
        println!("connection {from}: {m:?}");
        let before = d.any();
        d.take(from, m);
        if d.any() != before { println!("  -> {}", if d.any() { "he lights up and goes to the window" } else { "his light goes out" }); }
    }
    Ok(())
}
