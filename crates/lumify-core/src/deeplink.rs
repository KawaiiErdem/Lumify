//! Canonical `lumify://` deep-link protocol parser & formatter shared across
//! Linux, Windows, and Android.
//!
//! Supported links:
//! - `lumify://jam/<INVITE_CODE>`
//! - `lumify://blend/<INVITE_CODE>`
//! - `lumify://play?t=<TITLE>&a=<ARTIST>&u=<URI>&pos=<SECS>`
//! - `lumify://auth/callback?...` (or `#...`)
//! - `https://kawaiierdem.github.io/Lumify/open/?...` (web bridge used by Discord Rich Presence buttons)

/// Public HTTPS deep-link bridge hosted on GitHub Pages (required for Discord Rich Presence buttons).
pub const LUMIFY_WEB_BRIDGE_URL: &str = "https://kawaiierdem.github.io/Lumify/open/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LumifyDeepLink {
    Jam(String),
    Blend(String),
    Play {
        title: String,
        artist: String,
        uri: String,
        pos_secs: u64,
    },
    AuthCallback(String),
}

fn pct_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push('+'),
            other => {
                out.push('%');
                out.push_str(&format!("{other:02X}"));
            }
        }
    }
    out
}

fn pct_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3])
                && let Ok(val) = u8::from_str_radix(hex_str, 16)
            {
                out.push(val);
                i += 3;
                continue;
            }
            out.push(bytes[i]);
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_query_map(qs: &str) -> Vec<(String, String)> {
    qs.trim_start_matches('?')
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((k, v)) => (pct_decode(k), pct_decode(v)),
            None => (pct_decode(pair), String::new()),
        })
        .collect()
}

/// Builds a compact `<= 480` char HTTPS URL for the Discord `"Lumify üzerinde oynat"` Rich Presence button!
pub fn build_discord_play_web_url(title: &str, artist: &str, source_uri: &str) -> String {
    let t: String = title.trim().chars().take(64).collect();
    let a: String = artist.trim().chars().take(48).collect();
    let u: String = if source_uri.starts_with("https://") && source_uri.len() <= 96 {
        source_uri.trim().to_string()
    } else {
        String::new()
    };
    if u.is_empty() {
        format!(
            "{LUMIFY_WEB_BRIDGE_URL}?t={}&a={}",
            pct_encode(&t),
            pct_encode(&a)
        )
    } else {
        format!(
            "{LUMIFY_WEB_BRIDGE_URL}?t={}&a={}&u={}",
            pct_encode(&t),
            pct_encode(&a),
            pct_encode(&u)
        )
    }
}

/// Builds a compact `<= 480` char HTTPS URL for the Discord `"Birlikte Dinle"` Rich Presence button!
/// Connects directly into the host's live Jam room if `jam_code` is active, otherwise opens the exact song & timestamp.
pub fn build_discord_listen_along_web_url(
    jam_code: Option<&str>,
    title: &str,
    artist: &str,
    source_uri: &str,
    pos_ms: u64,
) -> String {
    let t: String = title.trim().chars().take(48).collect();
    let a: String = artist.trim().chars().take(36).collect();
    if let Some(code) = jam_code.and_then(normalize_invite_code) {
        return format!(
            "{LUMIFY_WEB_BRIDGE_URL}?jam={}&t={}&a={}",
            pct_encode(&code),
            pct_encode(&t),
            pct_encode(&a)
        );
    }
    let pos_secs = pos_ms / 1000;
    let base = build_discord_play_web_url(&t, &a, source_uri);
    format!("{base}&pos={pos_secs}")
}

/// Validates and normalizes an invite code (`6..=12` uppercase ASCII letters or digits).
pub fn normalize_invite_code(raw: &str) -> Option<String> {
    let clean: String = raw
        .trim()
        .trim_matches('/')
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        .collect();
    if (6..=12).contains(&clean.len()) {
        Some(clean)
    } else {
        None
    }
}

/// Formats a clickable `lumify://jam/<CODE>` share link.
pub fn format_jam_link(code: &str) -> String {
    let norm = normalize_invite_code(code).unwrap_or_else(|| code.trim().to_uppercase());
    format!("lumify://jam/{norm}")
}

/// Formats a clickable `lumify://blend/<CODE>` share link.
pub fn format_blend_link(code: &str) -> String {
    let norm = normalize_invite_code(code).unwrap_or_else(|| code.trim().to_uppercase());
    format!("lumify://blend/{norm}")
}

/// Parses a `lumify://` deep link (or a `https://kawaiierdem.github.io/Lumify/open/?...` web bridge link).
pub fn parse_lumify_link(raw: &str) -> Option<LumifyDeepLink> {
    let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
    let lower = trimmed.to_ascii_lowercase();

    // Also support web bridge URLs directly (e.g. pasted into Jam/Blend input or opened from browser)
    if lower.starts_with("https://kawaiierdem.github.io/lumify/")
        && let Some((_, qs)) = trimmed.split_once('?')
    {
        let pairs = parse_query_map(qs);
        let get = |key: &str| {
            pairs
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        if let Some(j) = get("jam").and_then(|c| normalize_invite_code(&c)) {
            return Some(LumifyDeepLink::Jam(j));
        }
        if let Some(b) = get("blend").and_then(|c| normalize_invite_code(&c)) {
            return Some(LumifyDeepLink::Blend(b));
        }
        let title = get("t").unwrap_or_default();
        let artist = get("a").unwrap_or_default();
        let uri = get("u").unwrap_or_default();
        let pos_secs = get("pos").and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
        if !title.is_empty() || !uri.is_empty() {
            return Some(LumifyDeepLink::Play {
                title,
                artist,
                uri,
                pos_secs,
            });
        }
        return None;
    }

    let rest = if lower.starts_with("lumify://") {
        &trimmed[9..]
    } else {
        return None;
    };

    let rest_lower = rest.to_ascii_lowercase();
    if rest_lower.starts_with("jam/") {
        let code_part = rest[4..].split(['?', '#', '/']).next()?;
        let code = normalize_invite_code(code_part)?;
        Some(LumifyDeepLink::Jam(code))
    } else if rest_lower.starts_with("blend/") {
        let code_part = rest[6..].split(['?', '#', '/']).next()?;
        let code = normalize_invite_code(code_part)?;
        Some(LumifyDeepLink::Blend(code))
    } else if rest_lower.starts_with("play") {
        let qs = rest.split_once('?').map(|(_, q)| q).unwrap_or("");
        let pairs = parse_query_map(qs);
        let get = |key: &str| {
            pairs
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let title = get("t").unwrap_or_default();
        let artist = get("a").unwrap_or_default();
        let uri = get("u").unwrap_or_default();
        let pos_secs = get("pos").and_then(|p| p.parse::<u64>().ok()).unwrap_or(0);
        if !title.is_empty() || !uri.is_empty() {
            Some(LumifyDeepLink::Play {
                title,
                artist,
                uri,
                pos_secs,
            })
        } else {
            None
        }
    } else if rest_lower.starts_with("auth/callback") {
        Some(LumifyDeepLink::AuthCallback(trimmed.to_string()))
    } else {
        None
    }
}

/// Parses EITHER a full `lumify://jam/CODE` link OR a raw `CODE` for Jam join inputs.
pub fn parse_jam_input(raw: &str) -> Option<String> {
    match parse_lumify_link(raw) {
        Some(LumifyDeepLink::Jam(code)) => Some(code),
        Some(_) => None,
        None => normalize_invite_code(raw),
    }
}

/// Parses EITHER a full `lumify://blend/CODE` link OR a raw `CODE` for Blend join inputs.
pub fn parse_blend_input(raw: &str) -> Option<String> {
    match parse_lumify_link(raw) {
        Some(LumifyDeepLink::Blend(code)) => Some(code),
        Some(_) => None,
        None => normalize_invite_code(raw),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_jam_blend_and_auth_deep_links() {
        assert_eq!(
            parse_lumify_link("lumify://jam/ab12cd34"),
            Some(LumifyDeepLink::Jam("AB12CD34".into()))
        );
        assert_eq!(
            parse_lumify_link("LUMIFY://BLEND/sakura99?ref=dc"),
            Some(LumifyDeepLink::Blend("SAKURA99".into()))
        );
        assert_eq!(
            parse_lumify_link("lumify://auth/callback?code=xyz123"),
            Some(LumifyDeepLink::AuthCallback(
                "lumify://auth/callback?code=xyz123".into()
            ))
        );
        assert_eq!(parse_lumify_link("lumify://jam/short"), None);
        assert_eq!(parse_lumify_link("https://example.com"), None);
    }

    #[test]
    fn formats_and_roundtrips_share_links() {
        let j = format_jam_link("lumi2027");
        assert_eq!(j, "lumify://jam/LUMI2027");
        assert_eq!(parse_jam_input(&j), Some("LUMI2027".into()));
        assert_eq!(parse_jam_input("lumi2027"), Some("LUMI2027".into()));

        let b = format_blend_link("mix88990");
        assert_eq!(b, "lumify://blend/MIX88990");
        assert_eq!(parse_blend_input(&b), Some("MIX88990".into()));

        let play_web = build_discord_play_web_url("Doldum", "Adamlar", "https://www.youtube.com/watch?v=abc123");
        assert!(play_web.starts_with("https://kawaiierdem.github.io/Lumify/open/?"));
        assert!(play_web.len() <= 512);
        assert_eq!(
            parse_lumify_link(&play_web),
            Some(LumifyDeepLink::Play {
                title: "Doldum".into(),
                artist: "Adamlar".into(),
                uri: "https://www.youtube.com/watch?v=abc123".into(),
                pos_secs: 0,
            })
        );
        assert_eq!(
            parse_lumify_link("lumify://play?t=The+Less+I+Know+The+Better&a=Tame+Impala&pos=42"),
            Some(LumifyDeepLink::Play {
                title: "The Less I Know The Better".into(),
                artist: "Tame Impala".into(),
                uri: String::new(),
                pos_secs: 42,
            })
        );
        let jam_web = build_discord_listen_along_web_url(Some("Z3NU9KUK"), "Doldum", "Adamlar", "", 95_000);
        assert_eq!(parse_lumify_link(&jam_web), Some(LumifyDeepLink::Jam("Z3NU9KUK".into())));
    }
}
