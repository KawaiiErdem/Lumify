use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use discord_rich_presence::{DiscordIpc, DiscordIpcClient, activity};
use lumify_core::{DiscordConfig, Track};
use tracing::{debug, info};

/// Minimum spacing between Discord IPC presence writes to avoid rate-limit drops.
const MIN_IPC_UPDATE_INTERVAL: Duration = Duration::from_secs(4);
/// Backoff after any Discord IPC connect or send failure so we never hammer the socket.
const IPC_FAILURE_BACKOFF: Duration = Duration::from_secs(60);
/// Default placeholder client ID that must never attempt a live IPC handshake.
const PLACEHOLDER_CLIENT_ID: &str = "1324567890123456789";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenceSnapshot {
    pub details: String,
    pub state: String,
    pub cover_url: Option<String>,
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
    PresenceSnapshot {
        details,
        state,
        cover_url: track.cover_url.clone(),
    }
}

fn truncate_discord(s: &str, max_chars: usize) -> String {
    let mut out: String = s.chars().take(max_chars).collect();
    if s.chars().count() > max_chars && max_chars > 3 {
        let target_len = out.chars().count().saturating_sub(3);
        out = out.chars().take(target_len).collect();
        out.push_str("...");
    }
    out
}

fn is_valid_client_id(id: &str) -> bool {
    let trimmed = id.trim();
    !trimmed.is_empty() && trimmed != PLACEHOLDER_CLIENT_ID
}

enum WorkerMsg {
    UpdateConfig(DiscordConfig),
    SetPresence(Option<PresenceSnapshot>),
}

pub struct DiscordPresenceManager {
    tx: Sender<WorkerMsg>,
    connected: Arc<AtomicBool>,
    last_preview: Option<PresenceSnapshot>,
    config: DiscordConfig,
}

impl DiscordPresenceManager {
    pub fn new(config: DiscordConfig) -> Self {
        let (tx, rx) = mpsc::channel::<WorkerMsg>();
        let connected = Arc::new(AtomicBool::new(false));
        let worker_connected = Arc::clone(&connected);
        let worker_config = config.clone();

        thread::Builder::new()
            .name("lumify-discord".into())
            .spawn(move || run_discord_worker(rx, worker_connected, worker_config))
            .expect("spawn lumify-discord thread");

        Self {
            tx,
            connected,
            last_preview: None,
            config,
        }
    }

    pub fn update_config(&mut self, config: DiscordConfig) {
        self.config = config.clone();
        if !config.enabled {
            self.last_preview = None;
        }
        let _ = self.tx.send(WorkerMsg::UpdateConfig(config));
    }

    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    pub fn has_valid_client_id(&self) -> bool {
        is_valid_client_id(&self.config.client_id)
    }

    pub fn disconnect(&mut self) {
        self.last_preview = None;
        let _ = self.tx.send(WorkerMsg::SetPresence(None));
    }

    /// 100% non-blocking: computes presence preview, deduplicates, and posts to worker thread.
    pub fn sync_now_playing(
        &mut self,
        track: Option<&Track>,
        active_lyric: Option<&str>,
        is_playing: bool,
    ) -> Option<PresenceSnapshot> {
        if !self.config.enabled {
            if self.last_preview.take().is_some() {
                let _ = self.tx.send(WorkerMsg::SetPresence(None));
            }
            return None;
        }

        let Some(track) = track else {
            if self.last_preview.take().is_some() {
                let _ = self.tx.send(WorkerMsg::SetPresence(None));
            }
            return None;
        };

        let mut payload =
            format_presence_payload(track, active_lyric, self.config.show_live_lyrics);
        if !is_playing {
            payload.state = truncate_discord(&format!("Duraklatıldı | {}", track.album), 120);
        }

        if self.last_preview.as_ref() != Some(&payload) {
            self.last_preview = Some(payload.clone());
            let _ = self.tx.send(WorkerMsg::SetPresence(Some(payload.clone())));
        }

        Some(payload)
    }
}

fn run_discord_worker(
    rx: mpsc::Receiver<WorkerMsg>,
    connected: Arc<AtomicBool>,
    mut config: DiscordConfig,
) {
    let mut client: Option<DiscordIpcClient> = None;
    let mut last_sent: Option<Instant> = None;
    let mut last_sent_payload: Option<PresenceSnapshot> = None;
    let mut pending_payload: Option<PresenceSnapshot> = None;
    let mut last_failed: Option<Instant> = None;

    let close_client = |client: &mut Option<DiscordIpcClient>, connected: &AtomicBool| {
        if let Some(mut c) = client.take() {
            let _ = c.clear_activity();
            let _ = c.close();
        }
        connected.store(false, Ordering::Relaxed);
    };

    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(WorkerMsg::UpdateConfig(next)) => {
                let disabled = !next.enabled;
                let client_changed = next.client_id != config.client_id;
                config = next;
                if disabled || client_changed {
                    close_client(&mut client, &connected);
                    last_failed = None;
                    last_sent_payload = None;
                }
            }
            Ok(WorkerMsg::SetPresence(payload)) => {
                pending_payload = payload;
                if pending_payload.is_none() && client.is_some() {
                    if let Some(c) = client.as_mut() {
                        let _ = c.clear_activity();
                    }
                    last_sent_payload = None;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        if !config.enabled || !is_valid_client_id(&config.client_id) {
            if client.is_some() {
                close_client(&mut client, &connected);
            }
            continue;
        }

        let Some(target) = pending_payload.clone() else {
            continue;
        };

        if last_sent_payload.as_ref() == Some(&target) {
            continue;
        }

        if let Some(ts) = last_sent
            && ts.elapsed() < MIN_IPC_UPDATE_INTERVAL
        {
            continue;
        }

        if let Some(failed_at) = last_failed
            && failed_at.elapsed() < IPC_FAILURE_BACKOFF
        {
            continue;
        }

        if client.is_none() {
            let mut c = DiscordIpcClient::new(&config.client_id);
            match c.connect() {
                Ok(()) => {
                    info!("Connected to local Discord IPC");
                    client = Some(c);
                    connected.store(true, Ordering::Relaxed);
                    last_failed = None;
                }
                Err(err) => {
                    debug!("Discord IPC unavailable (backing off 60s): {err}");
                    connected.store(false, Ordering::Relaxed);
                    last_failed = Some(Instant::now());
                    continue;
                }
            }
        }

        if let Some(c) = client.as_mut() {
            let mut act = activity::Activity::new()
                .activity_type(activity::ActivityType::Listening)
                .details(&target.details)
                .state(&target.state);
            if let Some(url) = target.cover_url.as_deref()
                && url.starts_with("http")
            {
                act = act.assets(activity::Assets::new().large_image(url).large_text("Lumify"));
            }
            match c.set_activity(act) {
                Ok(()) => {
                    last_sent = Some(Instant::now());
                    last_sent_payload = Some(target);
                    last_failed = None;
                }
                Err(err) => {
                    debug!("Failed to update Discord presence (backing off 60s): {err}");
                    close_client(&mut client, &connected);
                    last_failed = Some(Instant::now());
                }
            }
        }
    }

    close_client(&mut client, &connected);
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

    #[test]
    fn placeholder_client_id_is_rejected_without_blocking() {
        assert!(!is_valid_client_id(PLACEHOLDER_CLIENT_ID));
        assert!(!is_valid_client_id("   "));
        assert!(is_valid_client_id("123456789012345678"));
    }
}
