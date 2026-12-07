//! Client for the Office release-history API
//! (`https://clients.config.office.net/releases/v1.0/OfficeReleases`).
//!
//! The API is not officially documented (DESIGN 8.4), so every caller must
//! have a degradation path: when anything fails, the builder offers only
//! "latest" and the download config omits `Version`. Kept behind the
//! `release-api` feature so the installer never pulls in network code.

use serde_json::Value;

/// Undocumented but stable endpoint; see DESIGN 8.4.
pub const ENDPOINT: &str = "https://clients.config.office.net/releases/v1.0/OfficeReleases";

/// One available build of a channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    /// Build number, e.g. `16.0.17932.21140`.
    pub version: String,
    /// Availability date as reported by the API (ISO 8601).
    pub availability_date: String,
}

#[derive(Debug)]
pub enum ReleaseError {
    Network(String),
    Http(String),
    Json(String),
    ChannelNotFound(String),
}

impl std::fmt::Display for ReleaseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReleaseError::Network(msg) => write!(f, "network error: {msg}"),
            ReleaseError::Http(msg) => write!(f, "HTTP error: {msg}"),
            ReleaseError::Json(msg) => write!(f, "unexpected response format: {msg}"),
            ReleaseError::ChannelNotFound(channel) => {
                write!(f, "channel '{channel}' is not in the release list")
            }
        }
    }
}

impl std::error::Error for ReleaseError {}

/// Fetches the builds of one channel, newest first as reported by the API.
pub fn fetch_channel_builds(channel: &str) -> Result<Vec<Release>, ReleaseError> {
    fetch_channel_builds_from(ENDPOINT, channel)
}

/// Fetches from an explicit URL (test seam).
pub fn fetch_channel_builds_from(url: &str, channel: &str) -> Result<Vec<Release>, ReleaseError> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| ReleaseError::Network(e.to_string()))?;
    let response = client
        .get(url)
        .header(reqwest::header::USER_AGENT, "OfficeIsoBuilder")
        .send()
        .map_err(|e| ReleaseError::Network(e.to_string()))?
        .error_for_status()
        .map_err(|e| ReleaseError::Http(e.to_string()))?;
    let text = response
        .text()
        .map_err(|e| ReleaseError::Network(e.to_string()))?;
    parse_releases(&text, channel)
}

/// Like [`fetch_channel_builds`] but degrades to an empty list (DESIGN 8.4:
/// fall back to "latest only" when the API is unreachable).
pub fn fetch_channel_builds_or_empty(channel: &str) -> Vec<Release> {
    match fetch_channel_builds(channel) {
        Ok(releases) => releases,
        Err(error) => {
            eprintln!("release API unavailable, using latest only: {error}");
            Vec::new()
        }
    }
}

/// Parses the API response and extracts one channel's builds. Public for
/// offline tests against a captured fixture.
pub fn parse_releases(json: &str, channel: &str) -> Result<Vec<Release>, ReleaseError> {
    let root: Value = serde_json::from_str(json).map_err(|e| ReleaseError::Json(e.to_string()))?;
    let channels = root
        .as_array()
        .ok_or_else(|| ReleaseError::Json("top level is not an array".into()))?;
    // Matching uses `channelId` (which carries the ODT channel name such as
    // `PerpetualVL2024`) and falls back to the display `channel` field: the
    // API renames LTSC channels to `LTSB2024`/`LTSB2021`/`LTSB` in the
    // display field while `channelId` keeps the ODT name.
    let entry = channels
        .iter()
        .find(|entry| {
            entry.get("channelId").and_then(Value::as_str) == Some(channel)
                || entry.get("channel").and_then(Value::as_str) == Some(channel)
        })
        .ok_or_else(|| ReleaseError::ChannelNotFound(channel.to_string()))?;
    let versions = entry
        .get("officeVersions")
        .and_then(Value::as_array)
        .ok_or_else(|| ReleaseError::Json("officeVersions missing".into()))?;
    let mut releases = Vec::new();
    for entry_version in versions {
        let version = entry_version
            .get("legacyVersion")
            .and_then(Value::as_str)
            .ok_or_else(|| ReleaseError::Json("legacyVersion missing".into()))?;
        let availability_date = entry_version
            .get("availabilityDate")
            .and_then(Value::as_str)
            .unwrap_or_default();
        releases.push(Release {
            version: version.to_string(),
            availability_date: availability_date.to_string(),
        });
    }
    Ok(releases)
}

/// The newest entry of a list, if any.
pub fn latest(releases: &[Release]) -> Option<&Release> {
    releases.first()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../tests/fixtures/office-releases.json");

    #[test]
    fn parses_real_response_fixture() {
        let releases = parse_releases(FIXTURE, "PerpetualVL2024").expect("fixture parses");
        assert!(!releases.is_empty());
        // Captured 2026-12-04: the newest PerpetualVL2024 build.
        assert_eq!(releases[0].version, "16.0.17932.21140");
        // Every entry looks like a build number.
        for release in &releases {
            let parts: Vec<&str> = release.version.split('.').collect();
            assert_eq!(parts.len(), 4, "{}", release.version);
            assert_eq!(parts[0], "16");
        }
    }

    #[test]
    fn parses_other_channels() {
        let lts2021 = parse_releases(FIXTURE, "PerpetualVL2021").expect("2021 parses");
        assert_eq!(lts2021[0].version, "16.0.14334.21048");
        let lts2019 = parse_releases(FIXTURE, "PerpetualVL2019").expect("2019 parses");
        assert_eq!(lts2019[0].version, "16.0.10417.20236");
    }

    #[test]
    fn unknown_channel_is_reported() {
        let error = parse_releases(FIXTURE, "PerpetualVL1999").unwrap_err();
        assert!(matches!(error, ReleaseError::ChannelNotFound(_)));
    }

    #[test]
    fn malformed_json_is_a_json_error() {
        let error = parse_releases("not json", "PerpetualVL2024").unwrap_err();
        assert!(matches!(error, ReleaseError::Json(_)));
    }

    #[test]
    fn unreachable_endpoint_degrades_to_empty() {
        // Port 79 is unassigned and firewalled off; the request fails fast.
        let releases =
            fetch_channel_builds_from("http://127.0.0.1:79/v1.0/OfficeReleases", "PerpetualVL2024")
                .unwrap_or_default();
        assert!(
            releases.is_empty(),
            "degradation path returns an empty list"
        );
    }

    #[test]
    fn latest_picks_first_entry() {
        let releases = vec![
            Release {
                version: "16.0.2.0".into(),
                availability_date: String::new(),
            },
            Release {
                version: "16.0.1.0".into(),
                availability_date: String::new(),
            },
        ];
        assert_eq!(
            latest(&releases).map(|r| r.version.as_str()),
            Some("16.0.2.0")
        );
        assert!(latest(&[]).is_none());
    }
}
