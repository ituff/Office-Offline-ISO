//! Regression test against the legacy 4.1 GB staging tree (acceptance for
//! development plan task 1.7). Heavy: builds a 4.1 GB image, so it is
//! `#[ignore]`d and run explicitly:
//!
//! `cargo test -p officeiso-iso --release --test big_dir -- --ignored`
//!
//! Ground truth: `2024/iso_root` (build 16.0.17932.20910) produced
//! `Office_LTSC_2024_16.0.17932.20910.iso` with the legacy C# IsoBuilder
//! (IMAPI2, UDF, FreeMediaBlocks 25_000_000, volume `OLTSC2024`).

use std::path::Path;

const SOURCE_DIR: &str = "../../../2024/iso_root";
const LEGACY_ISO: &str = "../../../2024/Office_LTSC_2024_16.0.17932.20910.iso";

#[test]
#[ignore = "builds a 4.1 GB image; run explicitly with --ignored"]
fn iso_root_matches_legacy_byte_size() {
    let source = Path::new(SOURCE_DIR);
    let legacy = Path::new(LEGACY_ISO);
    if !source.is_dir() || !legacy.is_file() {
        // The legacy data lives outside the repo tree; skip politely when a
        // checkout does not carry it.
        eprintln!("skipping: legacy data not found next to the workspace");
        return;
    }
    let expected = std::fs::metadata(legacy).unwrap().len();

    let output = std::env::temp_dir().join("officeiso-big-dir.iso");
    let mut last_reported = 0u64;
    let mut callback = |progress: officeiso_iso::IsoProgress| {
        if progress.written_bytes / (1024 * 1024 * 1024) != last_reported / (1024 * 1024 * 1024) {
            eprintln!(
                "  ... {} GiB",
                progress.written_bytes / (1024 * 1024 * 1024)
            );
            last_reported = progress.written_bytes;
        }
        Ok(())
    };
    let started = std::time::Instant::now();
    let written = officeiso_iso::build_iso(source, &output, "OLTSC2024", &mut callback)
        .expect("build from iso_root");
    let elapsed = started.elapsed();
    eprintln!("built {written} bytes in {elapsed:.1?}");

    assert_eq!(
        written, expected,
        "output must have exactly the legacy builder's byte size"
    );
    let _ = std::fs::remove_file(&output);
}
