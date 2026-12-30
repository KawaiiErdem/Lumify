use std::fs::File;
use std::io::{BufReader, Cursor};
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use lumify_core::PlaybackStatus;
use rodio::{Decoder, DeviceSinkBuilder, Player};
use tracing::{info, warn};

pub const DEMO_SOUNDCHECK_URI: &str = "lumify://demo-soundcheck";

#[derive(Debug, Clone)]
pub struct AudioSnapshot {
    pub status: PlaybackStatus,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub energy: f32,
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
            track_finished: false,
            last_error: None,
        }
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
}

impl AudioEngine {
    pub fn spawn(initial_volume: f32) -> Self {
        let (tx, rx) = mpsc::channel::<AudioCommand>();
        let snapshot = Arc::new(Mutex::new(AudioSnapshot {
            volume: initial_volume.clamp(0.0, 1.0),
            ..Default::default()
        }));
        let snap_clone = Arc::clone(&snapshot);

        thread::Builder::new()
            .name("lumify-audio".into())
            .spawn(move || run_audio_thread(rx, snap_clone, initial_volume))
            .expect("spawn lumify-audio thread");

        Self { tx, snapshot }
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

    pub fn acknowledge_finished(&self) {
        if let Ok(mut g) = self.snapshot.lock() {
            g.track_finished = false;
        }
    }
}

fn run_audio_thread(
    rx: mpsc::Receiver<AudioCommand>,
    snapshot: Arc<Mutex<AudioSnapshot>>,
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
        p.set_volume(initial_volume.clamp(0.0, 1.0));
    }

    let mut has_active_track = false;
    let mut current_duration_ms: u64 = 0;
    let mut current_volume: f32 = initial_volume.clamp(0.0, 1.0);
    let mut fallback_clock: Option<Instant> = None;
    let mut fallback_offset_ms: u64 = 0;
    let mut fallback_paused = false;

    loop {
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(cmd) => match cmd {
                AudioCommand::PlayUri { uri, duration_ms } => {
                    current_duration_ms = duration_ms;
                    if let Ok(mut s) = snapshot.lock() {
                        s.last_error = None;
                        s.track_finished = false;
                        s.duration_ms = duration_ms;
                        s.position_ms = 0;
                    }

                    if let Some(p) = &player {
                        p.stop();
                        p.set_volume(current_volume);
                        if uri == DEMO_SOUNDCHECK_URI {
                            let wav = synthesize_ambient_demo_wav();
                            match Decoder::new_wav(Cursor::new(wav)) {
                                Ok(source) => {
                                    p.append(source);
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
                                        p.append(source);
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
                    fallback_clock = None;
                    fallback_offset_ms = 0;
                    fallback_paused = false;
                }
                AudioCommand::Seek(pos) => {
                    if let Some(p) = &player {
                        if let Err(e) = p.try_seek(pos) {
                            warn!("Seek failed: {e}");
                        }
                    } else {
                        fallback_offset_ms = pos.as_millis() as u64;
                        if !fallback_paused {
                            fallback_clock = Some(Instant::now());
                        }
                    }
                }
                AudioCommand::SetVolume(vol) => {
                    current_volume = vol.clamp(0.0, 1.0);
                    if let Some(p) = &player {
                        p.set_volume(current_volume);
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
                (PlaybackStatus::Stopped, current_duration_ms, true)
            } else if p.is_paused() {
                (PlaybackStatus::Paused, p.get_pos().as_millis() as u64, false)
            } else {
                (PlaybackStatus::Playing, p.get_pos().as_millis() as u64, false)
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

        let energy = if status == PlaybackStatus::Playing {
            let t = pos_ms as f32 * 0.001;
            let pulse = (t * 2.4).sin().abs() * 0.55
                + (t * 5.1 + 0.8).sin().abs() * 0.30
                + (t * 1.1).cos().abs() * 0.15;
            (pulse * current_volume).clamp(0.05, 1.0)
        } else {
            0.0
        };

        if let Ok(mut s) = snapshot.lock() {
            s.status = status;
            s.position_ms = pos_ms;
            s.duration_ms = current_duration_ms;
            s.volume = current_volume;
            s.energy = energy;
            if finished {
                s.track_finished = true;
            }
        }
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
        let decoder = Decoder::new_wav(Cursor::new(wav));
        assert!(decoder.is_ok(), "synthesized WAV should decode cleanly");
    }
}
