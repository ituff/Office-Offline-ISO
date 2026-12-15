//! Manual probe for the self-update path: checks GitHub, optionally
//! downloads the builder asset through the mirror and verifies it.
//!
//! Usage: cargo run -p officeiso-builder --example update-probe -- [download]

use officeiso_builder::update::{self, DownloadEvent};

fn main() {
    println!("current: {}", update::CURRENT_VERSION);
    let release = match update::check_latest() {
        Ok(release) => release,
        Err(error) => {
            eprintln!("check failed: {error}");
            std::process::exit(1);
        }
    };
    println!(
        "latest: tag={} version={} prerelease={} published={} name={}",
        release.tag, release.version, release.prerelease, release.published_at, release.name
    );
    println!("html: {}", release.html_url);
    println!(
        "newer: {}",
        update::is_newer(&release.version, update::CURRENT_VERSION)
    );
    if !std::env::args().any(|arg| arg == "download") {
        return;
    }
    let dest = std::env::temp_dir().join("officeiso-update-probe");
    let mut last = 0u64;
    let result = update::download_release(&release, true, &dest, |event| match event {
        DownloadEvent::Stage(stage) => println!("stage: {stage}"),
        DownloadEvent::Progress(percent) => {
            if percent / 10 != last {
                last = percent / 10;
                println!("progress: {percent}%");
            }
        }
    });
    match result {
        Ok(downloaded) => {
            println!(
                "downloaded: {} ({} bytes, verified={})",
                downloaded.path.display(),
                std::fs::metadata(&downloaded.path)
                    .map(|meta| meta.len())
                    .unwrap_or(0),
                downloaded.verified
            );
        }
        Err(error) => {
            eprintln!("download failed: {error}");
            std::process::exit(1);
        }
    }
}
