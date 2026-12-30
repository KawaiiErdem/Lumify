use std::path::{Path, PathBuf};

use anyhow::Result;
use lofty::prelude::*;
use lofty::probe::Probe;
use lumify_core::{ProviderKind, Track};
use tracing::debug;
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
            status_summary: "Ucretsiz akis, hareketli MV ve cevrimdisi indirme (Faz 2 adaptoru)".into(),
        },
        ProviderDescriptor {
            kind: ProviderKind::SoundCloud,
            available: true,
            requires_login: false,
            status_summary: "Ucretsiz akis ve cevrimdisi indirme (Faz 2 adaptoru)".into(),
        },
        ProviderDescriptor {
            kind: ProviderKind::SpotifyPremium,
            available: spotify_connected,
            requires_login: true,
            status_summary: if spotify_connected {
                "Spotify Premium bagli (librespot akisi hazir)".into()
            } else {
                "Opsiyonel - Spotify Premium hesabi baglanabilir".into()
            },
        },
    ]
}

pub fn demo_soundcheck_track() -> Track {
    Track {
        id: DEMO_TRACK_ID.to_string(),
        provider: ProviderKind::Local,
        title: "Glass Horizon (Soundcheck)".to_string(),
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
[00:22.00]Kendi müzik klasörünü ekle veya servislerini bağla
"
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
        .unwrap_or("Bilinmeyen Parca")
        .to_string();

    let mut title = fallback_title;
    let mut artist = "Bilinmeyen Sanatci".to_string();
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
