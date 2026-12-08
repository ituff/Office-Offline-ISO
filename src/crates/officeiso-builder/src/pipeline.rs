//! Build pipeline (DESIGN 8.3-8.9): ODT acquisition, version resolution,
//! per-architecture downloads, staging with hard links, manifest emission,
//! ISO creation and SHA-256. Runs on a background task; every step reports
//! through the callback.

use crate::ui::PipelineInput;
use officeiso_core::catalog;
use officeiso_core::manifest::{self, Architecture, ManifestInput, ProductInput};
use officeiso_core::{LocalizedText, UiLanguage, i18n};
use officeiso_iso::{IsoProgress, build_iso};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Latest ODT build (Microsoft requires the newest one).
const ODT_URL: &str = "https://officecdn.microsoft.com/pr/wsus/setup.exe";

/// Cancellation flag shared between the UI and the pipeline.
#[derive(Clone, Default)]
pub struct Cancel(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Cancel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

pub struct Outcome {
    pub iso_path: PathBuf,
    pub sha256: String,
    pub bytes: u64,
}

pub enum Failure {
    Message(String),
    /// Reserved for the cancel button on the progress page.
    #[allow(dead_code)]
    Cancelled,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Message(m) => write!(f, "{m}"),
            Failure::Cancelled => write!(f, "cancelled"),
        }
    }
}

/// A pipeline event. The UI turns `Step` into the progress page's step
/// list and `Detail` into its log box.
pub enum Event {
    Step { index: usize, text: String },
    Detail(String),
    Fraction(f32),
}

/// Number of steps the progress page renders.
pub const STEP_COUNT: usize = 7;

type Report<'a> = dyn FnMut(Event) -> Result<(), Failure> + 'a;

fn cache_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("OfficeIsoBuilder")
}

fn arch_dir(arch: Architecture) -> &'static str {
    match arch {
        Architecture::X64 => "x64",
        Architecture::X86 => "x86",
    }
}

fn tree_bytes(path: &Path) -> u64 {
    let mut total = 0;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            match entry.metadata() {
                Ok(meta) if meta.is_dir() => total += tree_bytes(&entry.path()),
                Ok(meta) => total += meta.len(),
                Err(_) => {}
            }
        }
    }
    total
}

/// Runs the whole pipeline. `report` receives human-readable status lines.
pub fn run(
    builder: &PipelineInput,
    cancel: &Cancel,
    report: &mut Report<'_>,
) -> Result<Outcome, Failure> {
    let language = builder.language;
    let channel = catalog::version_by_year(builder.ltsc_year)
        .map(|v| v.channel)
        .unwrap_or("PerpetualVL2024");
    let cache = if builder.cache_dir.trim().is_empty() {
        cache_root()
    } else {
        PathBuf::from(builder.cache_dir.trim())
    };

    // 0. Embedded installers must be real binaries (build.ps1 embeds them;
    //    a plain `cargo build` leaves placeholders — never ship those).
    for (name, bytes) in [
        ("OfficeInstaller.exe", crate::INSTALLER_X86),
        ("OfficeInstaller64.exe", crate::INSTALLER_X64),
    ] {
        if bytes.len() < 1024 || &bytes[..2] != b"MZ" {
            return Err(Failure::Message(i18n::text(
                language,
                &format!("嵌入的 {name} 不是有效程序(占位文件);请用 build.ps1 构建制作端"),
                &format!(
                    "The embedded {name} is not a valid program (placeholder); build the builder with build.ps1"
                ),
                &format!(
                    "埋め込まれた {name} は有効なプログラムではありません（プレースホルダー）。build.ps1 で作成ツールをビルドしてください"
                ),
            )));
        }
    }

    // 1. ODT acquisition (DESIGN 8.3).
    report(Event::Step {
        index: 0,
        text: i18n::text(language, "获取 ODT", "Fetch ODT", "ODT を取得"),
    })?;
    let odt = ensure_odt(&cache, language, report)?;
    if !verify_signature(&odt) {
        return Err(Failure::Message(i18n::text(
            language,
            "ODT 签名校验失败,拒绝使用该文件",
            "ODT signature check failed; the file is refused",
            "ODT の署名検証に失敗したため、このファイルは使用しません",
        )));
    }
    match signer_display_name(&odt) {
        Some(name) if name.to_ascii_lowercase().contains("microsoft") => {
            report(Event::Detail(i18n::text(
                language,
                &format!("ODT 签名校验通过(签名者: {name})"),
                &format!("ODT signature verified (signer: {name})"),
                &format!("ODT の署名を検証しました（署名者: {name}）"),
            )))?;
        }
        Some(name) => {
            return Err(Failure::Message(i18n::text(
                language,
                &format!("ODT 签名者不是微软({name}),拒绝使用"),
                &format!("The ODT signer is not Microsoft ({name}); refused"),
                &format!(
                    "ODT の署名者が Microsoft ではありません（{name}）。このファイルは使用しません"
                ),
            )));
        }
        None => {
            // Chain trust already passed; a missing subject name is
            // unusual but not a reason to block the build.
            report(Event::Detail(i18n::text(
                language,
                "ODT 签名校验通过(未能读取签名者名称)",
                "ODT signature verified (signer name unavailable)",
                "ODT の署名を検証しました（署名者名を取得できません）",
            )))?;
        }
    }
    let odt_version = file_version(&odt).unwrap_or_else(|| "unknown".into());
    report(Event::Detail(i18n::text(
        language,
        &format!("ODT 就绪: {} (版本 {odt_version})", odt.display()),
        &format!("ODT ready: {} (version {odt_version})", odt.display()),
        &format!(
            "ODT の準備完了: {}（バージョン {odt_version}）",
            odt.display()
        ),
    )))?;

    // 2. Build resolution (DESIGN 8.4).
    report(Event::Step {
        index: 1,
        text: i18n::text(language, "解析 build", "Resolve build", "ビルドを解決"),
    })?;
    // Selected products must exist in the catalog for this LTSC year;
    // otherwise the manifest would silently lose its Products section.
    for product in &builder.products {
        let known = catalog::products_for_year(builder.ltsc_year)
            .iter()
            .any(|p| p.id == product);
        if !known {
            return Err(Failure::Message(i18n::text(
                language,
                &format!(
                    "产品 {product} 不属于 LTSC {}(请检查选择)",
                    builder.ltsc_year
                ),
                &format!(
                    "Product {product} does not belong to LTSC {} (check the selection)",
                    builder.ltsc_year
                ),
                &format!(
                    "製品 {product} は LTSC {} に含まれません（選択を確認してください）",
                    builder.ltsc_year
                ),
            )));
        }
    }
    let build = if builder.build.trim().is_empty() {
        match latest_build(channel) {
            Some(build) => {
                report(Event::Detail(i18n::text(
                    language,
                    &format!("最新 build: {build}"),
                    &format!("Latest build: {build}"),
                    &format!("最新ビルド: {build}"),
                )))?;
                build
            }
            None => {
                report(Event::Detail(i18n::text(
                    language,
                    "版本接口不可用,使用“最新”模式(下载配置不写 Version)",
                    "Release API unavailable; using “latest” (no Version in the download config)",
                    "リリース API を利用できないため「最新」モードを使用します（ダウンロード構成に Version を書きません）",
                )))?;
                String::new()
            }
        }
    } else {
        builder.build.trim().to_string()
    };

    // 3. Downloads per architecture (DESIGN 8.5).
    let cache_build = if build.is_empty() {
        "latest"
    } else {
        build.as_str()
    };
    for arch in &builder.architectures {
        let source = cache
            .join("cache")
            .join(channel)
            .join(cache_build)
            .join(arch_dir(*arch));
        std::fs::create_dir_all(&source).map_err(|e| io_failure(language, e))?;
        let before = tree_bytes(&source);
        let product_ids: Vec<String> = builder.products.clone();
        let languages: Vec<String> = builder.languages.clone();
        let version_opt = if build.is_empty() {
            None
        } else {
            Some(build.as_str())
        };
        let xml = officeiso_core::odt_config::download_config_xml(
            &officeiso_core::odt_config::DownloadInput {
                architecture: *arch,
                channel,
                version: version_opt,
                source_path: &source.to_string_lossy(),
                product_ids: &product_ids,
                languages: &languages,
            },
        );
        let config = source.join("download.xml");
        std::fs::write(&config, xml).map_err(|e| io_failure(language, e))?;
        report(Event::Step {
            index: 2,
            text: i18n::text(
                language,
                &format!("下载 {} 位安装文件", arch.id()),
                &format!("Downloading the {} payload", arch.id()),
                &format!("{} ビットのペイロードをダウンロード中", arch.id()),
            ),
        })?;
        let mut child = std::process::Command::new(&odt)
            .arg("/download")
            .arg(&config)
            .current_dir(&source)
            .spawn()
            .map_err(|e| io_failure(language, e))?;
        // Progress: poll cache bytes every 500 ms.
        let mut last_report = std::time::Instant::now();
        loop {
            match child.try_wait().map_err(|e| io_failure(language, e))? {
                Some(status) => {
                    let code = status.code().unwrap_or(-1);
                    if code != 0 {
                        return Err(Failure::Message(i18n::text(
                            language,
                            &format!(
                                "ODT 下载失败,退出码 {code}(退出码 32 = 文件仍被占用,请稍后重试)"
                            ),
                            &format!(
                                "ODT download failed with exit code {code} (32 = file still in use; retry later)"
                            ),
                            &format!(
                                "ODT のダウンロードに失敗しました（終了コード {code}）。32 はファイルが使用中です。しばらくしてから再試行してください"
                            ),
                        )));
                    }
                    break;
                }
                None => {
                    if cancel.is_cancelled() {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(Failure::Cancelled);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    if last_report.elapsed() >= std::time::Duration::from_secs(2) {
                        last_report = std::time::Instant::now();
                        let now = tree_bytes(&source);
                        report(Event::Detail(i18n::text(
                            language,
                            &format!("{} 已下载 {:.2} GB", arch.id(), now as f64 / 1e9),
                            &format!("{}: {:.2} GB downloaded", arch.id(), now as f64 / 1e9),
                            &format!("{}: {:.2} GB ダウンロード済み", arch.id(), now as f64 / 1e9),
                        )))?;
                    }
                }
            }
        }
        let after = tree_bytes(&source);
        report(Event::Detail(i18n::text(
            language,
            &format!(
                "{} 下载完成: +{:.2} GB(缓存共 {:.2} GB)",
                arch.id(),
                (after - before) as f64 / 1e9,
                after as f64 / 1e9
            ),
            &format!(
                "{} download finished: +{:.2} GB (cache now {:.2} GB)",
                arch.id(),
                (after - before) as f64 / 1e9,
                after as f64 / 1e9
            ),
            &format!(
                "{} のダウンロード完了: +{:.2} GB（キャッシュ合計 {:.2} GB）",
                arch.id(),
                (after - before) as f64 / 1e9,
                after as f64 / 1e9
            ),
        )))?;
        // The version descriptor cab names the build when "latest" was used.
        if build.is_empty()
            && let Some(actual) = detect_cached_build(&source)
        {
            report(Event::Detail(i18n::text(
                language,
                &format!("实际下载的 build: {actual}"),
                &format!("Build actually downloaded: {actual}"),
                &format!("実際にダウンロードしたビルド: {actual}"),
            )))?;
        }
    }
    let effective_build = if build.is_empty() {
        builder
            .architectures
            .iter()
            .find_map(|arch| {
                detect_cached_build(
                    &cache
                        .join("cache")
                        .join(channel)
                        .join(cache_build)
                        .join(arch_dir(*arch)),
                )
            })
            .ok_or_else(|| {
                Failure::Message(i18n::text(
                    language,
                    "无法确定下载的 build",
                    "Cannot determine the downloaded build",
                    "ダウンロードしたビルドを特定できません",
                ))
            })?
    } else {
        build.clone()
    };

    // 4. Staging (DESIGN 8.7).
    report(Event::Step {
        index: 3,
        text: i18n::text(
            language,
            "暂存文件",
            "Stage files",
            "ファイルをステージング",
        ),
    })?;
    let staging = cache.join("staging").join(format!(
        "build-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    ));
    if staging.exists() {
        std::fs::remove_dir_all(&staging).map_err(|e| io_failure(language, e))?;
    }
    std::fs::create_dir_all(staging.join("Office\\Data")).map_err(|e| io_failure(language, e))?;
    std::fs::copy(&odt, staging.join("setup.exe")).map_err(|e| io_failure(language, e))?;
    std::fs::write(staging.join("OfficeInstaller.exe"), crate::INSTALLER_X86)
        .map_err(|e| io_failure(language, e))?;
    std::fs::write(staging.join("OfficeInstaller64.exe"), crate::INSTALLER_X64)
        .map_err(|e| io_failure(language, e))?;
    std::fs::write(staging.join("qr.jpg"), crate::QR_JPG).map_err(|e| io_failure(language, e))?;
    std::fs::write(staging.join("LICENSE.txt"), crate::LICENSE_TXT)
        .map_err(|e| io_failure(language, e))?;
    std::fs::write(staging.join("Office.ico"), crate::ICON_ICO)
        .map_err(|e| io_failure(language, e))?;
    std::fs::write(
        staging.join("autorun.inf"),
        format!(
            "[autorun]\r\nopen=OfficeInstaller.exe\r\nicon=Office.ico\r\nlabel={}\r\n",
            builder.volume_label
        ),
    )
    .map_err(|e| io_failure(language, e))?;
    // Version descriptor cabs sit at Office\Data root; content goes into the
    // per-build subdirectory (DESIGN 5, measured 2026-12-07).
    for arch in &builder.architectures {
        let source = cache
            .join("cache")
            .join(channel)
            .join(cache_build)
            .join(arch_dir(*arch))
            .join("Office\\Data");
        if let Ok(entries) = std::fs::read_dir(&source) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("cab"))
                {
                    link_or_copy(&path, &staging.join("Office\\Data").join(entry.file_name()))
                        .map_err(|e| io_failure(language, e))?;
                }
            }
        }
        let data_dir = source.join(&effective_build);
        if data_dir.is_dir() {
            link_tree(
                &data_dir,
                &staging.join("Office\\Data").join(&effective_build),
            )
            .map_err(|e| io_failure(language, e))?;
        }
    }

    // 5. Manifest (DESIGN 6).
    report(Event::Step {
        index: 4,
        text: i18n::text(language, "生成清单", "Write manifest", "マニフェストを生成"),
    })?;
    let manifest_xml = render_manifest(builder, channel, &effective_build, &odt_version);
    std::fs::write(staging.join("manifest.xml"), manifest_xml)
        .map_err(|e| io_failure(language, e))?;

    // 6. ISO (DESIGN 8.7/8.8).
    let output_dir = PathBuf::from(&builder.output_dir);
    std::fs::create_dir_all(&output_dir).map_err(|e| io_failure(language, e))?;
    let file_name = if builder.output_name.trim().is_empty() {
        format!(
            "Office_LTSC_{}_{}_{}langs_{}.iso",
            builder.ltsc_year,
            builder
                .architectures
                .iter()
                .map(|a| if *a == Architecture::X64 {
                    "x64"
                } else {
                    "x86"
                })
                .collect::<Vec<_>>()
                .join("+"),
            builder.languages.len(),
            effective_build
        )
    } else {
        builder.output_name.trim().to_string()
    };
    let iso_path = output_dir.join(&file_name);
    let staging_bytes = tree_bytes(&staging);
    report(Event::Step {
        index: 5,
        text: i18n::text(language, "写入 ISO", "Write ISO", "ISO を書き込み"),
    })?;
    report(Event::Detail(i18n::text(
        language,
        &format!("输出: {}", iso_path.display()),
        &format!("Output: {}", iso_path.display()),
        &format!("出力: {}", iso_path.display()),
    )))?;
    let started = std::time::Instant::now();
    let mut last_report = std::time::Instant::now();
    let written = build_iso(
        &staging,
        &iso_path,
        &builder.volume_label,
        &mut |progress: IsoProgress| {
            if cancel.is_cancelled() {
                return Err(officeiso_iso::IsoError::Cancelled);
            }
            if last_report.elapsed() >= std::time::Duration::from_secs(2) {
                last_report = std::time::Instant::now();
                let _ = report(Event::Fraction(
                    (progress.written_bytes as f64 / staging_bytes.max(1) as f64) as f32,
                ));
            }
            Ok(())
        },
    )
    .map_err(|error| match error {
        officeiso_iso::IsoError::Cancelled => {
            let _ = std::fs::remove_file(&iso_path);
            let _ = std::fs::remove_dir_all(&staging);
            Failure::Cancelled
        }
        other => Failure::Message(i18n::text(
            language,
            &format!("ISO 写入失败: {other}"),
            &format!("ISO write failed: {other}"),
            &format!("ISO の書き込みに失敗: {other}"),
        )),
    })?;
    report(Event::Detail(i18n::text(
        language,
        &format!(
            "ISO 完成: {:.2} GB,用时 {:.1} 秒",
            written as f64 / 1e9,
            started.elapsed().as_secs_f64()
        ),
        &format!(
            "ISO finished: {:.2} GB in {:.1} s",
            written as f64 / 1e9,
            started.elapsed().as_secs_f64()
        ),
        &format!(
            "ISO 完成: {:.2} GB、所要 {:.1} 秒",
            written as f64 / 1e9,
            started.elapsed().as_secs_f64()
        ),
    )))?;

    // 7. SHA-256 (DESIGN 8.8).
    report(Event::Step {
        index: 6,
        text: i18n::text(language, "计算 SHA-256", "Hash the ISO", "SHA-256 を計算"),
    })?;
    let hash = sha256_file(&iso_path).map_err(|e| io_failure(language, e))?;
    std::fs::write(
        iso_path.with_extension("iso.sha256"),
        format!("{hash} *{file_name}\r\n"),
    )
    .map_err(|e| io_failure(language, e))?;

    // 8. Drop staging (links only; the cache survives).
    let _ = std::fs::remove_dir_all(&staging);

    Ok(Outcome {
        iso_path,
        sha256: hash,
        bytes: written,
    })
}

fn io_failure(language: UiLanguage, error: std::io::Error) -> Failure {
    Failure::Message(i18n::text(
        language,
        &format!("文件操作失败: {error}"),
        &format!("File operation failed: {error}"),
        &format!("ファイル操作に失敗: {error}"),
    ))
}

fn odt_failure(language: UiLanguage, error: reqwest::Error) -> Failure {
    Failure::Message(i18n::text(
        language,
        &format!("ODT 下载失败: {error}"),
        &format!("ODT download failed: {error}"),
        &format!("ODT のダウンロードに失敗: {error}"),
    ))
}

/// Ensures `cache/odt/setup.exe` exists, downloading from the official URL
/// when absent. Existing files are reused (DESIGN 8.3 allows offline reuse).
fn ensure_odt(
    cache: &Path,
    language: UiLanguage,
    report: &mut Report<'_>,
) -> Result<PathBuf, Failure> {
    let dir = cache.join("odt");
    let target = dir.join("setup.exe");
    if target.is_file() && std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0) > 1_000_000 {
        return Ok(target);
    }
    std::fs::create_dir_all(&dir).map_err(|e| io_failure(language, e))?;
    report(Event::Detail(i18n::text(
        language,
        "下载 ODT …",
        "Downloading the ODT…",
        "ODT をダウンロードしています…",
    )))?;
    let bytes = reqwest::blocking::get(ODT_URL)
        .map_err(|e| odt_failure(language, e))?
        .error_for_status()
        .map_err(|e| odt_failure(language, e))?
        .bytes()
        .map_err(|e| odt_failure(language, e))?;
    if bytes.len() < 1_000_000 || &bytes[..2] != b"MZ" {
        return Err(Failure::Message(i18n::text(
            language,
            "ODT 文件无效(不是 PE 文件)",
            "The ODT file is invalid (not a PE file)",
            "ODT ファイルが無効です（PE ファイルではありません）",
        )));
    }
    std::fs::write(&target, &bytes).map_err(|e| io_failure(language, e))?;
    report(Event::Detail(i18n::text(
        language,
        &format!("ODT 已下载: {} 字节", bytes.len()),
        &format!("ODT downloaded: {} bytes", bytes.len()),
        &format!("ODT をダウンロードしました: {} バイト", bytes.len()),
    )))?;
    Ok(target)
}

/// Newest build of a channel from the release API (best effort).
fn latest_build(channel: &str) -> Option<String> {
    let releases = officeiso_core::release::fetch_channel_builds(channel).ok()?;
    releases.first().map(|release| release.version.clone())
}

/// Reads the build number from the version descriptor cab name in a cache
/// directory (`v64_<build>.cab`).
fn detect_cached_build(arch_cache: &Path) -> Option<String> {
    let data = arch_cache.join("Office\\Data");
    for entry in std::fs::read_dir(data).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        for prefix in ["v64_", "v32_"] {
            if let Some(rest) = name.strip_prefix(prefix)
                && let Some(build) = rest.strip_suffix(".cab")
            {
                return Some(build.to_string());
            }
        }
    }
    None
}

/// Hard link when possible (same volume, NTFS); copy otherwise (DESIGN 8.7).
fn link_or_copy(source: &Path, target: &Path) -> std::io::Result<()> {
    match std::fs::hard_link(source, target) {
        Ok(()) => Ok(()),
        Err(_) => std::fs::copy(source, target).map(|_| ()),
    }
}

fn link_tree(source: &Path, target: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        if from.is_dir() {
            link_tree(&from, &to)?;
        } else {
            link_or_copy(&from, &to)?;
        }
    }
    Ok(())
}

fn sha256_file(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 4 * 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()).to_uppercase())
}

/// Reads the file version resource of an executable (`0.0.0.0` fallback).
fn file_version(path: &Path) -> Option<String> {
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    use windows::core::PCWSTR;
    let utf16: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let mut handle = 0u32;
        let size = GetFileVersionInfoSizeW(PCWSTR(utf16.as_ptr()), Some(&mut handle));
        if size == 0 {
            return None;
        }
        let mut buffer = vec![0u8; size as usize];
        GetFileVersionInfoW(
            PCWSTR(utf16.as_ptr()),
            Some(0),
            size,
            buffer.as_mut_ptr() as *mut core::ffi::c_void,
        )
        .ok()?;
        let mut value: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let query: Vec<u16> = "\\\0".encode_utf16().collect();
        if !VerQueryValueW(
            buffer.as_ptr() as *const core::ffi::c_void,
            PCWSTR(query.as_ptr()),
            &mut value,
            &mut len,
        )
        .as_bool()
        {
            return None;
        }
        let fixed = &*(value as *const u32);
        // FixedFileInfo: dwFileVersionMS / dwFileVersionLS after dwSignature.
        let ms = *((value as *const u32).add(2));
        let ls = *((value as *const u32).add(3));
        let _ = (fixed, len);
        Some(format!(
            "{}.{}.{}.{}",
            ms >> 16,
            ms & 0xFFFF,
            ls >> 16,
            ls & 0xFFFF
        ))
    }
}

/// Current local time as RFC 3339 (`2026-12-07T21:40:00+08:00`), used for
/// the manifest's `BuiltBy@at` so the About page shows the real build time.
fn now_rfc3339() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    unsafe {
        let time = GetLocalTime();
        let mut zone = TIME_ZONE_INFORMATION::default();
        let id = GetTimeZoneInformation(&mut zone);
        // Bias is minutes west of UTC; daylight time adds DaylightBias.
        // 2 = TIME_ZONE_ID_DAYLIGHT (the constant is not re-exported).
        let daylight = id == 2;
        let bias = zone.Bias
            + if daylight {
                zone.DaylightBias
            } else {
                zone.StandardBias
            };
        let offset = -bias;
        let sign = if offset < 0 { '-' } else { '+' };
        let offset = offset.abs();
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{}{:02}:{:02}",
            time.wYear,
            time.wMonth,
            time.wDay,
            time.wHour,
            time.wMinute,
            time.wSecond,
            sign,
            offset / 60,
            offset % 60
        )
    }
}

/// Manifest for the disc (DESIGN 6): only the selected products, all
/// catalog languages that were selected, real build and ODT version.
fn render_manifest(
    builder: &PipelineInput,
    channel: &str,
    build: &str,
    odt_version: &str,
) -> String {
    let archs = builder.architectures.clone();
    let languages: Vec<(String, LocalizedText)> = builder
        .languages
        .iter()
        .filter_map(|tag| {
            catalog::languages::LANGUAGES
                .iter()
                .find(|l| l.tag == *tag)
                .map(|l| (l.tag.to_string(), l.name))
        })
        .collect();
    let component_lists: Vec<Vec<(String, bool, LocalizedText)>> =
        catalog::products_for_year(builder.ltsc_year)
            .iter()
            .map(|product| {
                product
                    .components
                    .iter()
                    .map(|c| (c.id.to_string(), c.default_installed, c.name))
                    .collect()
            })
            .collect();
    let unsupported: Vec<String> = catalog::VISIO_PROJECT_UNSUPPORTED_LANGS
        .iter()
        .map(|s| s.to_string())
        .collect();
    let products: Vec<ProductInput> = catalog::products_for_year(builder.ltsc_year)
        .iter()
        .zip(&component_lists)
        .filter(|(product, _)| builder.products.iter().any(|p| p == product.id))
        .map(|(product, components)| ProductInput {
            id: product.id,
            gvlk: Some(product.gvlk),
            default_selected: builder.default_products.iter().any(|p| p == product.id),
            names: product.name,
            components,
            unsupported_languages: &unsupported,
        })
        .collect();
    let built_at = now_rfc3339();
    let built_at = built_at.as_str();
    let input = ManifestInput {
        tool: "OfficeIsoBuilder",
        tool_version: env!("CARGO_PKG_VERSION"),
        built_at,
        ltsc_year: builder.ltsc_year,
        channel,
        build,
        source: ".",
        odt_version,
        architectures: &archs,
        languages: &languages,
        products: &products,
    };
    manifest::generate(&input)
}

/// Authenticode check for the ODT binary (DESIGN 8.3): WinVerifyTrust with
/// the generic verify action. Returns true only when the signature chains to
/// a trusted root. Publisher pinning (subject must be "Microsoft
/// Corporation") is a follow-up on task 3.2.
fn verify_signature(path: &Path) -> bool {
    use windows::Win32::Security::WinTrust::{
        WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
        WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY,
        WTD_UI_NONE, WinVerifyTrust,
    };
    use windows::core::GUID;
    let wide: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut file_info = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: windows::core::PCWSTR(wide.as_ptr()),
        hFile: Default::default(),
        pgKnownSubject: std::ptr::null_mut(),
    };
    let mut trust_data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 {
            pFile: &mut file_info,
        },
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    let mut action: GUID = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let status = unsafe {
        WinVerifyTrust(
            Default::default(),
            &mut action,
            &mut trust_data as *mut _ as *mut core::ffi::c_void,
        )
    };
    // Close the state handle regardless of the outcome.
    trust_data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe {
        WinVerifyTrust(
            Default::default(),
            &mut action,
            &mut trust_data as *mut _ as *mut core::ffi::c_void,
        );
    }
    status == 0
}

/// be queried.
fn signer_display_name(path: &Path) -> Option<String> {
    use windows::Win32::Security::Cryptography::{
        CERT_NAME_SIMPLE_DISPLAY_TYPE, CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
        CERT_QUERY_FORMAT_FLAG_BINARY, CERT_QUERY_OBJECT_FILE, CertCloseStore,
        CertEnumCertificatesInStore, CertFreeCertificateContext, CertGetNameStringW, CryptMsgClose,
        CryptQueryObject, HCERTSTORE,
    };
    let wide: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let mut store = HCERTSTORE::default();
        let mut message: *mut core::ffi::c_void = std::ptr::null_mut();
        CryptQueryObject(
            CERT_QUERY_OBJECT_FILE,
            wide.as_ptr() as *const core::ffi::c_void,
            CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED,
            CERT_QUERY_FORMAT_FLAG_BINARY,
            0,
            None,
            None,
            None,
            Some(&mut store),
            Some(&mut message),
            None,
        )
        .ok()?;
        // The store shipped with the signature holds the signer chain;
        // the first certificate is the leaf (the actual signer).
        let cert = CertEnumCertificatesInStore(store, None);
        let name = if cert.is_null() {
            None
        } else {
            let mut buffer = [0u16; 256];
            let len = CertGetNameStringW(
                cert,
                CERT_NAME_SIMPLE_DISPLAY_TYPE,
                0,
                None,
                Some(&mut buffer),
            );
            if len > 1 {
                Some(String::from_utf16_lossy(&buffer[..(len - 1) as usize]))
            } else {
                None
            }
        };
        let _ = CertFreeCertificateContext(None);
        let _ = CryptMsgClose(Some(message));
        let _ = CertCloseStore(Some(store), 0);
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> PipelineInput {
        PipelineInput {
            language: UiLanguage::Zh,
            ltsc_year: 2024,
            build: "16.0.17932.21140".into(),
            architectures: vec![Architecture::X64],
            products: vec!["ProPlus2024Volume".into()],
            languages: vec!["zh-cn".into(), "en-us".into()],
            volume_label: "OLTSC2024".into(),
            output_dir: ".".into(),
            output_name: String::new(),
            default_products: vec!["ProPlus2024Volume".into()],
            cache_dir: String::new(),
        }
    }

    #[test]
    fn manifest_lists_only_selected_products() {
        let xml = render_manifest(
            &input(),
            "PerpetualVL2024",
            "16.0.17932.21140",
            "16.0.20527.20150",
        );
        assert!(xml.contains("ProPlus2024Volume"));
        assert!(
            !xml.contains("VisioPro2024Volume"),
            "unselected product must be absent"
        );
        assert!(xml.contains("build=\"16.0.17932.21140\""));
        assert!(xml.contains("odtVersion=\"16.0.20527.20150\""));
        let parsed = officeiso_core::manifest::parse(&xml).expect("generated manifest parses");
        assert_eq!(parsed.office.products.len(), 1);
        assert_eq!(parsed.office.languages.len(), 2);
    }

    #[test]
    fn sha256_of_known_content() {
        let dir = std::env::temp_dir().join("officeiso-builder-sha-test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("data.bin");
        std::fs::write(&file, b"abc").unwrap();
        let hash = sha256_file(&file).expect("hash");
        // SHA-256("abc")
        assert_eq!(
            hash,
            "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_detected_from_descriptor_cab() {
        let dir = std::env::temp_dir().join("officeiso-builder-cab-test");
        let data = dir.join("Office").join("Data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("v64_16.0.17932.21140.cab"), b"x").unwrap();
        let build = detect_cached_build(&dir).expect("detect");
        assert_eq!(build, "16.0.17932.21140");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
