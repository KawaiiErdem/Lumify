use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub name: String,
    pub body: String,
    pub html_url: String,
    pub asset_url: Option<String>,
    pub is_newer: bool,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: String,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

/// Checks GitHub Releases for a newer version than `current_version`.
pub async fn check_for_updates(
    github_repo: &str,
    current_version: &str,
) -> Result<Option<ReleaseInfo>> {
    let url = format!("https://api.github.com/repos/{github_repo}/releases/latest");
    let client = reqwest::Client::builder()
        .user_agent(format!("Lumify/{current_version}"))
        .build()?;

    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Ok(None);
    }

    let release: GithubRelease = resp.json().await?;
    let is_newer = is_version_newer(current_version, &release.tag_name);

    let asset_url = select_platform_asset(&release.assets);

    Ok(Some(ReleaseInfo {
        name: release.name.unwrap_or_else(|| release.tag_name.clone()),
        tag_name: release.tag_name,
        body: release.body.unwrap_or_default(),
        html_url: release.html_url,
        asset_url,
        is_newer,
    }))
}

fn select_platform_asset(assets: &[GithubAsset]) -> Option<String> {
    #[cfg(target_os = "linux")]
    let needles = ["linux", "appimage", "x86_64-unknown-linux"];
    #[cfg(target_os = "windows")]
    let needles = ["windows", ".exe", ".msi", "x86_64-pc-windows"];
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    let needles: [&str; 0] = [];

    for asset in assets {
        let lower = asset.name.to_lowercase();
        if needles.iter().any(|n| lower.contains(n)) {
            return Some(asset.browser_download_url.clone());
        }
    }
    None
}

pub fn is_version_newer(current: &str, candidate: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.trim()
            .trim_start_matches('v')
            .split('-')
            .next()
            .unwrap_or("")
            .split('.')
            .filter_map(|p| p.parse::<u64>().ok())
            .collect()
    };
    let cur = parse(current);
    let cand = parse(candidate);
    let max_len = cur.len().max(cand.len());
    for i in 0..max_len {
        let a = cur.get(i).copied().unwrap_or(0);
        let b = cand.get(i).copied().unwrap_or(0);
        if b > a {
            return true;
        }
        if b < a {
            return false;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_version_newer("0.1.0", "v0.2.0"));
        assert!(is_version_newer("0.1.0", "0.1.1"));
        assert!(!is_version_newer("0.2.0", "v0.2.0"));
        assert!(!is_version_newer("1.0.0", "v0.9.9"));
    }
}
