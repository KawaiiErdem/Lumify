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

/// Fetches synced lyrics from LRCLIB (free, no-key open lyric database).
pub async fn fetch_lrclib(
    track_name: &str,
    artist_name: &str,
    album_name: &str,
    duration_secs: u64,
) -> Result<Vec<SyncedLyricLine>> {
    let client = reqwest::Client::builder()
        .user_agent("Lumify/0.1.0 (https://github.com/KawaiiErdem/lumify)")
        .build()?;
    let url = reqwest::Url::parse_with_params(
        "https://lrclib.net/api/get",
        &[
            ("track_name", track_name),
            ("artist_name", artist_name),
            ("album_name", album_name),
            ("duration", &duration_secs.to_string()),
        ],
    )?;
    let resp = client.get(url).send().await?;

    if !resp.status().is_success() {
        return Ok(Vec::new());
    }

    let payload: LrcLibResponse = resp.json().await?;
    if let Some(synced) = payload.synced_lyrics {
        return Ok(parse_lrc(&synced));
    }
    if let Some(plain) = payload.plain_lyrics {
        let fallback = plain
            .lines()
            .enumerate()
            .map(|(i, text)| SyncedLyricLine {
                timestamp_ms: i as u64 * 4_000,
                text: text.trim().to_string(),
            })
            .filter(|l| !l.text.is_empty())
            .collect();
        return Ok(fallback);
    }
    Ok(Vec::new())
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
