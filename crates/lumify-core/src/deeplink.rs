//! Canonical `lumify://` deep-link protocol parser & formatter shared across
//! Linux, Windows, and Android.
//!
//! Supported links:
//! - `lumify://jam/<INVITE_CODE>`
//! - `lumify://blend/<INVITE_CODE>`
//! - `lumify://auth/callback?...` (or `#...`)

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LumifyDeepLink {
    Jam(String),
    Blend(String),
    AuthCallback(String),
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

/// Parses a `lumify://` deep link (or extracts one from CLI args / clipboard text).
pub fn parse_lumify_link(raw: &str) -> Option<LumifyDeepLink> {
    let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
    let lower = trimmed.to_ascii_lowercase();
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
    }
}
