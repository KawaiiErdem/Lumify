//! Core state, background Tokio runtime, audio playback, lyrics, cloud sync,
//! Jam & Blend live rooms, deep links, and Yearly Jan–Nov Wrapped telemetry
//! for Lumify Android (Phone & Tablet).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use egui::{ColorImage, TextureHandle, TextureOptions};
use lumify_audio::AudioEngine;
use lumify_core::{
    AppSettings, ListeningEvent, LumifyDeepLink, LumifyStore, MIN_WRAPPED_LISTEN_MS,
    PlaybackStatus, Playlist, ProviderKind, RepeatMode, ShuffleMode, SyncedLyricLine, Track,
    YearlyWrappedStats, build_month_rollups, compute_wrapped_stats, current_utc_ymdh,
    detect_track_language, parse_lumify_link,
};
use lumify_i18n::Language;
use lumify_lyrics::{active_line_at, fetch_lyrics_smart, translate_lyrics};
use lumify_providers::{
    BlendSession, CloudSyncPayload, DISCOVER_CATEGORIES, JamSession, SpotifyApiAlbum,
    SupabaseAuthResult, SyncedTrackMeta, build_recommendation_queries, complete_mobile_pkce_oauth,
    create_blend_session, create_jam_session, delete_jam_session, effective_supabase_config,
    ensure_fresh_session, fetch_and_cache_cover, fetch_universal_album_tracks, join_blend_session,
    join_jam_session, merge_sync_payload, poll_jam_session, pull_cloud_sync_state,
    push_cloud_sync_state, resolve_and_cache_audio_pure_rust, search_albums_universal,
    search_online, sign_out_supabase, start_mobile_pkce_oauth, update_jam_state,
    upsert_cloud_profile, validate_username,
};
use lumify_theme::{MaterialScheme, Spring, SpringConfig, ThemeConfig, ThemeStyle};

use crate::bridge::{
    MediaCommand, app_data_dir, apply_orientation_lock, drain_deeplinks, drain_media_commands,
    open_external_url, update_native_media_session,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobileTab {
    Home,
    Discover,
    Library,
    Appearance,
    Settings,
}

impl MobileTab {
    pub fn desktop_rail_index(self) -> usize {
        match self {
            MobileTab::Home => 0,
            MobileTab::Discover => 1,
            MobileTab::Library => 2,
            MobileTab::Appearance => 3,
            MobileTab::Settings => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibrarySection {
    Playlists,
    Liked,
    Downloads,
    Albums,
}

pub enum AsyncEvent {
    RecommendationsLoaded(Vec<Track>),
    DiscoverLoaded(Vec<Track>),
    SearchResults(Vec<Track>),
    AlbumsSearched(Vec<SpotifyApiAlbum>),
    AlbumTracksOpened(Result<(String, Vec<Track>), String>),
    PlayDeepLinkResolved(Option<Track>, u64),
    AudioReady {
        seq: u64,
        track: Track,
        result: Result<PathBuf, String>,
    },
    CoverLoaded {
        track_id: String,
        rgba: Vec<u8>,
        w: u32,
        h: u32,
        blur_rgba: Vec<u8>,
        bw: u32,
        bh: u32,
    },
    LyricsLoaded {
        track_id: String,
        lines: Vec<SyncedLyricLine>,
    },
    LyricsTranslated(Vec<String>),
    AuthFinished(Result<SupabaseAuthResult, String>),
    CloudSyncPulled(Result<(String, Option<String>, u64, Option<CloudSyncPayload>), String>),
    CloudSyncPushed(Result<(), String>),
    ProfileSaved(Result<(), String>),
    JamCreated(Result<JamSession, String>),
    JamJoined(Result<JamSession, String>),
    JamPolled(Result<Option<JamSession>, String>),
    BlendCreated(Result<BlendSession, String>),
    BlendJoined(Result<BlendSession, String>),
}

pub struct LumifyMobileApp {
    pub rt: tokio::runtime::Runtime,
    pub tx: Sender<AsyncEvent>,
    pub rx: Receiver<AsyncEvent>,

    pub store: Option<LumifyStore>,
    pub settings: AppSettings,
    pub theme_cfg: ThemeConfig,
    pub active_scheme: MaterialScheme,
    pub target_scheme: MaterialScheme,
    pub language: Language,

    pub active_tab: MobileTab,
    pub prev_tab: Option<MobileTab>,
    pub tab_transition: f32,
    pub library_section: LibrarySection,
    pub selected_playlist_id: Option<String>,
    pub appearance_subtab: usize, // 0: Stil, 1: Renkler, 2: Blur, 3: Yazı Tipi
    pub settings_subtab: usize,   // 0: Ekolayzır, 1: Platformlar, 2: Sözler, 3: Performans, 4: Dil
    pub lyrics_panel_open: bool,
    pub logo_clicks: u8,
    pub logo_angle: Spring,
    pub nav_pill_y: Spring,
    pub lumiya_modal_open: bool,
    pub create_pl_open: bool,
    pub create_pl_input: String,
    pub pre_mute_volume: f32,
    pub profile_fade: Spring,
    pub jam_fade: Spring,
    pub lumiya_fade: Spring,
    pub create_pl_fade: Spring,
    pub last_visual_style: ThemeStyle,
    pub visuals_initialized: bool,

    // Fullscreen & Now Playing transitions + Orientation blur veil
    pub now_playing_open: bool,
    pub fullscreen_lyrics: bool,
    pub fs_sync_open: bool,
    pub fs_font_size: f32,
    pub last_was_landscape: Option<bool>,
    pub last_orientation_allow: Option<bool>,
    pub rotation_veil: f32,
    pub sheet_veil: f32,

    // Modals
    pub profile_modal_open: bool,
    pub profile_username_input: String,
    pub profile_display_input: String,
    pub profile_status: Option<String>,
    pub pending_oauth_verifier: Option<(String, String)>, // (provider, verifier)
    pub cloud_sync_busy: bool,

    pub jam_modal_open: bool,
    pub jam_modal_tab: usize, // 0 = Jam, 1 = Blend
    pub jam_input: String,
    pub blend_input: String,
    pub jam_status: Option<String>,
    pub jam_busy: bool,
    pub active_jam: Option<JamSession>,
    pub is_jam_host: bool,
    pub last_jam_sync: Instant,
    pub active_blend: Option<BlendSession>,
    pub pending_deeplink: Option<String>,

    pub wrapped_modal_open: bool,
    pub wrapped_slide: usize,
    pub wrapped_stats: YearlyWrappedStats,
    pub listen_accum_ms: u64,

    // Search & Library
    pub search_query: String,
    pub searching: bool,
    pub search_results: Vec<Track>,
    pub search_albums: Vec<SpotifyApiAlbum>,
    pub pending_seek_ms: Option<u64>,
    pub recommended: Vec<Track>,
    pub discover_category_idx: usize,
    pub discover_tracks: Vec<Track>,
    pub tracks: Vec<Track>,
    pub liked_ids: Vec<String>,
    pub playlists: Vec<Playlist>,

    // Audio & Lyrics
    pub audio: AudioEngine,
    pub queue: Vec<Track>,
    pub current_idx: Option<usize>,
    pub play_seq: u64,
    pub playback_status: PlaybackStatus,
    pub position_ms: u64,
    pub smooth_pos_secs: f32,
    pub duration_ms: u64,
    pub shuffle_mode: ShuffleMode,
    pub repeat_mode: RepeatMode,
    pub resolving_track: bool,

    pub lyrics: Vec<SyncedLyricLine>,
    pub translated_lyrics: Vec<String>,
    pub active_lyric_idx: Option<usize>,

    // Textures & Animation Springs
    pub cover_textures: HashMap<String, TextureHandle>,
    pub blur_textures: HashMap<String, TextureHandle>,
    pub google_icon_tex: Option<TextureHandle>,
    pub discord_icon_tex: Option<TextureHandle>,
    pub bass_spring: Spring,
    pub mid_spring: Spring,
    pub treble_spring: Spring,
    pub time_secs: f32,
    pub last_frame: Instant,
    pub notice: Option<String>,
}

impl LumifyMobileApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        crate::theme_ui::install_lumify_fonts(&cc.egui_ctx);
        let (google_icon_tex, discord_icon_tex) =
            crate::theme_ui::load_brand_icon_textures(&cc.egui_ctx);
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("Lumify tokio runtime");
        let (tx, rx) = mpsc::channel();

        let data_dir = app_data_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        let store = LumifyStore::open_path(data_dir.join("lumify.db")).ok();

        let settings = store
            .as_ref()
            .and_then(|s| s.load_settings().ok())
            .unwrap_or_default();
        let theme_cfg = store
            .as_ref()
            .and_then(|s| s.load_kv("theme_config_toml").ok().flatten())
            .and_then(|raw| ThemeConfig::from_toml(&raw).ok())
            .unwrap_or_default();
        let scheme = theme_cfg.scheme();
        let language = Language::from_code(&settings.language);
        let tracks = store
            .as_ref()
            .and_then(|s| s.list_tracks().ok())
            .unwrap_or_default();
        let liked_ids = store
            .as_ref()
            .and_then(|s| s.list_liked_ids().ok())
            .unwrap_or_default();
        let playlists = store
            .as_ref()
            .and_then(|s| s.list_playlists().ok())
            .unwrap_or_default();

        let (cur_year, cur_month, _, _) = current_utc_ymdh();
        let wrapped_stats = {
            let evs = store
                .as_ref()
                .and_then(|s| s.list_listening_events_for_year(cur_year).ok())
                .unwrap_or_default();
            let remote = store
                .as_ref()
                .map(|s| s.load_remote_wrapped_rollups())
                .unwrap_or_default();
            compute_wrapped_stats(cur_year, &evs, &remote, cur_month)
        };

        let audio = AudioEngine::spawn_with_eq(settings.volume, settings.eq.clone());

        let top_artists = store
            .as_ref()
            .and_then(|s| s.top_artists(4).ok())
            .unwrap_or_default();
        let rec_q = build_recommendation_queries(&top_artists, None)
            .into_iter()
            .next()
            .unwrap_or_else(|| "chill indie sakura official audio".to_string());

        let tx_rec = tx.clone();
        rt.spawn(async move {
            if let Ok(found) = search_online(ProviderKind::YouTubeMusic, &rec_q, 14).await {
                let _ = tx_rec.send(AsyncEvent::RecommendationsLoaded(found));
            }
        });

        let tx_disc = tx.clone();
        if let Some(first_cat) = DISCOVER_CATEGORIES.first() {
            let cat_q = first_cat.query.to_string();
            let cat_prov = first_cat.provider;
            rt.spawn(async move {
                if let Ok(found) = search_online(cat_prov, &cat_q, 12).await {
                    let _ = tx_disc.send(AsyncEvent::DiscoverLoaded(found));
                }
            });
        }

        let initial_style = theme_cfg.style;
        let mut app = Self {
            rt,
            tx,
            rx,
            store,
            profile_username_input: settings.profile.username.clone(),
            profile_display_input: settings.profile.display_name.clone(),
            settings,
            theme_cfg,
            active_scheme: scheme,
            target_scheme: scheme,
            language,
            active_tab: MobileTab::Home,
            prev_tab: None,
            tab_transition: 1.0,
            library_section: LibrarySection::Playlists,
            selected_playlist_id: None,
            appearance_subtab: 0,
            settings_subtab: 0,
            lyrics_panel_open: true,
            logo_clicks: 0,
            logo_angle: Spring::new(0.0, SpringConfig::FLUID),
            nav_pill_y: Spring::new(0.0, SpringConfig::BOUNCY),
            lumiya_modal_open: false,
            create_pl_open: false,
            create_pl_input: String::new(),
            pre_mute_volume: 0.85,
            profile_fade: Spring::new(0.0, SpringConfig::SNAPPY),
            jam_fade: Spring::new(0.0, SpringConfig::SNAPPY),
            lumiya_fade: Spring::new(0.0, SpringConfig::SNAPPY),
            create_pl_fade: Spring::new(0.0, SpringConfig::SNAPPY),
            last_visual_style: initial_style,
            visuals_initialized: false,
            now_playing_open: false,
            fullscreen_lyrics: false,
            fs_sync_open: false,
            fs_font_size: 23.0,
            last_was_landscape: None,
            last_orientation_allow: None,
            rotation_veil: 0.0,
            sheet_veil: 0.0,
            profile_modal_open: false,
            profile_status: None,
            pending_oauth_verifier: None,
            cloud_sync_busy: false,
            jam_modal_open: false,
            jam_modal_tab: 0,
            jam_input: String::new(),
            blend_input: String::new(),
            jam_status: None,
            jam_busy: false,
            active_jam: None,
            is_jam_host: false,
            last_jam_sync: Instant::now(),
            active_blend: None,
            pending_deeplink: None,
            wrapped_modal_open: false,
            wrapped_slide: 0,
            wrapped_stats,
            listen_accum_ms: 0,
            search_query: String::new(),
            searching: false,
            search_results: Vec::new(),
            search_albums: Vec::new(),
            pending_seek_ms: None,
            recommended: Vec::new(),
            discover_category_idx: 0,
            discover_tracks: Vec::new(),
            tracks,
            liked_ids,
            playlists,
            audio,
            queue: Vec::new(),
            current_idx: None,
            play_seq: 0,
            playback_status: PlaybackStatus::Stopped,
            position_ms: 0,
            smooth_pos_secs: 0.0,
            duration_ms: 0,
            shuffle_mode: ShuffleMode::Off,
            repeat_mode: RepeatMode::Off,
            resolving_track: false,
            lyrics: Vec::new(),
            translated_lyrics: Vec::new(),
            active_lyric_idx: None,
            cover_textures: HashMap::new(),
            blur_textures: HashMap::new(),
            google_icon_tex,
            discord_icon_tex,
            bass_spring: Spring::new(0.0, SpringConfig::SNAPPY),
            mid_spring: Spring::new(0.0, SpringConfig::SNAPPY),
            treble_spring: Spring::new(0.0, SpringConfig::SNAPPY),
            time_secs: 0.0,
            last_frame: Instant::now(),
            notice: None,
        };

        let initial_tracks: Vec<Track> = app.tracks.iter().take(12).cloned().collect();
        for t in &initial_tracks {
            app.ensure_cover_loaded(t);
        }

        if app.settings.profile.signed_in && app.settings.profile.user_id.is_some() {
            app.trigger_cloud_sync();
        }
        app
    }

    pub fn is_tr(&self) -> bool {
        self.settings.language.starts_with("tr")
    }

    pub fn l<'a>(&self, tr: &'a str, en: &'a str) -> &'a str {
        if self.is_tr() { tr } else { en }
    }

    /// Switches active tab with Desktop's exact Waterfall ("Şelale") cascade & spring pill glide!
    pub fn select_tab(&mut self, next: MobileTab) {
        if self.active_tab != next {
            self.prev_tab = Some(self.active_tab);
            self.active_tab = next;
            self.tab_transition = 0.0;
        }
        self.nav_pill_y
            .set_target(next.desktop_rail_index() as f32 * 54.0);
    }

    /// Exact Desktop Waterfall ("Şelale") per-row motion `(offset_x, opacity)`:
    /// Outgoing phase (< 0.38) cascades right (+115px) & fades out;
    /// Incoming phase (>= 0.38) glides in from left (-90px -> 0) & fades in!
    pub fn waterfall_motion(&self, row_idx: usize) -> (f32, f32) {
        if !self.theme_cfg.waterfall_transitions || self.prev_tab.is_none() {
            return (0.0, 1.0);
        }
        let clamped_idx = row_idx.min(14) as f32;
        let t = self.tab_transition;
        if t < 0.38 {
            let delay = clamped_idx * 0.013;
            let local = ((t - delay) / 0.22).clamp(0.0, 1.0);
            let ease = local * local * (3.0 - 2.0 * local);
            (ease * 115.0, (1.0 - ease).clamp(0.0, 1.0))
        } else {
            let delay = clamped_idx * 0.017;
            let local = (((t - 0.38) - delay) / 0.34).clamp(0.0, 1.0);
            let inv = 1.0 - local;
            let ease = inv * inv * inv;
            (-ease * 90.0, local.sqrt().clamp(0.0, 1.0))
        }
    }

    pub fn display_tab(&self) -> MobileTab {
        if let Some(prev) = self.prev_tab
            && self.theme_cfg.waterfall_transitions
            && self.tab_transition < 0.38
        {
            prev
        } else {
            self.active_tab
        }
    }

    pub fn refresh_recommendations(&mut self) {
        let top_artists = self
            .store
            .as_ref()
            .and_then(|s| s.top_artists(4).ok())
            .unwrap_or_default();
        let rec_q = build_recommendation_queries(&top_artists, None)
            .into_iter()
            .next()
            .unwrap_or_else(|| "indie chill synthwave official audio".to_string());
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            if let Ok(found) = search_online(ProviderKind::YouTubeMusic, &rec_q, 14).await {
                let _ = tx.send(AsyncEvent::RecommendationsLoaded(found));
            }
        });
    }

    pub fn load_discover_category(&mut self, idx: usize) {
        self.discover_category_idx = idx;
        if let Some(cat) = DISCOVER_CATEGORIES.get(idx) {
            self.searching = true;
            let q = cat.query.to_string();
            let prov = cat.provider;
            let tx = self.tx.clone();
            self.rt.spawn(async move {
                if let Ok(found) = search_online(prov, &q, 14).await {
                    let _ = tx.send(AsyncEvent::DiscoverLoaded(found));
                }
            });
        }
    }

    pub fn create_playlist(&mut self) {
        let name = self.create_pl_input.trim().to_string();
        if name.is_empty() {
            return;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let pl = Playlist {
            id: format!("pl_{now}"),
            name,
            description: String::new(),
            track_ids: Vec::new(),
            cover_path: None,
        };
        if let Some(st) = self.store.as_mut() {
            let _ = st.upsert_playlist(&pl);
        }
        self.playlists.insert(0, pl.clone());
        self.selected_playlist_id = Some(pl.id);
        self.library_section = LibrarySection::Playlists;
        self.create_pl_input.clear();
        self.create_pl_open = false;
        if self.settings.profile.signed_in {
            self.push_cloud_sync();
        }
    }

    /// True whenever any animation, spring, waterfall transition, modal fade, or audio is active
    /// so Android locks to smooth 60-120 FPS (NEVER 4 FPS stutter!).
    pub fn needs_continuous_repaint(&self) -> bool {
        let color_delta = (self.active_scheme.primary.r - self.target_scheme.primary.r).abs()
            + (self.active_scheme.background.r - self.target_scheme.background.r).abs()
            + (self.active_scheme.surface_container.b - self.target_scheme.surface_container.b).abs();
        self.playback_status == PlaybackStatus::Playing
            || self.playback_status == PlaybackStatus::Buffering
            || self.prev_tab.is_some()
            || self.tab_transition < 0.999
            || !self.nav_pill_y.is_settled()
            || !self.logo_angle.is_settled()
            || !self.profile_fade.is_settled()
            || !self.jam_fade.is_settled()
            || !self.lumiya_fade.is_settled()
            || !self.create_pl_fade.is_settled()
            || !self.bass_spring.is_settled()
            || color_delta > 0.004
            || self.rotation_veil > 0.0
            || self.sheet_veil > 0.0
            || self.theme_cfg.sakura_petals
            || self.theme_cfg.style == ThemeStyle::SakuraBlossom
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.current_idx.and_then(|i| self.queue.get(i))
    }

    pub fn effective_lyric_ms(&self) -> u64 {
        let track_off = self
            .current_track()
            .and_then(|t| self.settings.lyrics_track_offsets_ms.get(&t.id).copied())
            .unwrap_or(0);
        let total_off = self.settings.lyrics_offset_ms + track_off;
        ((self.smooth_pos_secs * 1000.0) as i64 + i64::from(total_off)).max(0) as u64
    }

    pub fn persist_all(&self) {
        if let Some(st) = &self.store {
            let _ = st.save_settings(&self.settings);
            if let Ok(toml) = self.theme_cfg.to_toml() {
                let _ = st.save_kv("theme_config_toml", &toml);
            }
        }
    }

    pub fn play_track(&mut self, track: Track, context_queue: Option<Vec<Track>>) {
        self.flush_listening_telemetry(false);
        if let Some(q) = context_queue {
            self.queue = q;
        }
        let idx = if let Some(pos) = self.queue.iter().position(|t| t.id == track.id) {
            pos
        } else {
            self.queue.insert(0, track.clone());
            0
        };
        self.current_idx = Some(idx);
        self.play_seq = self.play_seq.wrapping_add(1);
        let seq = self.play_seq;
        self.duration_ms = track.duration_ms;
        self.position_ms = 0;
        self.smooth_pos_secs = 0.0;
        self.playback_status = PlaybackStatus::Buffering;
        self.resolving_track = true;
        self.lyrics.clear();
        self.translated_lyrics.clear();
        self.active_lyric_idx = None;
        self.audio.stop();

        update_native_media_session(&track.title, &track.artist, true);
        if let Some(st) = self.store.as_mut() {
            let _ = st.upsert_tracks(&[track.clone()]);
            let _ = st.record_play(&track);
        }
        if !self.tracks.iter().any(|t| t.id == track.id) {
            self.tracks.insert(0, track.clone());
        }

        // 1. Pure-Rust audio resolution & caching (zero yt-dlp needed on Android!)
        let tx_aud = self.tx.clone();
        let tr_aud = track.clone();
        let cache_dir = app_data_dir().join("cache");
        self.rt.spawn(async move {
            let res = resolve_and_cache_audio_pure_rust(&tr_aud, &cache_dir)
                .await
                .map_err(|e| format!("{e}"));
            let _ = tx_aud.send(AsyncEvent::AudioReady {
                seq,
                track: tr_aud,
                result: res,
            });
        });

        // 2. Fetch synced word-level lyrics
        let tx_lyr = self.tx.clone();
        let tr_lyr = track.clone();
        let api_key = self.settings.better_lyrics_api_key.clone();
        let lyr_cache_dir = app_data_dir().join("cache").join("lyrics");
        self.rt.spawn(async move {
            if let Ok(lines) = fetch_lyrics_smart(
                &tr_lyr.title,
                &tr_lyr.artist,
                &tr_lyr.album,
                tr_lyr.duration_ms,
                Some(lyr_cache_dir.as_path()),
                if api_key.trim().is_empty() {
                    None
                } else {
                    Some(api_key.as_str())
                },
            )
            .await
                && !lines.is_empty()
            {
                let _ = tx_lyr.send(AsyncEvent::LyricsLoaded {
                    track_id: tr_lyr.id,
                    lines,
                });
            }
        });

        // 3. Ensure crisp + blurred album cover textures
        self.ensure_cover_loaded(&track);
    }

    pub fn ensure_cover_loaded(&mut self, track: &Track) {
        if self.cover_textures.contains_key(&track.id) {
            return;
        }
        let Some(url) = track.cover_url.clone() else {
            return;
        };
        let tx = self.tx.clone();
        let tid = track.id.clone();
        let cover_dir = app_data_dir().join("cache").join("covers");
        self.rt.spawn(async move {
            if let Ok(path) = fetch_and_cache_cover(&url, &tid, &cover_dir).await
                && let Ok(img) = image::open(&path)
            {
                let crisp = img.resize_to_fill(360, 360, image::imageops::FilterType::Triangle);
                let blurred = img.blur(18.0).resize_to_fill(160, 160, image::imageops::FilterType::Triangle);
                let rgba = crisp.to_rgba8();
                let b_rgba = blurred.to_rgba8();
                let _ = tx.send(AsyncEvent::CoverLoaded {
                    track_id: tid,
                    w: rgba.width(),
                    h: rgba.height(),
                    rgba: rgba.into_raw(),
                    bw: b_rgba.width(),
                    bh: b_rgba.height(),
                    blur_rgba: b_rgba.into_raw(),
                });
            }
        });
    }

    pub fn toggle_play_pause(&mut self) {
        match self.playback_status {
            PlaybackStatus::Playing => {
                self.flush_listening_telemetry(false);
                self.audio.pause();
                self.playback_status = PlaybackStatus::Paused;
                if let Some(t) = self.current_track() {
                    update_native_media_session(&t.title, &t.artist, false);
                }
            }
            PlaybackStatus::Paused => {
                self.audio.resume();
                self.playback_status = PlaybackStatus::Playing;
                if let Some(t) = self.current_track() {
                    update_native_media_session(&t.title, &t.artist, true);
                }
            }
            _ => {
                if let Some(t) = self.current_track().cloned().or_else(|| self.recommended.first().cloned()) {
                    self.play_track(t, None);
                }
            }
        }
    }

    pub fn next_track(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        let next = match self.current_idx {
            Some(i) => (i + 1) % self.queue.len(),
            None => 0,
        };
        if let Some(t) = self.queue.get(next).cloned() {
            self.play_track(t, None);
        }
    }

    pub fn prev_track(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        let prev = match self.current_idx {
            Some(i) => (i + self.queue.len() - 1) % self.queue.len(),
            None => 0,
        };
        if let Some(t) = self.queue.get(prev).cloned() {
            self.play_track(t, None);
        }
    }

    pub fn seek_to_ratio(&mut self, ratio: f32) {
        if self.duration_ms == 0 {
            return;
        }
        let target_ms = (self.duration_ms as f32 * ratio.clamp(0.0, 1.0)) as u64;
        self.position_ms = target_ms;
        self.smooth_pos_secs = target_ms as f32 / 1000.0;
        self.audio.seek(Duration::from_millis(target_ms));
    }

    pub fn toggle_like(&mut self, track: &Track) {
        if let Some(st) = &self.store
            && let Ok(now_liked) = st.toggle_like(&track.id)
        {
            if now_liked {
                if !self.liked_ids.contains(&track.id) {
                    self.liked_ids.insert(0, track.id.clone());
                }
            } else {
                self.liked_ids.retain(|id| id != &track.id);
            }
        }
    }

    pub fn trigger_search(&mut self) {
        let q = self.search_query.trim().to_string();
        if q.is_empty() {
            self.search_results.clear();
            self.search_albums.clear();
            return;
        }
        self.searching = true;
        let tx = self.tx.clone();
        let q_alb = q.clone();
        let tx_alb = self.tx.clone();
        self.rt.spawn(async move {
            if let Ok(res) = search_online(ProviderKind::YouTubeMusic, &q, 16).await {
                let _ = tx.send(AsyncEvent::SearchResults(res));
            }
        });
        self.rt.spawn(async move {
            let albs = search_albums_universal(&q_alb, 12, None).await;
            let _ = tx_alb.send(AsyncEvent::AlbumsSearched(albs));
        });
    }

    pub fn open_online_album(&mut self, album_id: String) {
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = fetch_universal_album_tracks(&album_id, None)
                .await
                .map(|(name, _, trs)| (name, trs))
                .map_err(|e| format!("{e}"));
            let _ = tx.send(AsyncEvent::AlbumTracksOpened(res));
        });
    }

    pub fn ensure_cover_url_loaded(&mut self, key: &str, url: Option<&str>) {
        if self.cover_textures.contains_key(key) {
            return;
        }
        let Some(u) = url.map(str::to_string) else {
            return;
        };
        let tx = self.tx.clone();
        let kid = key.to_string();
        let cover_dir = app_data_dir().join("cache").join("covers");
        self.rt.spawn(async move {
            if let Ok(path) = fetch_and_cache_cover(&u, &kid, &cover_dir).await
                && let Ok(img) = image::open(&path)
            {
                let crisp = img.resize_to_fill(320, 320, image::imageops::FilterType::Triangle);
                let rgba = crisp.to_rgba8();
                let _ = tx.send(AsyncEvent::CoverLoaded {
                    track_id: kid,
                    w: rgba.width(),
                    h: rgba.height(),
                    rgba: rgba.into_raw(),
                    bw: 1,
                    bh: 1,
                    blur_rgba: vec![0, 0, 0, 255],
                });
            }
        });
    }

    pub fn start_mobile_oauth(&mut self, provider: &str) {
        let (sb_url, _) =
            effective_supabase_config(&self.settings.supabase_url, &self.settings.supabase_anon_key);
        match start_mobile_pkce_oauth(&sb_url, provider) {
            Ok((url, verifier)) => {
                // Persist PKCE verifier to SQLite so OAuth survives even if Android reclaims RAM while browser is open!
                if let Some(st) = &self.store {
                    let _ = st.save_kv("pending_oauth_pkce", &format!("{provider}|{verifier}"));
                }
                self.pending_oauth_verifier = Some((provider.to_string(), verifier));
                if open_external_url(&url) {
                    self.profile_status = Some(
                        self.l(
                            "Tarayıcıda giriş açıldı — onay sonrası Lumify'a otomatik dönecek.",
                            "Sign-in opened in browser — returning to Lumify automatically.",
                        )
                        .to_string(),
                    );
                } else {
                    self.profile_status = Some(
                        self.l(
                            "Tarayıcı açılamadı! Lütfen varsayılan bir tarayıcı (Chrome vb.) yüklü olduğundan emin ol.",
                            "Could not open browser! Please verify a default browser (e.g. Chrome) is installed.",
                        )
                        .to_string(),
                    );
                }
            }
            Err(e) => {
                self.profile_status = Some(format!("{e}"));
            }
        }
    }

    pub fn trigger_cloud_sync(&mut self) {
        if self.cloud_sync_busy || !self.settings.profile.signed_in {
            return;
        }
        let Some(uid) = self.settings.profile.user_id.clone() else {
            return;
        };
        let (sb_url, sb_key) =
            effective_supabase_config(&self.settings.supabase_url, &self.settings.supabase_anon_key);
        let at = self
            .settings
            .profile
            .access_token
            .clone()
            .unwrap_or_default();
        let rt_tok = self.settings.profile.refresh_token.clone();
        let exp = self.settings.profile.token_expires_at;
        self.cloud_sync_busy = true;
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = async {
                let (fresh_at, fresh_rt, new_exp) =
                    ensure_fresh_session(&sb_url, &sb_key, &at, rt_tok.as_deref(), exp)
                        .await
                        .map_err(|e| format!("{e}"))?;
                let remote = pull_cloud_sync_state(&sb_url, &sb_key, &fresh_at, &uid)
                    .await
                    .map_err(|e| format!("{e}"))?;
                Ok((fresh_at, fresh_rt, new_exp, remote))
            }
            .await;
            let _ = tx.send(AsyncEvent::CloudSyncPulled(res));
        });
    }

    pub fn push_cloud_sync(&mut self) {
        let Some(uid) = self.settings.profile.user_id.clone() else {
            return;
        };
        let (sb_url, sb_key) =
            effective_supabase_config(&self.settings.supabase_url, &self.settings.supabase_anon_key);
        let at = self
            .settings
            .profile
            .access_token
            .clone()
            .unwrap_or_default();
        let (cur_year, _, _, _) = current_utc_ymdh();
        let rollups = self
            .store
            .as_ref()
            .and_then(|s| s.list_listening_events_for_year(cur_year).ok())
            .map(|evs| build_month_rollups(cur_year, &evs))
            .unwrap_or_default();
        let payload = CloudSyncPayload {
            liked_track_ids: self.liked_ids.clone(),
            playlists: self.playlists.clone(),
            tracks: self.tracks.iter().map(SyncedTrackMeta::from).collect(),
            playlists_json: String::new(),
            theme_toml: self.theme_cfg.to_toml().unwrap_or_default(),
            language: self.settings.language.clone(),
            lyrics_offset_ms: self.settings.lyrics_offset_ms,
            lyrics_track_offsets_ms: self.settings.lyrics_track_offsets_ms.clone(),
            wrapped_rollups: rollups,
            updated_at_epoch: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        };
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = push_cloud_sync_state(&sb_url, &sb_key, &at, &uid, &payload)
                .await
                .map_err(|e| format!("{e}"));
            let _ = tx.send(AsyncEvent::CloudSyncPushed(res));
        });
    }

    pub fn handle_deeplink(&mut self, raw: String) {
        match parse_lumify_link(&raw) {
            Some(LumifyDeepLink::AuthCallback(cb_url)) => {
                let pending = self.pending_oauth_verifier.take().or_else(|| {
                    self.store
                        .as_ref()
                        .and_then(|st| st.load_kv("pending_oauth_pkce").ok().flatten())
                        .and_then(|raw| {
                            let (p, v) = raw.split_once('|')?;
                            Some((p.to_string(), v.to_string()))
                        })
                });
                if let Some((provider, verifier)) = pending {
                    if let Some(st) = &self.store {
                        let _ = st.save_kv("pending_oauth_pkce", "");
                    }
                    self.profile_modal_open = true;
                    self.profile_status = Some(
                        self.l("Oturum doğrulanıyor...", "Verifying sign-in...")
                            .to_string(),
                    );
                    let (sb_url, sb_key) = effective_supabase_config(
                        &self.settings.supabase_url,
                        &self.settings.supabase_anon_key,
                    );
                    let lu = self.settings.profile.username.clone();
                    let ld = self.settings.profile.display_name.clone();
                    let tx = self.tx.clone();
                    self.rt.spawn(async move {
                        let res = complete_mobile_pkce_oauth(
                            &sb_url, &sb_key, &provider, &cb_url, &verifier, &lu, &ld,
                        )
                        .await
                        .map_err(|e| format!("{e}"));
                        let _ = tx.send(AsyncEvent::AuthFinished(res));
                    });
                }
            }
            Some(LumifyDeepLink::Jam(code)) => {
                self.jam_modal_open = true;
                self.jam_modal_tab = 0;
                self.jam_input = format!("lumify://jam/{code}");
                if self.settings.profile.signed_in {
                    self.join_jam();
                } else {
                    self.pending_deeplink = Some(raw);
                    self.jam_status = Some(
                        self.l(
                            "Jam linki algılandı! Katılmak için Profil'den giriş yap.",
                            "Jam link detected! Sign in via Profile to join.",
                        )
                        .to_string(),
                    );
                }
            }
            Some(LumifyDeepLink::Blend(code)) => {
                self.jam_modal_open = true;
                self.jam_modal_tab = 1;
                self.blend_input = format!("lumify://blend/{code}");
                if self.settings.profile.signed_in {
                    self.join_blend();
                } else {
                    self.pending_deeplink = Some(raw);
                    self.jam_status = Some(
                        self.l(
                            "Blend linki algılandı! Birleştirmek için Profil'den giriş yap.",
                            "Blend link detected! Sign in via Profile to blend.",
                        )
                        .to_string(),
                    );
                }
            }
            Some(LumifyDeepLink::Play {
                title,
                artist,
                uri,
                pos_secs,
            }) => {
                let q = format!("{} {}", artist.trim(), title.trim())
                    .trim()
                    .to_string();
                if !q.is_empty() {
                    let tx = self.tx.clone();
                    self.rt.spawn(async move {
                        let found = search_online(ProviderKind::YouTubeMusic, &q, 1)
                            .await
                            .ok()
                            .and_then(|v| v.into_iter().next())
                            .or_else(|| {
                                if !uri.is_empty() {
                                    Some(Track {
                                        id: format!("dl:{}", title.to_lowercase()),
                                        provider: ProviderKind::YouTubeMusic,
                                        title,
                                        artist,
                                        album: String::new(),
                                        duration_ms: 0,
                                        source_uri: uri,
                                        cover_path: None,
                                        cover_url: None,
                                        is_downloaded: false,
                                        has_video: false,
                                    })
                                } else {
                                    None
                                }
                            });
                        let _ = tx.send(AsyncEvent::PlayDeepLinkResolved(found, pos_secs));
                    });
                }
            }
            None => {}
        }
    }

    pub fn start_jam(&mut self) {
        if self.jam_busy || !self.settings.profile.signed_in {
            self.jam_status = Some(
                self.l("Jam için önce Profil'den giriş yap.", "Sign in first to start a Jam.")
                    .to_string(),
            );
            return;
        }
        let Some(uid) = self.settings.profile.user_id.clone() else {
            return;
        };
        let host_name = if !self.settings.profile.display_name.is_empty() {
            self.settings.profile.display_name.clone()
        } else {
            self.settings.profile.username.clone()
        };
        let (sb_url, sb_key) =
            effective_supabase_config(&self.settings.supabase_url, &self.settings.supabase_anon_key);
        let at = self.settings.profile.access_token.clone().unwrap_or_default();
        let tr = self.current_track().cloned();
        let pos = self.position_ms;
        let playing = self.playback_status == PlaybackStatus::Playing;
        self.jam_busy = true;
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = create_jam_session(
                &sb_url,
                &sb_key,
                &at,
                &uid,
                &host_name,
                tr.as_ref(),
                pos,
                playing,
            )
            .await
            .map_err(|e| format!("{e}"));
            let _ = tx.send(AsyncEvent::JamCreated(res));
        });
    }

    pub fn join_jam(&mut self) {
        if self.jam_busy || !self.settings.profile.signed_in {
            return;
        }
        let input = self.jam_input.trim().to_string();
        if input.is_empty() {
            return;
        }
        let (sb_url, sb_key) =
            effective_supabase_config(&self.settings.supabase_url, &self.settings.supabase_anon_key);
        let at = self.settings.profile.access_token.clone().unwrap_or_default();
        self.jam_busy = true;
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = join_jam_session(&sb_url, &sb_key, &at, &input)
                .await
                .map_err(|e| format!("{e}"));
            let _ = tx.send(AsyncEvent::JamJoined(res));
        });
    }

    pub fn leave_jam(&mut self) {
        let ended = self.active_jam.take();
        let was_host = self.is_jam_host;
        self.is_jam_host = false;
        if was_host
            && let Some(jam) = ended
            && let Some(at) = self.settings.profile.access_token.clone()
        {
            let (sb_url, sb_key) = effective_supabase_config(
                &self.settings.supabase_url,
                &self.settings.supabase_anon_key,
            );
            let code = jam.invite_code;
            self.rt.spawn(async move {
                delete_jam_session(&sb_url, &sb_key, &at, &code).await;
            });
        }
    }

    pub fn create_blend(&mut self) {
        if self.jam_busy || !self.settings.profile.signed_in {
            self.jam_status = Some(
                self.l("Blend için önce Profil'den giriş yap.", "Sign in first to create a Blend.")
                    .to_string(),
            );
            return;
        }
        let Some(uid) = self.settings.profile.user_id.clone() else {
            return;
        };
        let host_name = if !self.settings.profile.display_name.is_empty() {
            self.settings.profile.display_name.clone()
        } else {
            self.settings.profile.username.clone()
        };
        let taste: Vec<Track> = self
            .tracks
            .iter()
            .chain(self.recommended.iter())
            .take(30)
            .cloned()
            .collect();
        let (sb_url, sb_key) =
            effective_supabase_config(&self.settings.supabase_url, &self.settings.supabase_anon_key);
        let at = self.settings.profile.access_token.clone().unwrap_or_default();
        self.jam_busy = true;
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = create_blend_session(&sb_url, &sb_key, &at, &uid, &host_name, &taste)
                .await
                .map_err(|e| format!("{e}"));
            let _ = tx.send(AsyncEvent::BlendCreated(res));
        });
    }

    pub fn join_blend(&mut self) {
        if self.jam_busy || !self.settings.profile.signed_in {
            return;
        }
        let input = self.blend_input.trim().to_string();
        if input.is_empty() {
            return;
        }
        let guest_name = if !self.settings.profile.display_name.is_empty() {
            self.settings.profile.display_name.clone()
        } else {
            self.settings.profile.username.clone()
        };
        let taste: Vec<Track> = self
            .tracks
            .iter()
            .chain(self.recommended.iter())
            .take(30)
            .cloned()
            .collect();
        let (sb_url, sb_key) =
            effective_supabase_config(&self.settings.supabase_url, &self.settings.supabase_anon_key);
        let at = self.settings.profile.access_token.clone().unwrap_or_default();
        self.jam_busy = true;
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = join_blend_session(&sb_url, &sb_key, &at, &input, &guest_name, &taste)
                .await
                .map_err(|e| format!("{e}"));
            let _ = tx.send(AsyncEvent::BlendJoined(res));
        });
    }

    pub fn save_profile(&mut self) {
        match validate_username(&self.profile_username_input) {
            Ok(clean) => {
                let dname: String = self.profile_display_input.trim().chars().take(40).collect();
                self.settings.profile.username = clean.clone();
                self.settings.profile.display_name = dname.clone();
                self.profile_username_input = clean.clone();
                self.persist_all();
                if self.settings.profile.signed_in
                    && let (Some(uid), Some(at)) = (
                        self.settings.profile.user_id.clone(),
                        self.settings.profile.access_token.clone(),
                    )
                {
                    let (sb_url, sb_key) = effective_supabase_config(
                        &self.settings.supabase_url,
                        &self.settings.supabase_anon_key,
                    );
                    let av = self.settings.profile.avatar_url.clone();
                    let tx = self.tx.clone();
                    self.rt.spawn(async move {
                        let res = upsert_cloud_profile(
                            &sb_url,
                            &sb_key,
                            &at,
                            &uid,
                            &clean,
                            &dname,
                            av.as_deref(),
                        )
                        .await
                        .map_err(|e| format!("{e}"));
                        let _ = tx.send(AsyncEvent::ProfileSaved(res));
                    });
                } else {
                    self.profile_status = Some(self.l("Profil kaydedildi!", "Profile saved!").to_string());
                }
            }
            Err(e) => self.profile_status = Some(format!("{e}")),
        }
    }

    pub fn sign_out(&mut self) {
        let old_tok = self.settings.profile.access_token.take();
        let (sb_url, sb_key) =
            effective_supabase_config(&self.settings.supabase_url, &self.settings.supabase_anon_key);
        self.settings.profile.signed_in = false;
        self.settings.profile.user_id = None;
        self.settings.profile.refresh_token = None;
        self.settings.profile.token_expires_at = 0;
        self.persist_all();
        if let Some(tok) = old_tok {
            self.rt.spawn(async move {
                sign_out_supabase(&sb_url, &sb_key, &tok).await;
            });
        }
    }

    pub fn flush_listening_telemetry(&mut self, completed: bool) {
        if self.listen_accum_ms < MIN_WRAPPED_LISTEN_MS {
            return;
        }
        let listened_ms = self.listen_accum_ms;
        self.listen_accum_ms = 0;
        let Some(tr) = self.current_track().cloned() else {
            return;
        };
        let sample: String = self
            .lyrics
            .iter()
            .take(6)
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let lang = detect_track_language(
            &tr.title,
            &tr.artist,
            if sample.is_empty() { None } else { Some(&sample) },
        );
        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let (year, month, _, hour_of_day) = current_utc_ymdh();
        let ev = ListeningEvent {
            track_id: tr.id,
            title: tr.title,
            artist: tr.artist,
            album: tr.album,
            cover_url: tr.cover_url,
            language: lang,
            listened_ms,
            year,
            month,
            hour_of_day,
            completed,
            recorded_at: now_secs,
        };
        if let Some(st) = &self.store {
            let _ = st.record_listening_event(&ev);
        }
        self.refresh_wrapped();
    }

    pub fn refresh_wrapped(&mut self) {
        let (y, m, _, _) = current_utc_ymdh();
        let evs = self
            .store
            .as_ref()
            .and_then(|s| s.list_listening_events_for_year(y).ok())
            .unwrap_or_default();
        let remote = self
            .store
            .as_ref()
            .map(|s| s.load_remote_wrapped_rollups())
            .unwrap_or_default();
        self.wrapped_stats = compute_wrapped_stats(y, &evs, &remote, m);
    }

    /// Per-frame update: drains async events, Android deep links, MediaSession commands,
    /// steps springs, Waterfall tab cascade, modal fades, audio telemetry, and live Jam sync.
    /// Returns `true` when egui global visuals need updating.
    pub fn tick(&mut self, ctx: &egui::Context, screen_size: egui::Vec2) -> bool {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame = now;
        self.time_secs += dt;

        // Waterfall ("Şelale") tab transition progress (identical speed curve to Desktop!)
        if self.prev_tab.is_some() {
            let speed = self.theme_cfg.animation_intensity.clamp(0.4, 2.0);
            self.tab_transition = (self.tab_transition + dt * 1.48 * speed).min(1.0);
            if self.tab_transition >= 1.0 {
                self.prev_tab = None;
            }
        }

        // Smooth modal fade springs (exact Desktop feel!)
        self.profile_fade
            .set_target(if self.profile_modal_open { 1.0 } else { 0.0 });
        self.jam_fade
            .set_target(if self.jam_modal_open { 1.0 } else { 0.0 });
        self.lumiya_fade
            .set_target(if self.lumiya_modal_open { 1.0 } else { 0.0 });
        self.create_pl_fade
            .set_target(if self.create_pl_open { 1.0 } else { 0.0 });
        self.profile_fade.step(dt, self.theme_cfg.animation_intensity);
        self.jam_fade.step(dt, self.theme_cfg.animation_intensity);
        self.lumiya_fade.step(dt, self.theme_cfg.animation_intensity);
        self.create_pl_fade.step(dt, self.theme_cfg.animation_intensity);

        // Smooth Portrait <-> Landscape blur-morph veil & dynamic orientation lock
        let is_tablet = screen_size.x.min(screen_size.y) >= 520.0;
        let is_landscape = screen_size.x > screen_size.y;
        if let Some(prev_land) = self.last_was_landscape
            && prev_land != is_landscape
        {
            self.rotation_veil = 0.02;
        }
        self.last_was_landscape = Some(is_landscape);
        if self.rotation_veil > 0.0 {
            self.rotation_veil += dt * 3.1;
            if self.rotation_veil >= 1.0 {
                self.rotation_veil = 0.0;
            }
        }
        if self.sheet_veil > 0.0 {
            self.sheet_veil += dt * 3.4;
            if self.sheet_veil >= 1.0 {
                self.sheet_veil = 0.0;
            }
        }

        let want_rotate = crate::bridge::should_allow_landscape_rotation(is_tablet, self.fullscreen_lyrics);
        if self.last_orientation_allow != Some(want_rotate) {
            self.last_orientation_allow = Some(want_rotate);
            apply_orientation_lock(is_tablet, self.fullscreen_lyrics);
        }

        // Smooth color interpolation (only rebuild egui visuals when color/style actually changed!)
        let color_delta = (self.active_scheme.primary.r - self.target_scheme.primary.r).abs()
            + (self.active_scheme.background.r - self.target_scheme.background.r).abs()
            + (self.active_scheme.surface_container.b - self.target_scheme.surface_container.b).abs();
        let visuals_changed = !self.visuals_initialized
            || self.last_visual_style != self.theme_cfg.style
            || color_delta > 0.002;
        if color_delta > 0.001 {
            self.active_scheme = self
                .active_scheme
                .lerp(self.target_scheme, (dt * 9.0).clamp(0.0, 1.0));
        } else {
            self.active_scheme = self.target_scheme;
        }
        self.visuals_initialized = true;
        self.last_visual_style = self.theme_cfg.style;

        // Drain Android deep links & lock-screen MediaSession commands
        for link in drain_deeplinks() {
            self.handle_deeplink(link);
        }
        for cmd in drain_media_commands() {
            match cmd {
                MediaCommand::Play => {
                    if self.playback_status != PlaybackStatus::Playing {
                        self.toggle_play_pause();
                    }
                }
                MediaCommand::Pause => {
                    if self.playback_status == PlaybackStatus::Playing {
                        self.toggle_play_pause();
                    }
                }
                MediaCommand::Toggle => self.toggle_play_pause(),
                MediaCommand::Next => self.next_track(),
                MediaCommand::Prev => self.prev_track(),
            }
        }

        // Audio snapshot + 3-band reactivity + lyric cursor + Wrapped telemetry
        if let Some(snap) = self.audio.try_snapshot() {
            self.position_ms = snap.position_ms;
            if snap.duration_ms > 0 {
                self.duration_ms = snap.duration_ms;
            }
            if snap.status == PlaybackStatus::Playing {
                let target_s = snap.position_ms as f32 / 1000.0;
                if (target_s - self.smooth_pos_secs).abs() > 0.8 {
                    self.smooth_pos_secs = target_s;
                }
            }
            self.bass_spring.set_target(snap.bass);
            self.mid_spring.set_target(snap.mid);
            self.treble_spring.set_target(snap.treble);
            if snap.track_finished {
                self.flush_listening_telemetry(true);
                match self.repeat_mode {
                    RepeatMode::One => {
                        if let Some(t) = self.current_track().cloned() {
                            self.play_track(t, None);
                        }
                    }
                    _ => self.next_track(),
                }
            }
        }

        if self.playback_status == PlaybackStatus::Playing {
            self.smooth_pos_secs += dt;
            self.listen_accum_ms = self.listen_accum_ms.saturating_add((dt * 1000.0) as u64);
            if self.listen_accum_ms >= 60_000 {
                self.flush_listening_telemetry(false);
            }
            let eff = self.effective_lyric_ms();
            self.active_lyric_idx = active_line_at(&self.lyrics, eff).map(|(i, _)| i);
        }
        self.bass_spring.step(dt, self.theme_cfg.animation_intensity);
        self.mid_spring.step(dt, self.theme_cfg.animation_intensity);
        self.treble_spring.step(dt, self.theme_cfg.animation_intensity);
        self.logo_angle.step(dt, self.theme_cfg.animation_intensity);
        self.nav_pill_y.step(dt, self.theme_cfg.animation_intensity);

        // Live Jam sync loop
        if let Some(jam) = self.active_jam.clone()
            && self.settings.profile.signed_in
            && self.last_jam_sync.elapsed() >= Duration::from_millis(if self.is_jam_host { 3000 } else { 2500 })
        {
            self.last_jam_sync = Instant::now();
            let (sb_url, sb_key) = effective_supabase_config(
                &self.settings.supabase_url,
                &self.settings.supabase_anon_key,
            );
            let at = self.settings.profile.access_token.clone().unwrap_or_default();
            let code = jam.invite_code.clone();
            if self.is_jam_host {
                let tr = self.current_track().cloned();
                let pos = self.position_ms;
                let playing = self.playback_status == PlaybackStatus::Playing;
                let tx = self.tx.clone();
                self.rt.spawn(async move {
                    let res = update_jam_state(&sb_url, &sb_key, &at, &code, tr.as_ref(), pos, playing)
                        .await
                        .map_err(|e| format!("{e}"));
                    let _ = tx.send(AsyncEvent::JamPolled(res));
                });
            } else {
                let tx = self.tx.clone();
                self.rt.spawn(async move {
                    let res = poll_jam_session(&sb_url, &sb_key, &at, &code)
                        .await
                        .map_err(|e| format!("{e}"));
                    let _ = tx.send(AsyncEvent::JamPolled(res));
                });
            }
        }

        // Drain async events
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AsyncEvent::RecommendationsLoaded(list) => {
                    for t in list.iter().take(12) {
                        self.ensure_cover_loaded(t);
                    }
                    self.recommended = list;
                }
                AsyncEvent::DiscoverLoaded(list) => {
                    self.searching = false;
                    for t in list.iter().take(12) {
                        self.ensure_cover_loaded(t);
                    }
                    self.discover_tracks = list;
                }
                AsyncEvent::SearchResults(list) => {
                    self.searching = false;
                    for t in list.iter().take(8) {
                        self.ensure_cover_loaded(t);
                    }
                    self.search_results = list;
                }
                AsyncEvent::AlbumsSearched(albs) => {
                    for a in albs.iter().take(10) {
                        self.ensure_cover_url_loaded(&format!("alb_{}", a.id), a.cover_url.as_deref());
                    }
                    self.search_albums = albs;
                }
                AsyncEvent::AlbumTracksOpened(Ok((alb_name, trs))) => {
                    if let Some(st) = self.store.as_mut() {
                        let _ = st.upsert_tracks_preserving_local(&trs);
                    }
                    for t in &trs {
                        self.ensure_cover_loaded(t);
                        if !self.tracks.iter().any(|x| x.id == t.id) {
                            self.tracks.push(t.clone());
                        }
                    }
                    let pl_id = format!("alb:{alb_name}");
                    let pl = Playlist {
                        id: pl_id.clone(),
                        name: alb_name,
                        description: format!("{} {}", trs.len(), self.l("parça", "tracks")),
                        track_ids: trs.iter().map(|t| t.id.clone()).collect(),
                        cover_path: None,
                    };
                    self.playlists.retain(|p| p.id != pl.id);
                    self.playlists.insert(0, pl);
                    self.search_query.clear();
                    self.search_results.clear();
                    self.search_albums.clear();
                    self.library_section = LibrarySection::Playlists;
                    self.selected_playlist_id = Some(pl_id);
                    self.select_tab(MobileTab::Library);
                }
                AsyncEvent::AlbumTracksOpened(Err(e)) => {
                    self.notice = Some(e);
                }
                AsyncEvent::PlayDeepLinkResolved(Some(tr), pos_secs) => {
                    self.pending_seek_ms = if pos_secs > 0 {
                        Some(pos_secs * 1000)
                    } else {
                        None
                    };
                    self.play_track(tr, None);
                }
                AsyncEvent::PlayDeepLinkResolved(None, _) => {}
                AsyncEvent::AudioReady { seq, track, result } => {
                    if seq != self.play_seq {
                        continue;
                    }
                    self.resolving_track = false;
                    match result {
                        Ok(path) => {
                            self.audio
                                .play_uri(path.to_string_lossy().to_string(), track.duration_ms);
                            if let Some(seek_ms) = self.pending_seek_ms.take() {
                                self.position_ms = seek_ms;
                                self.smooth_pos_secs = seek_ms as f32 / 1000.0;
                                self.audio.seek(Duration::from_millis(seek_ms));
                            }
                            self.playback_status = PlaybackStatus::Playing;
                        }
                        Err(err) => {
                            self.playback_status = PlaybackStatus::Stopped;
                            self.notice = Some(err);
                        }
                    }
                }
                AsyncEvent::CoverLoaded {
                    track_id,
                    rgba,
                    w,
                    h,
                    blur_rgba,
                    bw,
                    bh,
                } => {
                    let cimg = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                    let bimg = ColorImage::from_rgba_unmultiplied([bw as usize, bh as usize], &blur_rgba);
                    let tex = ctx.load_texture(format!("cov_{track_id}"), cimg, TextureOptions::LINEAR);
                    let btex = ctx.load_texture(format!("blur_{track_id}"), bimg, TextureOptions::LINEAR);
                    self.cover_textures.insert(track_id.clone(), tex);
                    self.blur_textures.insert(track_id, btex);
                }
                AsyncEvent::LyricsLoaded { track_id, lines } => {
                    if self.current_track().is_some_and(|t| t.id == track_id) {
                        self.lyrics = lines.clone();
                        if self.settings.lyrics_translate_enabled {
                            let tx = self.tx.clone();
                            let target_lang = self.settings.lyrics_translate_lang.clone();
                            self.rt.spawn(async move {
                                if let Ok(tr) = translate_lyrics(&lines, &target_lang).await {
                                    let _ = tx.send(AsyncEvent::LyricsTranslated(tr));
                                }
                            });
                        }
                    }
                }
                AsyncEvent::LyricsTranslated(tr) => {
                    self.translated_lyrics = tr;
                }
                AsyncEvent::AuthFinished(Ok(res)) => {
                    self.settings.profile.signed_in = true;
                    self.settings.profile.user_id = Some(res.user_id);
                    self.settings.profile.email = res.email;
                    self.settings.profile.access_token = Some(res.access_token);
                    self.settings.profile.refresh_token = res.refresh_token;
                    self.settings.profile.token_expires_at = res.expires_at;
                    self.settings.profile.username = res.username.clone();
                    self.settings.profile.display_name = res.display_name.clone();
                    self.settings.profile.auth_provider = Some(res.provider);
                    self.profile_username_input = res.username;
                    self.profile_display_input = res.display_name;
                    self.profile_status = Some(self.l("Giriş başarılı! Eşitleniyor...", "Signed in! Syncing...").to_string());
                    self.persist_all();
                    self.trigger_cloud_sync();
                    if let Some(pending) = self.pending_deeplink.take() {
                        self.handle_deeplink(pending);
                    }
                }
                AsyncEvent::AuthFinished(Err(e)) => self.profile_status = Some(e),
                AsyncEvent::CloudSyncPulled(Ok((at, rt_tok, exp, remote_opt))) => {
                    self.settings.profile.access_token = Some(at);
                    if rt_tok.is_some() {
                        self.settings.profile.refresh_token = rt_tok;
                    }
                    self.settings.profile.token_expires_at = exp;
                    if let Some(remote) = remote_opt {
                        let (likes, pls, new_tracks, offsets) = merge_sync_payload(
                            &self.liked_ids,
                            &self.playlists,
                            &self.tracks,
                            &self.settings.lyrics_track_offsets_ms,
                            &remote,
                        );
                        self.liked_ids = likes.clone();
                        self.playlists = pls.clone();
                        self.settings.lyrics_track_offsets_ms = offsets;
                        if let Some(st) = self.store.as_mut() {
                            if !new_tracks.is_empty() {
                                let _ = st.upsert_tracks_preserving_local(&new_tracks);
                            }
                            for lid in &likes {
                                let _ = st.ensure_liked(lid);
                            }
                            for pl in &pls {
                                let _ = st.upsert_playlist(pl);
                            }
                            if !remote.wrapped_rollups.is_empty() {
                                let _ = st.save_remote_wrapped_rollups(&remote.wrapped_rollups);
                            }
                        }
                        for t in new_tracks {
                            self.ensure_cover_loaded(&t);
                            self.tracks.push(t);
                        }
                        self.refresh_wrapped();
                    }
                    self.persist_all();
                    self.push_cloud_sync();
                }
                AsyncEvent::CloudSyncPulled(Err(e)) => {
                    self.cloud_sync_busy = false;
                    self.profile_status = Some(e);
                }
                AsyncEvent::CloudSyncPushed(Ok(())) => {
                    self.cloud_sync_busy = false;
                    self.profile_status = Some(
                        self.l("PC ↔ Android senkron tamamlandı!", "PC ↔ Android sync complete!")
                            .to_string(),
                    );
                }
                AsyncEvent::CloudSyncPushed(Err(e)) => {
                    self.cloud_sync_busy = false;
                    self.profile_status = Some(e);
                }
                AsyncEvent::ProfileSaved(Ok(())) => {
                    self.profile_status = Some(self.l("Profil buluta kaydedildi!", "Profile saved to cloud!").to_string());
                }
                AsyncEvent::ProfileSaved(Err(e)) => self.profile_status = Some(e),
                AsyncEvent::JamCreated(Ok(s)) => {
                    self.jam_busy = false;
                    let link = s.share_link();
                    ctx.copy_text(link.clone());
                    self.active_jam = Some(s);
                    self.is_jam_host = true;
                    self.jam_status = Some(format!("Jam hazır! {link}"));
                }
                AsyncEvent::JamCreated(Err(e)) | AsyncEvent::JamJoined(Err(e)) => {
                    self.jam_busy = false;
                    self.jam_status = Some(e);
                }
                AsyncEvent::JamJoined(Ok(s)) => {
                    self.jam_busy = false;
                    self.is_jam_host = false;
                    self.sync_from_jam(&s);
                    self.active_jam = Some(s);
                    self.jam_status = Some(self.l("Jam'e katıldın!", "Joined Jam!").to_string());
                }
                AsyncEvent::JamPolled(Ok(Some(s))) => {
                    if !self.is_jam_host {
                        self.sync_from_jam(&s);
                    }
                    self.active_jam = Some(s);
                }
                AsyncEvent::JamPolled(Ok(None)) => {
                    self.active_jam = None;
                    self.jam_status = Some(self.l("Jam sona erdi.", "Jam ended.").to_string());
                }
                AsyncEvent::JamPolled(Err(_)) => {}
                AsyncEvent::BlendCreated(Ok(b)) => {
                    self.jam_busy = false;
                    let link = b.share_link();
                    ctx.copy_text(link.clone());
                    self.active_blend = Some(b);
                    self.jam_status = Some(format!("Blend linkin kopyalandı: {link}"));
                }
                AsyncEvent::BlendCreated(Err(e)) | AsyncEvent::BlendJoined(Err(e)) => {
                    self.jam_busy = false;
                    self.jam_status = Some(e);
                }
                AsyncEvent::BlendJoined(Ok(b)) => {
                    self.jam_busy = false;
                    let (pl, trs) = b.to_playlist_and_tracks();
                    if let Some(st) = self.store.as_mut() {
                        let _ = st.upsert_tracks_preserving_local(&trs);
                        let _ = st.upsert_playlist(&pl);
                    }
                    for t in &trs {
                        self.ensure_cover_loaded(t);
                        if !self.tracks.iter().any(|x| x.id == t.id) {
                            self.tracks.push(t.clone());
                        }
                    }
                    self.playlists.retain(|p| p.id != pl.id);
                    self.playlists.insert(0, pl.clone());
                    self.jam_status = Some(format!(
                        "%{} {} — {}",
                        b.taste_match_pct,
                        self.l("Müzik Uyumu!", "Taste Match!"),
                        pl.name
                    ));
                    self.active_blend = Some(b);
                }
            }
        }
        visuals_changed
    }

    fn sync_from_jam(&mut self, s: &JamSession) {
        if let Some(meta) = &s.current_track {
            let cur_id = self.current_track().map(|t| t.id.as_str());
            if cur_id != Some(meta.id.as_str()) {
                self.play_track(meta.clone().into_track(), None);
            } else {
                if s.is_playing && self.playback_status == PlaybackStatus::Paused {
                    self.toggle_play_pause();
                } else if !s.is_playing && self.playback_status == PlaybackStatus::Playing {
                    self.toggle_play_pause();
                }
                if self.position_ms.abs_diff(s.position_ms) > 3_500 && self.duration_ms > 0 {
                    self.seek_to_ratio(s.position_ms as f32 / self.duration_ms as f32);
                }
            }
        }
    }
}
