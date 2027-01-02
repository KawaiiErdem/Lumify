//! Live Jam (listen together) and Blend (shared taste playlist) client backed by
//! Supabase PostgreSQL FORCE-RLS tables & zero-enumeration SECURITY DEFINER RPCs.
//!
//! Shareable deep links:
//! - `lumify://jam/<CODE>`
//! - `lumify://blend/<CODE>`

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Result, anyhow};
use lumify_core::{
    Playlist, Track, format_blend_link, format_jam_link, normalize_invite_code, parse_blend_input,
    parse_jam_input,
};
use serde::{Deserialize, Serialize};

use crate::supabase_sync::{SyncedTrackMeta, unix_epoch_secs};

static CODE_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JamSession {
    pub id: String,
    pub host_id: String,
    #[serde(default)]
    pub host_name: String,
    pub invite_code: String,
    #[serde(default)]
    pub current_track: Option<SyncedTrackMeta>,
    #[serde(default)]
    pub position_ms: u64,
    #[serde(default)]
    pub is_playing: bool,
    #[serde(default)]
    pub participant_count: u32,
    #[serde(default)]
    pub updated_at: Option<String>,
}

impl JamSession {
    pub fn share_link(&self) -> String {
        format_jam_link(&self.invite_code)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlendSession {
    pub id: String,
    pub invite_code: String,
    pub host_id: String,
    #[serde(default)]
    pub host_name: String,
    #[serde(default)]
    pub guest_id: Option<String>,
    #[serde(default)]
    pub guest_name: String,
    #[serde(default)]
    pub host_tracks: Vec<SyncedTrackMeta>,
    #[serde(default)]
    pub guest_tracks: Vec<SyncedTrackMeta>,
    #[serde(default)]
    pub blended_tracks: Vec<SyncedTrackMeta>,
    #[serde(default)]
    pub taste_match_pct: u8,
}

impl BlendSession {
    pub fn share_link(&self) -> String {
        format_blend_link(&self.invite_code)
    }

    /// Converts a completed Blend into a ready-to-play Lumify `Playlist` + `Vec<Track>`.
    pub fn to_playlist_and_tracks(&self) -> (Playlist, Vec<Track>) {
        let host = if self.host_name.trim().is_empty() {
            "Host"
        } else {
            self.host_name.trim()
        };
        let guest = if self.guest_name.trim().is_empty() {
            "Arkadaş"
        } else {
            self.guest_name.trim()
        };
        let tracks: Vec<Track> = self
            .blended_tracks
            .iter()
            .cloned()
            .map(SyncedTrackMeta::into_track)
            .collect();
        let track_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
        let pl = Playlist {
            id: format!("blend:{}", self.invite_code),
            name: format!("Blend: {host} × {guest}"),
            description: format!(
                "%{} Müzik Uyumu · {}",
                self.taste_match_pct,
                self.share_link()
            ),
            track_ids,
            cover_path: None,
        };
        (pl, tracks)
    }
}

/// Generates a crisp 8-character uppercase alphanumeric invite code (avoiding confusing 0/O/1/I).
pub fn generate_invite_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x517cc1b727220a95)
        ^ (std::process::id() as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ CODE_SEQ
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_mul(0xbf58476d1ce4e5b9);
    let mut out = String::with_capacity(8);
    for _ in 0..8 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        out.push(ALPHABET[(seed as usize) % ALPHABET.len()] as char);
    }
    out
}

/// Pure-Rust Taste-Match & Playlist Interleaving Engine for **Lumify Blend**!
/// Computes an authentic `42%..=99%` compatibility score based on shared artists, shared tracks,
/// and complementary musical energy, then interleaves up to 40 unique tracks from both listeners.
pub fn compute_blend(
    host_tracks: &[SyncedTrackMeta],
    guest_tracks: &[SyncedTrackMeta],
) -> (Vec<SyncedTrackMeta>, u8) {
    let host_artists: HashSet<String> = host_tracks
        .iter()
        .map(|t| t.artist.trim().to_lowercase())
        .filter(|a| !a.is_empty())
        .collect();
    let guest_artists: HashSet<String> = guest_tracks
        .iter()
        .map(|t| t.artist.trim().to_lowercase())
        .filter(|a| !a.is_empty())
        .collect();
    let host_ids: HashSet<&str> = host_tracks.iter().map(|t| t.id.as_str()).collect();
    let guest_ids: HashSet<&str> = guest_tracks.iter().map(|t| t.id.as_str()).collect();

    let shared_artists = host_artists.intersection(&guest_artists).count();
    let union_artists = host_artists.union(&guest_artists).count().max(1);
    let shared_tracks = host_ids.intersection(&guest_ids).count();
    let union_tracks = host_ids.union(&guest_ids).count().max(1);

    let artist_ratio = shared_artists as f32 / union_artists as f32;
    let track_ratio = shared_tracks as f32 / union_tracks as f32;

    // Harmonic compatibility curve: even two eclectic listeners with 1–2 overlapping artists feel
    // rewarding (58–74%), while strong overlap rises smoothly up to 99%.
    let raw_score = 54.0 + (artist_ratio * 34.0) + (track_ratio * 22.0)
        + if shared_artists > 0 { 6.0 } else { 0.0 };
    let match_pct = raw_score.round().clamp(42.0, 99.0) as u8;

    let mut blended: Vec<SyncedTrackMeta> = Vec::with_capacity(40);
    let mut seen: HashSet<String> = HashSet::new();
    let mut push_unique = |tr: &SyncedTrackMeta, out: &mut Vec<SyncedTrackMeta>| {
        if out.len() < 40 && seen.insert(tr.id.clone()) {
            out.push(tr.clone());
        }
    };

    // 1. Lead with shared favorite songs & shared artists!
    for t in host_tracks {
        if guest_ids.contains(t.id.as_str())
            || guest_artists.contains(&t.artist.trim().to_lowercase())
        {
            push_unique(t, &mut blended);
        }
    }

    // 2. Interleave alternating host and guest top tracks (A, B, A, B...)
    let max_len = host_tracks.len().max(guest_tracks.len());
    for i in 0..max_len {
        if let Some(ht) = host_tracks.get(i) {
            push_unique(ht, &mut blended);
        }
        if let Some(gt) = guest_tracks.get(i) {
            push_unique(gt, &mut blended);
        }
        if blended.len() >= 40 {
            break;
        }
    }

    // Deduplicate same normalized title+artist across providers too
    let mut title_seen: HashMap<String, bool> = HashMap::new();
    blended.retain(|t| {
        let key = format!(
            "{}::{}",
            t.artist.trim().to_lowercase(),
            t.title.trim().to_lowercase()
        );
        title_seen.insert(key, true).is_none()
    });

    (blended, match_pct)
}

/// Starts a new live Jam room owned by the authenticated user and returns its `lumify://jam/CODE` session.
pub async fn create_jam_session(
    supabase_url: &str,
    publishable_key: &str,
    access_token: &str,
    host_id: &str,
    host_name: &str,
    current_track: Option<&Track>,
    position_ms: u64,
    is_playing: bool,
) -> Result<JamSession> {
    let base = supabase_url.trim().trim_end_matches('/');
    let code = generate_invite_code();
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.4.0")
        .timeout(std::time::Duration::from_secs(12))
        .build()?;

    let track_meta = current_track.map(SyncedTrackMeta::from);
    let body = serde_json::json!({
        "host_id": host_id,
        "host_name": host_name.trim().chars().take(40).collect::<String>(),
        "invite_code": code,
        "current_track": track_meta,
        "position_ms": position_ms as i64,
        "is_playing": is_playing,
        "participant_count": 1,
    });

    let resp = client
        .post(format!("{base}/rest/v1/jam_sessions"))
        .header("apikey", publishable_key.trim())
        .header("Prefer", "return=representation")
        .bearer_auth(access_token.trim())
        .json(&body)
        .send()
        .await?;

    if !resp.status().is_success() {
        let status = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Jam odası oluşturulamadı (HTTP {status}): {txt}"));
    }

    let rows: Vec<JamSession> = resp.json().await?;
    rows.into_iter()
        .next()
        .ok_or_else(|| anyhow!("Jam odası yanıtı boş döndü."))
}

/// Host pushes live track, position, and play/pause updates to the Jam room
/// and returns the live room row (including updated `participant_count`!) in the same round-trip.
pub async fn update_jam_state(
    supabase_url: &str,
    publishable_key: &str,
    access_token: &str,
    invite_code: &str,
    current_track: Option<&Track>,
    position_ms: u64,
    is_playing: bool,
) -> Result<Option<JamSession>> {
    let base = supabase_url.trim().trim_end_matches('/');
    let Some(code) = normalize_invite_code(invite_code) else {
        return Err(anyhow!("Geçersiz Jam kodu."));
    };
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.4.1")
        .timeout(std::time::Duration::from_secs(8))
        .build()?;
    let track_meta = current_track.map(SyncedTrackMeta::from);
    let body = serde_json::json!({
        "current_track": track_meta,
        "position_ms": position_ms as i64,
        "is_playing": is_playing,
        "updated_at": format!("{}Z", unix_epoch_iso()),
    });
    let resp = client
        .patch(format!("{base}/rest/v1/jam_sessions?invite_code=eq.{code}"))
        .header("apikey", publishable_key.trim())
        .header("Prefer", "return=representation")
        .bearer_auth(access_token.trim())
        .json(&body)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Jam güncellenemedi: HTTP {}", resp.status()));
    }
    let rows: Vec<JamSession> = resp.json().await.unwrap_or_default();
    Ok(rows.into_iter().next())
}

/// Joins an existing Jam via `lumify://jam/<CODE>` link or raw code using zero-enumeration RPC.
pub async fn join_jam_session(
    supabase_url: &str,
    publishable_key: &str,
    access_token: &str,
    link_or_code: &str,
) -> Result<JamSession> {
    let code = parse_jam_input(link_or_code)
        .ok_or_else(|| anyhow!("Geçersiz Jam linki veya kodu (ör: lumify://jam/ABCD1234)."))?;
    let base = supabase_url.trim().trim_end_matches('/');
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.4.0")
        .timeout(std::time::Duration::from_secs(12))
        .build()?;
    let resp = client
        .post(format!("{base}/rest/v1/rpc/join_jam_by_code"))
        .header("apikey", publishable_key.trim())
        .bearer_auth(access_token.trim())
        .json(&serde_json::json!({ "p_code": code }))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Jam'e katılınamadı: HTTP {}", resp.status()));
    }
    let val: serde_json::Value = resp.json().await?;
    if val.is_null() {
        return Err(anyhow!("Bu koda ait aktif bir Jam odası bulunamadı ({code})."));
    }
    Ok(serde_json::from_value(val)?)
}

/// Polls the live Jam room state for synced playback on guest devices.
pub async fn poll_jam_session(
    supabase_url: &str,
    publishable_key: &str,
    access_token: &str,
    invite_code: &str,
) -> Result<Option<JamSession>> {
    let Some(code) = normalize_invite_code(invite_code) else {
        return Ok(None);
    };
    let base = supabase_url.trim().trim_end_matches('/');
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.4.0")
        .timeout(std::time::Duration::from_secs(8))
        .build()?;
    let resp = client
        .post(format!("{base}/rest/v1/rpc/get_jam_by_code"))
        .header("apikey", publishable_key.trim())
        .bearer_auth(access_token.trim())
        .json(&serde_json::json!({ "p_code": code }))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let val: serde_json::Value = resp.json().await?;
    if val.is_null() {
        return Ok(None);
    }
    Ok(Some(serde_json::from_value(val)?))
}

/// Ends & deletes the host's Jam room cleanly.
pub async fn delete_jam_session(
    supabase_url: &str,
    publishable_key: &str,
    access_token: &str,
    invite_code: &str,
) {
    let Some(code) = normalize_invite_code(invite_code) else {
        return;
    };
    let base = supabase_url.trim().trim_end_matches('/');
    if let Ok(client) = crate::http_client_builder()
        .user_agent("Lumify/1.4.0")
        .timeout(std::time::Duration::from_secs(6))
        .build()
    {
        let _ = client
            .delete(format!("{base}/rest/v1/jam_sessions?invite_code=eq.{code}"))
            .header("apikey", publishable_key.trim())
            .bearer_auth(access_token.trim())
            .send()
            .await;
    }
}

/// Creates a shareable **Lumify Blend** invite (`lumify://blend/<CODE>`) packed with up to 30 top taste tracks.
pub async fn create_blend_session(
    supabase_url: &str,
    publishable_key: &str,
    access_token: &str,
    host_id: &str,
    host_name: &str,
    host_tracks: &[Track],
) -> Result<BlendSession> {
    let base = supabase_url.trim().trim_end_matches('/');
    let code = generate_invite_code();
    let sample: Vec<SyncedTrackMeta> = host_tracks
        .iter()
        .filter(|t| t.artist != "Lumify Acoustic Lab")
        .take(30)
        .map(SyncedTrackMeta::from)
        .collect();
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.4.0")
        .timeout(std::time::Duration::from_secs(12))
        .build()?;
    let body = serde_json::json!({
        "invite_code": code,
        "host_id": host_id,
        "host_name": host_name.trim().chars().take(40).collect::<String>(),
        "host_tracks": sample,
        "blended_tracks": sample,
        "taste_match_pct": 0,
    });
    let resp = client
        .post(format!("{base}/rest/v1/blend_sessions"))
        .header("apikey", publishable_key.trim())
        .header("Prefer", "return=representation")
        .bearer_auth(access_token.trim())
        .json(&body)
        .send()
        .await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Blend oluşturulamadı (HTTP {status}): {txt}"));
    }
    let rows: Vec<BlendSession> = resp.json().await?;
    rows.into_iter()
        .next()
        .ok_or_else(|| anyhow!("Blend yanıtı boş döndü."))
}

/// Joins an existing Blend via `lumify://blend/<CODE>` or code, computes the shared taste match
/// & interleaved playlist, stores it in Supabase, and returns the ready-to-play `BlendSession`!
pub async fn join_blend_session(
    supabase_url: &str,
    publishable_key: &str,
    access_token: &str,
    link_or_code: &str,
    guest_name: &str,
    guest_tracks: &[Track],
) -> Result<BlendSession> {
    let code = parse_blend_input(link_or_code)
        .ok_or_else(|| anyhow!("Geçersiz Blend linki veya kodu (ör: lumify://blend/ABCD1234)."))?;
    let base = supabase_url.trim().trim_end_matches('/');
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.4.0")
        .timeout(std::time::Duration::from_secs(14))
        .build()?;

    let preview_resp = client
        .post(format!("{base}/rest/v1/rpc/get_blend_by_code"))
        .header("apikey", publishable_key.trim())
        .bearer_auth(access_token.trim())
        .json(&serde_json::json!({ "p_code": code }))
        .send()
        .await?;
    if !preview_resp.status().is_success() {
        return Err(anyhow!(
            "Blend odası okunamadı: HTTP {}",
            preview_resp.status()
        ));
    }
    let preview_val: serde_json::Value = preview_resp.json().await?;
    if preview_val.is_null() {
        return Err(anyhow!("Bu koda ait bir Blend daveti bulunamadı ({code})."));
    }
    let existing: BlendSession = serde_json::from_value(preview_val)?;

    let guest_meta: Vec<SyncedTrackMeta> = guest_tracks
        .iter()
        .filter(|t| t.artist != "Lumify Acoustic Lab")
        .take(30)
        .map(SyncedTrackMeta::from)
        .collect();
    let (blended, match_pct) = compute_blend(&existing.host_tracks, &guest_meta);

    let join_resp = client
        .post(format!("{base}/rest/v1/rpc/join_blend_by_code"))
        .header("apikey", publishable_key.trim())
        .bearer_auth(access_token.trim())
        .json(&serde_json::json!({
            "p_code": code,
            "p_guest_name": guest_name.trim().chars().take(40).collect::<String>(),
            "p_guest_tracks": guest_meta,
            "p_blended_tracks": blended,
            "p_match_pct": i32::from(match_pct),
        }))
        .send()
        .await?;
    if !join_resp.status().is_success() {
        let status = join_resp.status();
        let txt = join_resp.text().await.unwrap_or_default();
        return Err(anyhow!("Blend birleştirilemedi (HTTP {status}): {txt}"));
    }
    let joined_val: serde_json::Value = join_resp.json().await?;
    if joined_val.is_null() {
        return Err(anyhow!(
            "Bu Blend daveti zaten başka iki kişi arasında eşleştirilmiş."
        ));
    }
    Ok(serde_json::from_value(joined_val)?)
}

fn unix_epoch_iso() -> String {
    let secs = unix_epoch_secs() as i64;
    let (y, m, d, h) = lumify_core::utc_ymdh_from_epoch(secs);
    let rem = secs.rem_euclid(3600);
    let min = rem / 60;
    let sec = rem % 60;
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{min:02}:{sec:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumify_core::ProviderKind;

    fn mk(id: &str, artist: &str, title: &str) -> SyncedTrackMeta {
        SyncedTrackMeta {
            id: id.into(),
            provider: ProviderKind::YouTubeMusic,
            title: title.into(),
            artist: artist.into(),
            album: "Alb".into(),
            duration_ms: 200_000,
            source_uri: format!("ytm-query:{artist} {title}"),
            cover_url: None,
        }
    }

    #[test]
    fn invite_codes_are_valid_uppercase_alnum() {
        let c = generate_invite_code();
        assert_eq!(c.len(), 8);
        assert_eq!(normalize_invite_code(&c), Some(c.clone()));
        assert!(format_jam_link(&c).starts_with("lumify://jam/"));
        assert!(format_blend_link(&c).starts_with("lumify://blend/"));
    }

    #[test]
    fn blend_engine_interleaves_and_scores_overlap() {
        let host = vec![
            mk("1", "YOASOBI", "Idol"),
            mk("2", "Madrigal", "Seni Dert Etmeler"),
            mk("3", "The Neighbourhood", "Sweater Weather"),
        ];
        let guest = vec![
            mk("1", "YOASOBI", "Idol"),
            mk("4", "YOASOBI", "Yoru ni Kakeru"),
            mk("5", "Cigarettes After Sex", "Apocalypse"),
        ];
        let (blended, pct) = compute_blend(&host, &guest);
        assert!(pct >= 65 && pct <= 99, "unexpected match pct: {pct}");
        assert_eq!(blended.len(), 5);
        assert_eq!(blended[0].id, "1"); // shared track leads!
    }
}
