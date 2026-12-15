//! Self-update support: check GitHub for the newest release, download the
//! builder asset (optionally through the `jscdn.msone.top` mirror) and
//! verify it against the release's `SHA256SUMS.txt`.
//!
//! The module is pure Rust (no UI, no Win32) so the parsing and comparison
//! rules can be unit-tested without network access.

use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// GitHub repository that publishes the releases.
pub const REPO: &str = "ituff/Office-Offline-ISO";
/// Download accelerator in front of GitHub (prefixes the original URL).
pub const PROXY_PREFIX: &str = "https://jscdn.msone.top/";
/// Asset downloaded by the self-update.
pub const ASSET_NAME: &str = "OfficeIsoBuilder.exe";
/// Checksum list published next to the asset.
pub const SUMS_NAME: &str = "SHA256SUMS.txt";
/// Version of the running builder.
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Human-facing release list.
pub const RELEASES_PAGE: &str = "https://github.com/ituff/Office-Offline-ISO/releases";

const API_RELEASES: &str =
    "https://api.github.com/repos/ituff/Office-Offline-ISO/releases?per_page=10";
const ATOM_RELEASES: &str = "https://github.com/ituff/Office-Offline-ISO/releases.atom";
const USER_AGENT: &str = concat!("OfficeIsoBuilder/", env!("CARGO_PKG_VERSION"));

/// One downloadable file of a release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

/// Release metadata the updater needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    /// Normalized `major.minor.patch` (or the raw tag when unparseable).
    pub version: String,
    pub name: String,
    pub html_url: String,
    pub published_at: String,
    pub prerelease: bool,
    pub assets: Vec<Asset>,
}

impl ReleaseInfo {
    /// Download URL for `name`; falls back to the canonical GitHub URL when
    /// the release metadata did not list assets (Atom feed).
    pub fn asset_url(&self, name: &str) -> Option<String> {
        if let Some(asset) = self
            .assets
            .iter()
            .find(|asset| asset.name.eq_ignore_ascii_case(name))
        {
            return Some(asset.url.clone());
        }
        if self.tag.is_empty() {
            None
        } else {
            Some(format!(
                "https://github.com/{REPO}/releases/download/{}/{name}",
                self.tag
            ))
        }
    }
}

/// Wraps a GitHub URL in the accelerator prefix.
pub fn accelerated_url(url: &str) -> String {
    format!("{PROXY_PREFIX}{url}")
}

/// Parses `v1.2.3`, `1.2`, `1.2.3-beta.1` into `(major, minor, patch)`.
/// Non-numeric tags such as `beta` return `None`.
pub fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let trimmed = text.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+', ' ']).next().unwrap_or("");
    let mut parts = core.split('.');
    let major = parse_number(parts.next()?)?;
    let minor = parts.next().map(parse_number).unwrap_or(Some(0))?;
    let patch = parts.next().map(parse_number).unwrap_or(Some(0))?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn parse_number(part: &str) -> Option<u64> {
    if part.is_empty() || !part.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

/// Normalizes a tag to `major.minor.patch`; unknown tags are kept verbatim.
pub fn normalize_version(tag: &str) -> String {
    match parse_version(tag) {
        Some((major, minor, patch)) => format!("{major}.{minor}.{patch}"),
        None => tag.trim().to_string(),
    }
}

/// Whether `latest` is strictly newer than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

/// Parses the GitHub `/releases` JSON array. Drafts are skipped; an API
/// error object becomes an `Err` carrying GitHub's message.
pub fn parse_releases_json(text: &str) -> Result<Vec<ReleaseInfo>, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| format!("invalid JSON: {error}"))?;
    if let Some(message) = value.get("message").and_then(|v| v.as_str()) {
        return Err(message.to_string());
    }
    let items = value
        .as_array()
        .ok_or_else(|| "unexpected JSON shape".to_string())?;
    let mut releases = Vec::new();
    for item in items {
        if item.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let tag = item
            .get("tag_name")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        if tag.is_empty() {
            continue;
        }
        let name = item
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&tag)
            .to_string();
        let html_url = item
            .get("html_url")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("https://github.com/{REPO}/releases/tag/{tag}"));
        let published_at = item
            .get("published_at")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let prerelease = item
            .get("prerelease")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let mut assets = Vec::new();
        if let Some(list) = item.get("assets").and_then(|v| v.as_array()) {
            for asset in list {
                let Some(asset_name) = asset.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                let url = asset
                    .get("browser_download_url")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        format!("https://github.com/{REPO}/releases/download/{tag}/{asset_name}")
                    });
                let size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
                assets.push(Asset {
                    name: asset_name.to_string(),
                    url,
                    size,
                });
            }
        }
        let version = normalize_version(&tag);
        releases.push(ReleaseInfo {
            tag,
            version,
            name,
            html_url,
            published_at,
            prerelease,
            assets,
        });
    }
    Ok(releases)
}

/// Parses the releases Atom feed (fallback when the API is rate-limited).
pub fn parse_releases_atom(xml: &str) -> Vec<ReleaseInfo> {
    let mut releases = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<entry>") {
        let after = &rest[start + "<entry>".len()..];
        let Some(end) = after.find("</entry>") else {
            break;
        };
        let entry = &after[..end];
        rest = &after[end + "</entry>".len()..];
        let Some(link) = element_attr(entry, "<link", "href") else {
            continue;
        };
        let Some(marker) = link.find("/releases/tag/") else {
            continue;
        };
        let tag = link[marker + "/releases/tag/".len()..]
            .trim_end_matches('/')
            .to_string();
        if tag.is_empty() {
            continue;
        }
        let name = element_text(entry, "title").unwrap_or_else(|| tag.clone());
        let published_at = element_text(entry, "updated").unwrap_or_default();
        let lower = tag.to_ascii_lowercase();
        let prerelease = lower.contains("beta")
            || lower.contains("alpha")
            || lower.contains("rc")
            || tag.contains('-')
            || matches!(parse_version(&tag), Some((0, _, _)));
        let html_url = format!("https://github.com/{REPO}/releases/tag/{tag}");
        let assets = [ASSET_NAME, SUMS_NAME]
            .iter()
            .map(|asset| Asset {
                name: (*asset).to_string(),
                url: format!("https://github.com/{REPO}/releases/download/{tag}/{asset}"),
                size: 0,
            })
            .collect();
        let version = normalize_version(&tag);
        releases.push(ReleaseInfo {
            tag,
            version,
            name,
            html_url,
            published_at,
            prerelease,
            assets,
        });
    }
    releases
}

fn element_text(entry: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = entry.find(&open)?;
    let after_open = &entry[start..];
    let content_start = after_open.find('>')? + 1;
    let close = format!("</{tag}>");
    let content_end = entry[content_start..].find(&close)?;
    Some(
        entry[content_start..content_start + content_end]
            .trim()
            .to_string(),
    )
}

fn element_attr(entry: &str, tag: &str, attr: &str) -> Option<String> {
    let start = entry.find(tag)?;
    let after_open = &entry[start..];
    let end = after_open.find('>')?;
    let inside = &after_open[..end];
    let needle = format!("{attr}=\"");
    let attr_start = inside.find(&needle)? + needle.len();
    let attr_end = inside[attr_start..].find('"')?;
    Some(inside[attr_start..attr_start + attr_end].to_string())
}

/// Picks the newest release: highest semantic version among stable
/// releases, falling back to pre-releases when no stable release exists.
pub fn latest_release(releases: &[ReleaseInfo]) -> Option<&ReleaseInfo> {
    let stable: Vec<&ReleaseInfo> = releases.iter().filter(|r| !r.prerelease).collect();
    let pool: Vec<&ReleaseInfo> = if stable.is_empty() {
        releases.iter().collect()
    } else {
        stable
    };
    let versioned: Vec<&ReleaseInfo> = pool
        .iter()
        .copied()
        .filter(|release| parse_version(&release.version).is_some())
        .collect();
    if let Some(best) = versioned.into_iter().max_by_key(|release| {
        parse_version(&release.version).expect("filtered to parseable versions")
    }) {
        return Some(best);
    }
    pool.first().copied()
}

fn build_client(
    connect: Duration,
    total: Option<Duration>,
) -> Result<reqwest::blocking::Client, String> {
    let mut builder = reqwest::blocking::Client::builder().connect_timeout(connect);
    if let Some(total) = total {
        builder = builder.timeout(total);
    }
    builder
        .build()
        .map_err(|error| format!("HTTP client: {error}"))
}

fn fetch_text(client: &reqwest::blocking::Client, url: &str) -> Result<String, String> {
    let response = client
        .get(url)
        .header(reqwest::header::USER_AGENT, USER_AGENT)
        .header(
            reqwest::header::ACCEPT,
            "application/vnd.github+json, application/atom+xml, */*",
        )
        .send()
        .map_err(|error| format!("{error}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()));
    }
    response.text().map_err(|error| format!("{error}"))
}

fn parse_release_payload(text: &str) -> Result<Vec<ReleaseInfo>, String> {
    let trimmed = text.trim_start();
    if trimmed.starts_with('[') || trimmed.starts_with('{') {
        parse_releases_json(text)
    } else if trimmed.contains("<feed") || trimmed.contains("<entry") {
        Ok(parse_releases_atom(text))
    } else {
        Err("unexpected response".to_string())
    }
}

/// Queries GitHub for the newest release. Tries the API directly, the API
/// through the mirror, then the Atom feed (direct and mirrored) so a
/// blocked or rate-limited API does not break the check.
pub fn check_latest() -> Result<ReleaseInfo, String> {
    let client = build_client(Duration::from_secs(4), Some(Duration::from_secs(10)))?;
    let candidates = [
        API_RELEASES.to_string(),
        accelerated_url(API_RELEASES),
        ATOM_RELEASES.to_string(),
        accelerated_url(ATOM_RELEASES),
    ];
    let mut last_error = String::new();
    for url in candidates {
        match fetch_text(&client, &url) {
            Ok(text) => match parse_release_payload(&text) {
                Ok(releases) => {
                    if let Some(latest) = latest_release(&releases) {
                        return Ok(latest.clone());
                    }
                    last_error = "no releases found".to_string();
                }
                Err(error) => last_error = error,
            },
            Err(error) => last_error = error,
        }
    }
    if last_error.is_empty() {
        last_error = "update check failed".to_string();
    }
    Err(last_error)
}

/// Result of a successful download.
#[derive(Clone, Debug)]
pub struct Downloaded {
    pub path: PathBuf,
    /// `true` when the file matched the release's `SHA256SUMS.txt`.
    pub verified: bool,
}

/// Default folder for downloaded updates.
pub fn updates_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("OfficeIsoBuilder")
        .join("updates")
}

/// Progress notifications emitted while downloading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadEvent {
    /// `"downloading"`, `"verifying"` or `"unverified"`.
    Stage(&'static str),
    /// Whole percent, 0..=100.
    Progress(u64),
}

/// Downloads the builder asset of `release`, trying the preferred route
/// first (mirror when `accelerated`, direct otherwise) and falling back to
/// the other one.
pub fn download_release(
    release: &ReleaseInfo,
    accelerated: bool,
    dest_dir: &Path,
    mut report: impl FnMut(DownloadEvent),
) -> Result<Downloaded, String> {
    let url = release
        .asset_url(ASSET_NAME)
        .ok_or_else(|| "release has no OfficeIsoBuilder.exe asset".to_string())?;
    std::fs::create_dir_all(dest_dir)
        .map_err(|error| format!("{}: {error}", dest_dir.display()))?;
    let final_path = dest_dir.join(format!("OfficeIsoBuilder-{}.exe", release.version));
    let temp_path = dest_dir.join(format!("OfficeIsoBuilder-{}.exe.part", release.version));

    let direct = url.clone();
    let mirrored = accelerated_url(&url);
    let routes = if accelerated {
        [mirrored, direct]
    } else {
        [direct, mirrored]
    };

    let client = build_client(Duration::from_secs(15), None)?;
    let mut last_error = String::new();
    let mut downloaded = false;
    for route in routes {
        if let Err(error) = stream_to_file(&client, &route, &temp_path, &mut report) {
            last_error = error;
            let _ = std::fs::remove_file(&temp_path);
            continue;
        }
        downloaded = true;
        break;
    }
    if !downloaded {
        return Err(if last_error.is_empty() {
            "download failed".to_string()
        } else {
            last_error
        });
    }

    // Checksum verification (best effort: an unavailable sums file does
    // not discard a completed download, but a mismatch does).
    report(DownloadEvent::Stage("verifying"));
    let mut verified = false;
    let sums_url = release.asset_url(SUMS_NAME);
    if let Some(sums_url) = sums_url {
        let sums_candidates = if accelerated {
            [accelerated_url(&sums_url), sums_url]
        } else {
            [sums_url.clone(), accelerated_url(&sums_url)]
        };
        let mut sums_text = None;
        for candidate in sums_candidates {
            if let Ok(text) = fetch_text(&client, &candidate)
                && parse_sha256sums(&text, ASSET_NAME).is_some()
            {
                sums_text = Some(text);
                break;
            }
        }
        if let Some(text) = sums_text
            && let Some(expected) = parse_sha256sums(&text, ASSET_NAME)
        {
            let actual = sha256_file(&temp_path)?;
            if actual != expected {
                let _ = std::fs::remove_file(&temp_path);
                return Err(format!(
                    "SHA-256 mismatch (expected {expected}, got {actual})"
                ));
            }
            verified = true;
        }
    }
    if !verified {
        report(DownloadEvent::Stage("unverified"));
    }
    if final_path.exists() {
        let _ = std::fs::remove_file(&final_path);
    }
    std::fs::rename(&temp_path, &final_path)
        .map_err(|error| format!("{}: {error}", final_path.display()))?;
    Ok(Downloaded {
        path: final_path,
        verified,
    })
}

fn stream_to_file(
    client: &reqwest::blocking::Client,
    url: &str,
    dest: &Path,
    report: &mut impl FnMut(DownloadEvent),
) -> Result<(), String> {
    report(DownloadEvent::Stage("downloading"));
    let mut response = client
        .get(url)
        .header(reqwest::header::USER_AGENT, USER_AGENT)
        .send()
        .map_err(|error| format!("{error}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()));
    }
    let total = response.content_length().unwrap_or(0);
    let mut file =
        std::fs::File::create(dest).map_err(|error| format!("{}: {error}", dest.display()))?;
    let mut buffer = vec![0u8; 64 * 1024];
    let mut written = 0u64;
    let mut last_percent = 0u64;
    loop {
        let read = response
            .read(&mut buffer)
            .map_err(|error| format!("read: {error}"))?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])
            .map_err(|error| format!("write: {error}"))?;
        written += read as u64;
        if let Some(percent) = (written * 100).checked_div(total) {
            let percent = percent.min(100);
            if percent != last_percent || written == total {
                last_percent = percent;
                report(DownloadEvent::Progress(percent));
            }
        }
    }
    file.flush().map_err(|error| format!("flush: {error}"))?;
    if total > 0 && written != total {
        return Err(format!("incomplete download ({written}/{total} bytes)"));
    }
    report(DownloadEvent::Progress(100));
    Ok(())
}

/// SHA-256 of a file as lowercase hex.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file =
        std::fs::File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("read: {error}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

/// Extracts the expected hash for `name` from a `SHA256SUMS.txt` text.
pub fn parse_sha256sums(text: &str, name: &str) -> Option<String> {
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(file) = parts.next() else {
            continue;
        };
        let file = file.trim_start_matches('*');
        if file.eq_ignore_ascii_case(name)
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Replaces the running executable with a downloaded update.
///
/// The helper runs from a copy outside the install path (Windows locks a
/// running image), waits for the old process to exit and then restarts the
/// new binary. Returns a non-zero exit code when the replacement failed.
pub fn apply_update(new_exe: &Path, target_exe: &Path) -> i32 {
    let deadline = std::time::Instant::now() + Duration::from_secs(90);
    loop {
        match std::fs::copy(new_exe, target_exe) {
            Ok(_) => break,
            Err(error) => {
                if std::time::Instant::now() >= deadline {
                    crate::update_ui::report_apply_failure(&error.to_string());
                    return 1;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    }
    match std::process::Command::new(target_exe).spawn() {
        Ok(_) => 0,
        Err(error) => {
            crate::update_ui::report_apply_failure(&format!("restart failed: {error}"));
            1
        }
    }
}

/// Copies the running helper out of the way and launches it to install
/// `new_exe` over `target_exe`. The caller must exit right after this
/// returns `Ok(())` so the target file is released.
pub fn launch_apply(new_exe: &Path, target_exe: &Path, helper_dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(helper_dir)
        .map_err(|error| format!("{}: {error}", helper_dir.display()))?;
    let helper = helper_dir.join("updater-helper.exe");
    if helper.exists() {
        let _ = std::fs::remove_file(&helper);
    }
    let current = std::env::current_exe().map_err(|error| format!("current exe: {error}"))?;
    std::fs::copy(&current, &helper).map_err(|error| format!("helper copy: {error}"))?;
    std::process::Command::new(&helper)
        .arg("--apply-update")
        .arg(new_exe)
        .arg(target_exe)
        .spawn()
        .map_err(|error| format!("helper start: {error}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versions() {
        assert_eq!(parse_version("v1.0.0"), Some((1, 0, 0)));
        assert_eq!(parse_version("0.9"), Some((0, 9, 0)));
        assert_eq!(parse_version("1.0.0-beta.1"), Some((1, 0, 0)));
        assert_eq!(parse_version("2.3.4+build5"), Some((2, 3, 4)));
        assert_eq!(parse_version("beta"), None);
        assert_eq!(parse_version("v"), None);
        assert_eq!(parse_version("1.2.3.4"), None);
        assert_eq!(normalize_version("v0.9"), "0.9.0");
        assert_eq!(normalize_version("beta"), "beta");
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("1.1.0", "1.0.0"));
        assert!(is_newer("1.0.1", "1.0.0"));
        assert!(is_newer("2.0", "1.9.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.0", "1.0.0"));
        assert!(!is_newer("beta", "1.0.0"));
        assert!(!is_newer("1.1.0", "not-a-version"));
    }

    #[test]
    fn builds_accelerated_url() {
        let original = "https://github.com/ituff/Office-Offline-ISO/releases/download/v1.0.0/OfficeIsoBuilder.exe";
        assert_eq!(
            accelerated_url(original),
            "https://jscdn.msone.top/https://github.com/ituff/Office-Offline-ISO/releases/download/v1.0.0/OfficeIsoBuilder.exe"
        );
    }

    #[test]
    fn parses_release_json() {
        let json = r#"[
            {"tag_name":"v0.9.0","name":"Office Offline ISO 0.9","html_url":"https://github.com/ituff/Office-Offline-ISO/releases/tag/v0.9.0","published_at":"2026-12-11T09:01:18Z","prerelease":true,"draft":false,"assets":[{"name":"OfficeIsoBuilder.exe","browser_download_url":"https://github.com/ituff/Office-Offline-ISO/releases/download/v0.9.0/OfficeIsoBuilder.exe","size":123}]},
            {"tag_name":"v1.0.0","name":"Office Offline ISO 1.0","html_url":"https://github.com/ituff/Office-Offline-ISO/releases/tag/v1.0.0","published_at":"2026-12-15T00:00:00Z","prerelease":false,"draft":false,"assets":[{"name":"OfficeIsoBuilder.exe","browser_download_url":"https://github.com/ituff/Office-Offline-ISO/releases/download/v1.0.0/OfficeIsoBuilder.exe","size":456},{"name":"SHA256SUMS.txt","browser_download_url":"https://github.com/ituff/Office-Offline-ISO/releases/download/v1.0.0/SHA256SUMS.txt","size":200}]},
            {"tag_name":"v9.9.9","name":"Draft","draft":true,"prerelease":false,"assets":[]}
        ]"#;
        let releases = parse_releases_json(json).expect("json");
        assert_eq!(releases.len(), 2);
        assert_eq!(releases[0].version, "0.9.0");
        assert!(releases[0].prerelease);
        let latest = latest_release(&releases).expect("latest");
        assert_eq!(latest.version, "1.0.0");
        assert_eq!(latest.tag, "v1.0.0");
        assert_eq!(
            latest.asset_url("OfficeIsoBuilder.exe").as_deref(),
            Some(
                "https://github.com/ituff/Office-Offline-ISO/releases/download/v1.0.0/OfficeIsoBuilder.exe"
            )
        );
        assert_eq!(latest.assets[0].size, 456);
    }

    #[test]
    fn reports_api_error_message() {
        let json = r#"{"message":"API rate limit exceeded"}"#;
        assert_eq!(
            parse_releases_json(json),
            Err("API rate limit exceeded".to_string())
        );
    }

    #[test]
    fn parses_atom_feed() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <entry>
    <id>tag:github.com,2008:Repository/1/v1.0.0</id>
    <updated>2026-12-15T01:00:00Z</updated>
    <link rel="alternate" type="text/html" href="https://github.com/ituff/Office-Offline-ISO/releases/tag/v1.0.0"/>
    <title>Office Offline ISO 1.0</title>
  </entry>
  <entry>
    <id>tag:github.com,2008:Repository/1/v0.9.0</id>
    <updated>2026-12-11T09:01:18Z</updated>
    <link rel="alternate" type="text/html" href="https://github.com/ituff/Office-Offline-ISO/releases/tag/v0.9.0"/>
    <title>Office Offline ISO 0.9</title>
  </entry>
</feed>"#;
        let releases = parse_releases_atom(xml);
        assert_eq!(releases.len(), 2);
        assert_eq!(releases[0].tag, "v1.0.0");
        assert_eq!(releases[0].version, "1.0.0");
        assert!(!releases[0].prerelease);
        assert!(releases[1].prerelease);
        assert_eq!(
            releases[0].asset_url("OfficeIsoBuilder.exe").as_deref(),
            Some(
                "https://github.com/ituff/Office-Offline-ISO/releases/download/v1.0.0/OfficeIsoBuilder.exe"
            )
        );
        let latest = latest_release(&releases).expect("latest");
        assert_eq!(latest.version, "1.0.0");
    }

    #[test]
    fn latest_prefers_stable_and_falls_back_to_prerelease() {
        let stable = ReleaseInfo {
            tag: "v1.0.0".into(),
            version: "1.0.0".into(),
            name: String::new(),
            html_url: String::new(),
            published_at: String::new(),
            prerelease: false,
            assets: Vec::new(),
        };
        let beta = ReleaseInfo {
            tag: "v1.1.0-beta.1".into(),
            version: "1.1.0".into(),
            prerelease: true,
            ..stable.clone()
        };
        assert_eq!(
            latest_release(&[stable.clone(), beta.clone()]).map(|r| r.tag.clone()),
            Some("v1.0.0".to_string())
        );
        assert_eq!(
            latest_release(std::slice::from_ref(&beta)).map(|r| r.tag.clone()),
            Some("v1.1.0-beta.1".to_string())
        );
        assert!(latest_release(&[]).is_none());
    }

    #[test]
    fn parses_checksum_list() {
        let sums = "aaaa  LICENSE.txt\nBC95966B1A0F4C2E9D7A5B3C8E1F0A2D4C6B8E0F2A4C6E8B0D2F4A6C8E0B2D4F *OfficeIsoBuilder.exe\n";
        assert_eq!(
            parse_sha256sums(sums, "OfficeIsoBuilder.exe").as_deref(),
            Some("bc95966b1a0f4c2e9d7a5b3c8e1f0a2d4c6b8e0f2a4c6e8b0d2f4a6c8e0b2d4f")
        );
        assert!(parse_sha256sums(sums, "missing.exe").is_none());
        assert!(
            parse_sha256sums("not-a-hash  OfficeIsoBuilder.exe", "OfficeIsoBuilder.exe").is_none()
        );
    }
}
