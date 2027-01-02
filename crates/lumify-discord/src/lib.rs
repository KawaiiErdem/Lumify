use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use lumify_core::{
    DiscordConfig, Track, build_discord_listen_along_web_url, build_discord_play_web_url,
};
use serde_json::{Value, json};
use tracing::{debug, info};

const BACKOFF_MIN: Duration = Duration::from_secs(10);
const BACKOFF_MAX: Duration = Duration::from_secs(90);
/// Built-in official Lumify Discord Application ID ("Lumify" -> shows "Lumify dinliyor" out-of-the-box!)
pub const DEFAULT_CLIENT_ID: &str = "1588125004761927682";
const PLACEHOLDER_CLIENT_ID: &str = "1324567890123456789";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenceSnapshot {
    pub details: String,
    pub state: String,
    pub album: String,
    pub cover_url: Option<String>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub is_playing: bool,
    pub buttons: Vec<(String, String)>,
}

/// Formats Discord fields to satisfy Discord's strict 2..=128 char requirement.
fn field(s: &str) -> String {
    let mut out: String = s.trim().chars().take(128).collect();
    while out.chars().count() < 2 {
        out.push(' ');
    }
    out
}

fn clock_ms(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}

pub fn format_presence_payload(
    track: &Track,
    active_lyric: Option<&str>,
    show_live_lyrics: bool,
) -> PresenceSnapshot {
    let details = field(&track.title);
    let artist = if track.artist.trim().is_empty() {
        "Lumify"
    } else {
        track.artist.as_str()
    };
    let state = if show_live_lyrics {
        if let Some(line) = active_lyric.map(str::trim).filter(|s| !s.is_empty()) {
            field(&format!("\"{line}\""))
        } else {
            field(artist)
        }
    } else {
        field(artist)
    };
    let play_url = build_discord_play_web_url(&track.title, artist, &track.source_uri);
    let along_url = build_discord_listen_along_web_url(None, &track.title, artist, &track.source_uri, 0);
    PresenceSnapshot {
        details,
        state,
        // Never expose user's playlist name on Discord Rich Presence
        album: String::new(),
        cover_url: track.cover_url.clone(),
        position_ms: 0,
        duration_ms: track.duration_ms,
        is_playing: true,
        buttons: vec![
            ("Lumify üzerinde oynat".to_string(), play_url),
            ("Birlikte Dinle".to_string(), along_url),
        ],
    }
}

fn resolve_client_id(config_id: &str) -> Option<String> {
    if let Ok(env_id) = std::env::var("LUMIFY_DISCORD_ID") {
        let trimmed = env_id.trim();
        if !trimmed.is_empty()
            && trimmed != PLACEHOLDER_CLIENT_ID
            && trimmed.bytes().all(|b| b.is_ascii_digit())
        {
            return Some(trimmed.to_string());
        }
    }
    let trimmed = config_id.trim();
    if !trimmed.is_empty()
        && trimmed != PLACEHOLDER_CLIENT_ID
        && trimmed.bytes().all(|b| b.is_ascii_digit())
    {
        return Some(trimmed.to_string());
    }
    // Always fall back to Lumify's built-in Discord Application ID so Rich Presence works with ZERO setup!
    Some(DEFAULT_CLIENT_ID.to_string())
}

fn is_valid_client_id(id: &str) -> bool {
    resolve_client_id(id).is_some()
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

    /// Non-blocking presence update (Vynz-grade coalesced IPC + live timestamps + paused indicator + clickable buttons).
    pub fn sync_now_playing(
        &mut self,
        track: Option<&Track>,
        active_lyric: Option<&str>,
        is_playing: bool,
        position_ms: u64,
        duration_ms: u64,
    ) -> Option<PresenceSnapshot> {
        self.sync_now_playing_with_jam(track, active_lyric, is_playing, position_ms, duration_ms, None)
    }

    pub fn sync_now_playing_with_jam(
        &mut self,
        track: Option<&Track>,
        active_lyric: Option<&str>,
        is_playing: bool,
        position_ms: u64,
        duration_ms: u64,
        jam_code: Option<&str>,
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
        payload.position_ms = position_ms;
        payload.duration_ms = if duration_ms > 0 {
            duration_ms
        } else {
            track.duration_ms
        };
        payload.is_playing = is_playing;
        let artist_for_btn = if track.artist.trim().is_empty() {
            "Lumify"
        } else {
            track.artist.as_str()
        };
        payload.buttons = vec![
            (
                "Lumify üzerinde oynat".to_string(),
                build_discord_play_web_url(&track.title, artist_for_btn, &track.source_uri),
            ),
            (
                "Birlikte Dinle".to_string(),
                build_discord_listen_along_web_url(
                    jam_code,
                    &track.title,
                    artist_for_btn,
                    &track.source_uri,
                    position_ms,
                ),
            ),
        ];

        if !is_playing {
            let artist = if track.artist.trim().is_empty() {
                "Lumify"
            } else {
                track.artist.as_str()
            };
            payload.state = if payload.duration_ms > 0 {
                field(&format!(
                    "⏸ {} / {} · {artist}",
                    clock_ms(payload.position_ms),
                    clock_ms(payload.duration_ms)
                ))
            } else {
                field(&format!("⏸ {} · {artist}", clock_ms(payload.position_ms)))
            };
        }

        let changed = self.last_preview.as_ref().is_none_or(|prev| {
            prev.details != payload.details
                || prev.state != payload.state
                || prev.is_playing != payload.is_playing
                || prev.cover_url != payload.cover_url
                || prev.buttons != payload.buttons
        });
        if changed {
            self.last_preview = Some(payload.clone());
            let _ = self.tx.send(WorkerMsg::SetPresence(Some(payload.clone())));
        }

        Some(payload)
    }
}

fn build_activity(p: &PresenceSnapshot, no_type: bool, plain: bool) -> Value {
    let mut a = json!({
        "details": field(&p.details),
        "state": field(&p.state),
    });
    if !no_type {
        // ActivityType::Listening (2) + status_display_type = 2 (shows song title in member list!)
        a["type"] = json!(2);
        a["status_display_type"] = json!(2);
    }
    let mut assets = serde_json::Map::new();
    if !plain
        && let Some(url) = p.cover_url.as_deref()
        && url.starts_with("https://")
        && url.len() <= 256
    {
        assets.insert("large_image".into(), json!(url));
        let txt = if p.album.trim().is_empty() {
            p.details.as_str()
        } else {
            p.album.as_str()
        };
        assets.insert("large_text".into(), json!(field(txt)));
    }
    if !p.is_playing {
        assets.insert("small_text".into(), json!("Duraklatıldı"));
    }
    if !assets.is_empty() {
        a["assets"] = Value::Object(assets);
    }
    if p.is_playing && !plain {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let start = now_ms - p.position_ms as i64;
        let mut ts = json!({ "start": start });
        if p.duration_ms > 0 {
            ts["end"] = json!(start + p.duration_ms as i64);
        }
        a["timestamps"] = ts;
    }
    if !plain && !p.buttons.is_empty() {
        let btns: Vec<Value> = p
            .buttons
            .iter()
            .take(2)
            .filter(|(lbl, url)| {
                !lbl.trim().is_empty() && url.starts_with("https://") && url.len() <= 512
            })
            .map(|(lbl, url)| {
                let label: String = lbl.trim().chars().take(32).collect();
                json!({
                    "label": label,
                    "url": url,
                })
            })
            .collect();
        if !btns.is_empty() {
            a["buttons"] = Value::Array(btns);
        }
    }
    a
}

fn run_discord_worker(
    rx: mpsc::Receiver<WorkerMsg>,
    connected: Arc<AtomicBool>,
    mut config: DiscordConfig,
) {
    let mut conn: Option<Conn> = None;
    let mut pending: Option<PresenceSnapshot> = None;
    let mut dirty = false;
    let mut backoff = BACKOFF_MIN;
    let mut last_try: Option<Instant> = None;
    let mut last_sent_at: Option<Instant> = None;
    let mut last_sent_track_key: Option<(String, String, bool)> = None;
    let mut no_type = false;

    const LYRIC_MIN_INTERVAL: Duration = Duration::from_millis(4200);

    loop {
        let track_changed = pending.as_ref().map(|p| {
            (p.details.clone(), p.album.clone(), p.is_playing)
        }) != last_sent_track_key;

        let rate_wait = if dirty && conn.is_some() && !track_changed {
            last_sent_at
                .map(|t| LYRIC_MIN_INTERVAL.saturating_sub(t.elapsed()))
                .unwrap_or_default()
        } else {
            Duration::ZERO
        };

        let waiting_reconnect = config.enabled && conn.is_none() && dirty;
        let ev = if waiting_reconnect {
            let wait = last_try
                .map(|t| backoff.saturating_sub(t.elapsed()))
                .unwrap_or_default();
            match rx.recv_timeout(wait) {
                Ok(e) => Some(e),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else if !rate_wait.is_zero() {
            // Respect Discord's ~5 updates/20s RPC rate limit for lyric ticks while keeping
            // track/play-pause changes instant and always delivering the LATEST lyric line!
            match rx.recv_timeout(rate_wait) {
                Ok(e) => Some(e),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        } else {
            match rx.recv() {
                Ok(e) => Some(e),
                Err(_) => break,
            }
        };

        if let Some(first) = ev {
            apply_worker_msg(first, &mut config, &mut pending, &mut conn, &connected);
            // Coalesce bursty updates over 120ms so only the newest lyric/track is kept
            while let Ok(more) = rx.recv_timeout(Duration::from_millis(120)) {
                apply_worker_msg(more, &mut config, &mut pending, &mut conn, &connected);
            }
            dirty = true;
        }

        if !config.enabled {
            dirty = false;
            continue;
        }

        let Some(client_id) = resolve_client_id(&config.client_id) else {
            if conn.is_some() {
                conn = None;
                connected.store(false, Ordering::Relaxed);
            }
            dirty = false;
            continue;
        };

        if !dirty {
            continue;
        }

        // Re-check rate limit after draining bursty messages (track switches still bypass immediately)
        let cur_track_key = pending
            .as_ref()
            .map(|p| (p.details.clone(), p.album.clone(), p.is_playing));
        if conn.is_some()
            && cur_track_key == last_sent_track_key
            && last_sent_at.is_some_and(|t| t.elapsed() < LYRIC_MIN_INTERVAL)
        {
            continue;
        }

        if conn.is_none() {
            if last_try.is_some_and(|t| t.elapsed() < backoff) {
                continue;
            }
            last_try = Some(Instant::now());
            match Conn::open(&client_id) {
                Some(c) => {
                    info!("Connected to local Discord IPC (multi-socket)");
                    conn = Some(c);
                    connected.store(true, Ordering::Relaxed);
                    backoff = BACKOFF_MIN;
                }
                None => {
                    debug!("Discord IPC not found; backing off {:?}", backoff);
                    connected.store(false, Ordering::Relaxed);
                    backoff = (backoff * 2).min(BACKOFF_MAX);
                    continue;
                }
            }
        }

        let Some(c) = conn.as_mut() else {
            continue;
        };
        let act = pending
            .as_ref()
            .map(|p| build_activity(p, no_type, false))
            .unwrap_or(Value::Null);

        match c.set_activity(act) {
            Ok(None) => {
                dirty = false;
                last_sent_at = Some(Instant::now());
                last_sent_track_key = cur_track_key;
            }
            Ok(Some(err)) => {
                debug!("Discord rejected activity: {err}");
                let type_err = !no_type && err.to_lowercase().contains("type");
                let fallback = pending
                    .as_ref()
                    .map(|p| build_activity(p, no_type || type_err, !type_err))
                    .unwrap_or(Value::Null);
                match c.set_activity(fallback) {
                    Ok(None) => {
                        no_type |= type_err;
                        last_sent_at = Some(Instant::now());
                        last_sent_track_key = cur_track_key;
                    }
                    Ok(Some(e2)) => debug!("Discord rejected fallback activity: {e2}"),
                    Err(_) => {
                        conn = None;
                        connected.store(false, Ordering::Relaxed);
                        last_try = None;
                    }
                }
                dirty = false;
            }
            Err(_) => {
                conn = None;
                connected.store(false, Ordering::Relaxed);
                last_try = None;
                no_type = false;
            }
        }
    }

    if let Some(mut c) = conn {
        let _ = c.set_activity(Value::Null);
    }
    connected.store(false, Ordering::Relaxed);
}

fn apply_worker_msg(
    msg: WorkerMsg,
    config: &mut DiscordConfig,
    pending: &mut Option<PresenceSnapshot>,
    conn: &mut Option<Conn>,
    connected: &AtomicBool,
) {
    match msg {
        WorkerMsg::UpdateConfig(next) => {
            let close = !next.enabled || next.client_id != config.client_id;
            *config = next;
            if close {
                if let Some(mut c) = conn.take() {
                    let _ = c.set_activity(Value::Null);
                }
                connected.store(false, Ordering::Relaxed);
            }
        }
        WorkerMsg::SetPresence(p) => {
            *pending = p;
        }
    }
}

// ---------------------------------------------------------------------------
// Zero-Dependency Multi-Socket Discord IPC (Standard, Flatpak, Snap, Vesktop, Windows)
// ---------------------------------------------------------------------------

trait Pipe: Read + Write + Send {}
impl<T: Read + Write + Send> Pipe for T {}

struct Conn {
    io: Box<dyn Pipe>,
    nonce: u64,
}

impl Conn {
    fn open(id: &str) -> Option<Self> {
        for io in ipc_candidates() {
            let mut c = Self { io, nonce: 0 };
            if c.handshake(id).is_ok() {
                return Some(c);
            }
        }
        None
    }

    fn write_frame(&mut self, op: u32, body: &Value) -> std::io::Result<()> {
        let data = serde_json::to_vec(body)?;
        let mut buf = Vec::with_capacity(8 + data.len());
        buf.extend_from_slice(&op.to_le_bytes());
        buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
        buf.extend_from_slice(&data);
        self.io.write_all(&buf)?;
        self.io.flush()
    }

    fn read_frame(&mut self) -> std::io::Result<(u32, Value)> {
        let mut head = [0u8; 8];
        self.io.read_exact(&mut head)?;
        let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        if len > 1 << 20 {
            return Err(std::io::Error::other("Discord IPC frame too large"));
        }
        let mut data = vec![0u8; len];
        self.io.read_exact(&mut data)?;
        Ok((op, serde_json::from_slice(&data).unwrap_or(Value::Null)))
    }

    fn handshake(&mut self, id: &str) -> std::io::Result<()> {
        self.write_frame(0, &json!({ "v": 1, "client_id": id }))?;
        let (op, body) = self.read_frame()?;
        if op == 1 && body["evt"] == "READY" {
            Ok(())
        } else {
            Err(std::io::Error::other("Discord handshake rejected"))
        }
    }

    fn set_activity(&mut self, activity: Value) -> std::io::Result<Option<String>> {
        self.nonce += 1;
        let req = json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": activity },
            "nonce": self.nonce.to_string(),
        });
        self.write_frame(1, &req)?;
        for _ in 0..8 {
            let (op, body) = self.read_frame()?;
            if op == 2 {
                return Err(std::io::Error::other("Discord closed IPC connection"));
            }
            if body["nonce"] == req["nonce"] {
                if body["evt"] == "ERROR" {
                    let msg = body["data"]["message"].as_str().unwrap_or("unknown error");
                    return Ok(Some(format!("{} ({})", msg, body["data"]["code"])));
                }
                return Ok(None);
            }
        }
        Ok(Some("no response from Discord IPC".into()))
    }
}

#[cfg(unix)]
fn ipc_candidates() -> Vec<Box<dyn Pipe>> {
    use std::os::unix::net::UnixStream;
    let mut bases = Vec::new();
    for var in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"] {
        if let Ok(v) = std::env::var(var)
            && !v.is_empty()
            && !bases.contains(&v)
        {
            bases.push(v);
        }
    }
    if !bases.iter().any(|b| b == "/tmp") {
        bases.push("/tmp".to_string());
    }
    // Covers Native Discord, Flatpak Discord, Flatpak Canary, Snap Discord, and Vesktop!
    let subs = [
        "",
        "app/com.discordapp.Discord/",
        "app/com.discordapp.DiscordCanary/",
        "snap.discord/",
        ".flatpak/dev.vencord.Vesktop/xdg-run/",
    ];
    let mut out: Vec<Box<dyn Pipe>> = Vec::new();
    for b in &bases {
        for s in subs {
            for i in 0..10 {
                let p = format!("{}/{}discord-ipc-{}", b.trim_end_matches('/'), s, i);
                if let Ok(st) = UnixStream::connect(&p) {
                    let _ = st.set_read_timeout(Some(Duration::from_secs(5)));
                    let _ = st.set_write_timeout(Some(Duration::from_secs(5)));
                    out.push(Box::new(st));
                }
            }
        }
    }
    out
}

#[cfg(windows)]
fn ipc_candidates() -> Vec<Box<dyn Pipe>> {
    let mut out: Vec<Box<dyn Pipe>> = Vec::new();
    for i in 0..10 {
        let p = format!(r"\\.\pipe\discord-ipc-{i}");
        if let Ok(f) = std::fs::OpenOptions::new().read(true).write(true).open(&p) {
            out.push(Box::new(f));
        }
    }
    out
}

#[cfg(not(any(unix, windows)))]
fn ipc_candidates() -> Vec<Box<dyn Pipe>> {
    Vec::new()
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
            cover_url: Some("https://i.ytimg.com/test.jpg".into()),
            is_downloaded: true,
            has_video: false,
        };

        let with_lyric = format_presence_payload(&track, Some("Isik kenarlarda kirilir"), true);
        assert_eq!(with_lyric.details, "Glass Horizon");
        assert_eq!(with_lyric.state, "\"Isik kenarlarda kirilir\"");

        let act = build_activity(&with_lyric, false, false);
        assert_eq!(act["type"], 2);
        assert_eq!(act["status_display_type"], 2);
        assert!(act["timestamps"]["end"].as_i64().unwrap() > act["timestamps"]["start"].as_i64().unwrap());
        assert_eq!(act["buttons"].as_array().unwrap().len(), 2);
        assert_eq!(act["buttons"][0]["label"], "Lumify üzerinde oynat");
        assert_eq!(act["buttons"][1]["label"], "Birlikte Dinle");

        let plain = build_activity(&with_lyric, false, true);
        assert_eq!(plain["type"], 2);
        assert!(plain.get("assets").is_none());
    }

    #[test]
    fn placeholder_client_id_falls_back_to_builtin_lumify_id() {
        assert_eq!(resolve_client_id(PLACEHOLDER_CLIENT_ID).as_deref(), Some(DEFAULT_CLIENT_ID));
        assert_eq!(resolve_client_id("   ").as_deref(), Some(DEFAULT_CLIENT_ID));
        assert_eq!(resolve_client_id("123456789012345678").as_deref(), Some("123456789012345678"));
        assert_eq!(field("x"), "x ");
    }
}
