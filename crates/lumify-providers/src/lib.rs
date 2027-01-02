pub mod android_stream;
pub mod jam_blend;
pub mod spotify_oauth;
pub mod supabase_sync;

use std::path::{Path, PathBuf};

pub use android_stream::{
    extract_youtube_video_id, resolve_and_cache_audio_pure_rust, resolve_innertube_audio_url,
};
pub use jam_blend::{
    BlendSession, JamSession, compute_blend, create_blend_session, create_jam_session,
    delete_jam_session, generate_invite_code, join_blend_session, join_jam_session,
    poll_jam_session, update_jam_state,
};
#[cfg(target_os = "android")]
pub use spotify_oauth::register_android_browser_opener;
pub use spotify_oauth::{
    SPOTIFY_REDIRECT_URI, SpotifyApiAlbum, SpotifyApiTrack, SpotifyAuthSession,
    authenticate_spotify_pkce, fetch_spotify_album_tracks_api, fetch_spotify_playlist_api,
    open_url_in_browser, search_spotify_albums_api, search_spotify_tracks_api,
};
pub use supabase_sync::{
    CloudSyncPayload, DEFAULT_SUPABASE_PUBLISHABLE_KEY, DEFAULT_SUPABASE_URL, MAX_AVATAR_BYTES,
    SUPABASE_MOBILE_REDIRECT_URI, SUPABASE_REDIRECT_URI, SupabaseAuthResult, SyncedTrackMeta,
    authenticate_supabase_oauth, build_supabase_oauth_url, complete_mobile_pkce_oauth,
    download_and_stage_remote_avatar, effective_supabase_config, ensure_fresh_session,
    merge_sync_payload, pull_cloud_sync_state, push_cloud_sync_state, sign_out_supabase,
    start_mobile_pkce_oauth, upload_profile_avatar, upsert_cloud_profile,
    validate_and_stage_avatar, validate_username,
};

use anyhow::{Context, Result, anyhow};
use lofty::prelude::*;
use lofty::probe::Probe;
use lumify_core::{ProviderKind, Track};
use tokio::process::Command;
use tracing::{debug, info};
use walkdir::WalkDir;

pub const DEMO_TRACK_ID: &str = "lumify:demo-soundcheck";

/// Returns a `reqwest::ClientBuilder` with pure-Rust Mozilla WebPKI root certificates on Android
/// (avoids `rustls-platform-verifier` JVM AAR init requirement on NativeActivity) and default OS
/// verification on Linux/Windows.
pub fn http_client_builder() -> reqwest::ClientBuilder {
    #[cfg(target_os = "android")]
    {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls = rustls::ClientConfig::builder_with_provider(
            std::sync::Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
        )
        .with_safe_default_protocol_versions()
        .expect("rustls protocol versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
        return reqwest::Client::builder().use_preconfigured_tls(tls);
    }
    #[cfg(not(target_os = "android"))]
    {
        reqwest::Client::builder()
    }
}

const SUPPORTED_EXTENSIONS: &[&str] = &["mp3", "flac", "ogg", "wav", "m4a", "opus", "aac"];

#[derive(Debug, Clone)]
pub struct ProviderDescriptor {
    pub kind: ProviderKind,
    pub available: bool,
    pub requires_login: bool,
    pub status_summary: String,
}

#[derive(Debug, Clone, Copy)]
pub struct QuickMix {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub provider: ProviderKind,
    pub query: &'static str,
    pub accent_hex: &'static str,
}

pub const CURATED_MIXES: &[QuickMix] = &[
    QuickMix {
        id: "night_lofi",
        title: "Gece Lo-Fi",
        subtitle: "Sakin ritimler",
        provider: ProviderKind::YouTubeMusic,
        query: "lofi chill beats",
        accent_hex: "#F29BB2",
    },
    QuickMix {
        id: "jpop_sakura",
        title: "J-Pop & Sakura",
        subtitle: "Japon esintisi",
        provider: ProviderKind::YouTubeMusic,
        query: "YOASOBI Ado Eve",
        accent_hex: "#E8A2C4",
    },
    QuickMix {
        id: "tr_alt",
        title: "Türkçe Alternatif",
        subtitle: "Sevilen parçalar",
        provider: ProviderKind::YouTubeMusic,
        query: "Duman Yüzyüzeyken Konuşuruz Madrigal",
        accent_hex: "#B89EE6",
    },
    QuickMix {
        id: "hardtekk_phonk",
        title: "Phonk & Hardtekk",
        subtitle: "Yüksek enerji",
        provider: ProviderKind::YouTubeMusic,
        query: "KORDHELL INTERWORLD phonk",
        accent_hex: "#E87D6D",
    },
    QuickMix {
        id: "night_drive",
        title: "Gece Sürüşü",
        subtitle: "Synth & ambient",
        provider: ProviderKind::YouTubeMusic,
        query: "The Weeknd Kavinsky synthwave",
        accent_hex: "#7FB6E6",
    },
    QuickMix {
        id: "indie_pop",
        title: "Indie & Pop",
        subtitle: "Günün favorileri",
        provider: ProviderKind::YouTubeMusic,
        query: "The Neighbourhood Arctic Monkeys Marina",
        accent_hex: "#F2A384",
    },
    QuickMix {
        id: "anime_ost",
        title: "Anime & OST",
        subtitle: "Unutulmaz melodiler",
        provider: ProviderKind::YouTubeMusic,
        query: "Kenshi Yonezu LiSA anime",
        accent_hex: "#C96E88",
    },
    QuickMix {
        id: "focus_ambient",
        title: "Odak & Yağmur",
        subtitle: "Derin atmosfer",
        provider: ProviderKind::YouTubeMusic,
        query: "Cigarettes After Sex Beach House",
        accent_hex: "#88BA9B",
    },
];

#[derive(Debug, Clone, Copy)]
pub struct DiscoverCategory {
    pub id: &'static str,
    pub label: &'static str,
    pub query: &'static str,
    pub provider: ProviderKind,
    pub accent_hex: &'static str,
}

pub const DISCOVER_CATEGORIES: &[DiscoverCategory] = &[
    DiscoverCategory { id: "trending", label: "Öne Çıkanlar", query: "The Neighbourhood Billie Eilish The Weeknd", provider: ProviderKind::YouTubeMusic, accent_hex: "#F29BB2" },
    DiscoverCategory { id: "tr_pop", label: "Türkçe Indie", query: "Madrigal Dolu Kadehi Ters Tut DKTT", provider: ProviderKind::YouTubeMusic, accent_hex: "#B89EE6" },
    DiscoverCategory { id: "phonk", label: "Phonk & Hardtekk", query: "INTERWORLD METAMORPHOSIS Kordhell", provider: ProviderKind::YouTubeMusic, accent_hex: "#E87D6D" },
    DiscoverCategory { id: "jpop", label: "J-Pop & Anime", query: "YOASOBI Idol Ado", provider: ProviderKind::YouTubeMusic, accent_hex: "#E8A2C4" },
    DiscoverCategory { id: "lofi", label: "Lo-Fi & Chill", query: "Nujabes Jinsang chillhop", provider: ProviderKind::YouTubeMusic, accent_hex: "#88BA9B" },
    DiscoverCategory { id: "synth", label: "Synthwave", query: "Kavinsky Nightcall The Midnight", provider: ProviderKind::YouTubeMusic, accent_hex: "#7FB6E6" },
    DiscoverCategory { id: "hyperpop", label: "Alt & Hyperpop", query: "Crystal Castles Pastel Ghost", provider: ProviderKind::YouTubeMusic, accent_hex: "#F2A384" },
    DiscoverCategory { id: "electronic", label: "Elektronik", query: "Daft Punk Fred again Flume", provider: ProviderKind::YouTubeMusic, accent_hex: "#6CC7BA" },
    DiscoverCategory { id: "rock", label: "Alternatif Rock", query: "Arctic Monkeys Radiohead Tame Impala", provider: ProviderKind::YouTubeMusic, accent_hex: "#D89E44" },
    DiscoverCategory { id: "dream", label: "Dream Pop", query: "Cigarettes After Sex Lana Del Rey", provider: ProviderKind::YouTubeMusic, accent_hex: "#DCBE8E" },
];

/// Builds personalized YouTube Music song queries based on listened artists.
pub fn build_recommendation_queries(top_artists: &[String], seed_artist: Option<&str>) -> Vec<String> {
    let mut queries = Vec::new();
    if let Some(a) = seed_artist
        && !a.trim().is_empty()
        && a != "Lumify Acoustic Lab"
    {
        queries.push(a.trim().to_string());
    }
    for artist in top_artists.iter().take(3) {
        if !artist.trim().is_empty() {
            queries.push(artist.trim().to_string());
        }
    }
    if queries.is_empty() {
        queries.push("The Neighbourhood Arctic Monkeys Cigarettes After Sex".to_string());
        queries.push("YOASOBI Billie Eilish Marina".to_string());
    }
    queries
}

#[derive(Debug, Clone)]
pub struct ImportedSpotifyPlaylist {
    pub name: String,
    pub cover_url: Option<String>,
    pub tracks: Vec<SpotifyApiTrack>,
}

fn extract_spotify_playlist_id(url_or_id: &str) -> Result<String> {
    let raw = url_or_id.trim();
    if raw.is_empty() {
        return Err(anyhow!("Spotify çalma listesi bağlantısı boş"));
    }

    let playlist_id = if let Some(rest) = raw.split("playlist/").nth(1) {
        rest.split(['?', '/', '&']).next().unwrap_or("").to_string()
    } else if let Some(rest) = raw.strip_prefix("spotify:playlist:") {
        rest.trim().to_string()
    } else {
        raw.to_string()
    };

    if playlist_id.len() < 10 {
        return Err(anyhow!("Geçersiz Spotify çalma listesi bağlantısı"));
    }
    Ok(playlist_id)
}

/// Extracts ALL tracks from a Spotify playlist URL or ID.
/// - When `access_token` is available, uses the official paginated Spotify Web API (unlimited tracks + cover URLs!).
/// - Otherwise parses Spotify's public embed `__NEXT_DATA__` with ZERO artificial 15/25 cap (all tracks in embed!).
pub async fn fetch_spotify_playlist_tracks(
    url_or_id: &str,
    access_token: Option<&str>,
) -> Result<ImportedSpotifyPlaylist> {
    let playlist_id = extract_spotify_playlist_id(url_or_id)?;

    if let Some(tok) = access_token
        && !tok.trim().is_empty()
        && let Ok((name, cover_url, tracks)) = fetch_spotify_playlist_api(&playlist_id, tok).await
        && !tracks.is_empty()
    {
        return Ok(ImportedSpotifyPlaylist {
            name,
            cover_url,
            tracks,
        });
    }

    let embed_url = format!("https://open.spotify.com/embed/playlist/{playlist_id}");
    let client = crate::http_client_builder()
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(15))
        .build()?;

    let html = client.get(&embed_url).send().await?.text().await?;
    let marker = r#"id="__NEXT_DATA__" type="application/json">"#;
    let start = html
        .find(marker)
        .ok_or_else(|| anyhow!("Spotify çalma listesi herkese açık değil veya okunamadı"))?
        + marker.len();
    let end = html[start..]
        .find("</script>")
        .ok_or_else(|| anyhow!("Spotify verisi ayrıştırılamadı"))?
        + start;

    let json_str = &html[start..end];
    let val: serde_json::Value = serde_json::from_str(json_str)?;

    let entity = val
        .pointer("/props/pageProps/state/data/entity")
        .ok_or_else(|| anyhow!("Çalma listesi içeriği bulunamadı"))?;

    let name = entity
        .get("name")
        .or_else(|| entity.get("title"))
        .and_then(|v| v.as_str())
        .unwrap_or("Spotify Çalma Listesi")
        .to_string();

    let playlist_cover = entity
        .pointer("/visualIdentity/image/0/url")
        .or_else(|| entity.pointer("/coverArt/sources/0/url"))
        .and_then(|v| v.as_str())
        .map(str::to_string);

    let mut tracks = Vec::new();
    if let Some(track_list) = entity.get("trackList").and_then(|v| v.as_array()) {
        for (idx, item) in track_list.iter().enumerate() {
            let title = item
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let artist = item
                .get("subtitle")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let duration_ms = item
                .get("duration")
                .and_then(|v| v.as_u64())
                .unwrap_or(180_000);
            let uri_id = item
                .get("uri")
                .and_then(|v| v.as_str())
                .and_then(|u| u.rsplit(':').next())
                .unwrap_or("")
                .to_string();
            // NEVER stamp the playlist's cover onto individual tracks; tracks without per-track art
            // are resolved in parallel against YouTube Music for their real unique album artwork!
            let item_cover = item
                .pointer("/image/url")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            if !title.is_empty() {
                tracks.push(SpotifyApiTrack {
                    id: if uri_id.is_empty() {
                        format!("{playlist_id}_{idx}")
                    } else {
                        uri_id
                    },
                    title: title.to_string(),
                    artist: artist.to_string(),
                    album: name.clone(),
                    duration_ms,
                    cover_url: item_cover,
                });
            }
        }
    }

    if tracks.is_empty() {
        return Err(anyhow!("Çalma listesinde parça bulunamadı"));
    }

    Ok(ImportedSpotifyPlaylist {
        name,
        cover_url: playlist_cover,
        tracks,
    })
}

/// Imports ALL tracks from a Spotify playlist in ~1 second, returning `(name, cover_url, tracks)`.
pub async fn import_spotify_playlist(
    url_or_id: &str,
    access_token: Option<&str>,
) -> Result<(String, Option<String>, Vec<Track>)> {
    let imported = fetch_spotify_playlist_tracks(url_or_id, access_token).await?;
    let pl_name = imported.name.clone();
    let pl_cover = imported.cover_url.clone();
    let total = imported.tracks.len();
    let eager_count = total.min(8);

    // Parallel YouTube Music resolution for the first 8 tracks (~0.8s total!)
    let mut handles = Vec::with_capacity(eager_count);
    for sp in imported.tracks.iter().take(eager_count).cloned() {
        let album_fallback = pl_name.clone();
        handles.push(tokio::spawn(async move {
            let q = if sp.artist.is_empty() {
                sp.title.clone()
            } else {
                format!("{} {}", sp.artist, sp.title)
            };
            if let Ok(mut found) = search_online(ProviderKind::YouTubeMusic, &q, 1).await
                && let Some(mut tr) = found.pop()
            {
                tr.title = sp.title;
                if !sp.artist.is_empty() {
                    tr.artist = sp.artist;
                }
                tr.album = if sp.album.is_empty() {
                    album_fallback
                } else {
                    sp.album
                };
                if tr.cover_url.is_none() {
                    tr.cover_url = sp.cover_url;
                }
                return tr;
            }
            make_lazy_spotify_track(sp, &album_fallback)
        }));
    }

    let mut resolved = Vec::with_capacity(total);
    for h in handles {
        if let Ok(tr) = h.await {
            resolved.push(tr);
        }
    }

    // Add ALL remaining tracks immediately with lazy on-demand YouTube Music resolution!
    for sp in imported.tracks.into_iter().skip(eager_count) {
        resolved.push(make_lazy_spotify_track(sp, &pl_name));
    }

    if resolved.is_empty() {
        return Err(anyhow!("Spotify parçaları eşleştirilemedi"));
    }
    Ok((pl_name, pl_cover, resolved))
}

pub async fn fetch_spotify_album_tracks(
    album_id: &str,
    access_token: &str,
) -> Result<(String, Option<String>, Vec<Track>)> {
    let raw_id = album_id.strip_prefix("sp:").unwrap_or(album_id);
    let (album_name, cover_url, items) = fetch_spotify_album_tracks_api(raw_id, access_token).await?;
    let tracks = items
        .into_iter()
        .map(|sp| make_lazy_spotify_track(sp, &album_name))
        .collect();
    Ok((album_name, cover_url, tracks))
}

async fn search_deezer_albums_api(query: &str, limit: usize) -> Vec<SpotifyApiAlbum> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let lim = limit.clamp(1, 25).to_string();
    let Ok(url) = reqwest::Url::parse_with_params(
        "https://api.deezer.com/search/album",
        &[("q", q), ("limit", lim.as_str())],
    ) else {
        return Vec::new();
    };
    let Ok(client) = crate::http_client_builder()
        .user_agent("Lumify/1.4.2")
        .timeout(std::time::Duration::from_secs(8))
        .build()
    else {
        return Vec::new();
    };
    let Ok(resp) = client.get(url).send().await else {
        return Vec::new();
    };
    let Ok(val) = resp.json::<serde_json::Value>().await else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(items) = val.get("data").and_then(|v| v.as_array()) {
        for item in items {
            let id = item
                .get("id")
                .and_then(|v| v.as_u64().map(|n| n.to_string()).or_else(|| v.as_str().map(str::to_string)))
                .unwrap_or_default();
            let name = item
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if id.is_empty() || name.is_empty() {
                continue;
            }
            let artist = item
                .get("artist")
                .and_then(|a| a.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let cover_url = item
                .get("cover_big")
                .or_else(|| item.get("cover_medium"))
                .and_then(|v| v.as_str())
                .filter(|u| u.starts_with("https://"))
                .map(str::to_string);
            let total_tracks = item
                .get("nb_tracks")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            out.push(SpotifyApiAlbum {
                id: format!("dz:{id}"),
                name,
                artist,
                cover_url,
                total_tracks,
            });
        }
    }
    out
}

async fn search_itunes_albums_api(query: &str, limit: usize) -> Vec<SpotifyApiAlbum> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let lim = limit.clamp(1, 25).to_string();
    let Ok(url) = reqwest::Url::parse_with_params(
        "https://itunes.apple.com/search",
        &[("term", q), ("entity", "album"), ("limit", lim.as_str())],
    ) else {
        return Vec::new();
    };
    let Ok(client) = crate::http_client_builder()
        .user_agent("Lumify/1.4.2")
        .timeout(std::time::Duration::from_secs(8))
        .build()
    else {
        return Vec::new();
    };
    let Ok(resp) = client.get(url).send().await else {
        return Vec::new();
    };
    let Ok(val) = resp.json::<serde_json::Value>().await else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(items) = val.get("results").and_then(|v| v.as_array()) {
        for item in items {
            let id = item
                .get("collectionId")
                .and_then(|v| v.as_u64())
                .map(|n| n.to_string())
                .unwrap_or_default();
            let name = item
                .get("collectionName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if id.is_empty() || name.is_empty() {
                continue;
            }
            let artist = item
                .get("artistName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let cover_url = item
                .get("artworkUrl100")
                .and_then(|v| v.as_str())
                .filter(|u| u.starts_with("https://"))
                .map(|u| u.replace("100x100bb", "600x600bb"));
            let total_tracks = item
                .get("trackCount")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            out.push(SpotifyApiAlbum {
                id: format!("it:{id}"),
                name,
                artist,
                cover_url,
                total_tracks,
            });
        }
    }
    out
}

/// Universal zero-auth online Album & EP search combining **Spotify** (if connected), **Deezer**,
/// and **Apple Music / iTunes** concurrently! Finds self-titled EPs (like *"Tame Impala - EP"*),
/// full studio albums, and deluxe editions with real 500x500–600x600 cover art for EVERY user!
pub async fn search_albums_universal(
    query: &str,
    limit: usize,
    spotify_token: Option<&str>,
) -> Vec<SpotifyApiAlbum> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let sp_fut = async {
        if let Some(tok) = spotify_token.filter(|t| !t.trim().is_empty())
            && let Ok(mut sp) = search_spotify_albums_api(q, tok, limit).await
        {
            for a in &mut sp {
                if !a.id.starts_with("sp:") {
                    a.id = format!("sp:{}", a.id);
                }
            }
            sp
        } else {
            Vec::new()
        }
    };
    let (sp_list, dz_list, it_list) = tokio::join!(
        sp_fut,
        search_deezer_albums_api(q, limit),
        search_itunes_albums_api(q, limit),
    );

    let mut combined: Vec<SpotifyApiAlbum> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let norm_key = |a: &SpotifyApiAlbum| -> String {
        let clean_name = a
            .name
            .trim()
            .to_lowercase()
            .trim_end_matches(" - single")
            .trim()
            .to_string();
        let clean_artist = a
            .artist
            .split([',', '&'])
            .next()
            .unwrap_or(&a.artist)
            .trim()
            .to_lowercase();
        format!("{clean_name}::{clean_artist}")
    };

    // Pass 1: Genuine multi-track albums & EPs (`total_tracks >= 2` or unknown 0)
    for alb in sp_list
        .iter()
        .chain(dz_list.iter())
        .chain(it_list.iter())
        .filter(|a| a.total_tracks != 1 && !a.name.to_lowercase().ends_with(" - single"))
    {
        if seen.insert(norm_key(alb)) {
            combined.push(alb.clone());
            if combined.len() >= limit {
                return combined;
            }
        }
    }
    // Pass 2: Singles fallback if fewer than `limit` albums matched
    for alb in sp_list.into_iter().chain(dz_list).chain(it_list) {
        if seen.insert(norm_key(&alb)) {
            combined.push(alb);
            if combined.len() >= limit {
                break;
            }
        }
    }
    combined
}

/// Fetches the complete ordered tracklist & high-res cover for ANY universal album ID
/// (`sp:<id>`, `dz:<id>`, or `it:<id>`) — zero Spotify auth required for `dz:` / `it:`!
pub async fn fetch_universal_album_tracks(
    album_id: &str,
    spotify_token: Option<&str>,
) -> Result<(String, Option<String>, Vec<Track>)> {
    let id = album_id.trim();
    if let Some(dz_id) = id.strip_prefix("dz:") {
        let client = crate::http_client_builder()
            .user_agent("Lumify/1.4.2")
            .timeout(std::time::Duration::from_secs(12))
            .build()?;
        let resp = client
            .get(format!("https://api.deezer.com/album/{dz_id}"))
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(anyhow!("Albüm yüklenemedi (HTTP {})", resp.status()));
        }
        let val: serde_json::Value = resp.json().await?;
        let album_name = val
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Album")
            .trim()
            .to_string();
        let cover_url = val
            .get("cover_big")
            .or_else(|| val.get("cover_medium"))
            .and_then(|v| v.as_str())
            .filter(|u| u.starts_with("https://"))
            .map(str::to_string);
        let fallback_artist = val
            .get("artist")
            .and_then(|a| a.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let mut tracks = Vec::new();
        if let Some(items) = val
            .get("tracks")
            .and_then(|t| t.get("data"))
            .and_then(|d| d.as_array())
        {
            for item in items {
                let tid = item
                    .get("id")
                    .and_then(|v| v.as_u64())
                    .map(|n| n.to_string())
                    .unwrap_or_default();
                let title = item
                    .get("title")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if title.is_empty() {
                    continue;
                }
                let artist = item
                    .get("artist")
                    .and_then(|a| a.get("name"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&fallback_artist)
                    .to_string();
                let dur_ms = item
                    .get("duration")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0)
                    * 1000;
                let q = format!("{artist} {title}");
                let hash = fnv1a_hash(format!("dz:{tid}:{q}").as_bytes());
                tracks.push(Track {
                    id: format!("dz:{hash:016x}"),
                    provider: ProviderKind::YouTubeMusic,
                    title,
                    artist,
                    album: album_name.clone(),
                    duration_ms: dur_ms,
                    source_uri: format!("ytm-query:{q}"),
                    cover_path: None,
                    cover_url: cover_url.clone(),
                    is_downloaded: false,
                    has_video: false,
                });
            }
        }
        if tracks.is_empty() {
            return Err(anyhow!("Albümde parça bulunamadı."));
        }
        return Ok((album_name, cover_url, tracks));
    }

    if let Some(it_id) = id.strip_prefix("it:") {
        let client = crate::http_client_builder()
            .user_agent("Lumify/1.4.2")
            .timeout(std::time::Duration::from_secs(12))
            .build()?;
        let url = reqwest::Url::parse_with_params(
            "https://itunes.apple.com/lookup",
            &[("id", it_id), ("entity", "song"), ("limit", "60")],
        )?;
        let resp = client.get(url).send().await?;
        if !resp.status().is_success() {
            return Err(anyhow!("Albüm yüklenemedi (HTTP {})", resp.status()));
        }
        let val: serde_json::Value = resp.json().await?;
        let results = val
            .get("results")
            .and_then(|v| v.as_array())
            .ok_or_else(|| anyhow!("Albüm yanıtı alınamadı"))?;
        let mut album_name = String::from("Album");
        let mut cover_url: Option<String> = None;
        let mut fallback_artist = String::new();
        let mut tracks = Vec::new();
        for item in results {
            let wtype = item.get("wrapperType").and_then(|v| v.as_str()).unwrap_or("");
            if wtype == "collection" {
                if let Some(n) = item.get("collectionName").and_then(|v| v.as_str()) {
                    album_name = n.trim().to_string();
                }
                if let Some(a) = item.get("artistName").and_then(|v| v.as_str()) {
                    fallback_artist = a.trim().to_string();
                }
                cover_url = item
                    .get("artworkUrl100")
                    .and_then(|v| v.as_str())
                    .filter(|u| u.starts_with("https://"))
                    .map(|u| u.replace("100x100bb", "600x600bb"));
            } else if wtype == "track" {
                let tid = item
                    .get("trackId")
                    .and_then(|v| v.as_u64())
                    .map(|n| n.to_string())
                    .unwrap_or_default();
                let title = item
                    .get("trackName")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if title.is_empty() {
                    continue;
                }
                let artist = item
                    .get("artistName")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&fallback_artist)
                    .to_string();
                let dur_ms = item
                    .get("trackTimeMillis")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let item_cov = item
                    .get("artworkUrl100")
                    .and_then(|v| v.as_str())
                    .filter(|u| u.starts_with("https://"))
                    .map(|u| u.replace("100x100bb", "600x600bb"))
                    .or_else(|| cover_url.clone());
                let q = format!("{artist} {title}");
                let hash = fnv1a_hash(format!("it:{tid}:{q}").as_bytes());
                tracks.push(Track {
                    id: format!("it:{hash:016x}"),
                    provider: ProviderKind::YouTubeMusic,
                    title,
                    artist,
                    album: album_name.clone(),
                    duration_ms: dur_ms,
                    source_uri: format!("ytm-query:{q}"),
                    cover_path: None,
                    cover_url: item_cov,
                    is_downloaded: false,
                    has_video: false,
                });
            }
        }
        if tracks.is_empty() {
            return Err(anyhow!("Albümde parça bulunamadı."));
        }
        return Ok((album_name, cover_url, tracks));
    }

    let tok = spotify_token
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| anyhow!("Bu Spotify albümünü açmak için Spotify bağlı olmalıdır."))?;
    fetch_spotify_album_tracks(id, tok).await
}

fn make_lazy_spotify_track(sp: SpotifyApiTrack, pl_name: &str) -> Track {
    let query = if sp.artist.is_empty() {
        sp.title.clone()
    } else {
        format!("{} {}", sp.artist, sp.title)
    };
    let hash = fnv1a_hash(format!("{}:{}", sp.id, query).as_bytes());
    Track {
        id: format!("sp:{hash:016x}"),
        provider: ProviderKind::YouTubeMusic,
        title: sp.title,
        artist: if sp.artist.is_empty() {
            "Spotify".to_string()
        } else {
            sp.artist
        },
        album: if sp.album.is_empty() {
            pl_name.to_string()
        } else {
            sp.album
        },
        duration_ms: sp.duration_ms.max(30_000),
        source_uri: format!("ytm-query:{query}"),
        cover_path: None,
        cover_url: sp.cover_url,
        is_downloaded: false,
        has_video: false,
    }
}

/// Resolves a lazy or duplicate-cover Spotify track against official YouTube Music Songs API,
/// preserving its `track.id` (so playlist references never break) while populating its real
/// YouTube Music `source_uri`, `duration_ms`, `cover_url`, and freshly downloaded rounded `cover_path`.
pub async fn resolve_lazy_track_ytm(mut track: Track, cover_cache_dir: &Path) -> Option<Track> {
    let query = if let Some(q) = track.source_uri.strip_prefix("ytm-query:") {
        q.trim().to_string()
    } else if track.artist.is_empty() || track.artist == "Spotify" {
        track.title.clone()
    } else {
        format!("{} {}", track.artist, track.title)
    };
    if query.is_empty() {
        return None;
    }

    let found = search_online(ProviderKind::YouTubeMusic, &query, 1)
        .await
        .ok()?
        .into_iter()
        .next()?;

    track.source_uri = found.source_uri;
    if found.duration_ms > 10_000 {
        track.duration_ms = found.duration_ms;
    }
    track.cover_url = found.cover_url;

    if let Some(url) = track.cover_url.clone() {
        // Delete any previously cached bogus/duplicate cover PNG for this track ID before saving the real art!
        let hash = fnv1a_hash(track.id.as_bytes());
        let stale_r = cover_cache_dir.join(format!("{hash:016x}_r.png"));
        let stale_old = cover_cache_dir.join(format!("{hash:016x}.png"));
        let _ = tokio::fs::remove_file(&stale_r).await;
        let _ = tokio::fs::remove_file(&stale_old).await;

        if let Ok(local_path) = fetch_and_cache_cover(&url, &track.id, cover_cache_dir).await {
            track.cover_path = Some(local_path);
        }
    }

    Some(track)
}

pub fn describe_providers(spotify_connected: bool) -> Vec<ProviderDescriptor> {
    vec![
        ProviderDescriptor {
            kind: ProviderKind::SpotifyPremium,
            available: spotify_connected,
            requires_login: true,
            status_summary: if spotify_connected {
                "Bağlı - Şarkı/albüm arama ve çalma listesi aktarımı aktif".into()
            } else {
                "Bağlı değil - OAuth ile Spotify hesabını bağla".into()
            },
        },
        ProviderDescriptor {
            kind: ProviderKind::YouTubeMusic,
            available: true,
            requires_login: false,
            status_summary: "Aktif - Ücretsiz arama, yüksek kaliteli akış ve çevrimdışı indirme".into(),
        },
        ProviderDescriptor {
            kind: ProviderKind::SoundCloud,
            available: true,
            requires_login: false,
            status_summary: "Aktif - Bağımsız sanatçılar, remixler ve ücretsiz akış".into(),
        },
        ProviderDescriptor {
            kind: ProviderKind::Deezer,
            available: true,
            requires_login: false,
            status_summary: "Aktif - Ücretsiz katalog, albüm listeleri ve yüksek çözünürlüklü kapaklar".into(),
        },
        ProviderDescriptor {
            kind: ProviderKind::AppleMusic,
            available: true,
            requires_login: false,
            status_summary: "Aktif - iTunes / Apple Music albüm & parça arama kataloğu".into(),
        },
    ]
}

pub fn demo_soundcheck_track() -> Track {
    Track {
        id: DEMO_TRACK_ID.to_string(),
        provider: ProviderKind::Local,
        title: "Glass Horizon".to_string(),
        artist: "Lumify Acoustic Lab".to_string(),
        album: "First Light Session".to_string(),
        duration_ms: 28_000,
        source_uri: "lumify://demo-soundcheck".to_string(),
        cover_path: None,
        cover_url: None,
        is_downloaded: true,
        has_video: false,
    }
}

pub fn demo_soundcheck_lrc() -> &'static str {
    "\
[00:00.50]Lumify ses motoru hazır — saf Rust akışı başladı
[00:04.20]Lumi'nin ana rengi Sakura yumuşakça nefes alıyor
[00:08.50]Müziğin ritmiyle arka plandaki bulanıklık dans eder
[00:13.00]Yay fiziği her dokunuşta canlı ve yumuşak tepki verir
[00:17.50]Discord üzerinde anlık şarkı sözleri senkronize akar
[00:22.00]YouTube Music, SoundCloud ve Spotify listelerin tek yerde
"
}

/// Searches Deezer's free public catalog API (no API key required) for tracks & album metadata.
pub async fn search_deezer(query: &str, limit: usize) -> Result<Vec<Track>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let lim = limit.clamp(1, 20).to_string();
    let url = reqwest::Url::parse_with_params(
        "https://api.deezer.com/search",
        &[("q", q), ("limit", lim.as_str())],
    )?;
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.2.0")
        .timeout(std::time::Duration::from_secs(7))
        .build()?;
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Ok(Vec::new());
    }
    let val: serde_json::Value = resp.json().await?;
    let mut out = Vec::new();
    if let Some(items) = val.get("data").and_then(|v| v.as_array()) {
        for item in items {
            let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
            if title.is_empty() {
                continue;
            }
            let artist = item
                .pointer("/artist/name")
                .and_then(|v| v.as_str())
                .unwrap_or("Deezer")
                .trim()
                .to_string();
            let album = item
                .pointer("/album/title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let duration_ms = item
                .get("duration")
                .and_then(|v| v.as_u64())
                .unwrap_or(180)
                * 1000;
            let cover_url = item
                .pointer("/album/cover_big")
                .or_else(|| item.pointer("/album/cover_medium"))
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let dz_id = item.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
            let hash = fnv1a_hash(format!("dz:{dz_id}:{artist}:{title}").as_bytes());
            out.push(Track {
                id: format!("dz:{hash:016x}"),
                provider: ProviderKind::Deezer,
                title: title.to_string(),
                artist: artist.clone(),
                album,
                duration_ms: duration_ms.max(30_000),
                source_uri: format!("ytm-query:{artist} {title}"),
                cover_path: None,
                cover_url,
                is_downloaded: false,
                has_video: false,
            });
        }
    }
    Ok(out)
}

/// Searches Apple Music / iTunes free public catalog API (no API key required).
pub async fn search_apple_music(query: &str, limit: usize) -> Result<Vec<Track>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let lim = limit.clamp(1, 20).to_string();
    let url = reqwest::Url::parse_with_params(
        "https://itunes.apple.com/search",
        &[
            ("term", q),
            ("media", "music"),
            ("entity", "song"),
            ("limit", lim.as_str()),
        ],
    )?;
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.2.0")
        .timeout(std::time::Duration::from_secs(7))
        .build()?;
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Ok(Vec::new());
    }
    let val: serde_json::Value = resp.json().await?;
    let mut out = Vec::new();
    if let Some(items) = val.get("results").and_then(|v| v.as_array()) {
        for item in items {
            let title = item.get("trackName").and_then(|v| v.as_str()).unwrap_or("").trim();
            if title.is_empty() {
                continue;
            }
            let artist = item
                .get("artistName")
                .and_then(|v| v.as_str())
                .unwrap_or("Apple Music")
                .trim()
                .to_string();
            let album = item
                .get("collectionName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let duration_ms = item
                .get("trackTimeMillis")
                .and_then(|v| v.as_u64())
                .unwrap_or(180_000);
            let cover_url = item
                .get("artworkUrl100")
                .and_then(|v| v.as_str())
                .map(|u| u.replace("100x100bb", "600x600bb"));
            let it_id = item.get("trackId").and_then(|v| v.as_u64()).unwrap_or(0);
            let hash = fnv1a_hash(format!("am:{it_id}:{artist}:{title}").as_bytes());
            out.push(Track {
                id: format!("am:{hash:016x}"),
                provider: ProviderKind::AppleMusic,
                title: title.to_string(),
                artist: artist.clone(),
                album,
                duration_ms: duration_ms.max(30_000),
                source_uri: format!("ytm-query:{artist} {title}"),
                cover_path: None,
                cover_url,
                is_downloaded: false,
                has_video: false,
            });
        }
    }
    Ok(out)
}

/// Fetches all tracks for an album by name from Spotify (if connected), Deezer, Apple Music, or YouTube Music
/// so opening ANY album page NEVER shows an empty 0-track list!
pub async fn fetch_album_tracks_online(
    album_name: &str,
    artist_hint: Option<&str>,
    spotify_token: Option<&str>,
) -> Result<Vec<Track>> {
    let alb = album_name.trim();
    if alb.is_empty() {
        return Ok(Vec::new());
    }
    let query = match artist_hint.map(str::trim).filter(|a| !a.is_empty()) {
        Some(art) => format!("{art} {alb}"),
        None => alb.to_string(),
    };

    // 1. Spotify Web API if connected
    if let Some(tok) = spotify_token.filter(|t| !t.trim().is_empty())
        && let Ok(albums) = search_spotify_albums_api(&query, tok, 3).await
        && let Some(first) = albums.into_iter().next()
        && let Ok((_name, _cov, tracks)) = fetch_spotify_album_tracks(&first.id, tok).await
        && !tracks.is_empty()
    {
        return Ok(tracks);
    }

    // 2. Deezer public album API (free, full album tracklist + 500x500 covers!)
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.2.0")
        .timeout(std::time::Duration::from_secs(7))
        .build()?;
    if let Ok(url) = reqwest::Url::parse_with_params(
        "https://api.deezer.com/search/album",
        &[("q", query.as_str()), ("limit", "3")],
    ) && let Ok(resp) = client.get(url).send().await
        && resp.status().is_success()
        && let Ok(val) = resp.json::<serde_json::Value>().await
        && let Some(alb_obj) = val
            .get("data")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
        && let Some(dz_alb_id) = alb_obj.get("id").and_then(|v| v.as_u64())
    {
        let cov = alb_obj
            .get("cover_big")
            .or_else(|| alb_obj.get("cover_medium"))
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let alb_title = alb_obj
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or(alb)
            .to_string();
        let tracks_url = format!("https://api.deezer.com/album/{dz_alb_id}/tracks");
        if let Ok(tr_resp) = client.get(&tracks_url).send().await
            && tr_resp.status().is_success()
            && let Ok(tr_val) = tr_resp.json::<serde_json::Value>().await
            && let Some(items) = tr_val.get("data").and_then(|v| v.as_array())
        {
            let mut out = Vec::new();
            for item in items {
                let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("").trim();
                if title.is_empty() {
                    continue;
                }
                let artist = item
                    .pointer("/artist/name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Deezer")
                    .trim()
                    .to_string();
                let dur = item.get("duration").and_then(|v| v.as_u64()).unwrap_or(180) * 1000;
                let id_num = item.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let hash = fnv1a_hash(format!("dz:{id_num}:{artist}:{title}").as_bytes());
                out.push(Track {
                    id: format!("dz:{hash:016x}"),
                    provider: ProviderKind::Deezer,
                    title: title.to_string(),
                    artist: artist.clone(),
                    album: alb_title.clone(),
                    duration_ms: dur.max(30_000),
                    source_uri: format!("ytm-query:{artist} {title}"),
                    cover_path: None,
                    cover_url: cov.clone(),
                    is_downloaded: false,
                    has_video: false,
                });
            }
            if !out.is_empty() {
                return Ok(out);
            }
        }
    }

    // 3. Apple Music / iTunes fallback
    if let Ok(mut am) = search_apple_music(&query, 12).await {
        for t in &mut am {
            if t.album.is_empty() {
                t.album = alb.to_string();
            }
        }
        if !am.is_empty() {
            return Ok(am);
        }
    }

    // 4. YouTube Music fallback
    let mut ytm = search_online(ProviderKind::YouTubeMusic, &query, 10).await?;
    for t in &mut ytm {
        if t.album.is_empty() || t.album == "YouTube Music" {
            t.album = alb.to_string();
        }
    }
    Ok(ytm)
}

/// Smart catalog search: when Spotify is connected (`spotify_token` is Some), fetches songs directly
/// from the official Spotify Web API (real Spotify catalog & covers), falling back to YouTube Music!
pub async fn search_catalog_smart(
    query: &str,
    limit: usize,
    spotify_token: Option<&str>,
) -> Result<Vec<Track>> {
    if let Some(tok) = spotify_token
        && !tok.trim().is_empty()
        && let Ok(sp_tracks) = search_spotify_tracks_api(query, tok, limit).await
        && !sp_tracks.is_empty()
    {
        return Ok(sp_tracks
            .into_iter()
            .map(|sp| make_lazy_spotify_track(sp, "Spotify"))
            .collect());
    }
    search_online(ProviderKind::YouTubeMusic, query, limit).await
}

/// Searches official **YouTube Music Songs** directly via the Innertube `WEB_REMIX` API (~0.5s).
/// Returns ONLY genuine songs with real artist names, durations, and high-res square cover URLs —
/// completely eliminating non-music YouTube videos (trailers, podcasts, news, long compilations).
pub async fn search_online(
    _provider: ProviderKind,
    query: &str,
    limit: usize,
) -> Result<Vec<Track>> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let client = crate::http_client_builder()
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(10))
        .build()?;

    let payload = serde_json::json!({
        "context": {
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": "1.20250101.01.00",
                "hl": "tr",
                "gl": "TR"
            }
        },
        "query": trimmed,
        // Official YouTube Music "Songs" filter parameter
        "params": "EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D"
    });

    let resp = client
        .post("https://music.youtube.com/youtubei/v1/search?prettyPrint=false")
        .header("Origin", "https://music.youtube.com")
        .json(&payload)
        .send()
        .await
        .context("YouTube Music arama isteği başarısız")?;

    if !resp.status().is_success() {
        return Err(anyhow!("YouTube Music arama hatası: HTTP {}", resp.status()));
    }

    let root: serde_json::Value = resp.json().await?;
    let mut results = Vec::new();
    collect_ytmusic_songs(&root, &mut results, limit.clamp(1, 20));
    Ok(results)
}

fn collect_ytmusic_songs(val: &serde_json::Value, out: &mut Vec<Track>, limit: usize) {
    if out.len() >= limit {
        return;
    }
    match val {
        serde_json::Value::Object(map) => {
            if let Some(renderer) = map.get("musicResponsiveListItemRenderer")
                && let Some(track) = parse_ytmusic_song(renderer)
                && !out.iter().any(|t| t.id == track.id)
            {
                out.push(track);
                if out.len() >= limit {
                    return;
                }
            }
            for v in map.values() {
                collect_ytmusic_songs(v, out, limit);
                if out.len() >= limit {
                    return;
                }
            }
        }
        serde_json::Value::Array(arr) => {
            for v in arr {
                collect_ytmusic_songs(v, out, limit);
                if out.len() >= limit {
                    return;
                }
            }
        }
        _ => {}
    }
}

fn parse_ytmusic_song(r: &serde_json::Value) -> Option<Track> {
    let vid = r
        .pointer("/playlistItemData/videoId")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())?;

    let cols = r.get("flexColumns")?.as_array()?;
    let title = cols
        .first()?
        .pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text")
        .and_then(|v| v.as_str())?
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }

    let mut artist = "YouTube Music".to_string();
    let mut album = "YouTube Music".to_string();
    let mut duration_ms: u64 = 180_000;

    if let Some(runs) = cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs"))
        .and_then(|v| v.as_array())
    {
        let parts: Vec<&str> = runs
            .iter()
            .filter_map(|x| x.get("text").and_then(|t| t.as_str()))
            .map(str::trim)
            .filter(|s| !s.is_empty() && !matches!(*s, "•" | "&" | "," | "ve"))
            .collect();
        if let Some(&first_artist) = parts.first() {
            artist = first_artist.to_string();
        }
        if let Some(&last_part) = parts.last()
            && let Some(ms) = parse_mm_ss_ms(last_part)
        {
            duration_ms = ms;
            if parts.len() >= 3 {
                album = parts[parts.len() - 2].to_string();
            }
        }
    }

    // Filter out >15 min mixes so only crisp songs appear
    if duration_ms < 20_000 || duration_ms > 900_000 {
        return None;
    }

    let cover_url = r
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(|u| {
            // Upgrade low-res lh3 thumbnail dimensions (`=w60-h60`) to crisp 360x360 square art!
            if let Some(pos) = u.find("=w") {
                format!("{}=w360-h360-l90-rj", &u[..pos])
            } else {
                u.to_string()
            }
        });

    Some(Track {
        id: format!("yt:{vid}"),
        provider: ProviderKind::YouTubeMusic,
        title,
        artist,
        album,
        duration_ms,
        source_uri: format!("https://www.youtube.com/watch?v={vid}"),
        cover_path: None,
        cover_url,
        is_downloaded: false,
        has_video: false,
    })
}

fn parse_mm_ss_ms(s: &str) -> Option<u64> {
    let mut parts = s.split(':');
    let a: u64 = parts.next()?.trim().parse().ok()?;
    let b: u64 = parts.next()?.trim().parse().ok()?;
    if let Some(c_str) = parts.next() {
        let c: u64 = c_str.trim().parse().ok()?;
        Some((a * 3600 + b * 60 + c) * 1000)
    } else {
        Some((a * 60 + b) * 1000)
    }
}

/// Downloads, decodes, resizes to a crisp 220x220 square RGBA PNG with anti-aliased rounded corners
/// in the alpha channel (keeping full RGB intact for GPU backdrop blur), and caches album cover art.
/// Guaranteed valid PNG prevents `iced_tiny_skia` decode panics and gives crisp rounded covers in BOTH GPU & Lite modes!
pub async fn fetch_and_cache_cover(
    url: &str,
    track_id: &str,
    cover_cache_dir: &Path,
) -> Result<String> {
    tokio::fs::create_dir_all(cover_cache_dir).await?;
    let hash = fnv1a_hash(track_id.as_bytes());
    let out_path = cover_cache_dir.join(format!("{hash:016x}_r.png"));
    if let Ok(meta) = tokio::fs::metadata(&out_path).await
        && meta.len() > 256
    {
        return Ok(out_path.to_string_lossy().to_string());
    }

    // Upgrade legacy square cached PNG directly without re-downloading!
    let legacy_path = cover_cache_dir.join(format!("{hash:016x}.png"));
    if let Ok(bytes) = tokio::fs::read(&legacy_path).await
        && bytes.len() > 256
    {
        let target = out_path.clone();
        if tokio::task::spawn_blocking(move || save_rounded_cover_png(&bytes, &target))
            .await
            .is_ok_and(|r| r.is_ok())
        {
            return Ok(out_path.to_string_lossy().to_string());
        }
    }

    let client = crate::http_client_builder()
        .user_agent("Lumify/0.1.0")
        .timeout(std::time::Duration::from_secs(12))
        .build()?;
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Kapak indirilemedi: HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await?;
    if bytes.len() < 256 {
        return Err(anyhow!("Kapak görseli geçersiz boyutta"));
    }

    let target = out_path.clone();
    tokio::task::spawn_blocking(move || save_rounded_cover_png(&bytes, &target)).await??;

    Ok(out_path.to_string_lossy().to_string())
}

/// Ensures an existing local cover PNG has anti-aliased rounded corners (for Lite `tiny-skia` mode).
pub fn ensure_rounded_cover_sync(path: &Path) -> Option<String> {
    let s = path.to_string_lossy();
    if s.ends_with("_r.png") && path.exists() {
        return Some(s.into_owned());
    }
    let stem = path.file_stem()?.to_string_lossy();
    let parent = path.parent()?;
    let out = parent.join(format!("{stem}_r.png"));
    if out.exists() {
        return Some(out.to_string_lossy().into_owned());
    }
    let bytes = std::fs::read(path).ok()?;
    save_rounded_cover_png(&bytes, &out).ok()?;
    Some(out.to_string_lossy().into_owned())
}

fn save_rounded_cover_png(bytes: &[u8], target: &Path) -> Result<()> {
    let img = image::load_from_memory(bytes).context("Kapak çözümlenemedi")?;
    let mut rgba = img
        .resize_to_fill(220, 220, image::imageops::FilterType::Triangle)
        .to_rgba8();
    // Apply smooth anti-aliased rounded-square SDF to alpha channel ONLY (RGB stays intact for backdrop blur!)
    let w = rgba.width() as f32;
    let h = rgba.height() as f32;
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let r = 22.0_f32;
    for (x, y, px) in rgba.enumerate_pixels_mut() {
        let qx = (x as f32 + 0.5 - half_w).abs() - (half_w - r);
        let qy = (y as f32 + 0.5 - half_h).abs() - (half_h - r);
        let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
        let inside = qx.max(qy).min(0.0);
        let dist = outside + inside - r;
        let alpha_f = (0.5 - dist).clamp(0.0, 1.0);
        px[3] = ((px[3] as f32) * alpha_f).round() as u8;
    }
    rgba.save_with_format(target, image::ImageFormat::Png)
        .context("Kapak PNG kaydedilemedi")?;
    Ok(())
}

fn configure_hidden_command(cmd: &mut Command) {
    #[cfg(target_os = "windows")]
    {
        // CREATE_NO_WINDOW prevents black CMD flashes behind the GUI when spawning yt-dlp / ffmpeg.
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = cmd;
    }
}

fn yt_dlp_bin_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    }
}

fn yt_dlp_download_url() -> Option<&'static str> {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux")
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux_aarch64")
    } else if cfg!(target_os = "macos") {
        Some("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_macos")
    } else {
        None
    }
}

static YT_DLP_BOOTSTRAP_LOCK: std::sync::OnceLock<tokio::sync::Mutex<()>> =
    std::sync::OnceLock::new();

async fn command_works(program: &Path) -> bool {
    let mut cmd = Command::new(program);
    configure_hidden_command(&mut cmd);
    cmd.kill_on_drop(true)
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    matches!(cmd.status().await, Ok(st) if st.success())
}

/// Locates a usable `yt-dlp` binary in priority order:
/// 1. Bundled right next to the Lumify executable (`exe_dir/yt-dlp(.exe)`)
/// 2. Previously auto-bootstrapped inside `cache_dir/bin/yt-dlp(.exe)`
/// 3. System `PATH`
/// 4. Automatic standalone download into `cache_dir/bin/` (zero manual setup!)
pub async fn ensure_yt_dlp(cache_dir: &Path) -> Result<PathBuf> {
    let bin_name = yt_dlp_bin_name();

    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let in_data = dir.join("data").join(bin_name);
        if in_data.is_file() {
            return Ok(in_data);
        }
        let bundled = dir.join(bin_name);
        if bundled.is_file() {
            return Ok(bundled);
        }
    }

    let managed = cache_dir.join("bin").join(bin_name);
    if managed.is_file() {
        return Ok(managed);
    }

    let sys_path = PathBuf::from(bin_name);
    if command_works(&sys_path).await {
        return Ok(sys_path);
    }

    // Serialize first-run auto-download so concurrent song clicks wait cleanly.
    let lock = YT_DLP_BOOTSTRAP_LOCK.get_or_init(|| tokio::sync::Mutex::new(()));
    let _guard = lock.lock().await;
    if managed.is_file() {
        return Ok(managed);
    }

    let url = yt_dlp_download_url()
        .ok_or_else(|| anyhow!("yt-dlp bulunamadı ve bu platform için otomatik indirme yok"))?;
    let bin_dir = cache_dir.join("bin");
    tokio::fs::create_dir_all(&bin_dir).await?;
    let part_path = bin_dir.join(format!("{bin_name}.part"));

    info!("Downloading standalone yt-dlp from {url} -> {}", managed.display());
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.0.1")
        .timeout(std::time::Duration::from_secs(90))
        .build()?;
    let resp = client
        .get(url)
        .send()
        .await
        .context("yt-dlp otomatik indirilemedi")?;
    if !resp.status().is_success() {
        return Err(anyhow!("yt-dlp indirilemedi: HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await.context("yt-dlp indirme verisi okunamadı")?;
    if bytes.len() < 512_000 {
        return Err(anyhow!("İndirilen yt-dlp dosyası geçersiz görünüyor"));
    }
    tokio::fs::write(&part_path, &bytes).await?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o755);
        tokio::fs::set_permissions(&part_path, perms).await?;
    }

    tokio::fs::rename(&part_path, &managed).await?;
    info!("Standalone yt-dlp installed at {}", managed.display());
    Ok(managed)
}

fn find_playable_output(target_dir: &Path, stem: &str) -> Option<String> {
    for ext in ["m4a", "flac", "mp4", "mp3", "ogg", "wav"] {
        let p = target_dir.join(format!("{stem}.{ext}"));
        if let Ok(meta) = std::fs::metadata(&p)
            && meta.len() > 4096
        {
            return Some(p.to_string_lossy().to_string());
        }
    }
    None
}

/// Checks ALL shared local locations (downloads folder + stream cache, by both `track.id` hash
/// AND `Artist - Title` filename) so any downloaded track plays instantaneously (0ms) across
/// every playlist and never falsely claims "downloaded" if missing from disk!
pub fn find_local_audio_for_track(
    track: &Track,
    cache_dir: &Path,
    downloads_dir: Option<&Path>,
) -> Option<String> {
    if track.provider == ProviderKind::Local {
        let p = Path::new(&track.source_uri);
        if p.is_file() {
            return Some(track.source_uri.clone());
        }
        return None;
    }
    if track.source_uri == "lumify://demo-soundcheck" {
        return Some(track.source_uri.clone());
    }

    let id_stem = format!("{:016x}", fnv1a_hash(track.id.as_bytes()));
    let name_stem = sanitize_filename(&format!("{} - {}", track.artist, track.title));
    let dl_dir = downloads_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| cache_dir.join("downloads"));
    let streams_dir = cache_dir.join("streams");

    for dir in [&dl_dir, &streams_dir] {
        if let Some(found) = find_playable_output(dir, &name_stem) {
            return Some(found);
        }
        if let Some(found) = find_playable_output(dir, &id_stem) {
            return Some(found);
        }
    }
    None
}

/// Returns true ONLY when the track actually has a verified playable file in `downloads_dir`.
pub fn is_track_downloaded_on_disk(
    track: &Track,
    cache_dir: &Path,
    downloads_dir: Option<&Path>,
) -> bool {
    if track.provider == ProviderKind::Local {
        return Path::new(&track.source_uri).is_file();
    }
    let dl_dir = downloads_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| cache_dir.join("downloads"));
    let id_stem = format!("{:016x}", fnv1a_hash(track.id.as_bytes()));
    let name_stem = sanitize_filename(&format!("{} - {}", track.artist, track.title));
    find_playable_output(&dl_dir, &name_stem).is_some()
        || find_playable_output(&dl_dir, &id_stem).is_some()
}

/// Resolves an online track to a playable high-quality local `.m4a` (or native `.flac`/`.mp3`/`.ogg`) file.
pub async fn resolve_and_download_audio(
    track: &Track,
    cache_dir: &Path,
    downloads_dir: Option<&Path>,
    save_offline: bool,
) -> Result<String> {
    if track.provider == ProviderKind::Local || track.source_uri == "lumify://demo-soundcheck" {
        return Ok(track.source_uri.clone());
    }

    let dl_dir = downloads_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| cache_dir.join("downloads"));
    let target_dir = if save_offline {
        dl_dir.clone()
    } else {
        cache_dir.join("streams")
    };
    tokio::fs::create_dir_all(&target_dir).await?;

    let stem = if save_offline {
        let raw = format!("{} - {}", track.artist, track.title);
        sanitize_filename(&raw)
    } else {
        format!("{:016x}", fnv1a_hash(track.id.as_bytes()))
    };

    // 0ms SHARED STORAGE HIT: if ANY playlist already downloaded or cached this song, reuse it instantly!
    if !save_offline
        && let Some(existing) = find_local_audio_for_track(track, cache_dir, downloads_dir)
    {
        return Ok(existing);
    }

    if save_offline
        && let Some(existing_dl) = find_playable_output(&dl_dir, &stem)
    {
        return Ok(existing_dl);
    }

    // Reuse stream cache if saving offline and it was already streamed (zero re-download!)
    let id_stem = format!("{:016x}", fnv1a_hash(track.id.as_bytes()));
    if save_offline
        && let Some(cached_stream) = find_playable_output(&cache_dir.join("streams"), &id_stem)
    {
        let ext = Path::new(&cached_stream)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("m4a");
        let dest = target_dir.join(format!("{stem}.{ext}"));
        if tokio::fs::copy(&cached_stream, &dest).await.is_ok() {
            return Ok(dest.to_string_lossy().to_string());
        }
    }

    // If this is a lazy Spotify / Deezer / Apple Music track (`ytm-query:...`), resolve its official
    // YouTube Music stream URL seamlessly on demand before downloading!
    let resolved_uri = if let Some(query) = track.source_uri.strip_prefix("ytm-query:") {
        let found = search_online(ProviderKind::YouTubeMusic, query, 1).await?;
        found
            .into_iter()
            .next()
            .map(|t| t.source_uri)
            .ok_or_else(|| anyhow!("Parça YouTube Music üzerinde bulunamadı: {}", track.title))?
    } else {
        track.source_uri.clone()
    };

    let output_template = target_dir.join(format!("{stem}.%(ext)s"));
    let yt_dlp_bin = ensure_yt_dlp(cache_dir).await?;
    info!(
        "Resolving high-quality audio for {} via {} -> {}",
        track.title,
        yt_dlp_bin.display(),
        target_dir.display()
    );

    // High-quality fast path: sort by highest audio bitrate (`-S abr`), prefer native high-bitrate
    // M4A/AAC/OGG/MP3 (>=128kbps, avoiding 48/64kbps low-quality fallbacks like 139/599!).
    let mut cmd_fast = Command::new(&yt_dlp_bin);
    configure_hidden_command(&mut cmd_fast);
    cmd_fast.kill_on_drop(true).args([
        "--no-config",
        "--no-cache-dir",
        "--force-ipv4",
        "--no-part",
        "--extractor-args",
        "youtube:player_client=android,mweb",
        "-S",
        "abr,ext:m4a",
        "-f",
        "bestaudio[ext=m4a][abr>=128]/bestaudio[ext=m4a]/bestaudio[ext=mp4][abr>=128]/bestaudio[ext=ogg]/bestaudio[ext=mp3]/140/bestaudio[ext=mp4]",
        "--concurrent-fragments",
        "8",
        "--socket-timeout",
        "8",
        "--no-playlist",
        "--no-warnings",
        "-o",
        &output_template.to_string_lossy(),
        &resolved_uri,
    ]);
    let out_mweb = cmd_fast
        .output()
        .await
        .context("yt-dlp ses indirme başlatılamadı")?;

    if out_mweb.status.success()
        && let Some(found) = find_playable_output(&target_dir, &stem)
    {
        return Ok(found);
    }

    // Fallback 1 (zero ffmpeg required): default client sorted by highest audio bitrate.
    let mut cmd_native = Command::new(&yt_dlp_bin);
    configure_hidden_command(&mut cmd_native);
    cmd_native.kill_on_drop(true).args([
        "--no-config",
        "--no-cache-dir",
        "--force-ipv4",
        "--no-part",
        "-S",
        "abr,ext:m4a",
        "-f",
        "bestaudio[ext=m4a][abr>=128]/140/bestaudio[ext=m4a]/bestaudio[ext=mp4]/bestaudio[ext=ogg]/bestaudio[ext=mp3]",
        "--concurrent-fragments",
        "8",
        "--socket-timeout",
        "8",
        "--no-playlist",
        "--no-warnings",
        "-o",
        &output_template.to_string_lossy(),
        &resolved_uri,
    ]);
    let out_native = cmd_native
        .output()
        .await
        .context("yt-dlp yedek ses indirme başlatılamadı")?;

    if out_native.status.success()
        && let Some(found) = find_playable_output(&target_dir, &stem)
    {
        return Ok(found);
    }

    // Fallback 2 (when ffmpeg is installed): extract Opus/WebM stream into native .m4a.
    let ffmpeg_ok = command_works(Path::new(if cfg!(target_os = "windows") {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }))
    .await;
    if ffmpeg_ok {
        let mut cmd_fb = Command::new(&yt_dlp_bin);
        configure_hidden_command(&mut cmd_fb);
        cmd_fb.kill_on_drop(true).args([
            "-f",
            "251/250/249/bestaudio",
            "--extract-audio",
            "--audio-format",
            "m4a",
            "--concurrent-fragments",
            "6",
            "--socket-timeout",
            "10",
            "--no-playlist",
            "--no-warnings",
            "-o",
            &output_template.to_string_lossy(),
            &resolved_uri,
        ]);
        let output = cmd_fb
            .output()
            .await
            .context("yt-dlp ffmpeg dönüştürme başlatılamadı")?;

        if output.status.success()
            && let Some(found) = find_playable_output(&target_dir, &stem)
        {
            return Ok(found);
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("Ses akışı alınamadı: {}", stderr.trim()));
    }

    let stderr = String::from_utf8_lossy(&out_native.stderr);
    let fallback_err = stderr.trim();
    if fallback_err.is_empty() {
        Err(anyhow!("Ses akışı alınamadı (yt-dlp çıktı üretmedi)"))
    } else {
        Err(anyhow!("Ses akışı alınamadı: {fallback_err}"))
    }
}

fn sanitize_filename(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .take(100)
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "lumify-track".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn scan_local_folders(folders: &[String], cover_cache_dir: &Path) -> Result<Vec<Track>> {
    let _ = std::fs::create_dir_all(cover_cache_dir);
    let mut tracks = Vec::new();

    for folder in folders {
        let root = PathBuf::from(folder);
        if !root.exists() {
            continue;
        }
        for entry in WalkDir::new(&root)
            .follow_links(false)
            .into_iter()
            .filter_map(Result::ok)
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !SUPPORTED_EXTENSIONS
                .iter()
                .any(|supported| supported.eq_ignore_ascii_case(ext))
            {
                continue;
            }

            if let Some(track) = read_local_track(path, cover_cache_dir) {
                tracks.push(track);
            }
        }
    }

    Ok(tracks)
}

fn read_local_track(path: &Path, cover_cache_dir: &Path) -> Option<Track> {
    let canonical = path.to_string_lossy().to_string();
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Bilinmeyen Parça")
        .to_string();

    let mut title = fallback_title;
    let mut artist = "Bilinmeyen Sanatçı".to_string();
    let mut album = "Tekli".to_string();
    let mut duration_ms: u64 = 0;
    let mut cover_path: Option<String> = None;

    if let Ok(probe) = Probe::open(path)
        && let Ok(tagged) = probe.read()
    {
        duration_ms = tagged.properties().duration().as_millis() as u64;
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title()
                && !t.trim().is_empty()
            {
                title = t.into_owned();
            }
            if let Some(a) = tag.artist()
                && !a.trim().is_empty()
            {
                artist = a.into_owned();
            }
            if let Some(al) = tag.album()
                && !al.trim().is_empty()
            {
                album = al.into_owned();
            }
            if let Some(pic) = tag.pictures().first() {
                let hash = fnv1a_hash(canonical.as_bytes());
                let out_path = cover_cache_dir.join(format!("{hash:016x}.img"));
                if !out_path.exists() {
                    let _ = std::fs::write(&out_path, pic.data());
                }
                if out_path.exists() {
                    cover_path = Some(out_path.to_string_lossy().to_string());
                }
            }
        }
    } else {
        debug!("Tag read fallback for {}", path.display());
    }

    let id = format!("local:{:016x}", fnv1a_hash(canonical.as_bytes()));
    Some(Track {
        id,
        provider: ProviderKind::Local,
        title,
        artist,
        album,
        duration_ms,
        source_uri: canonical,
        cover_path,
        cover_url: None,
        is_downloaded: true,
        has_video: false,
    })
}

pub(crate) fn fnv1a_hash(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_filename_strips_invalid_chars() {
        assert_eq!(sanitize_filename("Artist / Title: 2026?"), "Artist _ Title_ 2026_");
        assert_eq!(sanitize_filename("   ...  "), "lumify-track");
        assert_eq!(CURATED_MIXES.len(), 8);
        assert_eq!(DISCOVER_CATEGORIES.len(), 10);
    }
}
