//! 100% Pure-Rust online audio stream resolver (ZERO external `yt-dlp` binary required!).
//! Used natively on Android (`aarch64-linux-android`) and available as a fast fallback on Desktop.
//!
//! Resolution pipeline:
//! 1. If `source_uri` is `ytm-query:...`, resolves the exact YouTube Music `videoId` via Innertube.
//! 2. Calls YouTube Innertube `/youtubei/v1/player` with `ANDROID_VR` / `IOS` client profiles to
//!    extract direct highest-bitrate audio-only (`audio/mp4` AAC / `audio/webm` Opus) stream URLs.
//! 3. Downloads/caches to `<cache_dir>/streams/<hash>.m4a` cleanly for instant `rodio`/`symphonia`
//!    playback and offline reuse.

use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow};
use lumify_core::{ProviderKind, Track};

use crate::{fnv1a_hash, search_online};

/// Extracts an 11-char YouTube video ID from a `watch?v=`, `youtu.be/`, or `ytm:` URI.
pub fn extract_youtube_video_id(uri: &str) -> Option<String> {
    let u = uri.trim();
    if let Some(rest) = u.split("v=").nth(1) {
        let id = rest.split(['&', '#', '/']).next().unwrap_or("");
        if id.len() == 11 {
            return Some(id.to_string());
        }
    }
    if let Some(rest) = u.split("youtu.be/").nth(1) {
        let id = rest.split(['?', '&', '#', '/']).next().unwrap_or("");
        if id.len() == 11 {
            return Some(id.to_string());
        }
    }
    if let Some(rest) = u.strip_prefix("ytm:") {
        let id = rest.trim();
        if id.len() == 11 {
            return Some(id.to_string());
        }
    }
    None
}

/// Resolves a direct audio stream URL using pure-Rust YouTube Innertube `/youtubei/v1/player`.
pub async fn resolve_innertube_audio_url(video_id: &str) -> Result<(String, &'static str)> {
    let client = crate::http_client_builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()?;

    let profiles = [
        (
            "ANDROID_VR",
            "1.60.19",
            "com.google.android.apps.youtube.vr.oculus/1.60.19 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
            serde_json::json!({
                "clientName": "ANDROID_VR",
                "clientVersion": "1.60.19",
                "deviceMake": "Oculus",
                "deviceModel": "Quest 3",
                "osName": "Android",
                "osVersion": "12L",
                "androidSdkVersion": 32,
                "hl": "en",
                "gl": "US"
            }),
        ),
        (
            "IOS",
            "20.10.4",
            "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
            serde_json::json!({
                "clientName": "IOS",
                "clientVersion": "20.10.4",
                "deviceMake": "Apple",
                "deviceModel": "iPhone16,2",
                "osName": "iPhone",
                "osVersion": "18.3.2.22D82",
                "hl": "en",
                "gl": "US"
            }),
        ),
    ];

    for (_name, _ver, ua, ctx) in profiles {
        let body = serde_json::json!({
            "videoId": video_id,
            "context": { "client": ctx },
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        let Ok(resp) = client
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("User-Agent", ua)
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(val) = resp.json::<serde_json::Value>().await else {
            continue;
        };
        let Some(formats) = val
            .pointer("/streamingData/adaptiveFormats")
            .and_then(|v| v.as_array())
        else {
            continue;
        };

        // Prefer highest-bitrate M4A/AAC (`audio/mp4`) because `symphonia` decodes MP4/AAC
        // universally at minimal CPU on both ARM64 Android and x86_64 Desktop!
        let mut best_m4a: Option<(u64, String)> = None;
        let mut best_any: Option<(u64, String, &'static str)> = None;

        for f in formats {
            let mime = f.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
            if !mime.starts_with("audio/") {
                continue;
            }
            let Some(url) = f.get("url").and_then(|v| v.as_str()) else {
                continue;
            };
            let bitrate = f
                .get("averageBitrate")
                .or_else(|| f.get("bitrate"))
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            if mime.contains("audio/mp4") {
                if best_m4a.as_ref().is_none_or(|(b, _)| bitrate > *b) {
                    best_m4a = Some((bitrate, url.to_string()));
                }
            } else {
                let ext = if mime.contains("webm") { "webm" } else { "m4a" };
                if best_any.as_ref().is_none_or(|(b, _, _)| bitrate > *b) {
                    best_any = Some((bitrate, url.to_string(), ext));
                }
            }
        }

        if let Some((_, url)) = best_m4a {
            return Ok((url, "m4a"));
        }
        if let Some((_, url, ext)) = best_any {
            return Ok((url, ext));
        }
    }

    Err(anyhow!("Innertube doğrudan ses akışı bulunamadı ({video_id})"))
}

/// Pure-Rust end-to-end audio resolver & disk cache (works natively on Android without `yt-dlp`!).
pub async fn resolve_and_cache_audio_pure_rust(
    track: &Track,
    cache_dir: &Path,
) -> Result<PathBuf> {
    let streams_dir = cache_dir.join("streams");
    tokio::fs::create_dir_all(&streams_dir).await?;
    let hash = fnv1a_hash(track.id.as_bytes());

    for ext in ["m4a", "mp3", "ogg", "webm", "wav"] {
        let candidate = streams_dir.join(format!("{hash:016x}.{ext}"));
        if let Ok(meta) = tokio::fs::metadata(&candidate).await
            && meta.len() > 16_384
        {
            return Ok(candidate);
        }
    }

    // Resolve video ID either directly from URI or via Innertube YouTube Music search
    let video_id = if let Some(id) = extract_youtube_video_id(&track.source_uri) {
        Some(id)
    } else {
        let q = track
            .source_uri
            .strip_prefix("ytm-query:")
            .map(str::to_string)
            .unwrap_or_else(|| format!("{} {}", track.artist, track.title));
        search_online(ProviderKind::YouTubeMusic, &q, 1)
            .await
            .ok()
            .and_then(|mut v| v.pop())
            .and_then(|t| extract_youtube_video_id(&t.source_uri))
    };

    if let Some(vid) = video_id
        && let Ok((stream_url, ext)) = resolve_innertube_audio_url(&vid).await
    {
        let client = crate::http_client_builder()
            .user_agent("com.google.android.apps.youtube.vr.oculus/1.60.19 (Linux; U; Android 12L) gzip")
            .timeout(std::time::Duration::from_secs(30))
            .build()?;
        if let Ok(resp) = client.get(&stream_url).send().await
            && resp.status().is_success()
            && let Ok(bytes) = resp.bytes().await
            && bytes.len() > 16_384
        {
            let dest = streams_dir.join(format!("{hash:016x}.{ext}"));
            let tmp = streams_dir.join(format!("{hash:016x}.{ext}.part"));
            tokio::fs::write(&tmp, &bytes).await?;
            tokio::fs::rename(&tmp, &dest).await?;
            return Ok(dest);
        }
    }

    // Fallback: Deezer public preview MP3 so playback still works even if YouTube throttles mobile IP
    let q = format!("{} {}", track.artist, track.title);
    let client = crate::http_client_builder()
        .user_agent("Lumify/1.4.0")
        .timeout(std::time::Duration::from_secs(10))
        .build()?;
    if let Ok(url) = reqwest::Url::parse_with_params(
        "https://api.deezer.com/search",
        &[("q", q.as_str()), ("limit", "1")],
    ) && let Ok(resp) = client.get(url).send().await
        && resp.status().is_success()
        && let Ok(val) = resp.json::<serde_json::Value>().await
        && let Some(preview_url) = val.pointer("/data/0/preview").and_then(|v| v.as_str())
        && preview_url.starts_with("https://")
        && let Ok(mp3_resp) = client.get(preview_url).send().await
        && mp3_resp.status().is_success()
        && let Ok(bytes) = mp3_resp.bytes().await
        && bytes.len() > 8_192
    {
        let dest = streams_dir.join(format!("{hash:016x}.mp3"));
        tokio::fs::write(&dest, &bytes).await?;
        return Ok(dest);
    }

    Err(anyhow!(
        "Ses akışı çözülemedi: {} - {}",
        track.artist,
        track.title
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_youtube_ids_from_all_formats() {
        assert_eq!(
            extract_youtube_video_id("https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=RD"),
            Some("dQw4w9WgXcQ".into())
        );
        assert_eq!(
            extract_youtube_video_id("https://youtu.be/dQw4w9WgXcQ?si=abc"),
            Some("dQw4w9WgXcQ".into())
        );
        assert_eq!(
            extract_youtube_video_id("ytm:dQw4w9WgXcQ"),
            Some("dQw4w9WgXcQ".into())
        );
    }
}
