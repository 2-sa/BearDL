use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::time::Duration;

const GITHUB_RELEASES_URL: &str = "https://api.github.com/repos/2-sa/BearDL/releases";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub version: String,
    pub html_url: String,
    pub is_prerelease: bool,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedVersion {
    core: Vec<u64>,
    prerelease: Option<Vec<PreId>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PreId {
    Numeric(u64),
    Alpha(String),
}

impl Ord for PreId {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Numeric(a), Self::Numeric(b)) => a.cmp(b),
            (Self::Numeric(_), Self::Alpha(_)) => Ordering::Less,
            (Self::Alpha(_), Self::Numeric(_)) => Ordering::Greater,
            (Self::Alpha(a), Self::Alpha(b)) => a.cmp(b),
        }
    }
}

impl PartialOrd for PreId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn normalize_version_str(raw: &str) -> &str {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
}

fn parse_version(raw: &str) -> Option<ParsedVersion> {
    let clean = normalize_version_str(raw);
    if clean.is_empty() {
        return None;
    }

    // Strip build metadata (+...)
    let without_build = clean.split('+').next().unwrap_or(clean);
    let (core_str, pre_str) = match without_build.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (without_build, None),
    };

    if core_str.is_empty() {
        return None;
    }

    let mut core = Vec::new();
    for seg in core_str.split('.') {
        if seg.is_empty() || !seg.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        core.push(seg.parse::<u64>().ok()?);
    }

    let prerelease = match pre_str {
        Some(pre) if !pre.is_empty() => {
            let mut ids = Vec::new();
            for part in pre.split('.') {
                if part.is_empty() {
                    return None;
                }
                if part.bytes().all(|b| b.is_ascii_digit()) {
                    ids.push(PreId::Numeric(part.parse::<u64>().ok()?));
                } else {
                    ids.push(PreId::Alpha(part.to_ascii_lowercase()));
                }
            }
            Some(ids)
        }
        Some(_) => return None,
        None => None,
    };

    Some(ParsedVersion { core, prerelease })
}

fn compare_versions(a: &ParsedVersion, b: &ParsedVersion) -> Ordering {
    let max_len = a.core.len().max(b.core.len());
    for i in 0..max_len {
        let av = a.core.get(i).copied().unwrap_or(0);
        let bv = b.core.get(i).copied().unwrap_or(0);
        match av.cmp(&bv) {
            Ordering::Equal => continue,
            non_eq => return non_eq,
        }
    }

    match (&a.prerelease, &b.prerelease) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(ap), Some(bp)) => {
            for (ai, bi) in ap.iter().zip(bp.iter()) {
                match ai.cmp(bi) {
                    Ordering::Equal => continue,
                    non_eq => return non_eq,
                }
            }
            ap.len().cmp(&bp.len())
        }
    }
}

/// Returns `true` if `candidate` represents a strictly newer version than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let Some(cur) = parse_version(current) else {
        return false;
    };
    let Some(cand) = parse_version(candidate) else {
        return false;
    };
    compare_versions(&cand, &cur) == Ordering::Greater
}

/// Parses GitHub releases JSON and returns the newest applicable update over `current_version`.
pub fn parse_latest_release(
    json: &str,
    current_version: &str,
    allow_preview: bool,
) -> Result<Option<UpdateInfo>, CoreError> {
    let releases: Vec<GitHubRelease> = serde_json::from_str(json)
        .map_err(|err| CoreError::ParseError(format!("Invalid GitHub releases JSON: {err}")))?;

    let mut best: Option<(ParsedVersion, UpdateInfo)> = None;

    for rel in releases {
        if rel.draft {
            continue;
        }
        let Some(parsed) = parse_version(&rel.tag_name) else {
            continue;
        };
        let is_prerelease = rel.prerelease || parsed.prerelease.is_some();
        if !allow_preview && is_prerelease {
            continue;
        }
        if !is_newer_version(current_version, &rel.tag_name) {
            continue;
        }

        let replace = match &best {
            None => true,
            Some((best_ver, _)) => compare_versions(&parsed, best_ver) == Ordering::Greater,
        };
        if replace {
            let info = UpdateInfo {
                version: normalize_version_str(&rel.tag_name).to_string(),
                html_url: rel.html_url,
                is_prerelease,
            };
            best = Some((parsed, info));
        }
    }

    Ok(best.map(|(_, info)| info))
}

/// Checks GitHub Releases (`2-sa/BearDL`) for a version newer than `current_version`.
pub async fn check_github_updates(
    current_version: &str,
    allow_preview: bool,
) -> Result<Option<UpdateInfo>, CoreError> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent("BearDL-App")
        .build()
        .map_err(|err| CoreError::NetworkError(err.to_string()))?;

    let resp = client
        .get(GITHUB_RELEASES_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|err| CoreError::NetworkError(err.to_string()))?;

    if !resp.status().is_success() {
        return Err(CoreError::NetworkError(format!(
            "GitHub API returned status {}",
            resp.status()
        )));
    }

    let body = resp
        .text()
        .await
        .map_err(|err| CoreError::NetworkError(err.to_string()))?;

    parse_latest_release(&body, current_version, allow_preview)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_calver_and_prerelease_versions_accurately() {
        assert!(is_newer_version("2026.5.100", "2026.5.101"));
        assert!(is_newer_version("2026.5.100", "v2026.5.101"));
        assert!(is_newer_version("v2026.5.100", "2026.6.0"));
        assert!(!is_newer_version("2026.5.100", "2026.5.100"));
        assert!(!is_newer_version("2026.5.101", "v2026.5.100"));

        // Stable release is newer than prerelease of the same version
        assert!(is_newer_version("2026.5.101-rc1", "2026.5.101"));
        assert!(!is_newer_version("2026.5.101", "2026.5.101-rc1"));

        // Prerelease ordering
        assert!(is_newer_version("2026.5.100", "2026.5.101-rc1"));
        assert!(is_newer_version("2026.5.101-rc1", "2026.5.101-rc2"));
        assert!(is_newer_version("2026.5.101-alpha.2", "2026.5.101-alpha.10"));
        assert!(is_newer_version("2026.5.101-alpha", "2026.5.101-beta"));

        // Invalid tags are ignored safely
        assert!(!is_newer_version("2026.5.100", "nightly"));
        assert!(!is_newer_version("invalid", "2026.5.100"));
    }

    #[test]
    fn parses_github_releases_respecting_drafts_and_preview_flag() {
        let json = r#"[
            {
                "tag_name": "v2026.5.105",
                "html_url": "https://github.com/2-sa/BearDL/releases/tag/v2026.5.105",
                "prerelease": false,
                "draft": true
            },
            {
                "tag_name": "v2026.5.103-rc1",
                "html_url": "https://github.com/2-sa/BearDL/releases/tag/v2026.5.103-rc1",
                "prerelease": true,
                "draft": false
            },
            {
                "tag_name": "v2026.5.102",
                "html_url": "https://github.com/2-sa/BearDL/releases/tag/v2026.5.102",
                "prerelease": false,
                "draft": false
            },
            {
                "tag_name": "v2026.5.100",
                "html_url": "https://github.com/2-sa/BearDL/releases/tag/v2026.5.100",
                "prerelease": false,
                "draft": false
            }
        ]"#;

        let stable = parse_latest_release(json, "2026.5.100", false)
            .unwrap()
            .unwrap();
        assert_eq!(
            stable,
            UpdateInfo {
                version: "2026.5.102".to_string(),
                html_url: "https://github.com/2-sa/BearDL/releases/tag/v2026.5.102".to_string(),
                is_prerelease: false,
            }
        );

        let preview = parse_latest_release(json, "2026.5.100", true)
            .unwrap()
            .unwrap();
        assert_eq!(
            preview,
            UpdateInfo {
                version: "2026.5.103-rc1".to_string(),
                html_url: "https://github.com/2-sa/BearDL/releases/tag/v2026.5.103-rc1".to_string(),
                is_prerelease: true,
            }
        );

        // Already up to date
        assert_eq!(parse_latest_release(json, "2026.5.102", false).unwrap(), None);
        assert_eq!(
            parse_latest_release(json, "2026.5.103-rc1", true).unwrap(),
            None
        );

        // Malformed JSON returns ParseError
        assert!(matches!(
            parse_latest_release("{not json", "2026.5.100", false),
            Err(CoreError::ParseError(_))
        ));
    }
}
