use anyhow::Result;
use lumify_core::{SyncedLyricLine, WordTiming};

fn http_client_builder() -> reqwest::ClientBuilder {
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

/// Parses standard & Enhanced LRC (`[mm:ss.xx] <mm:ss.xx>word ...`) preserving real per-word timestamps!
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

        let (text, words) = parse_inline_word_tags(cursor.trim());
        for ts in timestamps {
            lines.push(SyncedLyricLine {
                timestamp_ms: ts,
                text: text.clone(),
                words: words.clone(),
                is_synced: true,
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

/// Parses Enhanced LRC inline word timestamps `<00:12.34>word` into clean display text + real `WordTiming` entries.
fn parse_inline_word_tags(raw: &str) -> (String, Vec<WordTiming>) {
    let mut out = String::with_capacity(raw.len());
    let mut segments: Vec<(u64, String)> = Vec::new();
    let mut cur_ts: Option<u64> = None;
    let mut cur_word = String::new();
    let mut chars = raw.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '<' {
            let mut buf = String::new();
            let mut closed = false;
            for inner in chars.by_ref() {
                if inner == '>' {
                    closed = true;
                    break;
                }
                buf.push(inner);
            }
            if closed && let Some(ms) = parse_timestamp_ms(&buf) {
                if let Some(prev_ts) = cur_ts.take() {
                    let w = cur_word.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !w.is_empty() {
                        segments.push((prev_ts, w));
                    }
                    cur_word.clear();
                }
                cur_ts = Some(ms);
                continue;
            }
            out.push('<');
            out.push_str(&buf);
            if closed {
                out.push('>');
            }
        } else {
            out.push(c);
            if cur_ts.is_some() {
                cur_word.push(c);
            }
        }
    }
    if let Some(prev_ts) = cur_ts {
        let w = cur_word.split_whitespace().collect::<Vec<_>>().join(" ");
        if !w.is_empty() {
            segments.push((prev_ts, w));
        }
    }

    let mut words = Vec::with_capacity(segments.len());
    for i in 0..segments.len() {
        let (start_ms, ref text) = segments[i];
        let end_ms = segments
            .get(i + 1)
            .map(|(n, _)| (*n).max(start_ms + 90))
            .unwrap_or(start_ms + 450);
        words.push(WordTiming {
            start_ms,
            end_ms,
            text: text.clone(),
        });
    }
    let clean_text = out.split_whitespace().collect::<Vec<_>>().join(" ");
    (clean_text, words)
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

// ---------------------------------------------------------------------------
// Sekaipop-Grade Syllable Timing, Continuous Cursor & Parabolic Hop Math
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricToken {
    pub text: String,
    pub has_gap: bool,
    pub is_adlib: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WordSpan {
    pub from_sec: f32,
    pub to_sec: f32,
    pub is_adlib: bool,
}

fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF
    )
}

fn is_kana_or_hangul(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0xAC00..=0xD7AF)
}

fn is_vowel(c: char) -> bool {
    matches!(
        c,
        'a' | 'e'
            | 'i'
            | 'o'
            | 'u'
            | 'y'
            | 'A'
            | 'E'
            | 'I'
            | 'O'
            | 'U'
            | 'Y'
            | 'ı'
            | 'İ'
            | 'ö'
            | 'Ö'
            | 'ü'
            | 'Ü'
            | 'ä'
            | 'Ä'
            | 'á'
            | 'é'
            | 'í'
            | 'ó'
            | 'ú'
    )
}

/// Counts approximate vocal syllables in a Latin/Turkish word.
pub fn latin_syllables(word: &str) -> f32 {
    let letters: Vec<char> = word.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.is_empty() {
        return 0.0;
    }
    if letters.len() <= 3 {
        return 1.0;
    }
    let mut groups = 0usize;
    let mut prev_vowel = false;
    for &ch in &letters {
        let v = is_vowel(ch);
        if v && !prev_vowel {
            groups += 1;
        }
        prev_vowel = v;
    }
    if groups > 1 && letters.iter().all(|c| c.is_ascii_alphabetic()) {
        let lower: String = letters.iter().map(|c| c.to_ascii_lowercase()).collect();
        if (lower.ends_with('e') && !lower.ends_with("le"))
            || (lower.ends_with("ed") && !lower.ends_with("ted") && !lower.ends_with("ded"))
        {
            groups = groups.saturating_sub(1);
        }
    }
    groups.max(1) as f32
}

/// Estimates sung syllable/timing units for a single token (Latin, Turkish, Japanese, Korean, Chinese).
pub fn word_units(word: &str) -> f32 {
    let mut units = 0.0_f32;
    let mut latin_buf = String::new();
    let mut digits = 0usize;

    for ch in word.chars() {
        if is_cjk(ch) {
            if !latin_buf.is_empty() {
                units += latin_syllables(&latin_buf);
                latin_buf.clear();
            }
            units += if is_kana_or_hangul(ch) { 1.0 } else { 2.0 };
        } else if ch.is_alphabetic() {
            latin_buf.push(ch);
        } else if ch.is_ascii_digit() {
            if !latin_buf.is_empty() {
                units += latin_syllables(&latin_buf);
                latin_buf.clear();
            }
            digits += 1;
        } else if !latin_buf.is_empty() {
            units += latin_syllables(&latin_buf);
            latin_buf.clear();
        }
    }
    if !latin_buf.is_empty() {
        units += latin_syllables(&latin_buf);
    }
    units += digits as f32;
    units.max(1.0)
}

/// Tokenizes a lyric line into words while marking parenthesized `(ad libs)` and grouping CJK characters.
pub fn tokenize_lyric_line(text: &str) -> Vec<LyricToken> {
    let mut tokens = Vec::new();
    let mut depth = 0usize;
    let mut cur = String::new();
    let mut cur_adlib = false;
    let mut cur_cjk = false;
    let mut cjk_count = 0usize;
    let mut pending_gap = false;

    let flush = |tokens: &mut Vec<LyricToken>,
                 cur: &mut String,
                 cur_adlib: bool,
                 pending_gap: &mut bool| {
        if !cur.is_empty() {
            let gap = !tokens.is_empty() && *pending_gap;
            tokens.push(LyricToken {
                text: std::mem::take(cur),
                has_gap: gap,
                is_adlib: cur_adlib,
            });
            *pending_gap = false;
        }
    };

    for ch in text.chars() {
        if ch.is_whitespace() {
            flush(&mut tokens, &mut cur, cur_adlib, &mut pending_gap);
            cur_cjk = false;
            cjk_count = 0;
            pending_gap = true;
            continue;
        }

        if ch == '(' || ch == '（' {
            flush(&mut tokens, &mut cur, cur_adlib, &mut pending_gap);
            depth += 1;
            cur_adlib = true;
            cur_cjk = false;
            cjk_count = 0;
            cur.push(ch);
            continue;
        }

        if ch == ')' || ch == '）' {
            cur.push(ch);
            flush(&mut tokens, &mut cur, cur_adlib, &mut pending_gap);
            depth = depth.saturating_sub(1);
            cur_adlib = depth > 0;
            cur_cjk = false;
            cjk_count = 0;
            pending_gap = true;
            continue;
        }

        let ch_is_cjk = is_cjk(ch);
        if ch_is_cjk {
            if !cur.is_empty() && (!cur_cjk || cjk_count >= 3) {
                flush(&mut tokens, &mut cur, cur_adlib, &mut pending_gap);
                cjk_count = 0;
            }
            if cur.is_empty() {
                cur_adlib = depth > 0;
            }
            cur.push(ch);
            cur_cjk = true;
            cjk_count += 1;
        } else {
            if !cur.is_empty() && cur_cjk {
                flush(&mut tokens, &mut cur, cur_adlib, &mut pending_gap);
                cjk_count = 0;
            }
            if cur.is_empty() {
                cur_adlib = depth > 0;
            }
            cur.push(ch);
            cur_cjk = false;
        }
    }
    flush(&mut tokens, &mut cur, cur_adlib, &mut pending_gap);
    // If the ENTIRE line is inside parentheses (e.g. "(Yap her istediğini)"), treat it as a normal
    // main lyric line so it NEVER shrinks to 78% when active!
    if !tokens.is_empty() && tokens.iter().all(|t| t.is_adlib) {
        for tok in &mut tokens {
            tok.is_adlib = false;
        }
    }
    tokens
}

/// Total main vocal syllable units in a lyric line (ignoring parenthesized ad-libs unless all tokens are ad-libs).
pub fn line_units(text: &str) -> f32 {
    let tokens = tokenize_lyric_line(text);
    let main_sum: f32 = tokens
        .iter()
        .filter(|t| !t.is_adlib)
        .map(|t| word_units(&t.text))
        .sum();
    if main_sum > 0.0 {
        main_sum
    } else {
        tokens.iter().map(|t| word_units(&t.text)).sum::<f32>().max(1.0)
    }
}

/// Learns the song's natural vocal delivery rate (syllables/sec) from median line durations.
pub fn song_rate(lines: &[SyncedLyricLine]) -> f32 {
    let mut rates = Vec::new();
    for i in 0..lines.len().saturating_sub(1) {
        let room = (lines[i + 1].timestamp_ms.saturating_sub(lines[i].timestamp_ms)) as f32 / 1000.0;
        if !(0.6..=10.0).contains(&room) {
            continue;
        }
        let u = line_units(&lines[i].text);
        if u >= 2.0 {
            rates.push(u / room);
        }
    }
    if rates.is_empty() {
        return 4.2;
    }
    rates.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = rates[rates.len() / 2];
    median.clamp(2.0, 9.0)
}

/// Realistic duration the singer actually spends singing `text` inside an available `room_secs` window.
/// Prevents short lines like "I don't know" from stretching sluggishly across long instrumental gaps!
pub fn sung_span(text: &str, room_secs: f32, rate: f32) -> f32 {
    let room = room_secs.max(0.35);
    let u = line_units(text);
    let est = (u / rate.clamp(2.4, 8.5) + 0.22) * 1.15;
    // Hard natural ceiling per syllable so short 2-4 word phrases finish crisply before silent gaps
    let max_natural = (u * 0.42 + 0.75).max(0.65);
    (room * 0.90).min(est).min(max_natural).clamp(0.28, room)
}

/// Computes per-word timing spans for a `SyncedLyricLine`, using REAL TTML / Enhanced LRC word
/// timestamps whenever available and falling back to syllable-weighted estimation otherwise!
pub fn compute_word_spans_for_line(
    line: &SyncedLyricLine,
    next_line_sec: f32,
    rate: f32,
) -> (Vec<LyricToken>, Vec<WordSpan>) {
    if !line.words.is_empty() {
        let mut tokens = Vec::with_capacity(line.words.len());
        let mut spans = Vec::with_capacity(line.words.len());
        for (idx, wt) in line.words.iter().enumerate() {
            let trimmed = wt.text.trim();
            if trimmed.is_empty() {
                continue;
            }
            let is_adlib = trimmed.starts_with('(') || trimmed.ends_with(')');
            let from_sec = wt.start_ms as f32 / 1000.0;
            let to_sec = (wt.end_ms as f32 / 1000.0).max(from_sec + 0.08);
            tokens.push(LyricToken {
                text: trimmed.to_string(),
                has_gap: idx > 0,
                is_adlib,
            });
            spans.push(WordSpan {
                from_sec,
                to_sec,
                is_adlib,
            });
        }
        if !tokens.is_empty() {
            return (tokens, spans);
        }
    }
    let start_sec = line.timestamp_ms as f32 / 1000.0;
    compute_word_spans(&line.text, start_sec, next_line_sec, rate)
}

/// Computes syllable-weighted per-word timing spans for a lyric line, matching `sekaipop`'s timing model.
pub fn compute_word_spans(
    text: &str,
    line_start_sec: f32,
    next_line_sec: f32,
    rate: f32,
) -> (Vec<LyricToken>, Vec<WordSpan>) {
    let tokens = tokenize_lyric_line(text);
    if tokens.is_empty() {
        return (tokens, Vec::new());
    }
    let room = (next_line_sec - line_start_sec).max(0.35);
    let span = sung_span(text, room, rate);
    let last_main = tokens.iter().rposition(|t| !t.is_adlib);

    let weights: Vec<f32> = tokens
        .iter()
        .enumerate()
        .map(|(i, tok)| {
            let mut w = word_units(&tok.text) + 0.35;
            if tok.is_adlib {
                w *= 0.65;
            }
            if last_main == Some(i) {
                w *= 1.3;
            }
            w
        })
        .collect();
    let total_w: f32 = weights.iter().sum::<f32>().max(0.01);

    let mut spans = Vec::with_capacity(tokens.len());
    let mut cursor = line_start_sec;
    for (tok, w) in tokens.iter().zip(weights.iter()) {
        let dur = span * (*w / total_w);
        spans.push(WordSpan {
            from_sec: cursor,
            to_sec: cursor + dur,
            is_adlib: tok.is_adlib,
        });
        cursor += dur;
    }
    (tokens, spans)
}

/// Smooth continuous lyric index cursor that holds at `-1.0` during instrumental intros
/// and begins gliding toward the next line `lead_sec` (default 0.45s) early.
pub fn lyrics_cursor(lines: &[SyncedLyricLine], t_sec: f32, lead_sec: f32) -> f32 {
    if lines.is_empty() {
        return -1.0;
    }
    let first_t = lines[0].timestamp_ms as f32 / 1000.0;
    if t_sec < first_t {
        if first_t <= 0.6 {
            return 0.0;
        }
        let eff_lead = lead_sec.min(first_t * 0.45).max(0.05);
        let climb_start = first_t - eff_lead;
        if t_sec <= climb_start {
            return -1.0;
        }
        let u = ((t_sec - climb_start) / eff_lead).clamp(0.0, 1.0);
        let smooth = u * u * (3.0 - 2.0 * u);
        return -1.0 + smooth;
    }
    let t_ms = (t_sec.max(0.0) * 1000.0) as u64;
    let idx = lines.partition_point(|l| l.timestamp_ms <= t_ms);
    let cur = idx.saturating_sub(1).min(lines.len() - 1);
    if cur + 1 >= lines.len() {
        return cur as f32;
    }
    let start_t = lines[cur].timestamp_ms as f32 / 1000.0;
    let next_t = lines[cur + 1].timestamp_ms as f32 / 1000.0;
    let room = (next_t - start_t).max(0.1);
    let eff_lead = lead_sec.min(room * 0.45).max(0.05);
    let climb_start = next_t - eff_lead;
    if t_sec <= climb_start {
        cur as f32
    } else {
        let u = ((t_sec - climb_start) / eff_lead).clamp(0.0, 1.0);
        let smooth = u * u * (3.0 - 2.0 * u);
        cur as f32 + smooth
    }
}

/// Returns `(from_word_idx, to_word_idx, hop_progress, hop_arch)` for the bouncing marker over main words.
pub fn hop_state(spans: &[WordSpan], t_sec: f32) -> Option<(usize, usize, f32, f32)> {
    let main_indices: Vec<usize> = spans
        .iter()
        .enumerate()
        .filter_map(|(i, s)| (!s.is_adlib).then_some(i))
        .collect();
    let indices = if main_indices.is_empty() {
        (0..spans.len()).collect::<Vec<_>>()
    } else {
        main_indices
    };
    if indices.is_empty() {
        return None;
    }

    let mut pos = 0usize;
    for (m_idx, &sp_idx) in indices.iter().enumerate() {
        if t_sec >= spans[sp_idx].from_sec {
            pos = m_idx;
        } else {
            break;
        }
    }

    let from_idx = indices[pos];
    let to_idx = indices.get(pos + 1).copied().unwrap_or(from_idx);
    let from_t = spans[from_idx].from_sec;
    let to_t = if to_idx != from_idx {
        spans[to_idx].from_sec
    } else {
        spans[from_idx].to_sec
    };
    let dur = (to_t - from_t).max(0.08);
    let p = ((t_sec - from_t) / dur).clamp(0.0, 1.0);
    let arch = 4.0 * p * (1.0 - p);
    Some((from_idx, to_idx, p, arch))
}

/// Progressive left-to-right fill ratio `[0.0, 1.0]` for a single word span at playback time `t_sec`.
pub fn word_sung(span: WordSpan, t_sec: f32) -> f32 {
    let dur = (span.to_sec - span.from_sec).max(0.08);
    ((t_sec - span.from_sec) / dur).clamp(0.0, 1.0)
}

/// Landing impulse `[0.0, 1.0]` right when the bouncing marker strikes a word (decays over 220ms).
pub fn word_hit(span: WordSpan, t_sec: f32) -> f32 {
    if t_sec < span.from_sec {
        return 0.0;
    }
    (1.0 - (t_sec - span.from_sec) / 0.22).clamp(0.0, 1.0)
}

#[derive(Debug, serde::Deserialize)]
struct LrcLibResponse {
    #[serde(rename = "trackName", default)]
    track_name: Option<String>,
    #[serde(rename = "artistName", default)]
    artist_name: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: Option<bool>,
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
}

fn clean_query_title(raw: &str) -> String {
    let mut s = raw.to_string();
    // Strip common YouTube/Spotify edition noise tags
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
        "(Super Slowed)",
        "(Ultra Slowed)",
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
    // Strip trailing " - Super Slowed Remix" / " - Slowed" / " - Sped Up" / " - Remix" suffixes
    if let Some((head, tail)) = s.rsplit_once(" - ") {
        let tl = tail.to_lowercase();
        if tl.contains("slowed")
            || tl.contains("sped up")
            || tl.contains("reverb")
            || tl.contains("remix")
            || tl.contains("nightcore")
            || tl.contains("instrumental")
            || tl.contains("extended")
            || tl.contains("version")
            || tl.contains("edit")
        {
            s = head.to_string();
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
    let artist_missing = cleaned_artist.is_empty()
        || cleaned_artist.eq_ignore_ascii_case("YouTube Music")
        || cleaned_artist.eq_ignore_ascii_case("Unknown");
    if artist_missing
        && let Some((a, t)) = cleaned_title.split_once(" - ")
    {
        let a = a.trim();
        let t = t.trim();
        if !a.is_empty() && !t.is_empty() {
            return (a.to_string(), t.to_string());
        }
    }
    (cleaned_artist, cleaned_title)
}

fn norm_tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(ToString::to_string)
        .collect()
}

fn candidate_matches(req_title: &str, req_artist: &str, item: &LrcLibResponse) -> bool {
    if item.instrumental == Some(true) {
        return false;
    }
    let req_t = norm_tokens(req_title);
    let cand_t = norm_tokens(item.track_name.as_deref().unwrap_or_default());
    if req_t.is_empty() || cand_t.is_empty() {
        return false;
    }
    let t_hits = req_t.iter().filter(|w| cand_t.contains(w)).count();
    let t_ratio = t_hits as f32 / req_t.len().max(cand_t.len()) as f32;
    let exact_title = req_t == cand_t;
    if t_ratio < 0.60 && !exact_title {
        return false;
    }
    let req_a = norm_tokens(req_artist);
    let cand_a = norm_tokens(item.artist_name.as_deref().unwrap_or_default());
    if !req_a.is_empty() && !cand_a.is_empty() {
        let a_hit = req_a.iter().any(|w| w.len() >= 2 && cand_a.contains(w));
        // Never return a different artist's lyrics just because the song title matches (e.g. KPHK vs Kang Xi)!
        if !a_hit {
            return false;
        }
    }
    true
}

fn is_tempo_variant(title: &str) -> bool {
    let tl = title.to_lowercase();
    tl.contains("slowed")
        || tl.contains("sped up")
        || tl.contains("speed up")
        || tl.contains("nightcore")
        || tl.contains("daycore")
        || tl.contains("0.8x")
        || tl.contains("0.85x")
        || tl.contains("0.9x")
        || tl.contains("1.1x")
        || tl.contains("1.2x")
        || tl.contains("1.25x")
        || tl.contains("1.5x")
}

fn lrc_timestamps_sane(synced: &str, lrc_dur: Option<f64>) -> bool {
    let Some(dur) = lrc_dur else {
        return true;
    };
    if dur < 15.0 {
        return false;
    }
    let parsed = parse_lrc(synced);
    let Some(last_ms) = parsed.last().map(|l| l.timestamp_ms) else {
        return false;
    };
    (last_ms as f64 / 1000.0) <= dur + 12.0
}

fn response_to_lines(
    payload: LrcLibResponse,
    duration_secs: u64,
    allow_time_scale: bool,
) -> Vec<SyncedLyricLine> {
    if payload.instrumental == Some(true) {
        return Vec::new();
    }
    if let Some(synced) = payload.synced_lyrics {
        let mut parsed = parse_lrc(&synced);
        if !parsed.is_empty() {
            // ONLY auto time-scale timestamps when the track title actually indicates a tempo change
            // (slowed / super slowed / sped up / nightcore). Never stretch normal-speed tracks just
            // because a YouTube upload has a longer outro or music-video intro!
            if allow_time_scale
                && duration_secs > 15
                && let Some(lrc_dur) = payload.duration
                && lrc_dur > 15.0
            {
                let ratio = duration_secs as f64 / lrc_dur;
                if (ratio - 1.0).abs() > 0.04 && (0.65..=1.55).contains(&ratio) {
                    for line in &mut parsed {
                        line.timestamp_ms = (line.timestamp_ms as f64 * ratio).round() as u64;
                    }
                }
            }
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
        // Mark unsynced plain lyrics honestly (`is_synced: false`) instead of fabricating drifting timestamps!
        let intro_ms: u64 = if duration_secs > 20 {
            ((duration_secs * 1000) / 14).clamp(4_000, 12_000)
        } else {
            2_500
        };
        let usable_ms = (duration_secs * 1000).saturating_sub(intro_ms);
        let step_ms = if duration_secs > 10 {
            (usable_ms / non_empty.len() as u64).clamp(2200, 6000)
        } else {
            3500
        };
        return non_empty
            .into_iter()
            .enumerate()
            .map(|(i, text)| SyncedLyricLine {
                timestamp_ms: intro_ms + i as u64 * step_ms,
                text: text.to_string(),
                words: Vec::new(),
                is_synced: false,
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
    let client = http_client_builder()
        .user_agent("Lumify/0.1.0 (https://github.com/KawaiiErdem/lumify)")
        .timeout(std::time::Duration::from_secs(10))
        .build()?;

    let (artist, title) = split_artist_title(track_name, artist_name);
    let raw_title = track_name.split_whitespace().collect::<Vec<_>>().join(" ");
    let has_variant_title = !raw_title.is_empty() && !raw_title.eq_ignore_ascii_case(&title);
    let allow_time_scale = is_tempo_variant(&raw_title);

    // Strategy 1: Exact /api/get (prefer raw variant title like "MY JEALOUSY - Slowed" before stripped base title!)
    let mut exact_titles: Vec<&str> = Vec::new();
    if has_variant_title {
        exact_titles.push(raw_title.as_str());
    }
    if !title.is_empty() {
        exact_titles.push(title.as_str());
    }
    for req_t in exact_titles {
        if artist.is_empty() {
            continue;
        }
        let mut params = vec![("track_name", req_t), ("artist_name", artist.as_str())];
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
            let lines = response_to_lines(payload, duration_secs, allow_time_scale);
            if !lines.is_empty() {
                return Ok(lines);
            }
        }
    }

    // Strategy 2: Fuzzy /api/search — always try the EXACT variant title ("Slowed", "Sped Up", etc.) FIRST
    // so we grab native slowed/sped-up timestamps instead of stretching the normal-speed entry!
    let mut queries = Vec::new();
    if has_variant_title {
        let variant_q = raw_title.replace(" - ", " ");
        if !artist.is_empty() {
            queries.push(format!("{artist} {variant_q}"));
        }
        queries.push(variant_q);
    }
    if !artist.is_empty() {
        queries.push(format!("{artist} {title}"));
    }
    queries.push(title.clone());

    for q in queries {
        if q.trim().is_empty() {
            continue;
        }
        if let Ok(url) = reqwest::Url::parse_with_params("https://lrclib.net/api/search", &[("q", q.as_str())])
            && let Ok(resp) = client.get(url).send().await
            && resp.status().is_success()
            && let Ok(mut items) = resp.json::<Vec<LrcLibResponse>>().await
        {
            // Keep ONLY genuinely matching non-instrumental entries (never show another song's lyrics!)
            items.retain(|it| {
                let matches = (has_variant_title && candidate_matches(&raw_title, &artist, it))
                    || candidate_matches(&title, &artist, it);
                if !matches {
                    return false;
                }
                // Reject corrupt LRCLIB snippets whose timestamps exceed their reported duration!
                if let Some(s) = it.synced_lyrics.as_deref()
                    && !s.trim().is_empty()
                    && !lrc_timestamps_sane(s, it.duration)
                {
                    return false;
                }
                true
            });
            // Prefer synced entries whose duration matches the playing track (and penalize corrupt timestamps > duration + 12s!)
            if duration_secs > 10 {
                items.sort_by(|a, b| {
                    let a_sync = a.synced_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty());
                    let b_sync = b.synced_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty());
                    let a_diff = a
                        .duration
                        .map(|d| (d - duration_secs as f64).abs())
                        .unwrap_or(9999.0);
                    let b_diff = b
                        .duration
                        .map(|d| (d - duration_secs as f64).abs())
                        .unwrap_or(9999.0);
                    let a_exact_var = has_variant_title && candidate_matches(&raw_title, &artist, a);
                    let b_exact_var = has_variant_title && candidate_matches(&raw_title, &artist, b);
                    b_sync
                        .cmp(&a_sync)
                        .then_with(|| b_exact_var.cmp(&a_exact_var))
                        .then_with(|| a_diff.total_cmp(&b_diff))
                });
            }
            if let Some(pos) = items.iter().position(|it| {
                it.synced_lyrics
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty())
            }) {
                let best = items.remove(pos);
                let lines = response_to_lines(best, duration_secs, allow_time_scale);
                if !lines.is_empty() {
                    return Ok(lines);
                }
            }
            if let Some(first) = items.into_iter().next() {
                let lines = response_to_lines(first, duration_secs, allow_time_scale);
                if !lines.is_empty() {
                    return Ok(lines);
                }
            }
        }
    }

    Ok(Vec::new())
}

/// Formats synced lyrics back to Enhanced LRC (preserving real word timestamps when present).
pub fn format_lrc(lines: &[SyncedLyricLine]) -> String {
    let mut out = String::new();
    for line in lines {
        let mins = line.timestamp_ms / 60_000;
        let secs = (line.timestamp_ms % 60_000) / 1000;
        let centis = (line.timestamp_ms % 1000) / 10;
        if !line.words.is_empty() {
            out.push_str(&format!("[{mins:02}:{secs:02}.{centis:02}]"));
            for (idx, w) in line.words.iter().enumerate() {
                let wm = w.start_ms / 60_000;
                let ws = (w.start_ms % 60_000) / 1000;
                let wc = (w.start_ms % 1000) / 10;
                if idx > 0 {
                    out.push(' ');
                }
                out.push_str(&format!("<{wm:02}:{ws:02}.{wc:02}>{}", w.text));
            }
            out.push('\n');
        } else {
            out.push_str(&format!("[{mins:02}:{secs:02}.{centis:02}]{}\n", line.text));
        }
    }
    out
}

fn fnv1a_hex(input: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in input.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn parse_ttml_time_ms(raw: &str) -> Option<u64> {
    let s = raw.trim().trim_end_matches('s');
    if s.contains(':') {
        let parts: Vec<&str> = s.split(':').collect();
        match parts.as_slice() {
            [m, sec] => parse_timestamp_ms(&format!("{m}:{sec}")),
            [h, m, sec] => {
                let hours: u64 = h.trim().parse().ok()?;
                let base = parse_timestamp_ms(&format!("{m}:{sec}"))?;
                Some(hours * 3_600_000 + base)
            }
            _ => None,
        }
    } else {
        let secs: f64 = s.parse().ok()?;
        Some((secs.max(0.0) * 1000.0).round() as u64)
    }
}

fn decode_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

/// Parses TTML XML (`<p begin="00:18.600"><span begin="..." end="...">word</span></p>`)
/// preserving REAL word-level timing spans whenever `<span>` tags carry `begin`/`end`!
pub fn parse_ttml(xml: &str) -> Vec<SyncedLyricLine> {
    let mut lines = Vec::new();
    let mut rest = xml;
    while let Some(p_start) = rest.find("<p ") {
        rest = &rest[p_start + 3..];
        let Some(tag_end) = rest.find('>') else {
            break;
        };
        let attrs = &rest[..tag_end];
        rest = &rest[tag_end + 1..];
        let Some(close_idx) = rest.find("</p>") else {
            break;
        };
        let inner = &rest[..close_idx];
        rest = &rest[close_idx + 4..];

        let begin_ms = attrs.find("begin=\"").and_then(|i| {
            let sub = &attrs[i + 7..];
            let end = sub.find('"')?;
            parse_ttml_time_ms(&sub[..end])
        });
        let Some(ts_ms) = begin_ms else {
            continue;
        };

        // Extract real word-level <span begin="..." end="...">word</span> timings when present!
        let mut words = Vec::new();
        let mut span_rest = inner;
        while let Some(sp_start) = span_rest.find("<span ") {
            span_rest = &span_rest[sp_start + 6..];
            let Some(sp_end) = span_rest.find('>') else {
                break;
            };
            let sp_attrs = &span_rest[..sp_end];
            span_rest = &span_rest[sp_end + 1..];
            let Some(sp_close) = span_rest.find("</span>") else {
                break;
            };
            let sp_inner = &span_rest[..sp_close];
            span_rest = &span_rest[sp_close + 7..];

            if let Some(wb) = sp_attrs.find("begin=\"").and_then(|i| {
                let sub = &sp_attrs[i + 7..];
                parse_ttml_time_ms(&sub[..sub.find('"')?])
            }) {
                let we = sp_attrs
                    .find("end=\"")
                    .and_then(|i| {
                        let sub = &sp_attrs[i + 5..];
                        parse_ttml_time_ms(&sub[..sub.find('"')?])
                    })
                    .unwrap_or(wb + 350);
                let w_clean = decode_xml_entities(sp_inner)
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                if !w_clean.is_empty() {
                    words.push(WordTiming {
                        start_ms: wb,
                        end_ms: we.max(wb + 80),
                        text: w_clean,
                    });
                }
            }
        }

        // Strip inner XML tags to build clean line text
        let mut clean = String::with_capacity(inner.len());
        let mut in_tag = false;
        for ch in inner.chars() {
            match ch {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => clean.push(ch),
                _ => {}
            }
        }
        let text = decode_xml_entities(&clean)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !text.is_empty() {
            lines.push(SyncedLyricLine {
                timestamp_ms: ts_ms,
                text,
                words,
                is_synced: true,
            });
        }
    }
    lines.sort_by_key(|l| l.timestamp_ms);
    lines
}

/// Verifies a parsed synced lyric list fits the playing audio's real duration (rejects wrong-speed cuts!).
fn lines_fit_duration(lines: &[SyncedLyricLine], duration_secs: u64) -> bool {
    if lines.is_empty() {
        return false;
    }
    if duration_secs < 20 {
        return true;
    }
    let last_sec = lines.last().map(|l| l.timestamp_ms as f64 / 1000.0).unwrap_or(0.0);
    // Reject lyrics that overshoot the song by >12s OR end suspiciously early (<42% of song length)
    last_sec <= duration_secs as f64 + 12.0 && last_sec >= (duration_secs as f64 * 0.42).min(45.0)
}

/// Queries Better Lyrics (`api.betterlyrics.org` / `lyrics-api.boidu.dev`).
/// Skips tempo-variant tracks (`Slowed`/`Sped Up`/`Nightcore`) so unscaled 1.0x lyrics NEVER
/// hijack slowed/sped-up songs!
pub async fn fetch_better_lyrics(
    track_name: &str,
    artist_name: &str,
    album_name: &str,
    duration_secs: u64,
    api_key: Option<&str>,
) -> Option<Vec<SyncedLyricLine>> {
    // CRITICAL: Never serve unscaled 1.0x Better Lyrics for Slowed / Sped Up / Nightcore tracks!
    if is_tempo_variant(track_name) {
        return None;
    }
    let (artist, title) = split_artist_title(track_name, artist_name);
    if title.is_empty() || artist.is_empty() {
        return None;
    }
    let client = http_client_builder()
        .user_agent("Lumify/1.3.0 (https://github.com/KawaiiErdem/Lumify)")
        .timeout(std::time::Duration::from_secs(4))
        .build()
        .ok()?;

    let dur_str = duration_secs.to_string();
    for base in [
        "https://api.betterlyrics.org/getLyrics",
        "https://lyrics-api.boidu.dev/getLyrics",
    ] {
        let mut params = vec![("s", title.as_str()), ("a", artist.as_str())];
        if duration_secs > 10 {
            params.push(("d", dur_str.as_str()));
        }
        if !album_name.is_empty()
            && album_name != "YouTube Music"
            && album_name != "SoundCloud"
            && album_name != "Spotify"
        {
            params.push(("al", album_name));
        }
        let Ok(url) = reqwest::Url::parse_with_params(base, &params) else {
            continue;
        };
        let mut req = client.get(url);
        if let Some(key) = api_key.map(str::trim).filter(|k| !k.is_empty()) {
            req = req.header("X-API-Key", key);
        }
        let Ok(resp) = req.send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(val) = resp.json::<serde_json::Value>().await else {
            continue;
        };
        if let Some(ttml) = val.get("ttml").and_then(|v| v.as_str()) {
            let parsed = parse_ttml(ttml);
            if lines_fit_duration(&parsed, duration_secs) {
                return Some(parsed);
            }
        }
        if let Some(lrc) = val
            .get("lrc")
            .or_else(|| val.get("syncedLyrics"))
            .and_then(|v| v.as_str())
        {
            let parsed = parse_lrc(lrc);
            if lines_fit_duration(&parsed, duration_secs) {
                return Some(parsed);
            }
        }
    }
    None
}

/// Free NetEase Cloud Music (`music.163.com`) synced LRC fallback with strict duration check.
pub async fn fetch_netease_lyrics(
    track_name: &str,
    artist_name: &str,
    duration_secs: u64,
) -> Option<Vec<SyncedLyricLine>> {
    if is_tempo_variant(track_name) {
        return None;
    }
    let (artist, title) = split_artist_title(track_name, artist_name);
    if title.is_empty() {
        return None;
    }
    let q = if artist.is_empty() {
        title.clone()
    } else {
        format!("{artist} {title}")
    };
    let client = http_client_builder()
        .user_agent("Mozilla/5.0")
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .ok()?;
    let search_url = reqwest::Url::parse_with_params(
        "https://music.163.com/api/search/get/web",
        &[("s", q.as_str()), ("type", "1"), ("limit", "5")],
    )
    .ok()?;
    let resp = client
        .get(search_url)
        .header("Referer", "https://music.163.com/")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val: serde_json::Value = resp.json().await.ok()?;
    let songs = val.pointer("/result/songs")?.as_array()?;

    // Pick the first song whose duration is within ±6s of the playing track
    let mut best_id: Option<u64> = None;
    for song in songs {
        let Some(sid) = song.get("id").and_then(|v| v.as_u64()) else {
            continue;
        };
        let dur_s = song.get("duration").and_then(|v| v.as_u64()).unwrap_or(0) / 1000;
        if duration_secs > 15 && dur_s > 15 && dur_s.abs_diff(duration_secs) > 6 {
            continue;
        }
        let s_name = song.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let req_t = norm_tokens(&title);
        let cand_t = norm_tokens(s_name);
        if req_t.is_empty() || cand_t.is_empty() {
            continue;
        }
        let hits = req_t.iter().filter(|w| cand_t.contains(w)).count();
        if (hits as f32 / req_t.len().max(cand_t.len()) as f32) < 0.60 {
            continue;
        }
        best_id = Some(sid);
        break;
    }
    let song_id = best_id?;
    let lrc_url = format!("https://music.163.com/api/song/lyric?id={song_id}&lv=1&tv=-1");
    let lrc_resp = client
        .get(&lrc_url)
        .header("Referer", "https://music.163.com/")
        .send()
        .await
        .ok()?;
    if !lrc_resp.status().is_success() {
        return None;
    }
    let lrc_val: serde_json::Value = lrc_resp.json().await.ok()?;
    let raw_lrc = lrc_val.pointer("/lrc/lyric")?.as_str()?;
    let parsed = parse_lrc(raw_lrc);
    if lines_fit_duration(&parsed, duration_secs) {
        Some(parsed)
    } else {
        None
    }
}

/// Smart multi-tier lyrics fetcher (v2 cache — automatically invalidates stale v1.2.0 caches!):
/// 1. Local disk cache (`cache_dir/lyrics/v2_<hash>.lrc`) — 0ms instant hit, preserves real word timings
/// 2. Better Lyrics (normal-speed tracks only, duration-verified; keyless cache-hit or optional `X-API-Key`)
/// 3. LRCLIB (native Slowed/Sped-Up variant first -> base title fallback with strict sanity checks)
/// 4. NetEase Cloud Music (`music.163.com`, duration-verified within ±6s)
pub async fn fetch_lyrics_smart(
    track_name: &str,
    artist_name: &str,
    album_name: &str,
    duration_secs: u64,
    cache_dir: Option<&std::path::Path>,
    better_lyrics_api_key: Option<&str>,
) -> Result<Vec<SyncedLyricLine>> {
    let cache_key = format!(
        "v2|{}|{}|{}",
        track_name.trim().to_lowercase(),
        artist_name.trim().to_lowercase(),
        duration_secs / 4
    );
    let cache_file =
        cache_dir.map(|dir| dir.join("lyrics").join(format!("v2_{}.lrc", fnv1a_hex(&cache_key))));

    if let Some(path) = &cache_file
        && let Ok(raw) = std::fs::read_to_string(path)
    {
        let parsed = parse_lrc(&raw);
        if !parsed.is_empty() {
            return Ok(parsed);
        }
    }

    let lines = if let Some(bl) =
        fetch_better_lyrics(track_name, artist_name, album_name, duration_secs, better_lyrics_api_key)
            .await
    {
        bl
    } else {
        let lrc = fetch_lrclib(track_name, artist_name, album_name, duration_secs)
            .await
            .unwrap_or_default();
        if !lrc.is_empty() && lrc.iter().any(|l| l.is_synced) {
            lrc
        } else if let Some(ne) = fetch_netease_lyrics(track_name, artist_name, duration_secs).await {
            ne
        } else {
            lrc
        }
    };

    if !lines.is_empty()
        && lines.iter().any(|l| l.is_synced)
        && let Some(path) = &cache_file
    {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, format_lrc(&lines));
    }

    Ok(lines)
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
    let client = http_client_builder()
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

    #[test]
    fn sekaipop_syllables_spans_and_cursor_behave_smoothly() {
        assert_eq!(latin_syllables("sakura"), 3.0);
        assert_eq!(latin_syllables("müziğin"), 3.0);
        assert_eq!(latin_syllables("love"), 1.0);

        let (tokens, spans) = compute_word_spans("You know (yeah) that's right", 10.0, 14.0, 4.2);
        assert_eq!(tokens.len(), 5);
        assert!(tokens[2].is_adlib);
        assert_eq!(spans.len(), 5);
        assert!(spans[0].from_sec >= 10.0);
        assert!(spans[4].to_sec <= 14.0);

        let (from_i, to_i, _p, arch) = hop_state(&spans, spans[1].from_sec + 0.05).unwrap();
        assert_eq!(from_i, 1);
        assert_eq!(to_i, 3); // skips ad-lib token 2!
        assert!(arch >= 0.0 && arch <= 1.0);

        let lines = vec![
            SyncedLyricLine {
                timestamp_ms: 1_000,
                text: "Line one".into(),
                words: Vec::new(),
                is_synced: true,
            },
            SyncedLyricLine {
                timestamp_ms: 4_000,
                text: "Line two".into(),
                words: Vec::new(),
                is_synced: true,
            },
        ];
        assert!((lyrics_cursor(&lines, 2.0, 0.45) - 0.0).abs() < 1e-4);
        let climbing = lyrics_cursor(&lines, 3.80, 0.45);
        assert!(climbing > 0.1 && climbing < 0.95);
        assert!((lyrics_cursor(&lines, 4.1, 0.45) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn intro_wait_holds_cursor_before_first_line_and_ttml_parses() {
        let lines = vec![
            SyncedLyricLine {
                timestamp_ms: 18_600,
                text: "Sometimes I feel like I'm not into money and fame".into(),
                words: Vec::new(),
                is_synced: true,
            },
            SyncedLyricLine {
                timestamp_ms: 23_000,
                text: "Second line".into(),
                words: Vec::new(),
                is_synced: true,
            },
        ];
        // During instrumental intro (0s..18s), cursor MUST stay at -1.0 (waiting, NOT singing line 0!)
        assert!((lyrics_cursor(&lines, 0.5, 0.45) - (-1.0)).abs() < 1e-4);
        assert!((lyrics_cursor(&lines, 15.0, 0.45) - (-1.0)).abs() < 1e-4);
        assert!(active_line_at(&lines, 15_000).is_none());
        // Right before vocal entry (18.4s), cursor glides smoothly from -1.0 -> 0.0
        let approaching = lyrics_cursor(&lines, 18.4, 0.45);
        assert!(approaching > -0.95 && approaching < 0.0);
        // Once vocal starts (18.6s+), line 0 is active
        assert!((lyrics_cursor(&lines, 19.0, 0.45) - 0.0).abs() < 1e-4);

        let ttml = r#"<tt><body><div><p begin="00:18.600" end="00:22.000"><span begin="00:18.600" end="00:19.400">Sometimes</span> <span begin="00:19.500" end="00:20.400">&amp; forever</span></p><p begin="23.5s">Next line</p></div></body></tt>"#;
        let parsed = parse_ttml(ttml);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].timestamp_ms, 18_600);
        assert_eq!(parsed[0].text, "Sometimes & forever");
        assert_eq!(parsed[0].words.len(), 2);
        assert_eq!(parsed[0].words[0].start_ms, 18_600);
        assert_eq!(parsed[0].words[1].start_ms, 19_500);
        assert_eq!(parsed[1].timestamp_ms, 23_500);

        let roundtrip = parse_lrc(&format_lrc(&parsed));
        assert_eq!(roundtrip.len(), 2);
        assert_eq!(roundtrip[0].text, "Sometimes & forever");
        assert_eq!(roundtrip[0].words.len(), 2);

        // Short phrase "I don't know" followed by a 7-second gap MUST finish crisply (<2.3s), not crawl!
        let short_span = sung_span("I don't know", 7.0, 3.2);
        assert!(short_span < 2.3, "short phrase should not stretch across 7s gap: {short_span}");
    }
}
