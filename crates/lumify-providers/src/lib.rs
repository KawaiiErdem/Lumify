pub mod spotify_oauth;

use std::path::{Path, PathBuf};

pub use spotify_oauth::{SPOTIFY_REDIRECT_URI, SpotifyAuthSession, authenticate_spotify_pkce};

use anyhow::{Context, Result, anyhow};
use lofty::prelude::*;
use lofty::probe::Probe;
use lumify_core::{ProviderKind, Track};
use serde::Deserialize;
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
        query: "chill lofi hip hop beats official audio",
        accent_hex: "#F29BB2",
    },
    QuickMix {
        id: "jpop_sakura",
        title: "J-Pop & Sakura",
        subtitle: "Japon esintisi",
        provider: ProviderKind::YouTubeMusic,
        query: "japanese city pop official audio",
        accent_hex: "#E8A2C4",
    },
    QuickMix {
        id: "tr_alt",
        title: "Türkçe Alternatif",
        subtitle: "Sevilen parçalar",
        provider: ProviderKind::YouTubeMusic,
        query: "turkce alternatif indie official audio",
        accent_hex: "#B89EE6",
    },
    QuickMix {
        id: "hardtekk_phonk",
        title: "Phonk & Hardtekk",
        subtitle: "Yüksek enerji",
        provider: ProviderKind::YouTubeMusic,
        query: "drift phonk hardtekk official audio",
        accent_hex: "#E87D6D",
    },
    QuickMix {
        id: "night_drive",
        title: "Gece Sürüşü",
        subtitle: "Synth & ambient",
        provider: ProviderKind::YouTubeMusic,
        query: "synthwave night drive official audio",
        accent_hex: "#7FB6E6",
    },
    QuickMix {
        id: "sc_discover",
        title: "SoundCloud Keşif",
        subtitle: "Bağımsız seçki",
        provider: ProviderKind::SoundCloud,
        query: "chill electronic aesthetic",
        accent_hex: "#F2A384",
    },
    QuickMix {
        id: "anime_ost",
        title: "Anime & OST",
        subtitle: "Unutulmaz melodiler",
        provider: ProviderKind::YouTubeMusic,
        query: "anime opening ending official audio",
        accent_hex: "#C96E88",
    },
    QuickMix {
        id: "focus_ambient",
        title: "Odak & Yağmur",
        subtitle: "Derin atmosfer",
        provider: ProviderKind::YouTubeMusic,
        query: "ambient dream pop instrumental",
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
    DiscoverCategory { id: "trending", label: "Öne Çıkanlar", query: "top hits 2026 official audio", provider: ProviderKind::YouTubeMusic, accent_hex: "#F29BB2" },
    DiscoverCategory { id: "tr_pop", label: "Türkçe Pop & Indie", query: "turkce indie pop official audio", provider: ProviderKind::YouTubeMusic, accent_hex: "#B89EE6" },
    DiscoverCategory { id: "phonk", label: "Phonk & Hardtekk", query: "phonk hardtekk remix", provider: ProviderKind::YouTubeMusic, accent_hex: "#E87D6D" },
    DiscoverCategory { id: "jpop", label: "J-Pop & Anime", query: "jpop anime official audio", provider: ProviderKind::YouTubeMusic, accent_hex: "#E8A2C4" },
    DiscoverCategory { id: "lofi", label: "Lo-Fi & Chill", query: "lofi chill beats", provider: ProviderKind::YouTubeMusic, accent_hex: "#88BA9B" },
    DiscoverCategory { id: "synth", label: "Synthwave", query: "retrowave synthwave official audio", provider: ProviderKind::YouTubeMusic, accent_hex: "#7FB6E6" },
    DiscoverCategory { id: "sc", label: "SoundCloud Seçki", query: "underground hyperpop electronic", provider: ProviderKind::SoundCloud, accent_hex: "#F2A384" },
    DiscoverCategory { id: "electronic", label: "Elektronik", query: "melodic house electronic official audio", provider: ProviderKind::YouTubeMusic, accent_hex: "#6CC7BA" },
    DiscoverCategory { id: "rock", label: "Alternatif Rock", query: "alternative rock indie official audio", provider: ProviderKind::YouTubeMusic, accent_hex: "#D89E44" },
    DiscoverCategory { id: "acoustic", label: "Akustik", query: "acoustic indie calm vocal", provider: ProviderKind::YouTubeMusic, accent_hex: "#DCBE8E" },
];

/// Builds personalized search queries for the Home recommendations & AI Smart Mix
/// based on the user's top listened artists and liked songs.
pub fn build_recommendation_queries(top_artists: &[String], seed_artist: Option<&str>) -> Vec<String> {
    let mut queries = Vec::new();
    if let Some(a) = seed_artist
        && !a.trim().is_empty()
        && a != "Lumify Acoustic Lab"
    {
        queries.push(format!("{} similar artists official audio", a.trim()));
    }
    for artist in top_artists.iter().take(3) {
        if !artist.trim().is_empty() {
            queries.push(format!("{} type music mix official audio", artist.trim()));
        }
    }
    if queries.is_empty() {
        queries.push("chill indie electronic aesthetic official audio".to_string());
        queries.push("japanese city pop lofi official audio".to_string());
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

#[derive(Debug, Deserialize)]
struct YtDlpPlaylist {
    #[serde(default)]
    entries: Vec<YtDlpEntry>,
}

#[derive(Debug, Deserialize)]
struct YtDlpEntry {
    id: Option<String>,
    title: Option<String>,
    uploader: Option<String>,
    channel: Option<String>,
    artist: Option<String>,
    duration: Option<f64>,
    is_live: Option<bool>,
    live_status: Option<String>,
    url: Option<String>,
    webpage_url: Option<String>,
    thumbnail: Option<String>,
    #[serde(default)]
    thumbnails: Vec<YtDlpThumbnail>,
}

#[derive(Debug, Deserialize)]
struct YtDlpThumbnail {
    url: Option<String>,
}

/// Searches YouTube Music or SoundCloud via `yt-dlp --flat-playlist --dump-single-json`.
/// Filters out live streams and ultra-long (>30 min) mixes so tracks play fast and reliably.
pub async fn search_online(
    provider: ProviderKind,
    query: &str,
    limit: usize,
) -> Result<Vec<Track>> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let fetch_limit = (limit.clamp(1, 20) + 6).min(24);
    let spec = match provider {
        ProviderKind::SoundCloud => format!("scsearch{fetch_limit}:{trimmed}"),
        _ => format!("ytsearch{fetch_limit}:{trimmed}"),
    };
    let effective_provider = match provider {
        ProviderKind::SoundCloud => ProviderKind::SoundCloud,
        _ => ProviderKind::YouTubeMusic,
    };

    let output = Command::new("yt-dlp")
        .args(["--flat-playlist", "--dump-single-json", "--no-warnings", &spec])
        .output()
        .await
        .context("yt-dlp çalıştırılamadı")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!("Arama başarısız: {}", stderr.trim()));
    }

    let parsed: YtDlpPlaylist =
        serde_json::from_slice(&output.stdout).context("Arama sonucu çözümlenemedi")?;

    let mut results = Vec::new();
    for entry in parsed.entries {
        if entry.is_live == Some(true)
            || matches!(
                entry.live_status.as_deref(),
                Some("is_live" | "is_upcoming")
            )
        {
            continue;
        }
        let Some(dur_secs) = entry.duration else {
            continue;
        };
        if !(15.0..=1800.0).contains(&dur_secs) {
            continue;
        }
        let Some(raw_id) = entry.id.filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(title) = entry.title.filter(|s| !s.trim().is_empty()) else {
            continue;
        };

        let source_uri = match effective_provider {
            ProviderKind::SoundCloud => entry
                .webpage_url
                .or(entry.url)
                .filter(|u| u.starts_with("http"))
                .unwrap_or_else(|| format!("https://soundcloud.com/{raw_id}")),
            _ => format!("https://www.youtube.com/watch?v={raw_id}"),
        };

        let artist = entry
            .artist
            .or(entry.uploader)
            .or(entry.channel)
            .unwrap_or_else(|| effective_provider.display_name().to_string());

        let cover_url = entry
            .thumbnails
            .iter()
            .rev()
            .find_map(|t| t.url.clone())
            .or(entry.thumbnail);

        let prefix = match effective_provider {
            ProviderKind::SoundCloud => "sc",
            _ => "yt",
        };
        let track_id = format!("{prefix}:{raw_id}");

        results.push(Track {
            id: track_id,
            provider: effective_provider,
            title: title.trim().to_string(),
            artist: artist.trim().to_string(),
            album: effective_provider.display_name().to_string(),
            duration_ms: (dur_secs * 1000.0) as u64,
            source_uri,
            cover_path: None,
            cover_url,
            is_downloaded: false,
            has_video: effective_provider == ProviderKind::YouTubeMusic,
        });

        if results.len() >= limit {
            break;
        }
    }

    Ok(results)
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

    let output = Command::new("yt-dlp")
        .args([
            "-f",
            "bestaudio[ext=m4a]/bestaudio[ext=mp3]/bestaudio",
            "--extract-audio",
            "--audio-format",
            "m4a",
            "--no-playlist",
            "--no-warnings",
            "-o",
            &output_template.to_string_lossy(),
            &track.source_uri,
        ])
        .output()
        .await
        .context("yt-dlp ses indirme başlatılamadı")?;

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
