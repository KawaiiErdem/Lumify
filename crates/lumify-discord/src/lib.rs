use std::time::{Duration, Instant};

use discord_rich_presence::{DiscordIpc, DiscordIpcClient, activity};
use lumify_core::{DiscordConfig, Track};
use tracing::{debug, info};

/// Minimum spacing between Discord IPC presence writes to avoid rate-limit drops.
const MIN_IPC_UPDATE_INTERVAL: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenceSnapshot {
    pub details: String,
    pub state: String,
}

pub fn format_presence_payload(
    track: &Track,
    active_lyric: Option<&str>,
    show_live_lyrics: bool,
) -> PresenceSnapshot {
    let details = truncate_discord(&format!("{} - {}", track.title, track.artist), 120);
    let state = if show_live_lyrics {
        if let Some(line) = active_lyric.map(str::trim).filter(|s| !s.is_empty()) {
            truncate_discord(&format!("\"{line}\""), 120)
        } else {
            truncate_discord(&format!("{} | Lumify", track.album), 120)
        }
    } else {
        truncate_discord(&format!("{} | Lumify", track.album), 120)
    };
    PresenceSnapshot { details, state }
}

fn truncate_discord(s: &str, max_chars: usize) -> String {
    let mut out: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars && max_chars > 3 {
        out.truncate(out.len().saturating_sub(3));
        out.push_str("...");
    }
    out
}

pub struct DiscordPresenceManager {
    client: Option<DiscordIpcClient>,
    connected: bool,
    last_sent: Option<Instant>,
    last_payload: Option<PresenceSnapshot>,
    config: DiscordConfig,
}

impl DiscordPresenceManager {
    pub fn new(config: DiscordConfig) -> Self {
        Self {
            client: None,
            connected: false,
            last_sent: None,
            last_payload: None,
            config,
        }
    }

    pub fn update_config(&mut self, config: DiscordConfig) {
        let disabled = !config.enabled;
        let client_changed = config.client_id != self.config.client_id;
        self.config = config;
        if disabled || client_changed {
            self.disconnect();
        }
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    pub fn disconnect(&mut self) {
        if let Some(mut c) = self.client.take() {
            let _ = c.clear_activity();
            let _ = c.close();
        }
        self.connected = false;
        self.last_payload = None;
    }

    fn ensure_connected(&mut self) -> bool {
        if !self.config.enabled {
            return false;
        }
        if self.connected && self.client.is_some() {
            return true;
        }
        let mut client = DiscordIpcClient::new(&self.config.client_id);
        match client.connect() {
            Ok(()) => {
                info!("Connected to local Discord IPC");
                self.client = Some(client);
                self.connected = true;
                true
            }
            Err(err) => {
                debug!("Discord IPC unavailable: {err}");
                self.connected = false;
                false
            }
        }
    }

    pub fn sync_now_playing(
        &mut self,
        track: Option<&Track>,
        active_lyric: Option<&str>,
        is_playing: bool,
    ) -> Option<PresenceSnapshot> {
        if !self.config.enabled {
            return None;
        }

        let Some(track) = track else {
            if self.connected {
                if let Some(c) = self.client.as_mut() {
                    let _ = c.clear_activity();
                }
                self.last_payload = None;
            }
            return None;
        };

        let mut payload =
            format_presence_payload(track, active_lyric, self.config.show_live_lyrics);
        if !is_playing {
            payload.state = truncate_discord(&format!("Duraklatildi | {}", track.album), 120);
        }

        if self.last_payload.as_ref() == Some(&payload) {
            return Some(payload);
        }

        if let Some(last) = self.last_sent
            && last.elapsed() < MIN_IPC_UPDATE_INTERVAL
        {
            return Some(payload);
        }

        if !self.ensure_connected() {
            return Some(payload);
        }

        if let Some(client) = self.client.as_mut() {
            let act = activity::Activity::new()
                .details(&payload.details)
                .state(&payload.state);
            match client.set_activity(act) {
                Ok(()) => {
                    self.last_sent = Some(Instant::now());
                    self.last_payload = Some(payload.clone());
                }
                Err(err) => {
                    debug!("Failed to update Discord presence: {err}");
                    self.connected = false;
                    self.client = None;
                }
            }
        }

        Some(payload)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumify_core::ProviderKind;

    #[test]
    fn formats_live_lyric_presence_and_truncates_safely() {
        let track = Track {
            id: "1".into(),
            provider: ProviderKind::Local,
            title: "Glass Horizon".into(),
            artist: "Lumify Lab".into(),
            album: "First Light".into(),
            duration_ms: 180_000,
            source_uri: "demo".into(),
            cover_path: None,
            cover_url: None,
            is_downloaded: true,
            has_video: false,
        };

        let with_lyric = format_presence_payload(&track, Some("Isik kenarlarda kirilir"), true);
        assert_eq!(with_lyric.details, "Glass Horizon - Lumify Lab");
        assert_eq!(with_lyric.state, "\"Isik kenarlarda kirilir\"");

        let without_lyric = format_presence_payload(&track, Some("Ignored"), false);
        assert_eq!(without_lyric.state, "First Light | Lumify");
    }
}
