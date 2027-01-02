use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub name: String,
    pub body: String,
    pub html_url: String,
    pub asset_url: Option<String>,
    #[serde(default)]
    pub asset_name: Option<String>,
    #[serde(default)]
    pub asset_size: Option<u64>,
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
    #[serde(default)]
    size: Option<u64>,
}

/// Extracts the section for `tag` (e.g. `v1.2.0`) from `CHANGELOG.md`.
fn extract_changelog_section(changelog: &str, tag: &str) -> String {
    let header = format!("## {tag}");
    let mut collecting = false;
    let mut out = Vec::new();
    for line in changelog.lines() {
        let trimmed = line.trim();
        if !collecting {
            if trimmed == header || trimmed.starts_with(&format!("{header} ")) {
                collecting = true;
                out.push(line);
            }
        } else if trimmed.starts_with("## v") {
            break;
        } else {
            out.push(line);
        }
    }
    out.join("\n").trim().to_string()
}

/// Rate-limit-free fallback via `github.com/{repo}/releases/latest` redirect + raw `CHANGELOG.md`.
async fn check_for_updates_web_fallback(
    client: &reqwest::Client,
    repo: &str,
    current_version: &str,
) -> Result<Option<ReleaseInfo>> {
    let latest_url = format!("https://github.com/{repo}/releases/latest");
    let resp = client.get(&latest_url).send().await?;
    let final_url = resp.url().as_str().to_string();
    let Some(tag_part) = final_url.rsplit("/tag/").next() else {
        return Ok(None);
    };
    let tag_name = tag_part.split(['?', '#']).next().unwrap_or("").trim().to_string();
    if tag_name.is_empty() || !tag_name.starts_with('v') {
        return Ok(None);
    }

    let is_newer = is_version_newer(current_version, &tag_name);
    let (asset_name, asset_url) = {
        #[cfg(target_os = "windows")]
        {
            let name = format!("Lumify-Setup-{tag_name}.exe");
            let url = format!("https://github.com/{repo}/releases/download/{tag_name}/{name}");
            (Some(name), Some(url))
        }
        #[cfg(target_os = "linux")]
        {
            let name = "lumify-linux-x86_64.tar.gz".to_string();
            let url = format!("https://github.com/{repo}/releases/download/{tag_name}/{name}");
            (Some(name), Some(url))
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            (None, None)
        }
    };

    let changelog_url = format!("https://raw.githubusercontent.com/{repo}/{tag_name}/CHANGELOG.md");
    let body = match client.get(&changelog_url).send().await {
        Ok(r) if r.status().is_success() => {
            let txt = r.text().await.unwrap_or_default();
            extract_changelog_section(&txt, &tag_name)
        }
        _ => String::new(),
    };

    Ok(Some(ReleaseInfo {
        name: format!("Lumify {tag_name}"),
        tag_name,
        body,
        html_url: final_url,
        asset_url,
        asset_name,
        asset_size: None,
        is_newer,
    }))
}

/// Checks GitHub Releases for a newer version than `current_version`.
/// Automatically falls back to the rate-limit-free web redirect + raw CHANGELOG when `api.github.com` is rate-limited.
pub async fn check_for_updates(
    github_repo: &str,
    current_version: &str,
) -> Result<Option<ReleaseInfo>> {
    let repo = if github_repo.eq_ignore_ascii_case("KawaiiErdem/lumify") {
        "KawaiiErdem/Lumify"
    } else {
        github_repo.trim()
    };
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let client = reqwest::Client::builder()
        .user_agent(format!("Lumify/{current_version}"))
        .timeout(std::time::Duration::from_secs(12))
        .build()?;

    if let Ok(resp) = client.get(url).send().await
        && resp.status().is_success()
        && let Ok(release) = resp.json::<GithubRelease>().await
    {
        let is_newer = is_version_newer(current_version, &release.tag_name);
        let (asset_url, asset_name, asset_size) = match select_platform_asset(&release.assets) {
            Some(a) => (Some(a.browser_download_url.clone()), Some(a.name.clone()), a.size),
            None => (None, None, None),
        };
        return Ok(Some(ReleaseInfo {
            name: release.name.unwrap_or_else(|| release.tag_name.clone()),
            tag_name: release.tag_name,
            body: release.body.unwrap_or_default(),
            html_url: release.html_url,
            asset_url,
            asset_name,
            asset_size,
            is_newer,
        }));
    }

    check_for_updates_web_fallback(&client, repo, current_version).await
}

fn select_platform_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    #[cfg(target_os = "windows")]
    {
        // Always prefer the real Inno Setup installer (.exe) for seamless 1-click updates!
        if let Some(a) = assets.iter().find(|a| {
            let l = a.name.to_lowercase();
            l.contains("setup") && l.ends_with(".exe")
        }) {
            return Some(a);
        }
        if let Some(a) = assets.iter().find(|a| a.name.to_lowercase().ends_with(".exe")) {
            return Some(a);
        }
        return assets
            .iter()
            .find(|a| a.name.to_lowercase().contains("windows"));
    }
    #[cfg(target_os = "linux")]
    {
        return assets.iter().find(|a| {
            let l = a.name.to_lowercase();
            l.contains("linux") && l.ends_with(".tar.gz")
        });
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = assets;
        None
    }
}

/// Streams the update package to `dest_dir` while updating `progress_pct` (`0..=100`).
pub async fn download_update_with_progress(
    url: &str,
    file_name: &str,
    dest_dir: &Path,
    known_size: Option<u64>,
    progress_pct: Arc<AtomicU8>,
) -> Result<PathBuf> {
    tokio::fs::create_dir_all(dest_dir).await?;
    let final_path = dest_dir.join(file_name);
    let part_path = dest_dir.join(format!("{file_name}.part"));

    progress_pct.store(1, Ordering::Relaxed);

    let client = reqwest::Client::builder()
        .user_agent("Lumify-Updater/1.1.0")
        .timeout(std::time::Duration::from_secs(300))
        .build()?;

    let mut resp = client
        .get(url)
        .send()
        .await
        .context("Güncelleme indirilemedi")?;
    if !resp.status().is_success() {
        return Err(anyhow!("Güncelleme indirilemedi: HTTP {}", resp.status()));
    }

    let total = resp.content_length().or(known_size).unwrap_or(0);
    let mut downloaded: u64 = 0;
    let mut file = tokio::fs::File::create(&part_path).await?;
    use tokio::io::AsyncWriteExt;

    while let Some(chunk) = resp.chunk().await.context("İndirme akışı kesildi")? {
        file.write_all(&chunk).await?;
        downloaded += chunk.len() as u64;
        if total > 0 {
            let pct = ((downloaded.saturating_mul(100)) / total).min(99) as u8;
            progress_pct.store(pct.max(1), Ordering::Relaxed);
        }
    }
    file.flush().await?;
    drop(file);

    tokio::fs::rename(&part_path, &final_path).await?;
    progress_pct.store(100, Ordering::Relaxed);
    Ok(final_path)
}

/// Launches the downloaded installer (Windows) or extracts & runs `install.sh` (Linux).
pub async fn apply_downloaded_update(file_path: &Path) -> Result<Option<PathBuf>> {
    #[cfg(target_os = "windows")]
    {
        let lower = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();
        if lower.ends_with(".exe") {
            std::process::Command::new(file_path)
                .args(["/SILENT", "/CLOSEAPPLICATIONS", "/RESTARTAPPLICATIONS"])
                .spawn()
                .context("Kurulum sihirbazı başlatılamadı")?;
            return Ok(None);
        }
        return Err(anyhow!("Otomatik kurulum yalnızca .exe kurulum dosyası için desteklenir"));
    }

    #[cfg(target_os = "linux")]
    {
        let extract_dir = file_path
            .parent()
            .unwrap_or_else(|| Path::new("/tmp"))
            .join("lumify-update-extract");
        let _ = tokio::fs::remove_dir_all(&extract_dir).await;
        tokio::fs::create_dir_all(&extract_dir).await?;

        let status = tokio::process::Command::new("tar")
            .args([
                "-xzf",
                &file_path.to_string_lossy(),
                "-C",
                &extract_dir.to_string_lossy(),
            ])
            .status()
            .await
            .context("Güncelleme arşivi açılamadı")?;
        if !status.success() {
            return Err(anyhow!("tar çıkarma işlemi başarısız oldu"));
        }

        let installer = extract_dir.join("lumify").join("install.sh");
        if installer.is_file() {
            let output = tokio::process::Command::new("bash")
                .arg(&installer)
                .output()
                .await
                .context("install.sh çalıştırılamadı")?;
            if !output.status.success() {
                let err_txt = String::from_utf8_lossy(&output.stderr).trim().to_string();
                let fallback_err = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let detail = if !err_txt.is_empty() {
                    err_txt
                } else {
                    fallback_err
                };
                if detail.is_empty() {
                    return Err(anyhow!("install.sh hata ile tamamlandı"));
                }
                return Err(anyhow!("install.sh hatası: {detail}"));
            }
            let _ = tokio::fs::remove_dir_all(&extract_dir).await;
            if let Some(home) = dirs::home_dir() {
                let installed_bin = home.join(".local/share/lumify/lumify");
                if installed_bin.is_file() {
                    return Ok(Some(installed_bin));
                }
            }
        }
        Ok(None)
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = file_path;
        Err(anyhow!("Bu platform için otomatik kurulum desteklenmiyor"))
    }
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
        assert!(is_version_newer("1.0.3", "v1.1.0"));
        assert!(!is_version_newer("0.2.0", "v0.2.0"));
        assert!(!is_version_newer("1.0.0", "v0.9.9"));
    }

    #[test]
    fn selects_setup_exe_on_windows_or_tarball_on_linux() {
        let assets = vec![
            GithubAsset {
                name: "lumify-windows-x86_64.zip".into(),
                browser_download_url: "https://example.com/win.zip".into(),
                size: Some(100),
            },
            GithubAsset {
                name: "Lumify-Setup-v1.1.0.exe".into(),
                browser_download_url: "https://example.com/setup.exe".into(),
                size: Some(50),
            },
            GithubAsset {
                name: "lumify-linux-x86_64.tar.gz".into(),
                browser_download_url: "https://example.com/linux.tar.gz".into(),
                size: Some(80),
            },
        ];
        let picked = select_platform_asset(&assets).expect("asset should match platform");
        #[cfg(target_os = "windows")]
        assert_eq!(picked.name, "Lumify-Setup-v1.1.0.exe");
        #[cfg(target_os = "linux")]
        assert_eq!(picked.name, "lumify-linux-x86_64.tar.gz");
    }
}
