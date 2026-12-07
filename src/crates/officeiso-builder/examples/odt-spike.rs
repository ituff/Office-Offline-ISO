//! Development spike for development plan task 0.6 (R-05): run
//! `setup.exe /download` silently and observe progress, exit codes,
//! elevation requirements and cancel residue.
//!
//!   cargo run -p officeiso-builder --release --example odt-spike -- \
//!     --odt <setup.exe path> --channel PerpetualVL2024 \
//!     --build 16.0.17932.21140 --arch x64 --langs zh-cn,en-us [--cancel-after 30]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

fn parse_args() -> (
    PathBuf,
    String,
    Option<String>,
    String,
    Vec<String>,
    Option<u64>,
) {
    let mut odt = None;
    let mut channel = "PerpetualVL2024".to_string();
    let mut build = None;
    let mut arch = "x64".to_string();
    let mut langs: Vec<String> = vec!["zh-cn".into(), "en-us".into()];
    let mut cancel_after = None;
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--odt" => odt = Some(PathBuf::from(iter.next().expect("value"))),
            "--channel" => channel = iter.next().expect("value"),
            "--build" => build = Some(iter.next().expect("value")),
            "--arch" => arch = iter.next().expect("value"),
            "--langs" => {
                langs = iter
                    .next()
                    .expect("value")
                    .split(',')
                    .map(str::to_string)
                    .collect()
            }
            "--cancel-after" => {
                cancel_after = Some(iter.next().expect("value").parse().expect("secs"))
            }
            other => panic!("unknown arg {other}"),
        }
    }
    (
        odt.expect("--odt is required"),
        channel,
        build,
        arch,
        langs,
        cancel_after,
    )
}

fn dir_bytes(path: &Path) -> u64 {
    let mut total = 0;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let meta = entry.metadata().expect("metadata");
            if meta.is_dir() {
                total += dir_bytes(&entry.path());
            } else {
                total += meta.len();
            }
        }
    }
    total
}

fn main() {
    let (odt, channel, build, arch, langs, cancel_after) = parse_args();
    let base = std::env::var("LOCALAPPDATA").unwrap();
    let cache = PathBuf::from(&base)
        .join("OfficeIsoBuilder")
        .join("cache")
        .join(&channel)
        .join(build.clone().unwrap_or_else(|| "latest".into()))
        .join(&arch);
    std::fs::create_dir_all(&cache).expect("create cache dir");

    let architecture = match arch.as_str() {
        "x64" => officeiso_core::manifest::Architecture::X64,
        _ => officeiso_core::manifest::Architecture::X86,
    };
    let product_ids = vec![
        "ProPlus2024Volume".to_string(),
        "Standard2024Volume".to_string(),
        "VisioPro2024Volume".to_string(),
        "VisioStd2024Volume".to_string(),
        "ProjectPro2024Volume".to_string(),
        "ProjectStd2024Volume".to_string(),
    ];
    let xml = officeiso_core::odt_config::download_config_xml(
        &officeiso_core::odt_config::DownloadInput {
            architecture,
            channel: &channel,
            version: build.as_deref(),
            source_path: &cache.to_string_lossy(),
            product_ids: &product_ids,
            languages: &langs,
        },
    );
    let config_path = cache.join("download-spike.xml");
    std::fs::write(&config_path, &xml).expect("write config");
    println!("config written:\n{xml}");

    let before = dir_bytes(&cache);
    println!("cache before: {before} B");
    let started = Instant::now();
    let mut child = Command::new(&odt)
        .args(["/download", &config_path.to_string_lossy()])
        .current_dir(&cache)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn ODT");

    let mut last_bytes = before;
    let mut last_instant = started;
    let mut last_file = String::new();
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let cancel_due =
            cancel_after.is_some_and(|secs| started.elapsed() >= Duration::from_secs(secs));
        if cancel_due {
            println!("cancelling...");
            let _ = child.kill();
            let _ = child.wait();
            let after = dir_bytes(&cache);
            println!(
                "CANCELLED: exit via kill, cache now {after} B (+{} B in {} s)",
                after - before,
                started.elapsed().as_secs()
            );
            let _ = std::fs::remove_file(&config_path);
            return;
        }
        let now = dir_bytes(&cache);
        let delta = now.saturating_sub(last_bytes);
        let elapsed = started.elapsed().as_secs_f64();
        if now != last_bytes {
            let speed = delta as f64 / last_instant.elapsed().as_secs_f64().max(0.001);
            // newest file in Office\Data
            if let Ok(entries) = std::fs::read_dir(cache.join("Office").join("Data")) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name != last_file {
                        println!("[{elapsed:6.1}s] new file: {name}");
                        last_file = name;
                    }
                }
            }
            println!(
                "[{elapsed:6.1}s] {now} B ({:.1} MB/s)",
                speed / 1024.0 / 1024.0
            );
            last_bytes = now;
            last_instant = Instant::now();
        }
        if let Some(status) = child.try_wait().expect("try_wait") {
            println!(
                "ODT exited after {:.1}s with code {:?}",
                elapsed,
                status.code()
            );
            break;
        }
    }
    let after = dir_bytes(&cache);
    println!("cache after: {after} B (+{} B)", after - before);
    let _ = std::fs::remove_file(&config_path);
}
