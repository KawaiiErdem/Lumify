use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};

/// Hard client-side avatar upload limit (matches Supabase `avatars` bucket 2 MB server limit!).
pub const MAX_AVATAR_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudSyncPayload {
    pub liked_track_ids: Vec<String>,
    pub playlists_json: String,
    pub theme_toml: String,
    pub language: String,
    pub lyrics_offset_ms: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupabaseAuthResult {
    pub user_id: String,
    pub email: Option<String>,
    pub access_token: String,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
}

/// Validates a Lumify `@username`: 3..=24 chars, lowercase ASCII letters, digits, `_`, or `.`.
pub fn validate_username(raw: &str) -> Result<String> {
    let clean = raw.trim().trim_start_matches('@').to_lowercase();
    if clean.len() < 3 || clean.len() > 24 {
        return Err(anyhow!("Kullanıcı adı 3 ile 24 karakter arasında olmalıdır."));
    }
    if !clean
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.')
    {
        return Err(anyhow!(
            "Kullanıcı adı yalnızca küçük harf, rakam, '_' ve '.' içerebilir."
        ));
    }
    Ok(clean)
}

/// Validates an avatar image against the strict 2 MB limit & allowed formats (PNG/JPG/WebP)
/// and copies it into `profile_dir/avatar.<ext>` for crisp, fast local display & optional cloud upload.
pub fn validate_and_stage_avatar(src_path: &Path, profile_dir: &Path) -> Result<PathBuf> {
    let meta = std::fs::metadata(src_path).context("Profil fotoğrafı okunamadı")?;
    if meta.len() == 0 {
        return Err(anyhow!("Seçilen dosya boş."));
    }
    if meta.len() > MAX_AVATAR_BYTES {
        let mb = meta.len() as f64 / (1024.0 * 1024.0);
        return Err(anyhow!(
            "Profil fotoğrafı en fazla 2 MB olabilir (seçilen: {mb:.1} MB)."
        ));
    }
    let ext = src_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return Err(anyhow!(
            "Yalnızca PNG, JPG veya WebP görselleri desteklenir."
        ));
    }
    // Verify image magic bytes (prevents spoofed HTML/SVG renamed to .png!)
    let bytes = std::fs::read(src_path)?;
    let valid_magic = bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) // PNG
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF]) // JPEG
        || (bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP"); // WebP
    if !valid_magic {
        return Err(anyhow!("Geçersiz görsel dosyası (PNG/JPEG/WebP doğrulanamadı)."));
    }

    std::fs::create_dir_all(profile_dir)?;
    let dest = profile_dir.join(format!("avatar.{ext}"));
    std::fs::write(&dest, &bytes)?;
    Ok(dest)
}

/// Opens Supabase OAuth PKCE flow in the user's browser for `"google"` or `"discord"`.
pub fn build_supabase_oauth_url(supabase_url: &str, provider: &str) -> Result<String> {
    let base = supabase_url.trim().trim_end_matches('/');
    if !base.starts_with("https://") {
        return Err(anyhow!(
            "Supabase URL'si https:// ile başlamalıdır (Ayarlar veya Profil'den tanımlanır)."
        ));
    }
    let url = reqwest::Url::parse_with_params(
        &format!("{base}/auth/v1/authorize"),
        &[
            ("provider", provider),
            ("redirect_to", "http://127.0.0.1:43822/auth/callback"),
        ],
    )?;
    Ok(url.to_string())
}

/// Pushes the user's encrypted-in-transit sync state to Supabase (`user_sync_state` RLS table).
pub async fn push_cloud_sync_state(
    supabase_url: &str,
    anon_key: &str,
    access_token: &str,
    user_id: &str,
    payload: &CloudSyncPayload,
) -> Result<()> {
    let base = supabase_url.trim().trim_end_matches('/');
    if !base.starts_with("https://") || anon_key.trim().is_empty() || access_token.trim().is_empty() {
        return Err(anyhow!("Bulut senkronizasyonu için Supabase oturumu gerekli."));
    }
    let client = reqwest::Client::builder()
        .user_agent("Lumify/1.3.0")
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let url = format!("{base}/rest/v1/user_sync_state");
    let body = serde_json::json!({
        "user_id": user_id,
        "payload": payload,
    });
    let resp = client
        .post(&url)
        .header("apikey", anon_key.trim())
        .header("Prefer", "resolution=merge-duplicates")
        .bearer_auth(access_token.trim())
        .json(&body)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Bulut senkron hatası: HTTP {}", resp.status()));
    }
    Ok(())
}

/// Pulls the user's sync state from Supabase (`user_sync_state` RLS table).
pub async fn pull_cloud_sync_state(
    supabase_url: &str,
    anon_key: &str,
    access_token: &str,
    user_id: &str,
) -> Result<Option<CloudSyncPayload>> {
    let base = supabase_url.trim().trim_end_matches('/');
    if !base.starts_with("https://") || anon_key.trim().is_empty() || access_token.trim().is_empty() {
        return Err(anyhow!("Bulut senkronizasyonu için Supabase oturumu gerekli."));
    }
    let client = reqwest::Client::builder()
        .user_agent("Lumify/1.3.0")
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let url = format!("{base}/rest/v1/user_sync_state?user_id=eq.{user_id}&select=payload");
    let resp = client
        .get(&url)
        .header("apikey", anon_key.trim())
        .bearer_auth(access_token.trim())
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Bulut senkron okuma hatası: HTTP {}", resp.status()));
    }
    let rows: Vec<serde_json::Value> = resp.json().await?;
    let Some(payload_val) = rows.first().and_then(|r| r.get("payload")).cloned() else {
        return Ok(None);
    };
    let parsed: CloudSyncPayload = serde_json::from_value(payload_val)?;
    Ok(Some(parsed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_validation_blocks_unsafe_chars() {
        assert_eq!(validate_username("@Kawaii_Erdem.1").unwrap(), "kawaii_erdem.1");
        assert!(validate_username("ab").is_err());
        assert!(validate_username("bad name!").is_err());
        assert!(validate_username("<script>").is_err());
    }

    #[test]
    fn avatar_validation_rejects_oversized_and_spoofed_files() {
        let dir = std::env::temp_dir().join("lumify_avatar_sec_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // Spoofed HTML renamed to .png MUST be rejected!
        let fake_png = dir.join("evil.png");
        std::fs::write(&fake_png, b"<html><script>alert(1)</script></html>").unwrap();
        assert!(validate_and_stage_avatar(&fake_png, &dir.join("out")).is_err());

        // Oversized (>2 MB) PNG MUST be rejected!
        let big_png = dir.join("big.png");
        let mut big = vec![0x89, 0x50, 0x4E, 0x47];
        big.resize((MAX_AVATAR_BYTES + 1024) as usize, 0);
        std::fs::write(&big_png, &big).unwrap();
        assert!(validate_and_stage_avatar(&big_png, &dir.join("out")).is_err());

        // Valid small PNG MUST pass!
        let good_png = dir.join("good.png");
        std::fs::write(&good_png, &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]).unwrap();
        assert!(validate_and_stage_avatar(&good_png, &dir.join("out")).is_ok());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
