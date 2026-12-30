use anyhow::Result;
use lumify_core::SyncedLyricLine;

/// Parses standard LRC timestamped lyrics (`[mm:ss.xx] line text`).
pub fn parse_lrc(input: &str) -> Vec<SyncedLyricLine> {
    let mut lines = Vec::new();
    for raw_line in input.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut cursor = trimmed;
        let mut timestamps = Vec::new();

        while cursor.starts_with('[') {
            let Some(end_idx) = cursor.find(']') else {
                break;
            };
            let tag = &cursor[1..end_idx];
            if let Some(ms) = parse_timestamp_ms(tag) {
                timestamps.push(ms);
            }
            cursor = &cursor[end_idx + 1..];
        }

        let text = cursor.trim().to_string();
        for ts in timestamps {
            lines.push(SyncedLyricLine {
                timestamp_ms: ts,
                text: text.clone(),
            });
        }
    }
    lines.sort_by_key(|l| l.timestamp_ms);
    lines
}

fn parse_timestamp_ms(tag: &str) -> Option<u64> {
    let (min_str, rest) = tag.split_once(':')?;
    let mins: u64 = min_str.trim().parse().ok()?;
    let (secs, millis) = if let Some((sec_str, frac_str)) = rest.split_once('.') {
        let secs: u64 = sec_str.trim().parse().ok()?;
        let frac = frac_str.trim();
        let ms = match frac.len() {
            0 => 0,
            1 => frac.parse::<u64>().ok()? * 100,
            2 => frac.parse::<u64>().ok()? * 10,
            _ => frac[..3].parse::<u64>().ok()?,
        };
        (secs, ms)
    } else {
        (rest.trim().parse::<u64>().ok()?, 0)
    };
    Some(mins * 60_000 + secs * 1_000 + millis)
}

/// Returns the active lyric index and line for a given playback position in milliseconds.
pub fn active_line_at(
    lines: &[SyncedLyricLine],
    position_ms: u64,
) -> Option<(usize, &SyncedLyricLine)> {
    if lines.is_empty() {
        return None;
    }
    let idx = lines.partition_point(|l| l.timestamp_ms <= position_ms);
    if idx == 0 {
        None
    } else {
        let active_idx = idx - 1;
        Some((active_idx, &lines[active_idx]))
    }
}

#[derive(Debug, serde::Deserialize)]
struct LrcLibResponse {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
}

fn clean_query_title(raw: &str) -> String {
    let mut s = raw.to_string();
    // Strip common YouTube noise tags in parentheses/brackets
    for noise in [
        "(Official Video)",
        "(Official Audio)",
        "(Official Music Video)",
        "[Official Video]",
        "[Official Audio]",
        "(Lyrics)",
        "[Lyrics]",
        "(Lyric Video)",
        "(Slowed)",
        "(Slowed + Reverb)",
        "(Sped Up)",
        "(Audio)",
        "(HD)",
        "(4K)",
        "official video",
        "official audio",
        "lyric video",
    ] {
        let lower = s.to_lowercase();
        let needle = noise.to_lowercase();
        if let Some(pos) = lower.find(&needle) {
            s.replace_range(pos..pos + needle.len(), " ");
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn split_artist_title(raw_title: &str, raw_artist: &str) -> (String, String) {
    let cleaned_title = clean_query_title(raw_title);
    let cleaned_artist = raw_artist
        .replace(" - Topic", "")
        .replace("VEVO", "")
        .trim()
        .to_string();
    if let Some((a, t)) = cleaned_title.split_once(" - ") {
        let a = a.trim();
        let t = t.trim();
        if !a.is_empty() && !t.is_empty() {
            return (a.to_string(), t.to_string());
        }
    }
    (cleaned_artist, cleaned_title)
}

fn response_to_lines(payload: LrcLibResponse, duration_secs: u64) -> Vec<SyncedLyricLine> {
    if let Some(synced) = payload.synced_lyrics {
        let parsed = parse_lrc(&synced);
        if !parsed.is_empty() {
            return parsed;
        }
    }
    if let Some(plain) = payload.plain_lyrics {
        let non_empty: Vec<&str> = plain
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if non_empty.is_empty() {
            return Vec::new();
        }
        let step_ms = if duration_secs > 10 {
            ((duration_secs * 1000) / non_empty.len() as u64).clamp(2200, 6000)
        } else {
            3500
        };
        return non_empty
            .into_iter()
            .enumerate()
            .map(|(i, text)| SyncedLyricLine {
                timestamp_ms: i as u64 * step_ms,
                text: text.to_string(),
            })
            .collect();
    }
    Vec::new()
}

/// Multi-fallback synced lyrics fetcher using LRCLIB (exact match -> artist+title search -> title search).
pub async fn fetch_lrclib(
    track_name: &str,
    artist_name: &str,
    album_name: &str,
    duration_secs: u64,
) -> Result<Vec<SyncedLyricLine>> {
    let client = reqwest::Client::builder()
        .user_agent("Lumify/0.1.0 (https://github.com/KawaiiErdem/lumify)")
        .timeout(std::time::Duration::from_secs(10))
        .build()?;

    let (artist, title) = split_artist_title(track_name, artist_name);

    // Strategy 1: Exact /api/get
    if !title.is_empty() && !artist.is_empty() {
        let mut params = vec![("track_name", title.as_str()), ("artist_name", artist.as_str())];
        let dur_str = duration_secs.to_string();
        if duration_secs > 10 {
            params.push(("duration", dur_str.as_str()));
        }
        if !album_name.is_empty()
            && album_name != "YouTube Music"
            && album_name != "SoundCloud"
        {
            params.push(("album_name", album_name));
        }
        if let Ok(url) = reqwest::Url::parse_with_params("https://lrclib.net/api/get", &params)
            && let Ok(resp) = client.get(url).send().await
            && resp.status().is_success()
            && let Ok(payload) = resp.json::<LrcLibResponse>().await
        {
            let lines = response_to_lines(payload, duration_secs);
            if !lines.is_empty() {
                return Ok(lines);
            }
        }
    }

    // Strategy 2: Fuzzy /api/search with "artist title"
    let queries = if !artist.is_empty() {
        vec![format!("{artist} {title}"), title.clone()]
    } else {
        vec![title.clone()]
    };

    for q in queries {
        if q.trim().is_empty() {
            continue;
        }
        if let Ok(url) = reqwest::Url::parse_with_params("https://lrclib.net/api/search", &[("q", q.as_str())])
            && let Ok(resp) = client.get(url).send().await
            && resp.status().is_success()
            && let Ok(mut items) = resp.json::<Vec<LrcLibResponse>>().await
        {
            // Prefer entries that actually have timestamped syncedLyrics
            if let Some(pos) = items.iter().position(|it| {
                it.synced_lyrics
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty())
            }) {
                let best = items.remove(pos);
                let lines = response_to_lines(best, duration_secs);
                if !lines.is_empty() {
                    return Ok(lines);
                }
            }
            if let Some(first) = items.into_iter().next() {
                let lines = response_to_lines(first, duration_secs);
                if !lines.is_empty() {
                    return Ok(lines);
                }
            }
        }
    }

    Ok(Vec::new())
}

/// Translates synced lyric lines to `target_lang` (e.g. `"tr"`, `"en"`, `"ja"`, `"ko"`...)
/// while preserving 1:1 line indices for synchronized display.
pub async fn translate_lyrics(
    lines: &[SyncedLyricLine],
    target_lang: &str,
) -> Result<Vec<String>> {
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    let client = reqwest::Client::builder()
        .user_agent("Lumify/0.1.0")
        .timeout(std::time::Duration::from_secs(12))
        .build()?;

    let mut translated_all = Vec::with_capacity(lines.len());
    // Translate in batches of 18 lines to keep URL size compact and fast
    for chunk in lines.chunks(18) {
        let joined = chunk
            .iter()
            .map(|l| if l.text.trim().is_empty() { "♪" } else { l.text.trim() })
            .collect::<Vec<_>>()
            .join("\n");

        let url = reqwest::Url::parse_with_params(
            "https://translate.googleapis.com/translate_a/single",
            &[
                ("client", "gtx"),
                ("sl", "auto"),
                ("tl", target_lang),
                ("dt", "t"),
                ("q", joined.as_str()),
            ],
        )?;

        let resp = client.get(url).send().await?;
        if !resp.status().is_success() {
            for l in chunk {
                translated_all.push(l.text.clone());
            }
            continue;
        }
        let val: serde_json::Value = resp.json().await?;
        let mut combined = String::new();
        if let Some(segments) = val.get(0).and_then(|v| v.as_array()) {
            for seg in segments {
                if let Some(part) = seg.get(0).and_then(|v| v.as_str()) {
                    combined.push_str(part);
                }
            }
        }
        let split_lines: Vec<String> = combined.lines().map(|s| s.trim().to_string()).collect();
        for (idx, orig) in chunk.iter().enumerate() {
            if let Some(tr) = split_lines.get(idx)
                && !tr.is_empty()
            {
                translated_all.push(tr.clone());
            } else {
                translated_all.push(orig.text.clone());
            }
        }
    }

    Ok(translated_all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_and_resolves_active_line() {
        let lrc = "\
[ar:Lumify Artist]
[00:01.50]First line here
[00:05.25][00:15.00]Chorus line
[00:10.00]Second verse
";
        let parsed = parse_lrc(lrc);
        assert_eq!(parsed.len(), 4);
        assert_eq!(parsed[0].timestamp_ms, 1_500);
        assert_eq!(parsed[1].text, "Chorus line");
        assert_eq!(parsed[2].timestamp_ms, 10_000);
        assert_eq!(parsed[3].timestamp_ms, 15_000);

        let (_, active) = active_line_at(&parsed, 6_000).expect("active line");
        assert_eq!(active.text, "Chorus line");
        assert!(active_line_at(&parsed, 500).is_none());
    }
}
