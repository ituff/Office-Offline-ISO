//! Development helper: build a UDF ISO from a directory.
//! Usage: cargo run -p officeiso-iso --release --example make-iso -- <source-dir> <output.iso> [volume]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: make-iso <source-dir> <output.iso> [volume]");
        std::process::exit(2);
    }
    let source = std::path::Path::new(&args[1]);
    let output = std::path::Path::new(&args[2]);
    let volume = args.get(3).map(String::as_str).unwrap_or("ANSWER");
    let started = std::time::Instant::now();
    let mut last = 0u64;
    let mut progress = |p: officeiso_iso::IsoProgress| {
        if p.written_bytes / (1024 * 1024) != last / (1024 * 1024) {
            eprintln!("  ... {} MB", p.written_bytes / (1024 * 1024));
            last = p.written_bytes;
        }
        Ok(())
    };
    let written =
        officeiso_iso::build_iso(source, output, volume, &mut progress).expect("build_iso failed");
    println!(
        "{} bytes in {:.1?} -> {}",
        written,
        started.elapsed(),
        output.display()
    );
}
