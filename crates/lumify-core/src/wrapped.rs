//! Yearly listening telemetry & November Lumify Wrapped engine (Jan–Nov window).
//!
//! Silently collects actual listening duration (`>= 10s`), artists, tracks,
//! peak hours, and detected track/lyric languages from January through November
//! so users get a rich Spotify-style Wrapped surprise every November!

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

/// Minimum real listening time (10 seconds) required before counting a play in Wrapped stats.
pub const MIN_WRAPPED_LISTEN_MS: u64 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListeningEvent {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub cover_url: Option<String>,
    /// ISO-ish language tag: `"tr"`, `"en"`, `"ja"`, `"ko"`, `"ru"`, `"es"`, `"fr"`, `"de"`, `"ar"`, `"zh"`, `"instrumental"`
    pub language: String,
    pub listened_ms: u64,
    pub year: i32,
    /// Calendar month `1..=12` (January = 1, November = 11)
    pub month: u8,
    /// Hour of day `0..=23` (UTC)
    pub hour_of_day: u8,
    pub completed: bool,
    pub recorded_at: i64,
}

/// Compact per-month rollup synced across PC & Android inside `CloudSyncPayload`
/// so Wrapped combines listening time from ALL of the user's devices.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrappedMonthRollup {
    pub year: i32,
    pub month: u8,
    pub total_ms: u64,
    #[serde(default)]
    pub top_artists: Vec<(String, u64)>,
    #[serde(default)]
    pub top_tracks: Vec<(String, String, String, u64)>, // (track_id, title, artist, ms)
    #[serde(default)]
    pub language_ms: Vec<(String, u64)>,
    #[serde(default)]
    pub hour_buckets: [u32; 4], // [Night 0-5, Morning 6-11, Afternoon 12-17, Evening 18-23]
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ArtistWrapStat {
    pub artist: String,
    pub total_ms: u64,
    pub plays: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrackWrapStat {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub cover_url: Option<String>,
    pub total_ms: u64,
    pub plays: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LanguageWrapStat {
    pub code: String,
    pub label_tr: String,
    pub label_en: String,
    pub total_ms: u64,
    pub percent: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct YearlyWrappedStats {
    pub year: i32,
    /// True from November 1st through December 31st (the November surprise unlock window!).
    pub is_november_unlocked: bool,
    pub total_ms: u64,
    pub total_plays: u32,
    pub unique_tracks: usize,
    pub unique_artists: usize,
    /// Monthly listening minutes for Jan (index 0) through Nov (index 10) + Dec (index 11).
    pub monthly_minutes: [u32; 12],
    /// Peak month `1..=11` within the Jan–Nov surprise window.
    pub peak_month: u8,
    pub top_artists: Vec<ArtistWrapStat>,
    pub top_tracks: Vec<TrackWrapStat>,
    pub languages: Vec<LanguageWrapStat>,
    pub persona_tr: String,
    pub persona_en: String,
    pub persona_desc_tr: String,
    pub persona_desc_en: String,
}

impl YearlyWrappedStats {
    pub fn total_minutes(&self) -> u64 {
        self.total_ms / 60_000
    }
}

/// Converts a Unix timestamp (seconds since 1970-01-01 UTC) to `(year, month 1..=12, day 1..=31, hour 0..=23)`.
/// Uses Howard Hinnant's branchless Gregorian calendar algorithm (zero external crate deps).
pub fn utc_ymdh_from_epoch(secs: i64) -> (i32, u8, u8, u8) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = (rem / 3_600) as u8;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + i64::from(m <= 2)) as i32;
    (year, m as u8, d as u8, hour)
}

/// Current UTC `(year, month 1..=12, day 1..=31, hour 0..=23)`.
pub fn current_utc_ymdh() -> (i32, u8, u8, u8) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    utc_ymdh_from_epoch(secs)
}

/// Returns `true` when the November surprise reveal window is active (November–December).
pub fn is_november_wrapped_window(month: u8) -> bool {
    month >= 11
}

/// Turkish & English month names (`month` in `1..=12`).
pub fn month_name(month: u8, is_tr: bool) -> &'static str {
    match (month, is_tr) {
        (1, true) => "Ocak",
        (2, true) => "Şubat",
        (3, true) => "Mart",
        (4, true) => "Nisan",
        (5, true) => "Mayıs",
        (6, true) => "Haziran",
        (7, true) => "Temmuz",
        (8, true) => "Ağustos",
        (9, true) => "Eylül",
        (10, true) => "Ekim",
        (11, true) => "Kasım",
        (12, true) => "Aralık",
        (1, false) => "Jan",
        (2, false) => "Feb",
        (3, false) => "Mar",
        (4, false) => "Apr",
        (5, false) => "May",
        (6, false) => "Jun",
        (7, false) => "Jul",
        (8, false) => "Aug",
        (9, false) => "Sep",
        (10, false) => "Oct",
        (11, false) => "Nov",
        _ => "Dec",
    }
}

pub fn language_labels(code: &str) -> (&'static str, &'static str) {
    match code {
        "tr" => ("Türkçe", "Turkish"),
        "en" => ("İngilizce", "English"),
        "ja" => ("Japonca", "Japanese"),
        "ko" => ("Korece", "Korean"),
        "ru" => ("Rusça", "Russian"),
        "es" => ("İspanyolca", "Spanish"),
        "fr" => ("Fransızca", "French"),
        "de" => ("Almanca", "German"),
        "ar" => ("Arapça", "Arabic"),
        "zh" => ("Çince", "Chinese"),
        "instrumental" => ("Enstrümantal", "Instrumental"),
        _ => ("Diğer", "Other"),
    }
}

/// Pure-Rust zero-dependency language detector using Unicode scripts + distinctive diacritics
/// + high-frequency lyric stopwords. Uses synced lyrics when available, falling back to title+artist.
pub fn detect_track_language(title: &str, artist: &str, lyrics_sample: Option<&str>) -> String {
    let combined = match lyrics_sample.filter(|s| s.trim().len() >= 16) {
        Some(lyr) => format!("{title} {artist} {lyr}"),
        None => format!("{title} {artist}"),
    };

    let lower_title = title.to_lowercase();
    if lyrics_sample.map(|s| s.trim().is_empty()).unwrap_or(true)
        && (lower_title.contains("instrumental")
            || lower_title.contains("no vocals")
            || lower_title.contains("lofi beat")
            || lower_title.contains("piano ver"))
    {
        return "instrumental".to_string();
    }

    let mut jp_kana = 0usize;
    let mut ko_hangul = 0usize;
    let mut cjk_han = 0usize;
    let mut cyrillic = 0usize;
    let mut arabic = 0usize;
    let mut tr_chars = 0usize;
    let mut es_chars = 0usize;
    let mut fr_chars = 0usize;
    let mut de_chars = 0usize;

    for ch in combined.chars() {
        let u = ch as u32;
        if (0x3040..=0x30FF).contains(&u) {
            jp_kana += 1;
        } else if (0xAC00..=0xD7AF).contains(&u) || (0x1100..=0x11FF).contains(&u) {
            ko_hangul += 1;
        } else if (0x4E00..=0x9FFF).contains(&u) {
            cjk_han += 1;
        } else if (0x0400..=0x04FF).contains(&u) {
            cyrillic += 1;
        } else if (0x0600..=0x06FF).contains(&u) {
            arabic += 1;
        } else {
            match ch {
                'ğ' | 'Ğ' | 'ş' | 'Ş' | 'ı' | 'İ' => tr_chars += 2,
                'ç' | 'Ç' | 'ö' | 'Ö' | 'ü' | 'Ü' => tr_chars += 1,
                'ñ' | 'Ñ' | '¡' | '¿' | 'á' | 'í' | 'ó' | 'ú' => es_chars += 1,
                'é' | 'è' | 'ê' | 'à' | 'ù' | 'ô' | 'î' | 'œ' => fr_chars += 1,
                'ß' | 'ä' | 'Ä' => de_chars += 2,
                _ => {}
            }
        }
    }

    if jp_kana >= 2 {
        return "ja".to_string();
    }
    if ko_hangul >= 2 {
        return "ko".to_string();
    }
    if cjk_han >= 3 {
        return "zh".to_string();
    }
    if cyrillic >= 3 {
        return "ru".to_string();
    }
    if arabic >= 3 {
        return "ar".to_string();
    }

    let lower = combined.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphabetic() && c != '\'')
        .filter(|w| w.len() >= 2)
        .collect();

    const TR_STOP: &[&str] = &[
        "bir", "ve", "ben", "sen", "beni", "seni", "bana", "sana", "aşk", "ask", "gece", "kalp",
        "kalbim", "değil", "degil", "gibi", "için", "icin", "yok", "var", "ama", "neden", "artık",
        "artik", "şimdi", "simdi", "böyle", "boyle", "olur", "gitme", "sensiz", "sevdim", "hayat",
        "yanımda", "dünya",
    ];
    const ES_STOP: &[&str] = &[
        "que", "por", "para", "con", "una", "pero", "como", "todo", "corazón", "amor", "noche",
        "quiero", "eres", "tengo", "siempre", "contigo",
    ];
    const FR_STOP: &[&str] = &[
        "je", "tu", "nous", "vous", "dans", "pour", "avec", "tout", "mais", "comme", "mon", "ton",
        "c'est", "suis", "toujours", "jamais", "coeur", "nuit",
    ];
    const DE_STOP: &[&str] = &[
        "ich", "und", "nicht", "dich", "mich", "mein", "dein", "wir", "ihr", "immer", "nacht",
        "herz", "liebe", "aber", "wenn",
    ];

    let mut tr_score = tr_chars;
    let mut es_score = es_chars;
    let mut fr_score = fr_chars;
    let mut de_score = de_chars;

    for w in &words {
        if TR_STOP.contains(w) {
            tr_score += 2;
        }
        if ES_STOP.contains(w) {
            es_score += 2;
        }
        if FR_STOP.contains(w) {
            fr_score += 2;
        }
        if DE_STOP.contains(w) {
            de_score += 2;
        }
    }

    let best = [
        ("tr", tr_score),
        ("es", es_score),
        ("fr", fr_score),
        ("de", de_score),
    ]
    .into_iter()
    .max_by_key(|(_, s)| *s);

    if let Some((code, score)) = best
        && score >= 3
    {
        return code.to_string();
    }

    "en".to_string()
}

/// Computes the complete `YearlyWrappedStats` for `year` (focusing on `1..=max_month`,
/// normally `11` for the Jan–Nov Wrapped collection window!).
pub fn compute_wrapped_stats(
    year: i32,
    events: &[ListeningEvent],
    remote_rollups: &[WrappedMonthRollup],
    current_month: u8,
) -> YearlyWrappedStats {
    let mut total_ms: u64 = 0;
    let mut total_plays: u32 = 0;
    let mut monthly_ms = [0u64; 12];
    let mut artist_map: HashMap<String, (u64, u32)> = HashMap::new();
    let mut track_map: HashMap<String, TrackWrapStat> = HashMap::new();
    let mut lang_map: HashMap<String, u64> = HashMap::new();
    let mut hour_buckets = [0u64; 4]; // [Night, Morning, Afternoon, Evening]
    let mut seen_artists: HashSet<String> = HashSet::new();

    for ev in events {
        if ev.year != year || ev.listened_ms < MIN_WRAPPED_LISTEN_MS {
            continue;
        }
        if ev.artist == "Lumify Acoustic Lab" {
            continue;
        }
        total_ms = total_ms.saturating_add(ev.listened_ms);
        total_plays = total_plays.saturating_add(1);
        let m_idx = (ev.month.clamp(1, 12) - 1) as usize;
        monthly_ms[m_idx] = monthly_ms[m_idx].saturating_add(ev.listened_ms);

        let art_clean = if ev.artist.trim().is_empty() {
            "Bilinmeyen Sanatçı".to_string()
        } else {
            ev.artist.trim().to_string()
        };
        seen_artists.insert(art_clean.to_lowercase());
        let a_entry = artist_map.entry(art_clean.clone()).or_insert((0, 0));
        a_entry.0 = a_entry.0.saturating_add(ev.listened_ms);
        a_entry.1 = a_entry.1.saturating_add(1);

        let t_entry = track_map
            .entry(ev.track_id.clone())
            .or_insert_with(|| TrackWrapStat {
                track_id: ev.track_id.clone(),
                title: ev.title.clone(),
                artist: art_clean.clone(),
                cover_url: ev.cover_url.clone(),
                total_ms: 0,
                plays: 0,
            });
        t_entry.total_ms = t_entry.total_ms.saturating_add(ev.listened_ms);
        t_entry.plays = t_entry.plays.saturating_add(1);
        if t_entry.cover_url.is_none() && ev.cover_url.is_some() {
            t_entry.cover_url = ev.cover_url.clone();
        }

        let lang_code = if ev.language.is_empty() {
            "en".to_string()
        } else {
            ev.language.clone()
        };
        *lang_map.entry(lang_code).or_insert(0) += ev.listened_ms;

        let bucket = match ev.hour_of_day {
            0..=5 => 0,
            6..=11 => 1,
            12..=17 => 2,
            _ => 3,
        };
        hour_buckets[bucket] = hour_buckets[bucket].saturating_add(ev.listened_ms);
    }

    // Merge remote cross-device rollups (e.g. Android minutes added into PC Wrapped without double-counting
    // months where local already has higher total, taking the max per-month contribution cleanly).
    for r in remote_rollups {
        if r.year != year || r.month == 0 || r.month > 12 {
            continue;
        }
        let m_idx = (r.month - 1) as usize;
        if r.total_ms > monthly_ms[m_idx] {
            let delta = r.total_ms - monthly_ms[m_idx];
            monthly_ms[m_idx] = r.total_ms;
            total_ms = total_ms.saturating_add(delta);
            for (art, ms) in &r.top_artists {
                seen_artists.insert(art.to_lowercase());
                let entry = artist_map.entry(art.clone()).or_insert((0, 0));
                if *ms > entry.0 {
                    entry.0 = *ms;
                }
            }
            for (tid, title, art, ms) in &r.top_tracks {
                let entry = track_map
                    .entry(tid.clone())
                    .or_insert_with(|| TrackWrapStat {
                        track_id: tid.clone(),
                        title: title.clone(),
                        artist: art.clone(),
                        cover_url: None,
                        total_ms: 0,
                        plays: 1,
                    });
                if *ms > entry.total_ms {
                    entry.total_ms = *ms;
                }
            }
            for (lc, ms) in &r.language_ms {
                let entry = lang_map.entry(lc.clone()).or_insert(0);
                if *ms > *entry {
                    *entry = *ms;
                }
            }
            for i in 0..4 {
                hour_buckets[i] = hour_buckets[i].saturating_add(u64::from(r.hour_buckets[i]) * 60_000);
            }
        }
    }

    let mut monthly_minutes = [0u32; 12];
    let mut peak_month: u8 = 1;
    let mut peak_ms: u64 = 0;
    for i in 0..12 {
        monthly_minutes[i] = (monthly_ms[i] / 60_000) as u32;
        if i < 11 && monthly_ms[i] > peak_ms {
            peak_ms = monthly_ms[i];
            peak_month = (i + 1) as u8;
        }
    }

    let mut top_artists: Vec<ArtistWrapStat> = artist_map
        .into_iter()
        .map(|(artist, (total_ms, plays))| ArtistWrapStat {
            artist,
            total_ms,
            plays,
        })
        .collect();
    top_artists.sort_by(|a, b| b.total_ms.cmp(&a.total_ms));
    top_artists.truncate(10);

    let mut top_tracks: Vec<TrackWrapStat> = track_map.into_values().collect();
    let unique_tracks = top_tracks.len();
    top_tracks.sort_by(|a, b| b.total_ms.cmp(&a.total_ms));
    top_tracks.truncate(10);

    let lang_total: u64 = lang_map.values().sum::<u64>().max(1);
    let mut languages: Vec<LanguageWrapStat> = lang_map
        .into_iter()
        .map(|(code, ms)| {
            let (ltr, len) = language_labels(&code);
            LanguageWrapStat {
                code,
                label_tr: ltr.to_string(),
                label_en: len.to_string(),
                total_ms: ms,
                percent: (ms as f32 / lang_total as f32) * 100.0,
            }
        })
        .collect();
    languages.sort_by(|a, b| b.total_ms.cmp(&a.total_ms));
    languages.truncate(6);

    let peak_bucket = hour_buckets
        .iter()
        .enumerate()
        .max_by_key(|(_, v)| *v)
        .map(|(i, _)| i)
        .unwrap_or(3);
    let (persona_tr, persona_en, persona_desc_tr, persona_desc_en) = match peak_bucket {
        0 => (
            "Gece Yarısı Hayalperesti",
            "Midnight Dreamer",
            "En derin melodilerini herkes uyurken, gece yarısından sonra keşfettin.",
            "You discovered your deepest melodies after midnight while the world slept.",
        ),
        1 => (
            "Sabah Işığı",
            "Morning Light",
            "Güne her zaman sevdiğin ritimlerle ve temiz bir enerjiyle başladın.",
            "You greeted every sunrise with your favorite rhythms and crisp energy.",
        ),
        2 => (
            "Gün Ortası Kaşifi",
            "Midday Explorer",
            "Gün içindeki her ana kendi film müziğini ekledin.",
            "You turned every daytime moment into your own personal soundtrack.",
        ),
        _ => (
            "Gün Batımı Gezgini",
            "Twilight Wanderer",
            "Akşam ışıklarıyla birlikte müziğin atmosferine en çok sen kapıldın.",
            "As dusk settled in, you lived most vividly inside your evening playlists.",
        ),
    };

    YearlyWrappedStats {
        year,
        is_november_unlocked: is_november_wrapped_window(current_month),
        total_ms,
        total_plays,
        unique_tracks,
        unique_artists: seen_artists.len(),
        monthly_minutes,
        peak_month,
        top_artists,
        top_tracks,
        languages,
        persona_tr: persona_tr.to_string(),
        persona_en: persona_en.to_string(),
        persona_desc_tr: persona_desc_tr.to_string(),
        persona_desc_en: persona_desc_en.to_string(),
    }
}

/// Builds compact per-month rollups from local events for lightweight cross-device Supabase sync.
pub fn build_month_rollups(year: i32, events: &[ListeningEvent]) -> Vec<WrappedMonthRollup> {
    let mut by_month: HashMap<u8, Vec<&ListeningEvent>> = HashMap::new();
    for ev in events {
        if ev.year == year && ev.listened_ms >= MIN_WRAPPED_LISTEN_MS {
            by_month.entry(ev.month.clamp(1, 12)).or_default().push(ev);
        }
    }
    let mut out = Vec::new();
    for (month, list) in by_month {
        let mut total_ms = 0u64;
        let mut artists: HashMap<String, u64> = HashMap::new();
        let mut tracks: HashMap<String, (String, String, u64)> = HashMap::new();
        let mut langs: HashMap<String, u64> = HashMap::new();
        let mut hours = [0u32; 4];
        for ev in list {
            total_ms = total_ms.saturating_add(ev.listened_ms);
            *artists.entry(ev.artist.clone()).or_insert(0) += ev.listened_ms;
            let tr = tracks
                .entry(ev.track_id.clone())
                .or_insert_with(|| (ev.title.clone(), ev.artist.clone(), 0));
            tr.2 = tr.2.saturating_add(ev.listened_ms);
            *langs.entry(ev.language.clone()).or_insert(0) += ev.listened_ms;
            let b = match ev.hour_of_day {
                0..=5 => 0,
                6..=11 => 1,
                12..=17 => 2,
                _ => 3,
            };
            hours[b] = hours[b].saturating_add((ev.listened_ms / 60_000).max(1) as u32);
        }
        let mut top_artists: Vec<(String, u64)> = artists.into_iter().collect();
        top_artists.sort_by(|a, b| b.1.cmp(&a.1));
        top_artists.truncate(6);

        let mut top_tracks: Vec<(String, String, String, u64)> = tracks
            .into_iter()
            .map(|(id, (t, a, ms))| (id, t, a, ms))
            .collect();
        top_tracks.sort_by(|a, b| b.3.cmp(&a.3));
        top_tracks.truncate(6);

        let mut language_ms: Vec<(String, u64)> = langs.into_iter().collect();
        language_ms.sort_by(|a, b| b.1.cmp(&a.1));

        out.push(WrappedMonthRollup {
            year,
            month,
            total_ms,
            top_artists,
            top_tracks,
            language_ms,
            hour_buckets: hours,
        });
    }
    out.sort_by_key(|r| r.month);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_languages_accurately() {
        assert_eq!(
            detect_track_language("アイドル", "YOASOBI", Some("無敵の笑顔で荒らすメディア")),
            "ja"
        );
        assert_eq!(
            detect_track_language("Super Shy", "NewJeans", Some("너에게 달려가는 지금")),
            "ko"
        );
        assert_eq!(
            detect_track_language("Seni Dert Etmeler", "Madrigal", Some("Bu gece yine kalbim sensiz")),
            "tr"
        );
        assert_eq!(
            detect_track_language("Судно", "Molchat Doma", None),
            "ru"
        );
        assert_eq!(
            detect_track_language("Sweater Weather", "The Neighbourhood", Some("All I am is a man")),
            "en"
        );
    }

    #[test]
    fn utc_date_conversion_matches_known_dates() {
        // 2027-01-02 03:00:00 UTC = 1798858800
        assert_eq!(utc_ymdh_from_epoch(1_798_858_800), (2027, 1, 2, 3));
        // 2027-11-01 00:00:00 UTC = 1825027200
        let (y, m, d, h) = utc_ymdh_from_epoch(1_825_027_200);
        assert_eq!((y, m, d, h), (2027, 11, 1, 0));
        assert!(is_november_wrapped_window(m));
    }

    #[test]
    fn aggregates_jan_to_nov_wrapped_stats() {
        let events = vec![
            ListeningEvent {
                track_id: "t1".into(),
                title: "Idol".into(),
                artist: "YOASOBI".into(),
                album: "The Book".into(),
                cover_url: None,
                language: "ja".into(),
                listened_ms: 210_000,
                year: 2027,
                month: 1,
                hour_of_day: 2,
                completed: true,
                recorded_at: 100,
            },
            ListeningEvent {
                track_id: "t2".into(),
                title: "Kufi".into(),
                artist: "Duman".into(),
                album: "Kufi".into(),
                cover_url: None,
                language: "tr".into(),
                listened_ms: 600_000,
                year: 2027,
                month: 3,
                hour_of_day: 1,
                completed: true,
                recorded_at: 200,
            },
        ];
        let stats = compute_wrapped_stats(2027, &events, &[], 11);
        assert!(stats.is_november_unlocked);
        assert_eq!(stats.total_minutes(), 13);
        assert_eq!(stats.peak_month, 3);
        assert_eq!(stats.top_artists[0].artist, "Duman");
        assert_eq!(stats.languages[0].code, "tr");
        assert_eq!(stats.persona_en, "Midnight Dreamer");
    }
}
