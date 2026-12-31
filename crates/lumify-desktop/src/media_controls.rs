use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumify_core::{PlaybackStatus, Track};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};
use tracing::{info, warn};

/// Cross-platform OS media integration:
/// - Linux: MPRIS2 (`org.mpris.MediaPlayer2.lumify`) for desktop media widgets, playerctl, media keys & Bluetooth headsets.
/// - Windows: SMTC (System Media Transport Controls) when an HWND is attached.
pub struct OsMediaControls {
    controls: Option<MediaControls>,
    events: Arc<Mutex<VecDeque<MediaControlEvent>>>,
    last_track_id: Option<String>,
    last_cover: Option<String>,
    last_status: PlaybackStatus,
}

impl OsMediaControls {
    pub fn new() -> Self {
        let events = Arc::new(Mutex::new(VecDeque::new()));
        let controls = init_controls(Arc::clone(&events));
        Self {
            controls,
            events,
            last_track_id: None,
            last_cover: None,
            last_status: PlaybackStatus::Stopped,
        }
    }

    pub fn drain_events(&self) -> Vec<MediaControlEvent> {
        let mut out = Vec::new();
        if let Ok(mut q) = self.events.lock() {
            while let Some(ev) = q.pop_front() {
                out.push(ev);
            }
        }
        out
    }

    pub fn sync(&mut self, track: Option<&Track>, status: PlaybackStatus, position_ms: u64, duration_ms: u64) {
        let Some(ctrl) = self.controls.as_mut() else {
            return;
        };

        let track_id = track.map(|t| t.id.clone());
        let cover = track.and_then(|t| t.cover_path.clone());
        if track_id != self.last_track_id || cover != self.last_cover {
            self.last_track_id = track_id;
            self.last_cover = cover.clone();
            if let Some(t) = track {
                let cover_uri = cover
                    .as_deref()
                    .map(|p| format!("file://{p}"))
                    .or_else(|| t.cover_url.clone());
                let dur = if duration_ms > 0 {
                    Some(Duration::from_millis(duration_ms))
                } else if t.duration_ms > 0 {
                    Some(Duration::from_millis(t.duration_ms))
                } else {
                    None
                };
                let _ = ctrl.set_metadata(MediaMetadata {
                    title: Some(t.title.as_str()),
                    artist: Some(t.artist.as_str()),
                    album: Some(t.album.as_str()),
                    cover_url: cover_uri.as_deref(),
                    duration: dur,
                });
            }
        }

        let pos = Some(MediaPosition(Duration::from_millis(position_ms)));
        let pb = match status {
            PlaybackStatus::Playing | PlaybackStatus::Buffering => MediaPlayback::Playing { progress: pos },
            PlaybackStatus::Paused => MediaPlayback::Paused { progress: pos },
            PlaybackStatus::Stopped => MediaPlayback::Stopped,
        };
        if status != self.last_status || status == PlaybackStatus::Playing {
            self.last_status = status;
            let _ = ctrl.set_playback(pb);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn init_controls(events: Arc<Mutex<VecDeque<MediaControlEvent>>>) -> Option<MediaControls> {
    let config = PlatformConfig {
        dbus_name: "lumify",
        display_name: "Lumify",
        hwnd: None,
    };
    match MediaControls::new(config) {
        Ok(mut ctrl) => {
            if let Err(e) = ctrl.attach(move |ev: MediaControlEvent| {
                if let Ok(mut q) = events.lock() {
                    q.push_back(ev);
                }
            }) {
                warn!("Failed to attach OS media controls: {e:?}");
                return None;
            }
            info!("OS Media Controls active (MPRIS2: org.mpris.MediaPlayer2.lumify)");
            Some(ctrl)
        }
        Err(e) => {
            warn!("OS Media Controls unavailable: {e:?}");
            None
        }
    }
}

#[cfg(target_os = "windows")]
fn init_controls(_events: Arc<Mutex<VecDeque<MediaControlEvent>>>) -> Option<MediaControls> {
    // Windows SMTC requires an active HWND; safely no-op until raw window handle is attached.
    None
}
