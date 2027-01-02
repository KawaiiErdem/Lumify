use anyhow::{Context, Result, anyhow};
use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub const SPOTIFY_REDIRECT_URI: &str = "http://127.0.0.1:43821/callback";

#[derive(Debug, Clone)]
pub struct SpotifyAuthSession {
    pub display_name: String,
    pub access_token: String,
    pub playlists: Vec<(String, String)>, // (playlist_id, name)
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
}

#[derive(Debug, Deserialize)]
struct MeResponse {
    display_name: Option<String>,
    id: String,
}

#[derive(Debug, Deserialize)]
struct PlaylistsPage {
    #[serde(default)]
    items: Vec<SpotifyPlaylistMeta>,
}

#[derive(Debug, Deserialize)]
struct SpotifyPlaylistMeta {
    id: String,
    name: String,
}

/// Runs a genuine Spotify OAuth 2.0 Authorization Code + PKCE browser login flow.
/// Binds a temporary local callback server on `127.0.0.1:43821`, opens the user's system browser
/// to `https://accounts.spotify.com/authorize`, exchanges the code for a real access token,
/// and fetches the authenticated user's profile and playlists.
pub async fn authenticate_spotify_pkce(client_id: &str) -> Result<SpotifyAuthSession> {
    let cid = client_id.trim();
    if cid.len() < 16 {
        return Err(anyhow!(
            "Geçerli bir Spotify Client ID girin (developer.spotify.com -> Redirect URI: {SPOTIFY_REDIRECT_URI})"
        ));
    }

    let verifier = generate_code_verifier();
    let challenge = pkce_code_challenge(&verifier);
    let state = &verifier[..16];

    let listener = TcpListener::bind("127.0.0.1:43821")
        .await
        .context("Yerel OAuth portu (127.0.0.1:43821) açılamadı")?;

    let auth_url = reqwest::Url::parse_with_params(
        "https://accounts.spotify.com/authorize",
        &[
            ("client_id", cid),
            ("response_type", "code"),
            ("redirect_uri", SPOTIFY_REDIRECT_URI),
            ("code_challenge_method", "S256"),
            ("code_challenge", challenge.as_str()),
            ("state", state),
            (
                "scope",
                "user-read-private playlist-read-private playlist-read-collaborative user-library-read",
            ),
        ],
    )?;

    open_system_browser(auth_url.as_str())?;

    // Wait up to 120 seconds for the user to finish signing in on Spotify's browser page
    let (mut stream, _) = tokio::time::timeout(
        std::time::Duration::from_secs(120),
        listener.accept(),
    )
    .await
    .map_err(|_| anyhow!("Spotify giriş zaman aşımına uğradı"))?
    .context("OAuth bağlantısı alınamadı")?;

    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).await?;
    let req_text = String::from_utf8_lossy(&buf[..n]);
    let first_line = req_text.lines().next().unwrap_or("");
    let path_and_query = first_line.split_whitespace().nth(1).unwrap_or("");

    let parsed_cb = reqwest::Url::parse(&format!("http://127.0.0.1:43821{path_and_query}"))
        .context("Spotify dönüş adresi ayrıştırılamadı")?;

    let mut auth_code = None;
    let mut returned_state = None;
    let mut oauth_error = None;
    for (k, v) in parsed_cb.query_pairs() {
        match k.as_ref() {
            "code" => auth_code = Some(v.into_owned()),
            "state" => returned_state = Some(v.into_owned()),
            "error" => oauth_error = Some(v.into_owned()),
            _ => {}
        }
    }

    let html_resp = if auth_code.is_some() {
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\r\n\
         <html><body style='background:#171115;color:#F29BB2;font-family:sans-serif;text-align:center;padding:80px'>\
         <h1>Lumify — Spotify Bağlandı!</h1><p style='color:#ddd'>Bu sekmeyi kapatıp Lumify'a dönebilirsin.</p></body></html>"
    } else {
        "HTTP/1.1 400 Bad Request\r\nContent-Type: text/html; charset=utf-8\r\n\r\n\
         <html><body style='background:#171115;color:#f88;font-family:sans-serif;text-align:center;padding:80px'>\
         <h1>Spotify girişi iptal edildi.</h1></body></html>"
    };
    let _ = stream.write_all(html_resp.as_bytes()).await;
    let _ = stream.shutdown().await;

    if let Some(err) = oauth_error {
        return Err(anyhow!("Spotify yetkilendirme hatası: {err}"));
    }
    if returned_state.as_deref() != Some(state) {
        return Err(anyhow!("OAuth güvenlik durumu (state) eşleşmedi"));
    }
    let code = auth_code.ok_or_else(|| anyhow!("Spotify yetkilendirme kodu alınamadı"))?;

    let client = crate::http_client_builder()
        .user_agent("Lumify/0.1.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()?;

    let form_url = reqwest::Url::parse_with_params(
        "http://localhost/",
        &[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", SPOTIFY_REDIRECT_URI),
            ("client_id", cid),
            ("code_verifier", verifier.as_str()),
        ],
    )?;
    let form_body = form_url.query().unwrap_or("").to_string();

    let token_resp = client
        .post("https://accounts.spotify.com/api/token")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form_body)
        .send()
        .await?;

    if !token_resp.status().is_success() {
        let body = token_resp.text().await.unwrap_or_default();
        return Err(anyhow!("Spotify token alınamadı: {body}"));
    }

    let token: TokenResponse = token_resp.json().await?;

    let me: MeResponse = client
        .get("https://api.spotify.com/v1/me")
        .bearer_auth(&token.access_token)
        .send()
        .await?
        .json()
        .await?;

    let display_name = me.display_name.filter(|s| !s.trim().is_empty()).unwrap_or(me.id);

    let playlists = match client
        .get("https://api.spotify.com/v1/me/playlists?limit=50")
        .bearer_auth(&token.access_token)
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r
            .json::<PlaylistsPage>()
            .await
            .map(|p| p.items.into_iter().map(|i| (i.id, i.name)).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    };

    Ok(SpotifyAuthSession {
        display_name,
        access_token: token.access_token,
        playlists,
    })
}

#[derive(Debug, Clone)]
pub struct SpotifyApiTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub cover_url: Option<String>,
}

/// Fetches ALL tracks of a Spotify playlist via the official paginated Web API
/// when an OAuth access token is available (handles 100, 500, 1000+ track playlists!).
pub async fn fetch_spotify_playlist_api(
    playlist_id: &str,
    access_token: &str,
) -> Result<(String, Option<String>, Vec<SpotifyApiTrack>)> {
    let client = crate::http_client_builder()
        .user_agent("Lumify/0.1.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()?;

    let meta_url = format!("https://api.spotify.com/v1/playlists/{playlist_id}?fields=name,images");
    let meta_resp = client
        .get(&meta_url)
        .bearer_auth(access_token)
        .send()
        .await?;
    if !meta_resp.status().is_success() {
        return Err(anyhow!(
            "Spotify Web API hatası: HTTP {}",
            meta_resp.status()
        ));
    }
    let meta_val: serde_json::Value = meta_resp.json().await?;
    let name = meta_val
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Spotify Çalma Listesi")
        .to_string();
    let cover_url = meta_val
        .get("images")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|img| img.get("url"))
        .and_then(|u| u.as_str())
        .map(str::to_string);

    let mut out = Vec::new();
    let mut next_url = Some(format!(
        "https://api.spotify.com/v1/playlists/{playlist_id}/tracks?limit=100"
    ));

    // Paginate up to 20 pages (2,000 tracks)
    for _ in 0..20 {
        let Some(url) = next_url.take() else {
            break;
        };
        let resp = client.get(&url).bearer_auth(access_token).send().await?;
        if !resp.status().is_success() {
            break;
        }
        let page: serde_json::Value = resp.json().await?;
        if let Some(items) = page.get("items").and_then(|v| v.as_array()) {
            for item in items {
                let Some(tr) = item.get("track") else {
                    continue;
                };
                if tr.is_null() {
                    continue;
                }
                let title = tr
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim();
                if title.is_empty() {
                    continue;
                }
                let artist = tr
                    .get("artists")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                let album = tr
                    .pointer("/album/name")
                    .and_then(|v| v.as_str())
                    .unwrap_or(&name)
                    .to_string();
                let duration_ms = tr
                    .get("duration_ms")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(180_000);
                let cover_url = tr
                    .pointer("/album/images")
                    .and_then(|v| v.as_array())
                    .and_then(|imgs| imgs.get(1).or_else(|| imgs.first()))
                    .and_then(|img| img.get("url"))
                    .and_then(|u| u.as_str())
                    .map(str::to_string);
                let sp_id = tr
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                out.push(SpotifyApiTrack {
                    id: sp_id,
                    title: title.to_string(),
                    artist,
                    album,
                    duration_ms,
                    cover_url,
                });
            }
        }
        next_url = page
            .get("next")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
    }

    if out.is_empty() {
        return Err(anyhow!("Spotify çalma listesinde parça bulunamadı"));
    }
    Ok((name, cover_url, out))
}

/// Searches the official Spotify Web API track catalog when the user has connected Spotify OAuth.
pub async fn search_spotify_tracks_api(
    query: &str,
    access_token: &str,
    limit: usize,
) -> Result<Vec<SpotifyApiTrack>> {
    let q = query.trim();
    if q.is_empty() || access_token.trim().is_empty() {
        return Ok(Vec::new());
    }
    let lim = limit.clamp(1, 30).to_string();
    let url = reqwest::Url::parse_with_params(
        "https://api.spotify.com/v1/search",
        &[("q", q), ("type", "track"), ("limit", lim.as_str())],
    )?;
    let client = crate::http_client_builder()
        .user_agent("Lumify/0.1.0")
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let resp = client.get(url).bearer_auth(access_token).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Spotify arama hatası: HTTP {}", resp.status()));
    }
    let val: serde_json::Value = resp.json().await?;
    let mut out = Vec::new();
    if let Some(items) = val.pointer("/tracks/items").and_then(|v| v.as_array()) {
        for tr in items {
            let title = tr.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            if title.is_empty() {
                continue;
            }
            let artist = tr
                .get("artists")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let album = tr
                .pointer("/album/name")
                .and_then(|v| v.as_str())
                .unwrap_or("Spotify")
                .to_string();
            let duration_ms = tr
                .get("duration_ms")
                .and_then(|v| v.as_u64())
                .unwrap_or(180_000);
            let cover_url = tr
                .pointer("/album/images")
                .and_then(|v| v.as_array())
                .and_then(|imgs| imgs.get(1).or_else(|| imgs.first()))
                .and_then(|img| img.get("url"))
                .and_then(|u| u.as_str())
                .map(str::to_string);
            let sp_id = tr
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            out.push(SpotifyApiTrack {
                id: sp_id,
                title: title.to_string(),
                artist,
                album,
                duration_ms,
                cover_url,
            });
        }
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct SpotifyApiAlbum {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub cover_url: Option<String>,
    pub total_tracks: u32,
}

/// Searches the official Spotify Web API album catalog when the user has connected Spotify OAuth.
pub async fn search_spotify_albums_api(
    query: &str,
    access_token: &str,
    limit: usize,
) -> Result<Vec<SpotifyApiAlbum>> {
    let q = query.trim();
    if q.is_empty() || access_token.trim().is_empty() {
        return Ok(Vec::new());
    }
    let lim = limit.clamp(1, 20).to_string();
    let url = reqwest::Url::parse_with_params(
        "https://api.spotify.com/v1/search",
        &[("q", q), ("type", "album"), ("limit", lim.as_str())],
    )?;
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.1")
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    let resp = client.get(url).bearer_auth(access_token).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Spotify albüm arama hatası: HTTP {}", resp.status()));
    }
    let val: serde_json::Value = resp.json().await?;
    let mut out = Vec::new();
    if let Some(items) = val.pointer("/albums/items").and_then(|v| v.as_array()) {
        for alb in items {
            let id = alb.get("id").and_then(|v| v.as_str()).unwrap_or("").trim();
            let name = alb.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            if id.is_empty() || name.is_empty() {
                continue;
            }
            let artist = alb
                .get("artists")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let cover_url = alb
                .get("images")
                .and_then(|v| v.as_array())
                .and_then(|imgs| imgs.get(1).or_else(|| imgs.first()))
                .and_then(|img| img.get("url"))
                .and_then(|u| u.as_str())
                .map(str::to_string);
            let total_tracks = alb
                .get("total_tracks")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            out.push(SpotifyApiAlbum {
                id: id.to_string(),
                name: name.to_string(),
                artist,
                cover_url,
                total_tracks,
            });
        }
    }
    Ok(out)
}

/// Fetches all tracks inside a Spotify album using the official Spotify Web API.
pub async fn fetch_spotify_album_tracks_api(
    album_id: &str,
    access_token: &str,
) -> Result<(String, Option<String>, Vec<SpotifyApiTrack>)> {
    let id = album_id.trim();
    if id.is_empty() || access_token.trim().is_empty() {
        return Err(anyhow!("Geçersiz albüm kimliği veya Spotify oturumu"));
    }
    let url = format!("https://api.spotify.com/v1/albums/{id}");
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.1")
        .timeout(std::time::Duration::from_secs(12))
        .build()?;
    let resp = client.get(&url).bearer_auth(access_token).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Spotify albüm hatası: HTTP {}", resp.status()));
    }
    let val: serde_json::Value = resp.json().await?;
    let album_name = val
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Album")
        .trim()
        .to_string();
    let cover_url = val
        .get("images")
        .and_then(|v| v.as_array())
        .and_then(|imgs| imgs.get(1).or_else(|| imgs.first()))
        .and_then(|img| img.get("url"))
        .and_then(|u| u.as_str())
        .map(str::to_string);

    let mut out = Vec::new();
    if let Some(items) = val.pointer("/tracks/items").and_then(|v| v.as_array()) {
        for tr in items {
            let title = tr.get("name").and_then(|v| v.as_str()).unwrap_or("").trim();
            if title.is_empty() {
                continue;
            }
            let artist = tr
                .get("artists")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| a.get("name").and_then(|n| n.as_str()))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let duration_ms = tr
                .get("duration_ms")
                .and_then(|v| v.as_u64())
                .unwrap_or(180_000);
            let sp_id = tr
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            out.push(SpotifyApiTrack {
                id: sp_id,
                title: title.to_string(),
                artist,
                album: album_name.clone(),
                duration_ms,
                cover_url: cover_url.clone(),
            });
        }
    }
    if out.is_empty() {
        return Err(anyhow!("Albümde parça bulunamadı"));
    }
    Ok((album_name, cover_url, out))
}

#[cfg(target_os = "android")]
static ANDROID_BROWSER_OPENER: std::sync::OnceLock<fn(&str) -> bool> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
pub fn register_android_browser_opener(opener: fn(&str) -> bool) {
    let _ = ANDROID_BROWSER_OPENER.set(opener);
}

pub fn open_url_in_browser(url: &str) -> Result<()> {
    open_system_browser(url)
}

fn open_system_browser(url: &str) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .context("Sistem tarayıcısı açılamadı")?;
        return Ok(());
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // CRITICAL: Never use `cmd /C start "" <url>` on Windows! `cmd.exe` splits unescaped `&`
        // query separators in OAuth URLs, stripping `&redirect_to=...&code_challenge=...` and
        // causing Supabase to fall back to `localhost:3000`. PowerShell single-quoted literals
        // pass the full URL verbatim to Win32 ShellExecuteW with zero shell splitting!
        let safe_url = url.replace('\'', "''");
        let ps_cmd = format!("Start-Process -FilePath '{safe_url}'");
        std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &ps_cmd,
            ])
            .creation_flags(0x0800_0000)
            .spawn()
            .context("Windows tarayıcısı açılamadı")?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .context("Sistem tarayıcısı açılamadı")?;
        return Ok(());
    }
    #[cfg(target_os = "android")]
    {
        if let Some(f) = ANDROID_BROWSER_OPENER.get()
            && f(url)
        {
            return Ok(());
        }
        return Err(anyhow!("Android tarayıcı köprüsü hazır değil"));
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos",
        target_os = "android"
    )))]
    {
        let _ = url;
        Err(anyhow!("Bu platformda sistem tarayıcısı desteklenmiyor"))
    }
}

fn generate_code_verifier() -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9e3779b97f4a7c15)
        ^ (std::process::id() as u64).wrapping_mul(0xbf58476d1ce4e5b9);
    let mut out = String::with_capacity(64);
    for _ in 0..64 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let idx = (seed as usize) % CHARS.len();
        out.push(CHARS[idx] as char);
    }
    out
}

pub(crate) fn pkce_code_challenge(verifier: &str) -> String {
    let digest = sha256(verifier.as_bytes());
    base64url_no_pad(&digest)
}

pub(crate) fn base64url_no_pad(data: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((data.len() * 4).div_ceil(3));
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[((n >> 18) & 63) as usize] as char);
        out.push(TBL[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TBL[((n >> 6) & 63) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TBL[(n & 63) as usize] as char);
        }
    }
    out
}

/// Pure-Rust FIPS 180-4 SHA-256 (zero external crate dependency).
fn sha256(msg: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (msg.len() as u64) * 8;
    let mut padded = msg.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let vals = [a, b, c, d, e, f, g, hh];
        for i in 0..8 {
            h[i] = h[i].wrapping_add(vals[i]);
        }
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[i * 4..i * 4 + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_matches_rfc7636_vector() {
        // RFC 7636 Appendix B test vector
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            pkce_code_challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
}
