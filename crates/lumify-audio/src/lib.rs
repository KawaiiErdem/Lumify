use std::fs::File;
use std::io::{BufReader, Cursor};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use lumify_core::{EqSettings, PlaybackStatus};
use rodio::source::SeekError;
use rodio::{ChannelCount, Decoder, DeviceSinkBuilder, Player, Sample, SampleRate, Source};
use tracing::{info, warn};

pub const DEMO_SOUNDCHECK_URI: &str = "lumify://demo-soundcheck";

#[derive(Debug, Clone)]
pub struct AudioSnapshot {
    pub status: PlaybackStatus,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub energy: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub track_finished: bool,
    pub last_error: Option<String>,
}

impl Default for AudioSnapshot {
    fn default() -> Self {
        Self {
            status: PlaybackStatus::Stopped,
            position_ms: 0,
            duration_ms: 0,
            volume: 0.85,
            energy: 0.0,
            bass: 0.0,
            mid: 0.0,
            treble: 0.0,
            track_finished: false,
            last_error: None,
        }
    }
}

struct SharedBands {
    bass: AtomicU32,
    mid: AtomicU32,
    treble: AtomicU32,
}

impl SharedBands {
    fn new() -> Self {
        Self {
            bass: AtomicU32::new(0.0_f32.to_bits()),
            mid: AtomicU32::new(0.0_f32.to_bits()),
            treble: AtomicU32::new(0.0_f32.to_bits()),
        }
    }

    fn store(&self, b: f32, m: f32, t: f32) {
        self.bass.store(b.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.mid.store(m.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        self.treble.store(t.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    fn load(&self) -> (f32, f32, f32) {
        (
            f32::from_bits(self.bass.load(Ordering::Relaxed)),
            f32::from_bits(self.mid.load(Ordering::Relaxed)),
            f32::from_bits(self.treble.load(Ordering::Relaxed)),
        )
    }

    fn clear(&self) {
        self.store(0.0, 0.0, 0.0);
    }
}

enum AudioCommand {
    PlayUri { uri: String, duration_ms: u64 },
    Pause,
    Resume,
    TogglePause,
    Stop,
    Seek(Duration),
    SetVolume(f32),
}

pub struct AudioEngine {
    tx: Sender<AudioCommand>,
    snapshot: Arc<Mutex<AudioSnapshot>>,
    eq_shared: Arc<SharedEqState>,
}

struct SharedEqState {
    version: AtomicU64,
    settings: Mutex<EqSettings>,
}

impl SharedEqState {
    fn new(settings: EqSettings) -> Self {
        Self {
            version: AtomicU64::new(1),
            settings: Mutex::new(settings),
        }
    }

    fn update(&self, settings: EqSettings) {
        if let Ok(mut g) = self.settings.lock() {
            *g = settings;
        }
        self.version.fetch_add(1, Ordering::Release);
    }
}

impl AudioEngine {
    pub fn spawn(initial_volume: f32) -> Self {
        Self::spawn_with_eq(initial_volume, EqSettings::default())
    }

    pub fn spawn_with_eq(initial_volume: f32, initial_eq: EqSettings) -> Self {
        let (tx, rx) = mpsc::channel::<AudioCommand>();
        let snapshot = Arc::new(Mutex::new(AudioSnapshot {
            volume: initial_volume.clamp(0.0, 1.0),
            ..Default::default()
        }));
        let eq_shared = Arc::new(SharedEqState::new(initial_eq));
        let snap_clone = Arc::clone(&snapshot);
        let eq_clone = Arc::clone(&eq_shared);

        thread::Builder::new()
            .name("lumify-audio".into())
            .spawn(move || run_audio_thread(rx, snap_clone, eq_clone, initial_volume))
            .expect("spawn lumify-audio thread");

        Self {
            tx,
            snapshot,
            eq_shared,
        }
    }

    pub fn set_eq(&self, eq: EqSettings) {
        self.eq_shared.update(eq);
    }

    pub fn play_uri(&self, uri: impl Into<String>, duration_ms: u64) {
        let _ = self.tx.send(AudioCommand::PlayUri {
            uri: uri.into(),
            duration_ms,
        });
    }

    pub fn pause(&self) {
        let _ = self.tx.send(AudioCommand::Pause);
    }

    pub fn resume(&self) {
        let _ = self.tx.send(AudioCommand::Resume);
    }

    pub fn toggle_pause(&self) {
        let _ = self.tx.send(AudioCommand::TogglePause);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(AudioCommand::Stop);
    }

    pub fn seek(&self, pos: Duration) {
        let _ = self.tx.send(AudioCommand::Seek(pos));
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = self.tx.send(AudioCommand::SetVolume(volume.clamp(0.0, 1.0)));
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        self.snapshot
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn try_snapshot(&self) -> Option<AudioSnapshot> {
        self.snapshot.try_lock().ok().map(|g| g.clone())
    }

    pub fn acknowledge_finished(&self) {
        if let Ok(mut g) = self.snapshot.lock() {
            g.track_finished = false;
        }
    }
}

/// Converts linear UI slider volume (`0.0..=1.0`) to a perceptual logarithmic audio gain.
/// Makes 20–30% genuinely quiet (great for Discord voice chat) while keeping 100% full volume.
#[inline]
fn perceptual_gain(slider: f32) -> f32 {
    let v = slider.clamp(0.0, 1.0);
    if v <= 0.002 {
        0.0
    } else {
        v.powf(2.35)
    }
}

fn run_audio_thread(
    rx: mpsc::Receiver<AudioCommand>,
    snapshot: Arc<Mutex<AudioSnapshot>>,
    eq_shared: Arc<SharedEqState>,
    initial_volume: f32,
) {
    let sink_handle = match DeviceSinkBuilder::open_default_sink() {
        Ok(h) => Some(h),
        Err(err) => {
            warn!("Failed to open default audio output device: {err}");
            if let Ok(mut s) = snapshot.lock() {
                s.last_error = Some(format!("Ses cihazi acilamadi: {err}"));
            }
            None
        }
    };

    let player = sink_handle
        .as_ref()
        .map(|h| Player::connect_new(h.mixer()));
    if let Some(p) = &player {
        p.set_volume(perceptual_gain(initial_volume));
    }

    let mut has_active_track = false;
    let mut current_uri: Option<String> = None;
    let mut current_duration_ms: u64 = 0;
    let mut last_pos_ms: u64 = 0;
    let mut last_seek_at: Option<Instant> = None;
    let mut current_volume: f32 = initial_volume.clamp(0.0, 1.0);
    let mut fallback_clock: Option<Instant> = None;
    let mut fallback_offset_ms: u64 = 0;
    let mut fallback_paused = false;
    let bands = Arc::new(SharedBands::new());

    loop {
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(cmd) => match cmd {
                AudioCommand::PlayUri { uri, duration_ms } => {
                    current_uri = Some(uri.clone());
                    current_duration_ms = duration_ms;
                    last_pos_ms = 0;
                    last_seek_at = None;
                    if let Ok(mut s) = snapshot.lock() {
                        s.last_error = None;
                        s.track_finished = false;
                        s.duration_ms = duration_ms;
                        s.position_ms = 0;
                    }

                    if let Some(p) = &player {
                        p.stop();
                        p.set_volume(perceptual_gain(current_volume));
                        if uri == DEMO_SOUNDCHECK_URI {
                            let wav = synthesize_ambient_demo_wav();
                            match Decoder::new_wav(Cursor::new(wav)) {
                                Ok(source) => {
                                    bands.clear();
                                    p.append(EqualizerSource::new(
                                        source,
                                        Arc::clone(&eq_shared),
                                        Arc::clone(&bands),
                                    ));
                                    p.play();
                                    has_active_track = true;
                                    info!("Started playback: {uri}");
                                }
                                Err(e) => {
                                    warn!("Demo audio decode failed: {e}");
                                    if let Ok(mut s) = snapshot.lock() {
                                        s.last_error = Some(format!("Demo ses cozumlenemedi: {e}"));
                                        s.status = PlaybackStatus::Stopped;
                                    }
                                    has_active_track = false;
                                }
                            }
                        } else {
                            let path = PathBuf::from(&uri);
                            match File::open(&path) {
                                Ok(f) => match Decoder::try_from(BufReader::new(f)) {
                                    Ok(source) => {
                                        if let Some(d) = source.total_duration() {
                                            let ms = d.as_millis() as u64;
                                            if ms > 1000 {
                                                current_duration_ms = ms;
                                            }
                                        }
                                        bands.clear();
                                        p.append(EqualizerSource::new(
                                            source,
                                            Arc::clone(&eq_shared),
                                            Arc::clone(&bands),
                                        ));
                                        p.play();
                                        has_active_track = true;
                                        info!("Started playback: {uri}");
                                    }
                                    Err(e) => {
                                        warn!("Audio decode failed for {uri}: {e}");
                                        if let Ok(mut s) = snapshot.lock() {
                                            s.last_error = Some(format!("Ses cozumlenemedi: {e}"));
                                            s.status = PlaybackStatus::Stopped;
                                        }
                                        has_active_track = false;
                                    }
                                },
                                Err(e) => {
                                    if let Ok(mut s) = snapshot.lock() {
                                        s.last_error =
                                            Some(format!("Dosya acilamadi ({}): {e}", path.display()));
                                        s.status = PlaybackStatus::Stopped;
                                    }
                                    has_active_track = false;
                                }
                            }
                        }
                    } else {
                        has_active_track = true;
                        fallback_offset_ms = 0;
                        fallback_paused = false;
                        fallback_clock = Some(Instant::now());
                    }
                }
                AudioCommand::Pause => {
                    if let Some(p) = &player {
                        p.pause();
                    } else if !fallback_paused {
                        if let Some(c) = fallback_clock.take() {
                            fallback_offset_ms += c.elapsed().as_millis() as u64;
                        }
                        fallback_paused = true;
                    }
                }
                AudioCommand::Resume => {
                    if let Some(p) = &player {
                        p.play();
                    } else if fallback_paused {
                        fallback_paused = false;
                        fallback_clock = Some(Instant::now());
                    }
                }
                AudioCommand::TogglePause => {
                    if let Some(p) = &player {
                        if p.is_paused() {
                            p.play();
                        } else {
                            p.pause();
                        }
                    } else if fallback_paused {
                        fallback_paused = false;
                        fallback_clock = Some(Instant::now());
                    } else {
                        if let Some(c) = fallback_clock.take() {
                            fallback_offset_ms += c.elapsed().as_millis() as u64;
                        }
                        fallback_paused = true;
                    }
                }
                AudioCommand::Stop => {
                    if let Some(p) = &player {
                        p.stop();
                    }
                    has_active_track = false;
                    current_uri = None;
                    last_pos_ms = 0;
                    last_seek_at = None;
                    fallback_clock = None;
                    fallback_offset_ms = 0;
                    fallback_paused = false;
                }
                AudioCommand::Seek(mut pos) => {
                    // Coalesce rapid drag seeks so symphonia/rodio NEVER starves or drops the stream!
                    while let Ok(next_cmd) = rx.try_recv() {
                        match next_cmd {
                            AudioCommand::Seek(newer) => pos = newer,
                            AudioCommand::SetVolume(vol) => {
                                current_volume = vol.clamp(0.0, 1.0);
                                if let Some(p) = &player {
                                    p.set_volume(perceptual_gain(current_volume));
                                }
                            }
                            _ => break,
                        }
                    }
                    // Safely clamp before EOF so seeking near the end never skips to another song!
                    let max_seek_ms = current_duration_ms.saturating_sub(400);
                    let clamped_ms = if current_duration_ms > 800 {
                        (pos.as_millis() as u64).min(max_seek_ms)
                    } else {
                        pos.as_millis() as u64
                    };
                    let clamped = Duration::from_millis(clamped_ms);
                    last_seek_at = Some(Instant::now());
                    last_pos_ms = clamped_ms;

                    if let Some(p) = &player {
                        let was_paused = p.is_paused();
                        let seek_ok = !p.empty() && p.try_seek(clamped).is_ok() && !p.empty();
                        if !seek_ok {
                            // Clean recovery: reopen current URI, seek the fresh decoder, preserve pause state
                            if let Some(uri) = current_uri.clone() {
                                p.stop();
                                p.set_volume(perceptual_gain(current_volume));
                                bands.clear();
                                if uri == DEMO_SOUNDCHECK_URI {
                                    let wav = synthesize_ambient_demo_wav();
                                    if let Ok(mut source) = Decoder::new_wav(Cursor::new(wav)) {
                                        let _ = source.try_seek(clamped);
                                        p.append(EqualizerSource::new(
                                            source,
                                            Arc::clone(&eq_shared),
                                            Arc::clone(&bands),
                                        ));
                                        if was_paused { p.pause(); } else { p.play(); }
                                        has_active_track = true;
                                    }
                                } else if let Ok(f) = File::open(&uri)
                                    && let Ok(mut source) = Decoder::try_from(BufReader::new(f))
                                {
                                    let _ = source.try_seek(clamped);
                                    p.append(EqualizerSource::new(
                                        source,
                                        Arc::clone(&eq_shared),
                                        Arc::clone(&bands),
                                    ));
                                    if was_paused { p.pause(); } else { p.play(); }
                                    has_active_track = true;
                                }
                            }
                        }
                    } else {
                        fallback_offset_ms = clamped_ms;
                        if !fallback_paused {
                            fallback_clock = Some(Instant::now());
                        }
                    }
                }
                AudioCommand::SetVolume(vol) => {
                    current_volume = vol.clamp(0.0, 1.0);
                    if let Some(p) = &player {
                        p.set_volume(perceptual_gain(current_volume));
                    }
                }
            },
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        let (status, pos_ms, finished) = if let Some(p) = &player {
            if !has_active_track {
                (PlaybackStatus::Stopped, 0, false)
            } else if p.empty() {
                has_active_track = false;
                let seek_grace = last_seek_at
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(900));
                let near_end =
                    current_duration_ms < 2500 || last_pos_ms + 2800 >= current_duration_ms;
                let genuine_finish = !seek_grace && near_end;
                (
                    PlaybackStatus::Stopped,
                    if genuine_finish { current_duration_ms } else { last_pos_ms },
                    genuine_finish,
                )
            } else if p.is_paused() {
                let cur = p.get_pos().as_millis() as u64;
                last_pos_ms = cur;
                (PlaybackStatus::Paused, cur, false)
            } else {
                let cur = p.get_pos().as_millis() as u64;
                last_pos_ms = cur;
                (PlaybackStatus::Playing, cur, false)
            }
        } else if !has_active_track {
            (PlaybackStatus::Stopped, 0, false)
        } else {
            let elapsed = fallback_offset_ms
                + fallback_clock
                    .map(|c| c.elapsed().as_millis() as u64)
                    .unwrap_or(0);
            if current_duration_ms > 0 && elapsed >= current_duration_ms {
                has_active_track = false;
                fallback_clock = None;
                (PlaybackStatus::Stopped, current_duration_ms, true)
            } else if fallback_paused {
                (PlaybackStatus::Paused, elapsed, false)
            } else {
                (PlaybackStatus::Playing, elapsed, false)
            }
        };

        let (bass, mid, treble, energy) = if status == PlaybackStatus::Playing {
            let (b, m, t) = bands.load();
            let b = b.clamp(0.0, 1.0);
            let m = m.clamp(0.0, 1.0);
            let t = t.clamp(0.0, 1.0);
            let e = (b * 0.50 + m * 0.34 + t * 0.16).clamp(0.0, 1.0);
            (b, m, t, e)
        } else {
            bands.clear();
            (0.0, 0.0, 0.0, 0.0)
        };

        if let Ok(mut s) = snapshot.lock() {
            s.status = status;
            s.position_ms = pos_ms;
            s.duration_ms = current_duration_ms;
            s.volume = current_volume;
            s.energy = energy;
            s.bass = bass;
            s.mid = mid;
            s.treble = treble;
            if finished {
                s.track_finished = true;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Real-time 5-Band Peaking + Low-Shelf Bass Boost Biquad Equalizer DSP
// ---------------------------------------------------------------------------

const BAND_FREQS: [f32; 5] = [60.0, 230.0, 910.0, 3600.0, 14000.0];

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }
}

impl BiquadCoeffs {
    fn peaking(sample_rate: f32, freq: f32, q: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.48 {
            return Self::default();
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    fn low_shelf(sample_rate: f32, freq: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.45 {
            return Self::default();
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let sqrt_a = a.sqrt();
        let alpha = sin_w0 / 2.0 * (2.0_f32).sqrt();
        let two_sqrt_a_alpha = 2.0 * sqrt_a * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct BiquadState {
    z1: f32,
    z2: f32,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, x: f32, c: &BiquadCoeffs) -> f32 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }
}

struct EqualizerSource<S> {
    inner: S,
    shared: Arc<SharedEqState>,
    seen_version: u64,
    enabled: bool,
    preamp_lin: f32,
    coeffs: [BiquadCoeffs; 6], // 5 peaking bands + 1 low-shelf bass boost
    states: [[BiquadState; 6]; 2],
    channel_cursor: usize,
    cached_channels: usize,
    cached_rate: f32,
    sample_counter: u32,
    // Real-time 3-band PCM crossover analyzer (<200Hz Bass, 200-2400Hz Mid, >2400Hz Treble)
    bands: Arc<SharedBands>,
    lp_bass: f32,
    lp_mid: f32,
    alpha_bass: f32,
    alpha_mid: f32,
    acc_bass: f32,
    acc_mid: f32,
    acc_treble: f32,
    mono_samples: u32,
    env_bass: f32,
    env_mid: f32,
    env_treble: f32,
}

impl<S: Source> EqualizerSource<S> {
    fn new(inner: S, shared: Arc<SharedEqState>, bands: Arc<SharedBands>) -> Self {
        let ch = (inner.channels().get() as usize).clamp(1, 2);
        let sr = (inner.sample_rate().get() as f32).max(8000.0);
        let dt = 1.0 / sr;
        let rc_bass = 1.0 / (2.0 * std::f32::consts::PI * 200.0);
        let rc_mid = 1.0 / (2.0 * std::f32::consts::PI * 2400.0);
        let mut src = Self {
            inner,
            shared,
            seen_version: 0,
            enabled: false,
            preamp_lin: 1.0,
            coeffs: [BiquadCoeffs::default(); 6],
            states: [[BiquadState::default(); 6]; 2],
            channel_cursor: 0,
            cached_channels: ch,
            cached_rate: sr,
            sample_counter: 0,
            bands,
            lp_bass: 0.0,
            lp_mid: 0.0,
            alpha_bass: (dt / (rc_bass + dt)).clamp(0.001, 0.99),
            alpha_mid: (dt / (rc_mid + dt)).clamp(0.001, 0.99),
            acc_bass: 0.0,
            acc_mid: 0.0,
            acc_treble: 0.0,
            mono_samples: 0,
            env_bass: 0.0,
            env_mid: 0.0,
            env_treble: 0.0,
        };
        src.refresh_coeffs();
        src
    }

    fn refresh_coeffs(&mut self) {
        let ver = self.shared.version.load(Ordering::Acquire);
        if ver == self.seen_version {
            return;
        }
        self.seen_version = ver;
        let Ok(cfg) = self.shared.settings.lock() else {
            return;
        };
        self.enabled = cfg.enabled || cfg.bass_boost_db.abs() > 0.05 || cfg.preamp_db.abs() > 0.05;
        // Automatic headroom protection prevents harsh digital clipping when boosting bass/treble!
        let max_pos_boost = cfg
            .bands_db
            .iter()
            .copied()
            .fold(0.0_f32, f32::max)
            .max(0.0)
            + cfg.bass_boost_db.clamp(0.0, 10.0) * 0.45;
        let auto_headroom_db = if self.enabled {
            -(max_pos_boost * 0.55).min(6.5)
        } else {
            0.0
        };
        let eff_preamp_db = (cfg.preamp_db.clamp(-12.0, 9.0) + auto_headroom_db).clamp(-15.0, 6.0);
        self.preamp_lin = 10.0_f32.powf(eff_preamp_db / 20.0);
        let sr = self.cached_rate.max(8000.0);
        for (i, &freq) in BAND_FREQS.iter().enumerate() {
            let db = if cfg.enabled {
                cfg.bands_db[i].clamp(-12.0, 12.0)
            } else {
                0.0
            };
            // Gentle mastering Q = 0.72 produces smooth, warm musical curves with zero ringing
            self.coeffs[i] = BiquadCoeffs::peaking(sr, freq, 0.72, db);
        }
        self.coeffs[5] = BiquadCoeffs::low_shelf(sr, 85.0, cfg.bass_boost_db.clamp(0.0, 10.0));
    }
}

impl<S: Source> Iterator for EqualizerSource<S> {
    type Item = Sample;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.inner.next()?;
        self.sample_counter = self.sample_counter.wrapping_add(1);
        if self.sample_counter & 255 == 0 {
            self.refresh_coeffs();
        }
        let ch = self.channel_cursor % self.cached_channels;
        self.channel_cursor = (self.channel_cursor + 1) % self.cached_channels;

        let out = if self.enabled {
            let mut y = sample * self.preamp_lin;
            for b in 0..6 {
                y = self.states[ch][b].process(y, &self.coeffs[b]);
            }
            // Transparent analog soft-limiter above 0.85 instead of harsh hard-clipping!
            if y.abs() > 0.85 {
                let sign = y.signum();
                let excess = y.abs() - 0.85;
                sign * (0.85 + 0.14 * (excess / 0.14).tanh())
            } else {
                y
            }
        } else {
            sample
        };

        // Real-time 3-band PCM energy extraction on channel 0 (dedicated mono_samples counter fixes stereo parity!)
        if ch == 0 {
            self.lp_bass += self.alpha_bass * (out - self.lp_bass);
            self.lp_mid += self.alpha_mid * (out - self.lp_mid);
            let bass_s = self.lp_bass;
            let mid_s = self.lp_mid - self.lp_bass;
            let treb_s = out - self.lp_mid;
            self.acc_bass += bass_s * bass_s;
            self.acc_mid += mid_s * mid_s;
            self.acc_treble += treb_s * treb_s;
            self.mono_samples += 1;

            if self.mono_samples >= 256 {
                let n = self.mono_samples as f32;
                let rms_b = ((self.acc_bass / n).sqrt() * 3.4).clamp(0.0, 1.0);
                let rms_m = ((self.acc_mid / n).sqrt() * 4.0).clamp(0.0, 1.0);
                let rms_t = ((self.acc_treble / n).sqrt() * 5.0).clamp(0.0, 1.0);
                self.acc_bass = 0.0;
                self.acc_mid = 0.0;
                self.acc_treble = 0.0;
                self.mono_samples = 0;

                // Snappy attack (0.62), smooth natural decay (0.20)
                let smooth = |env: &mut f32, target: f32| {
                    let k = if target > *env { 0.62 } else { 0.20 };
                    *env += (target - *env) * k;
                };
                smooth(&mut self.env_bass, rms_b);
                smooth(&mut self.env_mid, rms_m);
                smooth(&mut self.env_treble, rms_t);
                self.bands.store(self.env_bass, self.env_mid, self.env_treble);
            }
        }

        Some(out)
    }
}

impl<S: Source> Source for EqualizerSource<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }

    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }

    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.states = [[BiquadState::default(); 6]; 2];
        self.inner.try_seek(pos)
    }
}

/// Synthesizes a 28-second warm lo-fi ambient chord progression WAV in pure Rust
/// so users can immediately experience playback, lyrics, and spring visualizers on first boot.
pub fn synthesize_ambient_demo_wav() -> Vec<u8> {
    let sample_rate: u32 = 22_050;
    let duration_secs: u32 = 28;
    let total_samples = (sample_rate * duration_secs) as usize;
    let num_channels: u16 = 2;

    let chords: [[f32; 4]; 4] = [
        [174.61, 220.00, 261.63, 329.63],
        [164.81, 196.00, 246.94, 293.66],
        [146.83, 220.00, 261.63, 329.63],
        [130.81, 196.00, 246.94, 329.63],
    ];

    let data_bytes = total_samples * num_channels as usize * 2;
    let mut wav = Vec::with_capacity(44 + data_bytes);

    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&num_channels.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    let byte_rate = sample_rate * num_channels as u32 * 2;
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&(num_channels * 2).to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data_bytes as u32).to_le_bytes());

    let chord_len_secs = 7.0_f32;
    for i in 0..total_samples {
        let t = i as f32 / sample_rate as f32;
        let chord_idx = ((t / chord_len_secs) as usize).min(chords.len() - 1);
        let local_t = t - chord_idx as f32 * chord_len_secs;

        let attack = (local_t / 0.85).min(1.0);
        let release = ((chord_len_secs - local_t) / 1.1).clamp(0.0, 1.0);
        let global_fade = (t / 0.6).min(1.0) * ((duration_secs as f32 - t) / 1.5).clamp(0.0, 1.0);
        let env = attack * release * global_fade;

        let mut left = 0.0_f32;
        let mut right = 0.0_f32;
        for (n, &freq) in chords[chord_idx].iter().enumerate() {
            let detune = 1.0 + (n as f32 - 1.5) * 0.0018;
            let phase_l = 2.0 * std::f32::consts::PI * freq * t;
            let phase_r = 2.0 * std::f32::consts::PI * (freq * detune) * t;
            let overtone = 0.18 * (phase_l * 2.0).sin();
            left += (phase_l.sin() + overtone) * 0.22;
            right += (phase_r.sin() + overtone) * 0.22;
        }

        let pulse = (2.0 * std::f32::consts::PI * (chords[chord_idx][0] * 0.5) * t).sin()
            * (0.5 + 0.5 * (t * 2.2).sin())
            * 0.18;
        let l = ((left + pulse) * env * 0.45).clamp(-0.95, 0.95);
        let r = ((right + pulse) * env * 0.45).clamp(-0.95, 0.95);

        wav.extend_from_slice(&((l * i16::MAX as f32) as i16).to_le_bytes());
        wav.extend_from_slice(&((r * i16::MAX as f32) as i16).to_le_bytes());
    }

    wav
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_wav_has_valid_header_and_decodes() {
        let wav = synthesize_ambient_demo_wav();
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        let decoder = Decoder::new_wav(Cursor::new(wav)).expect("synthesized WAV should decode");
        let eq = Arc::new(SharedEqState::new(EqSettings::default()));
        let bands = Arc::new(SharedBands::new());
        let mut src = EqualizerSource::new(decoder, eq, Arc::clone(&bands));
        // Consume ~0.25s of stereo audio so the 3-band PCM analyzer populates real bass/mid/treble!
        for _ in 0..22_050 {
            let _ = src.next();
        }
        let (b, m, t) = bands.load();
        assert!(b > 0.05 && m > 0.05 && t > 0.01, "expected real stereo PCM bands, got ({b}, {m}, {t})");
    }
}
