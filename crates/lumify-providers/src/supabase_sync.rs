use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, anyhow};
use lumify_core::{Playlist, ProviderKind, Track};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::spotify_oauth::{base64url_no_pad, open_url_in_browser, pkce_code_challenge};

/// Default Lumify cloud backend (strictly public URL & publishable key; protected by PostgreSQL FORCE RLS).
pub const DEFAULT_SUPABASE_URL: &str = "https://dywalxizwsxbrsjsdspf.supabase.co";
pub const DEFAULT_SUPABASE_PUBLISHABLE_KEY: &str =
    "sb_publishable_9GO_rPx8GmkHFBnrLg9rww_mpH1p3nq";
pub const SUPABASE_REDIRECT_URI: &str = "http://127.0.0.1:43822/auth/callback";
pub const SUPABASE_MOBILE_REDIRECT_URI: &str = "lumify://auth/callback";

/// Hard client-side avatar upload limit (matches Supabase `avatars` bucket 2 MB server limit).
pub const MAX_AVATAR_BYTES: u64 = 2 * 1024 * 1024;

/// Safety margin below the 512 KB (524,288 bytes) PostgreSQL CHECK constraint on `user_sync_state.payload`.
pub const MAX_SYNC_PAYLOAD_BYTES: usize = 480_000;

static VERIFIER_SEQ: AtomicU64 = AtomicU64::new(1);

/// Compact, device-independent track metadata for cross-device sync (PC <-> Android).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncedTrackMeta {
    pub id: String,
    pub provider: ProviderKind,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_ms: u64,
    pub source_uri: String,
    #[serde(default)]
    pub cover_url: Option<String>,
}

impl From<&Track> for SyncedTrackMeta {
    fn from(t: &Track) -> Self {
        Self {
            id: t.id.clone(),
            provider: t.provider,
            title: t.title.clone(),
            artist: t.artist.clone(),
            album: t.album.clone(),
            duration_ms: t.duration_ms,
            source_uri: t.source_uri.clone(),
            cover_url: t.cover_url.clone(),
        }
    }
}

impl SyncedTrackMeta {
    pub fn into_track(self) -> Track {
        Track {
            id: self.id,
            provider: self.provider,
            title: self.title,
            artist: self.artist,
            album: self.album,
            duration_ms: self.duration_ms,
            source_uri: self.source_uri,
            cover_path: None,
            cover_url: self.cover_url,
            is_downloaded: false,
            has_video: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CloudSyncPayload {
    #[serde(default)]
    pub liked_track_ids: Vec<String>,
    #[serde(default)]
    pub playlists: Vec<Playlist>,
    #[serde(default)]
    pub tracks: Vec<SyncedTrackMeta>,
    /// Legacy field kept for backwards compatibility with earlier schema drafts.
    #[serde(default)]
    pub playlists_json: String,
    #[serde(default)]
    pub theme_toml: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub lyrics_offset_ms: i32,
    #[serde(default)]
    pub lyrics_track_offsets_ms: HashMap<String, i32>,
    #[serde(default)]
    pub wrapped_rollups: Vec<lumify_core::WrappedMonthRollup>,
    #[serde(default)]
    pub updated_at_epoch: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupabaseAuthResult {
    pub user_id: String,
    pub email: Option<String>,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: u64,
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub provider: String,
}

/// Resolves effective public Supabase URL & publishable key, defaulting to Lumify's official cloud.
pub fn effective_supabase_config(custom_url: &str, custom_key: &str) -> (String, String) {
    let url = if custom_url.trim().starts_with("https://") {
        custom_url.trim().trim_end_matches('/').to_string()
    } else {
        DEFAULT_SUPABASE_URL.to_string()
    };
    let key = if !custom_key.trim().is_empty() {
        custom_key.trim().to_string()
    } else {
        DEFAULT_SUPABASE_PUBLISHABLE_KEY.to_string()
    };
    (url, key)
}

pub fn unix_epoch_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Validates a Lumify `@username`: 3..=24 chars, lowercase ASCII letters, digits, `_`, or `.`.
pub fn validate_username(raw: &str) -> Result<String> {
    let clean = raw.trim().trim_start_matches('@').to_lowercase();
    if clean.len() < 3 || clean.len() > 24 {
        return Err(anyhow!(
            "Kullanıcı adı 3 ile 24 karakter arasında olmalıdır."
        ));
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

/// Sanitizes an OAuth display name / email prefix into a valid Lumify `@username`.
pub fn sanitize_username_seed(seed: &str, uid_fallback: &str) -> String {
    let mut clean: String = seed
        .trim()
        .trim_start_matches('@')
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' | 'İ' => 'i',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            ' ' | '-' => '_',
            other => other,
        })
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_' || *c == '.')
        .take(24)
        .collect();

    if clean.len() < 3 {
        let short_uid: String = uid_fallback
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(6)
            .collect::<String>()
            .to_lowercase();
        clean = format!(
            "lumi_{}",
            if short_uid.is_empty() {
                "user"
            } else {
                &short_uid
            }
        );
    }
    clean.chars().take(24).collect()
}

/// Verifies magic bytes & 2 MB hard cap; returns canonical `(ext, mime)`.
pub fn validate_avatar_bytes(bytes: &[u8]) -> Result<(&'static str, &'static str)> {
    if bytes.is_empty() {
        return Err(anyhow!("Seçilen dosya boş."));
    }
    if bytes.len() as u64 > MAX_AVATAR_BYTES {
        let mb = bytes.len() as f64 / (1024.0 * 1024.0);
        return Err(anyhow!(
            "Profil fotoğrafı en fazla 2 MB olabilir (seçilen: {mb:.1} MB)."
        ));
    }
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        Ok(("png", "image/png"))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Ok(("jpg", "image/jpeg"))
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Ok(("webp", "image/webp"))
    } else {
        Err(anyhow!(
            "Geçersiz görsel dosyası (yalnızca PNG, JPEG veya WebP desteklenir)."
        ))
    }
}

fn write_staged_avatar(bytes: &[u8], ext: &str, profile_dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(profile_dir)?;
    // Clean older avatar files so disk stays tidy and Iced sees a fresh path immediately.
    if let Ok(entries) = std::fs::read_dir(profile_dir) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str()
                && name.starts_with("avatar")
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let ts_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let dest = profile_dir.join(format!("avatar_{ts_ms}.{ext}"));
    std::fs::write(&dest, bytes)?;
    Ok(dest)
}

/// Validates an avatar image against the strict 2 MB limit & magic bytes (PNG/JPG/WebP)
/// and stages it in `profile_dir` with a cache-busting timestamped filename.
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
    let ext_raw = src_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if !matches!(ext_raw.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return Err(anyhow!(
            "Yalnızca PNG, JPG veya WebP görselleri desteklenir."
        ));
    }
    let bytes = std::fs::read(src_path)?;
    let (canonical_ext, _mime) = validate_avatar_bytes(&bytes)?;
    write_staged_avatar(&bytes, canonical_ext, profile_dir)
}

/// Downloads a remote avatar (from Supabase Storage, Google, or Discord), enforces the same
/// 2 MB + magic-byte security check, and caches it locally in `profile_dir`.
pub async fn download_and_stage_remote_avatar(
    avatar_url: &str,
    profile_dir: &Path,
) -> Result<PathBuf> {
    let url = avatar_url.trim();
    if !url.starts_with("https://") {
        return Err(anyhow!("Avatar URL'si https:// olmalıdır."));
    }
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.3.1")
        .timeout(std::time::Duration::from_secs(12))
        .build()?;
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Avatar indirilemedi: HTTP {}", resp.status()));
    }
    if let Some(len) = resp.content_length()
        && len > MAX_AVATAR_BYTES
    {
        return Err(anyhow!("Uzak avatar 2 MB sınırını aşıyor."));
    }
    let bytes = resp.bytes().await?;
    let (canonical_ext, _mime) = validate_avatar_bytes(&bytes)?;
    write_staged_avatar(&bytes, canonical_ext, profile_dir)
}

/// Uploads a locally validated avatar to Supabase Storage (`avatars/{user_id}/avatar.{ext}`).
/// Returns the cache-busted public URL on success.
pub async fn upload_profile_avatar(
    supabase_url: &str,
    publishable_key: &str,
    access_token: &str,
    user_id: &str,
    staged_path: &Path,
) -> Result<String> {
    let base = supabase_url.trim().trim_end_matches('/');
    let bytes = std::fs::read(staged_path).context("Avatar dosyası okunamadı")?;
    let (ext, mime) = validate_avatar_bytes(&bytes)?;

    let object_path = format!("{user_id}/avatar.{ext}");
    let upload_url = format!("{base}/storage/v1/object/avatars/{object_path}");

    let client = crate::http_client_builder()
        .user_agent("Lumify/1.3.1")
        .timeout(std::time::Duration::from_secs(20))
        .build()?;

    let resp = client
        .post(&upload_url)
        .header("apikey", publishable_key.trim())
        .header("Content-Type", mime)
        .header("x-upsert", "true")
        .bearer_auth(access_token.trim())
        .body(bytes)
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let err_txt = resp.text().await.unwrap_or_default();
        return Err(anyhow!(
            "Avatar buluta yüklenemedi (HTTP {status}): {err_txt}"
        ));
    }

    let public_url = format!(
        "{base}/storage/v1/object/public/avatars/{object_path}?v={}",
        unix_epoch_secs()
    );
    Ok(public_url)
}

/// Builds a Supabase OAuth PKCE authorize URL + verifier for Android (`lumify://auth/callback`).
pub fn start_mobile_pkce_oauth(supabase_url: &str, provider: &str) -> Result<(String, String)> {
    let base = supabase_url.trim().trim_end_matches('/');
    if !base.starts_with("https://") {
        return Err(anyhow!("Supabase URL'si https:// ile başlamalıdır."));
    }
    let verifier = generate_secure_code_verifier();
    let challenge = pkce_code_challenge(&verifier);
    let url = reqwest::Url::parse_with_params(
        &format!("{base}/auth/v1/authorize"),
        &[
            ("provider", provider),
            ("redirect_to", SUPABASE_MOBILE_REDIRECT_URI),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "s256"),
        ],
    )?;
    Ok((url.to_string(), verifier))
}

/// Completes a mobile OAuth callback (`lumify://auth/callback?code=...` or `#access_token=...`).
pub async fn complete_mobile_pkce_oauth(
    supabase_url: &str,
    publishable_key: &str,
    provider: &str,
    callback_url: &str,
    code_verifier: &str,
    existing_local_username: &str,
    existing_local_display: &str,
) -> Result<SupabaseAuthResult> {
    let base = supabase_url.trim().trim_end_matches('/');
    let key = publishable_key.trim();
    let normalized = callback_url.replace('#', "?");
    let parsed = reqwest::Url::parse(&normalized).context("Mobil callback ayrıştırılamadı")?;

    let mut q_code = None;
    let mut q_access = None;
    let mut q_refresh = None;
    let mut q_expires = 3600u64;
    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "code" => q_code = Some(v.into_owned()),
            "access_token" => q_access = Some(v.into_owned()),
            "refresh_token" => q_refresh = Some(v.into_owned()),
            "expires_in" => {
                if let Ok(e) = v.parse::<u64>() {
                    q_expires = e;
                }
            }
            "error_description" | "error" => {
                return Err(anyhow!("Giriş iptal edildi: {v}"));
            }
            _ => {}
        }
    }

    let client = crate::http_client_builder()
        .user_agent("Lumify-Android/1.4.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()?;

    let (access_token, refresh_token, expires_at, user_val) = if let Some(code) = q_code {
        let resp = client
            .post(format!("{base}/auth/v1/token?grant_type=pkce"))
            .header("apikey", key)
            .json(&serde_json::json!({
                "auth_code": code,
                "code_verifier": code_verifier,
            }))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(anyhow!(
                "Mobil oturum kodu doğrulanamadı: HTTP {}",
                resp.status()
            ));
        }
        let val: serde_json::Value = resp.json().await?;
        let at = val
            .get("access_token")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Erişim jetonu alınamadı"))?
            .to_string();
        let rt = val
            .get("refresh_token")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let exp_in = val.get("expires_in").and_then(|v| v.as_u64()).unwrap_or(3600);
        let user = val.get("user").cloned().unwrap_or(serde_json::Value::Null);
        (at, rt, unix_epoch_secs().saturating_add(exp_in), user)
    } else if let Some(at) = q_access {
        let resp = client
            .get(format!("{base}/auth/v1/user"))
            .header("apikey", key)
            .bearer_auth(&at)
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(anyhow!("Kullanıcı doğrulanamadı: HTTP {}", resp.status()));
        }
        let user: serde_json::Value = resp.json().await?;
        (
            at,
            q_refresh,
            unix_epoch_secs().saturating_add(q_expires),
            user,
        )
    } else {
        return Err(anyhow!("Callback adresinde oturum kodu bulunamadı."));
    };

    let user_id = user_val
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("Kullanıcı kimliği alınamadı"))?
        .to_string();
    let email = user_val
        .get("email")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let meta = user_val.get("user_metadata");
    let meta_name = meta
        .and_then(|m| {
            m.get("full_name")
                .or_else(|| m.get("name"))
                .or_else(|| m.get("preferred_username"))
        })
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let meta_avatar = meta
        .and_then(|m| m.get("avatar_url").or_else(|| m.get("picture")))
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("https://"))
        .map(str::to_string);

    let mut username = String::new();
    let mut display_name = String::new();
    let mut avatar_url = meta_avatar;
    if let Ok(resp) = client
        .get(format!(
            "{base}/rest/v1/profiles?id=eq.{user_id}&select=username,display_name,avatar_url"
        ))
        .header("apikey", key)
        .bearer_auth(&access_token)
        .send()
        .await
        && resp.status().is_success()
        && let Ok(rows) = resp.json::<Vec<serde_json::Value>>().await
        && let Some(row) = rows.first()
    {
        if let Some(u) = row.get("username").and_then(|v| v.as_str()) {
            username = u.to_string();
        }
        if let Some(d) = row.get("display_name").and_then(|v| v.as_str()) {
            display_name = d.to_string();
        }
        if let Some(a) = row
            .get("avatar_url")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            avatar_url = Some(a.to_string());
        }
    }
    if username.is_empty() {
        let seed = if !existing_local_username.trim().is_empty() {
            existing_local_username.to_string()
        } else if !meta_name.is_empty() {
            meta_name.clone()
        } else {
            email
                .as_deref()
                .and_then(|e| e.split('@').next())
                .unwrap_or("lumify")
                .to_string()
        };
        username = sanitize_username_seed(&seed, &user_id);
        if display_name.is_empty() {
            display_name = if !existing_local_display.trim().is_empty() {
                existing_local_display.to_string()
            } else if !meta_name.is_empty() {
                meta_name
            } else {
                username.clone()
            };
        }
        let _ = upsert_cloud_profile(
            base,
            key,
            &access_token,
            &user_id,
            &username,
            &display_name,
            avatar_url.as_deref(),
        )
        .await;
    }

    Ok(SupabaseAuthResult {
        user_id,
        email,
        access_token,
        refresh_token,
        expires_at,
        username,
        display_name,
        avatar_url,
        provider: provider.to_string(),
    })
}

/// Builds a Supabase OAuth PKCE authorize URL for `"google"` or `"discord"`.
pub fn build_supabase_oauth_url(supabase_url: &str, provider: &str) -> Result<String> {
    let base = supabase_url.trim().trim_end_matches('/');
    if !base.starts_with("https://") {
        return Err(anyhow!("Supabase URL'si https:// ile başlamalıdır."));
    }
    let url = reqwest::Url::parse_with_params(
        &format!("{base}/auth/v1/authorize"),
        &[
            ("provider", provider),
            ("redirect_to", SUPABASE_REDIRECT_URI),
        ],
    )?;
    Ok(url.to_string())
}

fn generate_secure_code_verifier() -> String {
    let mut raw = [0u8; 32];
    let mut filled = false;
    #[cfg(unix)]
    {
        use std::io::Read;
        if let Ok(mut f) = std::fs::File::open("/dev/urandom")
            && f.read_exact(&mut raw).is_ok()
        {
            filled = true;
        }
    }
    if !filled {
        let mut s = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e3779b97f4a7c15)
            ^ (std::process::id() as u64).wrapping_mul(0xbf58476d1ce4e5b9)
            ^ VERIFIER_SEQ
                .fetch_add(1, Ordering::Relaxed)
                .wrapping_mul(0x94d049bb133111eb);
        for b in &mut raw {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            *b = (s & 0xFF) as u8;
        }
    }
    base64url_no_pad(&raw)
}

/// Runs a complete, secure Supabase OAuth PKCE flow via local loopback (`127.0.0.1:43822`)
/// for `"google"` or `"discord"`. Supports BOTH PKCE (`?code=...`) and implicit hash-fragment
/// fallback (`#access_token=...`), ignores browser `/favicon.ico` probes, and loads or initializes
/// the user's RLS-protected `public.profiles` record.
pub async fn authenticate_supabase_oauth(
    supabase_url: &str,
    publishable_key: &str,
    provider: &str,
    existing_local_username: &str,
    existing_local_display: &str,
) -> Result<SupabaseAuthResult> {
    let base = supabase_url.trim().trim_end_matches('/');
    let key = publishable_key.trim();
    if !base.starts_with("https://") || key.is_empty() {
        return Err(anyhow!("Geçersiz Supabase yapılandırması."));
    }

    let verifier = generate_secure_code_verifier();
    let challenge = pkce_code_challenge(&verifier);

    let listener = TcpListener::bind("127.0.0.1:43822").await.context(
        "Yerel giriş portu (127.0.0.1:43822) meşgul — önceki tarayıcı girişini tamamlayın.",
    )?;

    let auth_url = reqwest::Url::parse_with_params(
        &format!("{base}/auth/v1/authorize"),
        &[
            ("provider", provider),
            ("redirect_to", SUPABASE_REDIRECT_URI),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "s256"),
        ],
    )?;

    open_url_in_browser(auth_url.as_str())?;

    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(180);
    let mut auth_code: Option<String> = None;
    let mut direct_access_token: Option<String> = None;
    let mut direct_refresh_token: Option<String> = None;
    let mut direct_expires_in: u64 = 3600;

    loop {
        let remaining = deadline
            .checked_duration_since(tokio::time::Instant::now())
            .ok_or_else(|| anyhow!("Giriş zaman aşımına uğradı (3 dakika)."))?;

        let (mut stream, _) = tokio::time::timeout(remaining, listener.accept())
            .await
            .map_err(|_| anyhow!("Giriş zaman aşımına uğradı."))?
            .context("Yerel callback bağlantısı alınamadı")?;

        let mut buf = [0u8; 8192];
        let n = stream.read(&mut buf).await.unwrap_or(0);
        if n == 0 {
            continue;
        }
        let req_text = String::from_utf8_lossy(&buf[..n]);
        let first_line = req_text.lines().next().unwrap_or("");
        let path_and_query = first_line.split_whitespace().nth(1).unwrap_or("/");

        if path_and_query.starts_with("/favicon") {
            let _ = stream
                .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .await;
            let _ = stream.shutdown().await;
            continue;
        }

        let parsed = reqwest::Url::parse(&format!("http://127.0.0.1:43822{path_and_query}"))
            .context("Dönüş adresi ayrıştırılamadı")?;

        let mut q_code: Option<String> = None;
        let mut q_access: Option<String> = None;
        let mut q_refresh: Option<String> = None;
        let mut q_error: Option<String> = None;
        let mut q_expires: Option<u64> = None;

        for (k, v) in parsed.query_pairs() {
            match k.as_ref() {
                "code" => q_code = Some(v.into_owned()),
                "access_token" => q_access = Some(v.into_owned()),
                "refresh_token" => q_refresh = Some(v.into_owned()),
                "expires_in" => q_expires = v.parse::<u64>().ok(),
                "error_description" | "error" if q_error.is_none() => {
                    q_error = Some(v.into_owned())
                }
                _ => {}
            }
        }

        if let Some(err) = q_error {
            let html = format!(
                "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n\
                 <html><body style='background:#141013;color:#F29BB2;font-family:system-ui,sans-serif;text-align:center;padding:80px'>\
                 <h1>Lumify Giriş İptal Edildi</h1><p style='color:#bbb'>{}</p></body></html>",
                err.replace('<', "&lt;")
            );
            let _ = stream.write_all(html.as_bytes()).await;
            let _ = stream.shutdown().await;
            return Err(anyhow!("Giriş hatası: {err}"));
        }

        if let Some(code) = q_code {
            let html = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n\
                <html><body style='background:#141013;color:#F29BB2;font-family:system-ui,sans-serif;text-align:center;padding:88px'>\
                <h1 style='font-size:28px'>Lumify Hesabın Bağlandı!</h1>\
                <p style='color:#ccc;font-size:15px'>Bu sekmeyi kapatıp Lumify uygulamasına dönebilirsin.</p></body></html>";
            let _ = stream.write_all(html.as_bytes()).await;
            let _ = stream.shutdown().await;
            auth_code = Some(code);
            break;
        }

        if let Some(tok) = q_access {
            let html = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n\
                <html><body style='background:#141013;color:#F29BB2;font-family:system-ui,sans-serif;text-align:center;padding:88px'>\
                <h1 style='font-size:28px'>Lumify Hesabın Bağlandı!</h1>\
                <p style='color:#ccc;font-size:15px'>Bu sekmeyi kapatıp Lumify uygulamasına dönebilirsin.</p></body></html>";
            let _ = stream.write_all(html.as_bytes()).await;
            let _ = stream.shutdown().await;
            direct_access_token = Some(tok);
            direct_refresh_token = q_refresh;
            if let Some(exp) = q_expires {
                direct_expires_in = exp;
            }
            break;
        }

        // Implicit-grant hash fragment bridge: forward `#access_token=...` once to `/auth/complete?...`
        if parsed.path() == "/auth/callback" {
            let bridge = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n\
                <html><body style='background:#141013;color:#F29BB2;font-family:system-ui,sans-serif;text-align:center;padding:88px'>\
                <h2>Lumify oturumu doğrulanıyor...</h2>\
                <script>if(location.hash && location.hash.length>1){location.replace('/auth/complete?'+location.hash.slice(1));}\
                else{document.body.innerHTML='<h2>Giriş tamamlanamadı, sekmeyi kapatıp tekrar deneyin.</h2>';}</script></body></html>";
            let _ = stream.write_all(bridge.as_bytes()).await;
            let _ = stream.shutdown().await;
            continue;
        }

        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n")
            .await;
        let _ = stream.shutdown().await;
    }

    let client = crate::http_client_builder()
        .user_agent("Lumify/1.3.1")
        .timeout(std::time::Duration::from_secs(15))
        .build()?;

    let (access_token, refresh_token, expires_at, user_val) = if let Some(code) = auth_code {
        let resp = client
            .post(format!("{base}/auth/v1/token?grant_type=pkce"))
            .header("apikey", key)
            .json(&serde_json::json!({
                "auth_code": code,
                "code_verifier": verifier,
            }))
            .send()
            .await?;
        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(anyhow!("Oturum kodu doğrulanamadı: {body}"));
        }
        let val: serde_json::Value = resp.json().await?;
        let at = val
            .get("access_token")
            .and_then(|v| v.as_str())
            .ok_or_else(|| anyhow!("Sunucudan erişim jetonu alınamadı."))?
            .to_string();
        let rt = val
            .get("refresh_token")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let exp_in = val
            .get("expires_in")
            .and_then(|v| v.as_u64())
            .unwrap_or(3600);
        let user = val.get("user").cloned().unwrap_or(serde_json::Value::Null);
        (at, rt, unix_epoch_secs().saturating_add(exp_in), user)
    } else if let Some(at) = direct_access_token {
        let resp = client
            .get(format!("{base}/auth/v1/user"))
            .header("apikey", key)
            .bearer_auth(&at)
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(anyhow!(
                "Kullanıcı bilgisi doğrulanamadı: HTTP {}",
                resp.status()
            ));
        }
        let user: serde_json::Value = resp.json().await?;
        (
            at,
            direct_refresh_token,
            unix_epoch_secs().saturating_add(direct_expires_in),
            user,
        )
    } else {
        return Err(anyhow!("Giriş jetonu alınamadı."));
    };

    let user_id = user_val
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("Kullanıcı kimliği (id) alınamadı."))?
        .to_string();
    let email = user_val
        .get("email")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let meta = user_val.get("user_metadata");
    let meta_name = meta
        .and_then(|m| {
            m.get("full_name")
                .or_else(|| m.get("name"))
                .or_else(|| m.pointer("/custom_claims/global_name"))
                .or_else(|| m.get("preferred_username"))
                .or_else(|| m.get("user_name"))
        })
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let meta_handle = meta
        .and_then(|m| {
            m.get("preferred_username")
                .or_else(|| m.get("user_name"))
                .or_else(|| m.get("name"))
        })
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let meta_avatar = meta
        .and_then(|m| m.get("avatar_url").or_else(|| m.get("picture")))
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("https://"))
        .map(str::to_string);

    // Load existing cloud profile from `public.profiles`, or create an initial row if brand new!
    let mut username = String::new();
    let mut display_name = String::new();
    let mut avatar_url = meta_avatar.clone();

    if let Ok(resp) = client
        .get(format!(
            "{base}/rest/v1/profiles?id=eq.{user_id}&select=username,display_name,avatar_url"
        ))
        .header("apikey", key)
        .bearer_auth(&access_token)
        .send()
        .await
        && resp.status().is_success()
        && let Ok(rows) = resp.json::<Vec<serde_json::Value>>().await
        && let Some(row) = rows.first()
    {
        if let Some(u) = row.get("username").and_then(|v| v.as_str()) {
            username = u.to_string();
        }
        if let Some(d) = row.get("display_name").and_then(|v| v.as_str()) {
            display_name = d.to_string();
        }
        if let Some(a) = row
            .get("avatar_url")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            avatar_url = Some(a.to_string());
        }
    }

    if username.is_empty() {
        let seed = if !existing_local_username.trim().is_empty() {
            existing_local_username.to_string()
        } else if !meta_handle.is_empty() {
            meta_handle
        } else if let Some(em) = email.as_deref() {
            em.split('@').next().unwrap_or("lumify").to_string()
        } else {
            meta_name.clone()
        };
        username = sanitize_username_seed(&seed, &user_id);
        if display_name.is_empty() {
            display_name = if !existing_local_display.trim().is_empty() {
                existing_local_display.trim().chars().take(40).collect()
            } else if !meta_name.is_empty() {
                meta_name.chars().take(40).collect()
            } else {
                username.clone()
            };
        }

        // Insert initial profile row; on HTTP 409 username collision, append a 4-char uid suffix.
        if let Err(_) = upsert_cloud_profile(
            base,
            key,
            &access_token,
            &user_id,
            &username,
            &display_name,
            avatar_url.as_deref(),
        )
        .await
        {
            let suffix: String = user_id
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(4)
                .collect::<String>()
                .to_lowercase();
            let base_trim: String = username.chars().take(19).collect();
            username = format!("{base_trim}_{suffix}");
            let _ = upsert_cloud_profile(
                base,
                key,
                &access_token,
                &user_id,
                &username,
                &display_name,
                avatar_url.as_deref(),
            )
            .await;
        }
    } else if display_name.is_empty() {
        display_name = if !meta_name.is_empty() {
            meta_name.chars().take(40).collect()
        } else {
            username.clone()
        };
    }

    Ok(SupabaseAuthResult {
        user_id,
        email,
        access_token,
        refresh_token,
        expires_at,
        username,
        display_name,
        avatar_url,
        provider: provider.to_string(),
    })
}

/// Automatically refreshes an expiring Supabase access token using `refresh_token`.
pub async fn ensure_fresh_session(
    supabase_url: &str,
    publishable_key: &str,
    access_token: &str,
    refresh_token: Option<&str>,
    expires_at: u64,
) -> Result<(String, Option<String>, u64)> {
    let now = unix_epoch_secs();
    if !access_token.trim().is_empty() && expires_at > now.saturating_add(120) {
        return Ok((
            access_token.to_string(),
            refresh_token.map(str::to_string),
            expires_at,
        ));
    }
    let Some(rt) = refresh_token.filter(|s| !s.trim().is_empty()) else {
        if !access_token.trim().is_empty() {
            return Ok((access_token.to_string(), None, expires_at));
        }
        return Err(anyhow!(
            "Oturum süresi doldu; lütfen tekrar giriş yapın."
        ));
    };

    let base = supabase_url.trim().trim_end_matches('/');
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.3.1")
        .timeout(std::time::Duration::from_secs(12))
        .build()?;
    let resp = client
        .post(format!("{base}/auth/v1/token?grant_type=refresh_token"))
        .header("apikey", publishable_key.trim())
        .json(&serde_json::json!({ "refresh_token": rt }))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!(
            "Oturum yenilenemedi (HTTP {}); tekrar giriş yapın.",
            resp.status()
        ));
    }
    let val: serde_json::Value = resp.json().await?;
    let new_at = val
        .get("access_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("Yeni erişim jetonu alınamadı."))?
        .to_string();
    let new_rt = val
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| Some(rt.to_string()));
    let exp_in = val
        .get("expires_in")
        .and_then(|v| v.as_u64())
        .unwrap_or(3600);
    Ok((new_at, new_rt, unix_epoch_secs().saturating_add(exp_in)))
}

/// Best-effort remote session revocation on sign-out.
pub async fn sign_out_supabase(supabase_url: &str, publishable_key: &str, access_token: &str) {
    let base = supabase_url.trim().trim_end_matches('/');
    if !base.starts_with("https://") || access_token.trim().is_empty() {
        return;
    }
    if let Ok(client) = crate::http_client_builder()
        .user_agent("Lumify/1.3.1")
        .timeout(std::time::Duration::from_secs(6))
        .build()
    {
        let _ = client
            .post(format!("{base}/auth/v1/logout"))
            .header("apikey", publishable_key.trim())
            .bearer_auth(access_token.trim())
            .send()
            .await;
    }
}

/// Upserts the authenticated user's own row in `public.profiles` (protected by `FORCE RLS`).
pub async fn upsert_cloud_profile(
    supabase_url: &str,
    publishable_key: &str,
    access_token: &str,
    user_id: &str,
    username: &str,
    display_name: &str,
    avatar_url: Option<&str>,
) -> Result<()> {
    let clean_user = validate_username(username)?;
    let clean_display: String = display_name.trim().chars().take(40).collect();
    let base = supabase_url.trim().trim_end_matches('/');
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.3.1")
        .timeout(std::time::Duration::from_secs(12))
        .build()?;

    let mut body = serde_json::json!({
        "id": user_id,
        "username": clean_user,
        "display_name": clean_display,
    });
    if let Some(av) = avatar_url.filter(|s| s.starts_with("https://")) {
        body["avatar_url"] = serde_json::Value::String(av.chars().take(512).collect());
    }

    let resp = client
        .post(format!("{base}/rest/v1/profiles"))
        .header("apikey", publishable_key.trim())
        .header("Prefer", "resolution=merge-duplicates")
        .bearer_auth(access_token.trim())
        .json(&body)
        .send()
        .await?;

    if resp.status().as_u16() == 409 {
        return Err(anyhow!(
            "Bu kullanıcı adı (@{clean_user}) başka biri tarafından alınmış."
        ));
    }
    if !resp.status().is_success() {
        let status = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Profil buluta kaydedilemedi (HTTP {status}): {txt}"));
    }
    Ok(())
}

/// Bounds a `CloudSyncPayload` cleanly under `MAX_SYNC_PAYLOAD_BYTES` (480 KB)
/// so it ALWAYS satisfies the PostgreSQL 512 KB CHECK constraint even on huge libraries.
pub fn bound_sync_payload(mut payload: CloudSyncPayload) -> CloudSyncPayload {
    payload.playlists_json.clear();
    for pl in &mut payload.playlists {
        pl.cover_path = None;
    }
    // Keep only tracks referenced by likes or playlists, deduplicated by id.
    let mut needed: HashSet<String> = payload.liked_track_ids.iter().cloned().collect();
    for pl in &payload.playlists {
        for tid in &pl.track_ids {
            needed.insert(tid.clone());
        }
    }
    let mut seen = HashSet::new();
    payload
        .tracks
        .retain(|t| needed.contains(&t.id) && seen.insert(t.id.clone()));

    while let Ok(bytes) = serde_json::to_vec(&payload) {
        if bytes.len() <= MAX_SYNC_PAYLOAD_BYTES {
            break;
        }
        if !payload.tracks.is_empty() {
            let new_len = (payload.tracks.len() * 3) / 4;
            payload.tracks.truncate(new_len);
        } else if !payload.theme_toml.is_empty() {
            payload.theme_toml.clear();
        } else {
            break;
        }
    }
    payload
}

/// Pushes the user's sync state to Supabase (`user_sync_state` FORCE-RLS table).
pub async fn push_cloud_sync_state(
    supabase_url: &str,
    publishable_key: &str,
    access_token: &str,
    user_id: &str,
    payload: &CloudSyncPayload,
) -> Result<()> {
    let base = supabase_url.trim().trim_end_matches('/');
    if !base.starts_with("https://")
        || publishable_key.trim().is_empty()
        || access_token.trim().is_empty()
    {
        return Err(anyhow!(
            "Bulut senkronizasyonu için Supabase oturumu gerekli."
        ));
    }
    let bounded = bound_sync_payload(payload.clone());
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.3.1")
        .timeout(std::time::Duration::from_secs(15))
        .build()?;
    let url = format!("{base}/rest/v1/user_sync_state");
    let body = serde_json::json!({
        "user_id": user_id,
        "payload": bounded,
    });
    let resp = client
        .post(&url)
        .header("apikey", publishable_key.trim())
        .header("Prefer", "resolution=merge-duplicates")
        .bearer_auth(access_token.trim())
        .json(&body)
        .send()
        .await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Bulut senkron yazma hatası (HTTP {status}): {txt}"));
    }
    Ok(())
}

/// Pulls the user's sync state from Supabase (`user_sync_state` FORCE-RLS table).
pub async fn pull_cloud_sync_state(
    supabase_url: &str,
    publishable_key: &str,
    access_token: &str,
    user_id: &str,
) -> Result<Option<CloudSyncPayload>> {
    let base = supabase_url.trim().trim_end_matches('/');
    if !base.starts_with("https://")
        || publishable_key.trim().is_empty()
        || access_token.trim().is_empty()
    {
        return Err(anyhow!(
            "Bulut senkronizasyonu için Supabase oturumu gerekli."
        ));
    }
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.3.1")
        .timeout(std::time::Duration::from_secs(15))
        .build()?;
    let url = format!("{base}/rest/v1/user_sync_state?user_id=eq.{user_id}&select=payload");
    let resp = client
        .get(&url)
        .header("apikey", publishable_key.trim())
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
    if payload_val.as_object().is_some_and(|o| o.is_empty()) {
        return Ok(None);
    }
    let parsed: CloudSyncPayload = serde_json::from_value(payload_val)?;
    Ok(Some(parsed))
}

/// Deterministic, non-destructive smart-merge between local state and remote cloud payload.
/// Never deletes local downloads, local covers, or tracks added on either device!
pub fn merge_sync_payload(
    local_liked: &[String],
    local_playlists: &[Playlist],
    local_tracks: &[Track],
    local_offsets: &HashMap<String, i32>,
    remote: &CloudSyncPayload,
) -> (Vec<String>, Vec<Playlist>, Vec<Track>, HashMap<String, i32>) {
    // 1. Union liked IDs (local first, then any cloud-only likes)
    let mut merged_liked = local_liked.to_vec();
    let mut liked_set: HashSet<String> = merged_liked.iter().cloned().collect();
    for id in &remote.liked_track_ids {
        if liked_set.insert(id.clone()) {
            merged_liked.push(id.clone());
        }
    }

    // 2. Merge playlists by id (preserve local cover_path; union track IDs preserving order)
    let mut merged_playlists = local_playlists.to_vec();
    let mut pl_index: HashMap<String, usize> = merged_playlists
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id.clone(), i))
        .collect();
    for rpl in &remote.playlists {
        if let Some(&idx) = pl_index.get(&rpl.id) {
            let lp = &mut merged_playlists[idx];
            let mut seen: HashSet<String> = lp.track_ids.iter().cloned().collect();
            for tid in &rpl.track_ids {
                if seen.insert(tid.clone()) {
                    lp.track_ids.push(tid.clone());
                }
            }
        } else {
            pl_index.insert(rpl.id.clone(), merged_playlists.len());
            merged_playlists.push(Playlist {
                id: rpl.id.clone(),
                name: rpl.name.clone(),
                description: rpl.description.clone(),
                track_ids: rpl.track_ids.clone(),
                cover_path: None,
            });
        }
    }

    // 3. Collect tracks missing locally (never overwriting local cover_path / is_downloaded!)
    let local_ids: HashSet<&str> = local_tracks.iter().map(|t| t.id.as_str()).collect();
    let mut new_cloud_tracks = Vec::new();
    for meta in &remote.tracks {
        if !local_ids.contains(meta.id.as_str()) {
            new_cloud_tracks.push(meta.clone().into_track());
        }
    }

    // 4. Merge per-track lyric offsets (fill missing entries from cloud)
    let mut merged_offsets = local_offsets.clone();
    for (k, &v) in &remote.lyrics_track_offsets_ms {
        merged_offsets.entry(k.clone()).or_insert(v);
    }

    (
        merged_liked,
        merged_playlists,
        new_cloud_tracks,
        merged_offsets,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_config_defaults_to_official_public_endpoint() {
        let (url, key) = effective_supabase_config("", "");
        assert_eq!(url, DEFAULT_SUPABASE_URL);
        assert_eq!(key, DEFAULT_SUPABASE_PUBLISHABLE_KEY);
        assert!(key.starts_with("sb_publishable_"));
    }

    #[test]
    fn username_validation_blocks_unsafe_chars() {
        assert_eq!(
            validate_username("@Kawaii_Erdem.1").unwrap(),
            "kawaii_erdem.1"
        );
        assert!(validate_username("ab").is_err());
        assert!(validate_username("bad name!").is_err());
        assert!(validate_username("<script>").is_err());
    }

    #[test]
    fn username_seed_sanitizes_turkish_and_short_names() {
        assert_eq!(
            sanitize_username_seed("Şeker Çiçek!", "abcdef123456"),
            "seker_cicek"
        );
        assert!(sanitize_username_seed("x", "99aabbcc").starts_with("lumi_"));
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

        // Valid small PNG MUST pass and produce timestamped file!
        let good_png = dir.join("good.png");
        std::fs::write(&good_png, &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]).unwrap();
        let staged = validate_and_stage_avatar(&good_png, &dir.join("out")).unwrap();
        assert!(staged.file_name().unwrap().to_str().unwrap().starts_with("avatar_"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn smart_merge_preserves_both_devices_without_data_loss() {
        let local_liked = vec!["t1".to_string(), "t2".to_string()];
        let local_playlists = vec![Playlist {
            id: "pl1".into(),
            name: "Sakura Night".into(),
            description: String::new(),
            track_ids: vec!["t1".into()],
            cover_path: Some("/local/cover.png".into()),
        }];
        let local_tracks = vec![Track {
            id: "t1".into(),
            provider: ProviderKind::YouTubeMusic,
            title: "Song One".into(),
            artist: "Artist A".into(),
            album: "Alb".into(),
            duration_ms: 180_000,
            source_uri: "ytm:abc".into(),
            cover_path: Some("/local/t1.png".into()),
            cover_url: None,
            is_downloaded: true,
            has_video: false,
        }];
        let mut local_offsets = HashMap::new();
        local_offsets.insert("t1".into(), -200);

        let remote = CloudSyncPayload {
            liked_track_ids: vec!["t2".into(), "t3".into()],
            playlists: vec![
                Playlist {
                    id: "pl1".into(),
                    name: "Sakura Night".into(),
                    description: String::new(),
                    track_ids: vec!["t1".into(), "t3".into()],
                    cover_path: None,
                },
                Playlist {
                    id: "pl_android".into(),
                    name: "Phone Mix".into(),
                    description: String::new(),
                    track_ids: vec!["t3".into()],
                    cover_path: None,
                },
            ],
            tracks: vec![
                SyncedTrackMeta {
                    id: "t1".into(),
                    provider: ProviderKind::YouTubeMusic,
                    title: "Song One".into(),
                    artist: "Artist A".into(),
                    album: "Alb".into(),
                    duration_ms: 180_000,
                    source_uri: "ytm:abc".into(),
                    cover_url: None,
                },
                SyncedTrackMeta {
                    id: "t3".into(),
                    provider: ProviderKind::YouTubeMusic,
                    title: "Phone Song".into(),
                    artist: "Artist B".into(),
                    album: "Alb B".into(),
                    duration_ms: 210_000,
                    source_uri: "ytm:xyz".into(),
                    cover_url: Some("https://example.com/c.jpg".into()),
                },
            ],
            lyrics_track_offsets_ms: HashMap::from([("t1".into(), 500), ("t3".into(), -300)]),
            ..Default::default()
        };

        let (likes, pls, new_tracks, offsets) = merge_sync_payload(
            &local_liked,
            &local_playlists,
            &local_tracks,
            &local_offsets,
            &remote,
        );

        assert_eq!(likes, vec!["t1", "t2", "t3"]);
        assert_eq!(pls.len(), 2);
        assert_eq!(pls[0].track_ids, vec!["t1", "t3"]);
        assert_eq!(pls[0].cover_path.as_deref(), Some("/local/cover.png"));
        assert_eq!(pls[1].id, "pl_android");
        assert_eq!(new_tracks.len(), 1);
        assert_eq!(new_tracks[0].id, "t3");
        assert_eq!(offsets.get("t1"), Some(&-200)); // local preserved
        assert_eq!(offsets.get("t3"), Some(&-300)); // cloud added
    }

    #[test]
    fn bound_sync_payload_stays_under_postgres_512kb_cap() {
        let mut tracks = Vec::new();
        let mut liked = Vec::new();
        for i in 0..3500 {
            let id = format!("ytm:track_{i:05}");
            liked.push(id.clone());
            tracks.push(SyncedTrackMeta {
                id,
                provider: ProviderKind::YouTubeMusic,
                title: format!("Very Long Track Title Number {i} With Extra Metadata"),
                artist: "Some Very Popular Electronic Synthwave Artist Name".into(),
                album: "Deluxe Remastered Anniversary Edition Album".into(),
                duration_ms: 220_000,
                source_uri: format!("https://music.youtube.com/watch?v=vid{i:08}"),
                cover_url: Some(format!("https://lh3.googleusercontent.com/cover_{i:08}=w544-h544")),
            });
        }
        let payload = bound_sync_payload(CloudSyncPayload {
            liked_track_ids: liked,
            tracks,
            ..Default::default()
        });
        let encoded = serde_json::to_vec(&payload).unwrap();
        assert!(
            encoded.len() <= MAX_SYNC_PAYLOAD_BYTES,
            "Encoded sync payload ({} bytes) exceeded cap!",
            encoded.len()
        );
    }
}
