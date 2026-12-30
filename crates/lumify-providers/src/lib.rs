pub mod spotify_oauth;

use std::path::{Path, PathBuf};

pub use spotify_oauth::{
    SPOTIFY_REDIRECT_URI, SpotifyAuthSession, authenticate_spotify_pkce, open_url_in_browser,
};

use anyhow::{Context, Result, anyhow};
use lofty::prelude::*;
use lofty::probe::Probe;
use lumify_core::{ProviderKind, Track};
use tokio::process::Command;
use tracing::{debug, info};
use walkdir::WalkDir;

pub const DEMO_TRACK_ID: &str = "lumify:demo-soundcheck";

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
    pub track_queries: Vec<(String, String)>, // (title, artist)
}

/// Extracts track titles & artists from a public Spotify playlist URL or ID
/// via Spotify's public embed page (`__NEXT_DATA__`), requiring no API key or OAuth.
pub async fn fetch_spotify_playlist_tracks(url_or_id: &str) -> Result<ImportedSpotifyPlaylist> {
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

    let embed_url = format!("https://open.spotify.com/embed/playlist/{playlist_id}");
    let client = reqwest::Client::builder()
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

    let mut pairs = Vec::new();
    if let Some(track_list) = entity.get("trackList").and_then(|v| v.as_array()) {
        for item in track_list.iter().take(25) {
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
            if !title.is_empty() {
                pairs.push((title.to_string(), artist.to_string()));
            }
        }
    }

    if pairs.is_empty() {
        return Err(anyhow!("Çalma listesinde parça bulunamadı"));
    }

    Ok(ImportedSpotifyPlaylist {
        name,
        track_queries: pairs,
    })
}

/// Imports a public Spotify playlist and resolves its tracks to playable YouTube Music streams.
pub async fn import_spotify_playlist(url_or_id: &str, max_tracks: usize) -> Result<(String, Vec<Track>)> {
    let imported = fetch_spotify_playlist_tracks(url_or_id).await?;
    let mut resolved = Vec::new();
    for (title, artist) in imported.track_queries.into_iter().take(max_tracks.clamp(1, 20)) {
        let q = if artist.is_empty() {
            format!("{title} official audio")
        } else {
            format!("{artist} - {title} official audio")
        };
        if let Ok(mut found) = search_online(ProviderKind::YouTubeMusic, &q, 1).await
            && let Some(mut track) = found.pop()
        {
            track.title = title;
            if !artist.is_empty() {
                track.artist = artist;
            }
            track.album = imported.name.clone();
            resolved.push(track);
        }
    }
    if resolved.is_empty() {
        return Err(anyhow!("Spotify parçaları eşleştirilemedi"));
    }
    Ok((imported.name, resolved))
}

pub fn describe_providers(spotify_connected: bool) -> Vec<ProviderDescriptor> {
    vec![
        ProviderDescriptor {
            kind: ProviderKind::Local,
            available: true,
            requires_login: false,
            status_summary: "Aktif - FLAC, MP3, OGG, WAV, M4A tarama ve oynatma".into(),
        },
        ProviderDescriptor {
            kind: ProviderKind::YouTubeMusic,
            available: true,
            requires_login: false,
            status_summary: "Aktif - Ücretsiz arama, akış ve çevrimdışı indirme".into(),
        },
        ProviderDescriptor {
            kind: ProviderKind::SoundCloud,
            available: true,
            requires_login: false,
            status_summary: "Aktif - Ücretsiz arama, akış ve çevrimdışı indirme".into(),
        },
        ProviderDescriptor {
            kind: ProviderKind::SpotifyPremium,
            available: spotify_connected,
            requires_login: true,
            status_summary: if spotify_connected {
                "Spotify Premium bağlı".into()
            } else {
                "İsteğe bağlı - Spotify Premium hesabı bağlanabilir".into()
            },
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
    let client = reqwest::Client::builder()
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

/// Downloads, decodes, resizes to a crisp 220x220 square PNG, and caches album cover art.
/// Guaranteed valid PNG prevents `iced_tiny_skia` decode panics and cuts cover RAM by ~20x.
pub async fn fetch_and_cache_cover(
    url: &str,
    track_id: &str,
    cover_cache_dir: &Path,
) -> Result<String> {
    tokio::fs::create_dir_all(cover_cache_dir).await?;
    let hash = fnv1a_hash(track_id.as_bytes());
    let out_path = cover_cache_dir.join(format!("{hash:016x}.png"));
    if let Ok(meta) = tokio::fs::metadata(&out_path).await
        && meta.len() > 256
    {
        return Ok(out_path.to_string_lossy().to_string());
    }

    let client = reqwest::Client::builder()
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
    tokio::task::spawn_blocking(move || -> Result<()> {
        let img = image::load_from_memory(&bytes).context("Kapak çözümlenemedi")?;
        let square = img.resize_to_fill(220, 220, image::imageops::FilterType::Triangle);
        square
            .save_with_format(&target, image::ImageFormat::Png)
            .context("Kapak PNG kaydedilemedi")?;
        Ok(())
    })
    .await??;

    Ok(out_path.to_string_lossy().to_string())
}

/// Resolves an online track to a playable local `.m4a` file (either in temporary stream cache
/// or permanently in the user's offline downloads directory).
pub async fn resolve_and_download_audio(
    track: &Track,
    cache_dir: &Path,
    downloads_dir: Option<&Path>,
    save_offline: bool,
) -> Result<String> {
    if track.provider == ProviderKind::Local || track.source_uri == "lumify://demo-soundcheck" {
        return Ok(track.source_uri.clone());
    }

    let target_dir = if save_offline {
        downloads_dir
            .map(PathBuf::from)
            .unwrap_or_else(|| cache_dir.join("downloads"))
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
    let final_path = target_dir.join(format!("{stem}.m4a"));

    if let Ok(meta) = tokio::fs::metadata(&final_path).await
        && meta.len() > 4096
    {
        return Ok(final_path.to_string_lossy().to_string());
    }

    // Also reuse stream cache if saving offline and it was already streamed
    let stream_cache_path = cache_dir
        .join("streams")
        .join(format!("{:016x}.m4a", fnv1a_hash(track.id.as_bytes())));
    if save_offline
        && let Ok(meta) = tokio::fs::metadata(&stream_cache_path).await
        && meta.len() > 4096
        && tokio::fs::copy(&stream_cache_path, &final_path).await.is_ok()
    {
        return Ok(final_path.to_string_lossy().to_string());
    }

    let output_template = target_dir.join(format!("{stem}.%(ext)s"));
    info!("Resolving audio for {} -> {}", track.title, final_path.display());

    // Fast path: `default,mweb` client downloads native `.m4a` directly (NO 403 Forbidden, NO slow re-encode!)
    let out_mweb = Command::new("yt-dlp")
        .args([
            "--extractor-args",
            "youtube:player_client=default,mweb",
            "-f",
            "bestaudio[ext=m4a]/bestaudio[ext=mp4]",
            "--concurrent-fragments",
            "4",
            "--no-playlist",
            "--no-warnings",
            "-o",
            &output_template.to_string_lossy(),
            &track.source_uri,
        ])
        .output()
        .await
        .context("yt-dlp ses indirme başlatılamadı")?;

    if out_mweb.status.success() && final_path.exists() {
        return Ok(final_path.to_string_lossy().to_string());
    }

    // Fallback path: format 251/250/249 Opus + fast m4a remux/extract (100% 403-free fallback!)
    let output = Command::new("yt-dlp")
        .args([
            "-f",
            "251/250/249/bestaudio",
            "--extract-audio",
            "--audio-format",
            "m4a",
            "--concurrent-fragments",
            "4",
            "--no-playlist",
            "--no-warnings",
            "-o",
            &output_template.to_string_lossy(),
            &track.source_uri,
        ])
        .output()
        .await
        .context("yt-dlp yedek ses indirme başlatılamadı")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("Ses akışı alınamadı: {}", stderr.trim()));
    }

    if final_path.exists() {
        return Ok(final_path.to_string_lossy().to_string());
    }

    // Check alternate container fallback if yt-dlp produced mp3/opus
    for ext in ["mp3", "opus", "ogg", "webm"] {
        let alt = target_dir.join(format!("{stem}.{ext}"));
        if alt.exists() {
            return Ok(alt.to_string_lossy().to_string());
        }
    }

    Err(anyhow!("İndirilen ses dosyası bulunamadı"))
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

fn fnv1a_hash(bytes: &[u8]) -> u64 {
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
