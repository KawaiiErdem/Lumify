use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use lumify_audio::AudioEngine;
use lumify_core::{
    AppSettings, EqPreset, LumifyStore, PerformanceMode, PlaybackStatus, Playlist, ProviderKind,
    RepeatMode, ShuffleMode, SyncedLyricLine, Track,
};
use lumify_discord::{DiscordPresenceManager, PresenceSnapshot};
use lumify_i18n::{Language, Strings, strings};
use lumify_theme::{
    BlurLayout, FontChoice, MaterialScheme, Spring, SpringConfig, ThemeConfig, ThemeStyle,
};
use lumify_updater::ReleaseInfo;

use crate::shaders::WallpaperTexture;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Home,
    Discover,
    Library,
    Appearance,
    Settings,
}

impl NavTab {
    pub fn index(self) -> usize {
        match self {
            Self::Home => 0,
            Self::Discover => 1,
            Self::Library => 2,
            Self::Appearance => 3,
            Self::Settings => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioTab {
    Surface,
    Colors,
    Backdrop,
    Fonts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    AudioEq,
    Algorithm,
    Lyrics,
    Performance,
    Integrations,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightPanelMode {
    Lyrics,
    Queue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeFilter {
    All,
    Music,
    Discover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnboardingStep {
    Welcome,
    Appearance,
    Sources,
    Ready,
}

impl OnboardingStep {
    pub fn index(self) -> usize {
        match self {
            Self::Welcome => 0,
            Self::Appearance => 1,
            Self::Sources => 2,
            Self::Ready => 3,
        }
    }

    pub fn next(self) -> Option<Self> {
        match self {
            Self::Welcome => Some(Self::Appearance),
            Self::Appearance => Some(Self::Sources),
            Self::Sources => Some(Self::Ready),
            Self::Ready => None,
        }
    }

    pub fn prev(self) -> Option<Self> {
        match self {
            Self::Welcome => None,
            Self::Appearance => Some(Self::Welcome),
            Self::Sources => Some(Self::Appearance),
            Self::Ready => Some(Self::Sources),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    FrameTick(Instant),
    SlowTick,
    WindowResized(f32, f32),

    // Navigation, Easter Egg & Onboarding
    SelectTab(NavTab),
    SelectStudioTab(StudioTab),
    SelectSettingsTab(SettingsTab),
    SelectHomeFilter(HomeFilter),
    SelectLanguage(Language),
    OnboardingNext,
    OnboardingPrev,
    CompleteOnboarding,
    ReopenOnboarding,
    LogoClicked,
    CloseEasterEgg,
    EasterBackdropCaptured(iced::window::Screenshot),

    // Audio, Queue, EQ & AI Smart Mix
    PlayTrack(Track),
    PlayFromList {
        track: Track,
        context: std::sync::Arc<Vec<Track>>,
    },
    OpenActivePlaylist,
    EnqueueTrackNext(Track),
    PlayDemoSoundcheck,
    TogglePlayPause,
    NextTrack,
    PrevTrack,
    SeekToRatio(f32),
    SetVolume(f32),
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,
    ToggleAiSmartMix(bool),
    ToggleAutoPlaySimilar(bool),
    ToggleLike(String),
    DownloadTrackOffline(Track),
    DownloadCurrentPlaylist,
    PlaylistTrackDownloaded {
        track_id: String,
        ok: bool,
    },
    TrackMetadataResolved(Option<Track>),
    TrackAudioResolved {
        request_seq: u64,
        track: Track,
        local_path: Result<String, String>,
        offline_save: bool,
    },
    PreFetchDone,
    CoverDownloaded {
        track_id: String,
        cover_path: String,
    },

    // Equalizer & Audio DSP
    ToggleEqEnabled(bool),
    SelectEqPreset(EqPreset),
    SetEqBand(usize, f32),
    SetBassBoost(f32),
    SetPreamp(f32),
    ToggleNormalizeVolume(bool),
    SetCrossfade(f32),

    // Online Search, Discover, Recommendations & Playlists
    SearchChanged(String),
    SubmitOnlineSearch,
    FilterProvider(Option<ProviderKind>),
    SelectDiscoverCategory(usize),
    LoadQuickMix(usize),
    OnlineSearchCompleted {
        target: SearchTarget,
        results: Result<Vec<Track>, String>,
    },
    SpotifyAlbumsSearchCompleted(Vec<lumify_providers::SpotifyApiAlbum>),
    OpenSpotifyAlbum {
        id: String,
        name: String,
        cover_url: Option<String>,
    },
    SpotifyAlbumTracksLoaded(Result<(String, Option<String>, Vec<Track>), String>),
    AlbumTracksResolved {
        album_name: String,
        tracks: Vec<Track>,
    },
    RefreshRecommendations,
    SpotifyImportInputChanged(String),
    ImportSpotifyPlaylist,
    ImportSpotifyPlaylistById(String),
    SpotifyImportCompleted(Result<(String, Option<String>, Vec<Track>), String>),
    SpotifyClientIdChanged(String),
    OpenSpotifyLogin,
    StartSpotifyOAuth,
    SpotifyOAuthCompleted(Result<lumify_providers::SpotifyAuthSession, String>),
    DisconnectSpotifyPremium,
    SelectPlaylist(Option<String>),
    ToggleCreatePlaylistBox,
    ToggleSpotifyImportBox,
    PlaylistSearchChanged(String),
    PlayCurrentPlaylist,
    PickPlaylistCover(String),
    PlaylistCoverPicked(String, Option<String>),
    PlaylistCoverDownloaded {
        playlist_id: String,
        cover_path: String,
    },
    NewPlaylistNameChanged(String),
    CreatePlaylist,
    DeletePlaylist(String),
    OpenPlaylistPicker(Track),
    ClosePlaylistPicker,
    AddTrackToSpecificPlaylist {
        playlist_id: String,
        track: Track,
    },
    RemoveTrackFromPlaylist {
        playlist_id: String,
        track_id: String,
    },
    AddTrackToPlaylist(String),
    ClearListeningHistory,

    // Synced Lyrics Side Panel, Fullscreen Lyrics, Visualizer & Translation
    ToggleLyricsPanel,
    ToggleFullscreenLyrics,
    CycleFsVizMode,
    CycleFsEffectStrength,
    ToggleFullscreenSyncPanel,
    NudgeTrackLyricsOffset(i32),
    ResetTrackLyricsOffset,
    SetBetterLyricsApiKey(String),
    ToggleFullscreenEditor,
    SetFullscreenCoverSize(f32),
    LyricsFetched {
        track_id: String,
        lines: Vec<SyncedLyricLine>,
    },
    ToggleLyricsTranslate,
    SelectLyricsTranslateLang(Language),
    LyricsTranslated {
        track_id: String,
        lang: String,
        translated: Result<Vec<String>, String>,
    },
    SelectLyricsFont(FontChoice),
    CycleLyricsFont,
    ToggleLyricsBlur(bool),
    SetLyricsOffset(i32),

    // Surface Theme, Dynamic Color & Custom Optics
    SetThemeStyle(ThemeStyle),
    ToggleColorMode,
    ToggleDynamicColor(bool),
    TogglePrismBorder(bool),
    ToggleSakuraPetals(bool),
    ToggleWaterfall(bool),
    ToggleSmoothScroll(bool),
    SetGlassRefraction(f32),
    SetGlassRimGlow(f32),
    SetGlassOpacity(f32),
    SetBorderWidth(f32),
    SetCornerRadius(f32),
    SetAnimationIntensity(f32),

    // Independent 20 Color Palettes + Full Custom Colors
    SelectPalette(usize),
    ToggleCustomPalette(bool),
    CustomPrimaryChanged(String),
    CustomSecondaryChanged(String),
    CustomTertiaryChanged(String),
    CustomBackgroundChanged(String),
    CustomSurfaceChanged(String),

    // Backdrop & Animated Music-Reactive Blur Placement
    SetBlurLayout(BlurLayout),
    SetBlur(f32),
    SetDarkness(f32),
    SetBlurAnchorX(f32),
    SetBlurAnchorY(f32),
    SetBlurSpread(f32),
    SetBlurMotionSpeed(f32),
    SetMusicReactivity(f32),
    PickBackgroundImage,
    BackgroundImagePicked(Option<String>),
    ClearBackgroundImage,

    // Fonts & Export
    SelectFont(FontChoice),
    PickCustomFont,
    CustomFontPicked(Option<String>),
    FontLoaded(Result<(), iced::font::Error>),
    ExportThemeToml,

    // Integrations, Performance & Updater
    SetPerformanceMode(PerformanceMode),
    RelaunchForRenderer,
    ToggleDiscordEnabled(bool),
    ToggleDiscordLyrics(bool),
    DiscordClientIdChanged(String),
    OpenDiscordDevPortal,
    CheckForUpdates,
    UpdateCheckFinished(Result<Option<ReleaseInfo>, String>),
    StartInAppUpdate,
    OpenUpdateModal,
    CloseUpdateModal,
    ToggleMiniPlayer,
    OpenProfileModal,
    CloseProfileModal,
    ProfileUsernameChanged(String),
    ProfileDisplayNameChanged(String),
    SaveProfileDetails,
    PickProfileAvatar,
    ProfileAvatarPicked(Option<std::path::PathBuf>),
    SignInSupabase(String),
    SupabaseAuthFinished(Result<(lumify_providers::SupabaseAuthResult, Option<PathBuf>), String>),
    SyncCloudNow,
    CloudSyncPulled(Result<CloudSyncOutcome, String>),
    CloudSyncPushed(Result<(), String>),
    CloudProfileSaved(Result<(), String>),
    CloudAvatarUploaded(Result<String, String>),
    SignOutProfile,
    // Jam, Blend, Deep Links & Yearly Wrapped (Jan–Nov -> November Reveal)
    OpenJamBlendModal(u8),
    CloseJamBlendModal,
    SelectJamBlendTab(u8),
    JamJoinInputChanged(String),
    BlendJoinInputChanged(String),
    StartJamSession,
    JamCreated(Result<lumify_providers::JamSession, String>),
    SilentJamCreated(Result<lumify_providers::JamSession, String>),
    JoinJamByInput,
    JamJoined(Result<lumify_providers::JamSession, String>),
    JamPolled(Result<Option<lumify_providers::JamSession>, String>),
    LeaveOrEndJam,
    CreateBlendSession,
    BlendCreated(Result<lumify_providers::BlendSession, String>),
    JoinBlendByInput,
    BlendJoined(Result<lumify_providers::BlendSession, String>),
    CopyShareLink(String),
    HandleDeepLink(String),
    PlayDeepLinkResolved {
        track: Option<Track>,
        pos_secs: u64,
    },
    AlbumCoverDownloaded {
        album_id: String,
        cover_path: String,
    },
    OpenWrappedModal,
    CloseWrappedModal,
    WrappedSlidePrev,
    WrappedSlideNext,
    WrappedSlideSelect(usize),
    NoOp,
    UpdateInstallFinished(Result<Option<PathBuf>, String>),
    ClearNotice,

    // Built-in Live Visual & FPS Self-Test
    VerifyTick,
    VerifyCaptureDone,
}

#[derive(Debug, Clone)]
pub struct CloudSyncOutcome {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: u64,
    pub remote_payload: Option<lumify_providers::CloudSyncPayload>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchTarget {
    Search,
    HomeRecommendations,
    Discover,
    AiMixAppend,
}

pub struct VerifySuiteState {
    pub out_dir: PathBuf,
    pub stage: usize,
    pub frame_deltas_ms: Vec<f32>,
    pub awaiting_capture: bool,
}

pub struct SpringBank {
    pub glass_mix: Spring,
    pub play_morph: Spring,
    pub press_pulse: Spring,
    pub step_progress: Spring,
    pub audio_energy: Spring,
    pub audio_bass: Spring,
    pub audio_mid: Spring,
    pub audio_treble: Spring,
    pub nav_pill_y: Spring,
    pub logo_angle: Spring,
    pub easter_fade: Spring,
    pub update_modal_fade: Spring,
    pub profile_modal_fade: Spring,
    pub jam_modal_fade: Spring,
    pub wrapped_modal_fade: Spring,
    pub lyrics_reveal: Spring,
    pub lyrics_scroll: Spring,
    pub onboarding_fade: Spring,
    pub studio_fade: Spring,
    pub fullscreen_fade: Spring,
}

impl SpringBank {
    pub fn new(initial_glass: f32) -> Self {
        Self {
            glass_mix: Spring::new(initial_glass, SpringConfig::FLUID),
            play_morph: Spring::new(0.0, SpringConfig::BOUNCY),
            press_pulse: Spring::new(0.0, SpringConfig::SNAPPY),
            step_progress: Spring::new(0.0, SpringConfig::FLUID),
            audio_energy: Spring::new(0.0, SpringConfig::SNAPPY),
            audio_bass: Spring::new(0.0, SpringConfig::SNAPPY),
            audio_mid: Spring::new(0.0, SpringConfig::SNAPPY),
            audio_treble: Spring::new(0.0, SpringConfig::SNAPPY),
            nav_pill_y: Spring::new(0.0, SpringConfig::BOUNCY),
            logo_angle: Spring::new(0.0, SpringConfig::FLUID),
            easter_fade: Spring::new(0.0, SpringConfig::FLUID),
            update_modal_fade: Spring::new(0.0, SpringConfig::FLUID),
            profile_modal_fade: Spring::new(0.0, SpringConfig::FLUID),
            jam_modal_fade: Spring::new(0.0, SpringConfig::FLUID),
            wrapped_modal_fade: Spring::new(0.0, SpringConfig::FLUID),
            lyrics_reveal: Spring::new(1.0, SpringConfig::FLUID),
            lyrics_scroll: Spring::new(0.0, SpringConfig::GENTLE),
            onboarding_fade: Spring::new(1.0, SpringConfig::GENTLE),
            studio_fade: Spring::new(1.0, SpringConfig::GENTLE),
            fullscreen_fade: Spring::new(
                0.0,
                SpringConfig {
                    stiffness: 28.0,
                    damping: 10.8,
                    mass: 1.0,
                    precision: 0.002,
                },
            ),
        }
    }

    pub fn any_active(&self) -> bool {
        !self.glass_mix.is_settled()
            || !self.play_morph.is_settled()
            || !self.press_pulse.is_settled()
            || !self.step_progress.is_settled()
            || !self.audio_energy.is_settled()
            || !self.audio_bass.is_settled()
            || !self.audio_mid.is_settled()
            || !self.audio_treble.is_settled()
            || !self.nav_pill_y.is_settled()
            || !self.logo_angle.is_settled()
            || !self.easter_fade.is_settled()
            || !self.update_modal_fade.is_settled()
            || !self.profile_modal_fade.is_settled()
            || !self.jam_modal_fade.is_settled()
            || !self.wrapped_modal_fade.is_settled()
            || !self.lyrics_reveal.is_settled()
            || !self.lyrics_scroll.is_settled()
            || !self.onboarding_fade.is_settled()
            || !self.studio_fade.is_settled()
            || !self.fullscreen_fade.is_settled()
    }

    pub fn step(&mut self, dt: f32, intensity: f32) {
        self.glass_mix.step(dt, intensity);
        self.play_morph.step(dt, intensity);
        self.press_pulse.step(dt, intensity);
        self.step_progress.step(dt, intensity);
        self.audio_energy.step(dt, intensity);
        self.audio_bass.step(dt, intensity);
        self.audio_mid.step(dt, intensity);
        self.audio_treble.step(dt, intensity);
        self.nav_pill_y.step(dt, intensity);
        self.logo_angle.step(dt, intensity);
        self.easter_fade.step(dt, intensity);
        self.update_modal_fade.step(dt, intensity);
        self.profile_modal_fade.step(dt, intensity);
        self.jam_modal_fade.step(dt, intensity);
        self.wrapped_modal_fade.step(dt, intensity);
        self.lyrics_reveal.step(dt, intensity);
        self.lyrics_scroll.step(dt, intensity);
        self.onboarding_fade.step(dt, intensity);
        self.studio_fade.step(dt, intensity);
        self.fullscreen_fade.step(dt, intensity);
    }
}

pub struct LumifyApp {
    pub store: Option<LumifyStore>,
    pub settings: AppSettings,
    pub language: Language,
    pub theme_cfg: ThemeConfig,
    pub active_scheme: MaterialScheme,
    pub target_scheme: MaterialScheme,
    pub dynamic_seed_hex: Option<String>,
    pub springs: SpringBank,

    pub is_lite_runtime: bool,
    pub pending_restart_for_mode: bool,
    pub active_tab: NavTab,
    pub prev_tab: Option<NavTab>,
    pub tab_transition: f32, // 0.0..=1.0 waterfall timer
    pub studio_tab: StudioTab,
    pub settings_tab: SettingsTab,
    pub home_filter: HomeFilter,
    pub onboarding_active: bool,
    pub onboarding_step: OnboardingStep,

    // L Logo Easter Egg + Live GPU Frosted Backdrop Blur Texture
    pub logo_clicks: u8,
    pub last_logo_click: Option<Instant>,
    pub easter_egg_open: bool,
    pub update_modal_open: bool,
    pub mini_player_mode: bool,
    pub profile_modal_open: bool,
    pub profile_username_input: String,
    pub profile_display_input: String,
    pub profile_status_msg: Option<String>,
    pub supabase_auth_busy: bool,
    pub cloud_sync_busy: bool,
    pub cloud_sync_dirty_since: Option<Instant>,
    // Jam & Blend + Deep Link IPC
    pub jam_modal_open: bool,
    pub jam_modal_tab: u8, // 0 = Jam, 1 = Blend
    pub jam_join_input: String,
    pub blend_join_input: String,
    pub jam_status_msg: Option<String>,
    pub jam_busy: bool,
    pub active_jam: Option<lumify_providers::JamSession>,
    pub is_jam_host: bool,
    pub auto_discord_jam: bool,
    pub last_jam_sync: Instant,
    pub active_blend: Option<lumify_providers::BlendSession>,
    pub pending_deeplink: Option<String>,
    pub deeplink_inbox: Arc<std::sync::Mutex<Vec<String>>>,
    // Yearly Wrapped (Jan–Nov telemetry & November surprise modal)
    pub wrapped_modal_open: bool,
    pub wrapped_slide: usize,
    pub wrapped_stats: lumify_core::YearlyWrappedStats,
    pub listen_accum_ms: u64,
    pub listen_track_id: Option<String>,
    pub easter_blur_texture: Option<WallpaperTexture>,

    pub window_size: (f32, f32),

    pub audio: AudioEngine,
    pub tracks: Vec<Track>,
    pub playback_queue: Vec<Track>,
    pub up_next_queue: Vec<Track>,
    pub shuffle_order: Vec<usize>,
    pub ai_mix_track_ids: Vec<String>,
    pub active_play_abort: Option<iced::task::Handle>,
    pub playlist_picker_track: Option<Track>,
    pub recommended_tracks: Vec<Track>,
    pub discover_tracks: Vec<Track>,
    pub discover_category_idx: usize,
    pub search_results: Vec<Track>,
    pub search_albums: Vec<lumify_providers::SpotifyApiAlbum>,
    pub search_album_covers: std::collections::HashMap<String, String>,
    pub loading_album_id: Option<String>,
    pub searching_online: bool,
    pub resolving_track_id: Option<String>,
    pub downloading_track_id: Option<String>,
    pub playlist_download_queue: Vec<Track>,
    pub playlist_download_done: usize,
    pub playlist_download_total: usize,
    pub playlist_download_active: usize,
    pub pending_metadata_resolve: Vec<Track>,
    pub metadata_resolving_active: usize,

    pub liked_ids: Vec<String>,
    pub playlists: Vec<Playlist>,
    pub selected_playlist_id: Option<String>,
    pub show_create_playlist: bool,
    pub show_spotify_import: bool,
    pub playlist_search: String,

    pub current_track_index: Option<usize>,
    pub play_request_seq: u64,
    pub playback_status: PlaybackStatus,
    pub position_ms: u64,
    pub smooth_pos_secs: f32,
    pub duration_ms: u64,
    pub pre_mute_volume: f32,
    pub shuffle_mode: ShuffleMode,
    pub playing_from_playlist: bool,
    pub active_playlist_id: Option<String>,
    pub play_history: Vec<String>,
    pub pending_resume_seek_ms: Option<u64>,
    pub last_pos_save: Instant,
    pub repeat: RepeatMode,

    pub search_query: String,
    pub search_debounce_at: Option<Instant>,
    pub provider_filter: Option<ProviderKind>,
    pub spotify_client_id_input: String,
    pub spotify_guide_open: bool,
    pub spotify_auth_busy: bool,
    pub spotify_access_token: Option<String>,
    pub spotify_user_playlists: Vec<(String, String)>,
    pub spotify_import_input: String,
    pub importing_spotify: bool,
    pub new_playlist_name: String,
    pub discord_client_id_input: String,

    // Fullscreen Lyrics Mode + 3-Band Visualizer Mode + Cover Contrast
    pub fullscreen_lyrics: bool,
    pub fs_viz_mode: u32,
    pub fullscreen_editor_open: bool,
    pub fullscreen_sync_open: bool,
    pub lyrics_loading: bool,
    pub fullscreen_cover_size: f32,
    pub active_cover_texture: Option<WallpaperTexture>,
    pub active_cover_luma: Option<f32>,

    pub lyrics: Vec<SyncedLyricLine>,
    pub lyrics_rate: f32,
    pub lyric_focus: Vec<f32>,
    pub translated_lyrics: Vec<String>,
    pub translating_lyrics: bool,
    pub active_lyric_index: Option<usize>,

    pub discord: DiscordPresenceManager,
    pub media_controls: crate::media_controls::OsMediaControls,
    pub discord_preview: Option<PresenceSnapshot>,
    pub last_discord_key: (Option<String>, Option<String>, bool),

    pub wallpaper: Option<WallpaperTexture>,
    pub wallpaper_version: u64,
    pub notice: Option<String>,
    pub latest_release: Option<ReleaseInfo>,
    pub checking_updates: bool,
    pub updating_in_progress: bool,
    pub update_progress: Arc<std::sync::atomic::AtomicU8>,
    pub update_status_text: Option<String>,

    pub dirty_since: Option<Instant>,
    pub last_frame: Instant,
    pub shader_time: f32,

    pub verify_suite: Option<VerifySuiteState>,
}

impl LumifyApp {
    pub fn tr(&self) -> &'static Strings {
        strings(self.language)
    }

    pub fn is_tr(&self) -> bool {
        self.language == Language::Tr
    }

    pub fn l<'a>(&self, tr: &'a str, en: &'a str) -> &'a str {
        if self.is_tr() { tr } else { en }
    }

    pub fn is_lite_effective(&self) -> bool {
        self.is_lite_runtime || self.settings.performance_mode.is_lite()
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.current_track_index
            .and_then(|i| self.playback_queue.get(i))
            .or_else(|| self.current_track_index.and_then(|i| self.tracks.get(i)))
    }

    pub fn is_liked(&self, track_id: &str) -> bool {
        self.liked_ids.iter().any(|id| id == track_id)
    }

    pub fn active_lyric_text(&self) -> Option<&str> {
        self.active_lyric_index
            .and_then(|i| self.lyrics.get(i))
            .map(|l| l.text.as_str())
    }

    pub fn lyric_focus_at(&self, idx: usize) -> f32 {
        self.lyric_focus.get(idx).copied().unwrap_or(
            if self.active_lyric_index == Some(idx) {
                1.0
            } else {
                0.0
            },
        )
    }

    /// Smooth monotonic playback clock in seconds with user's lyrics offset applied.
    pub fn current_track_offset_ms(&self) -> i32 {
        self.current_track()
            .and_then(|t| self.settings.lyrics_track_offsets_ms.get(&t.id).copied())
            .unwrap_or(0)
    }

    pub fn effective_lyric_time_sec(&self) -> f32 {
        let total_ms = self.settings.lyrics_offset_ms + self.current_track_offset_ms();
        (self.smooth_pos_secs + total_ms as f32 / 1000.0).max(0.0)
    }

    /// Continuous floating-point cursor (`sekaipop` style) for buttery upward-gliding lyrics viewport.
    pub fn lyrics_cursor_value(&self) -> Option<f32> {
        if self.lyrics.is_empty() {
            return None;
        }
        Some(lumify_lyrics::lyrics_cursor(
            &self.lyrics,
            self.effective_lyric_time_sec(),
            0.45,
        ))
    }

    pub fn lyrics_animating(&self) -> bool {
        self.lyric_focus.iter().enumerate().any(|(i, &v)| {
            let target = if self.active_lyric_index == Some(i) {
                1.0
            } else {
                0.0
            };
            (v - target).abs() > 0.008
        })
    }

    /// Computes `(offset_x, opacity)` for silky, cohesive, strictly-clipped Waterfall ("Şelale") transitions.
    /// Tight top-to-bottom cascade with graceful fade-out/in so items dissolve cleanly inside the center pane
    /// and NEVER detach or bleed onto the right music panel!
    pub fn waterfall_motion(&self, row_idx: usize) -> (f32, f32) {
        if !self.theme_cfg.waterfall_transitions
            || self.prev_tab.is_none()
            || self.is_lite_effective()
        {
            return (0.0, 1.0);
        }
        let clamped_idx = row_idx.min(14) as f32;
        let t = self.tab_transition;
        if t < 0.38 {
            // Outgoing phase: top-to-bottom smooth glide right (+115px) while fading smoothly to 0
            let delay = clamped_idx * 0.013;
            let local = ((t - delay) / 0.22).clamp(0.0, 1.0);
            let ease = local * local * (3.0 - 2.0 * local);
            (ease * 115.0, (1.0 - ease).clamp(0.0, 1.0))
        } else {
            // Incoming phase: top-to-bottom smooth glide in from left (-90px -> 0) while fading smoothly in
            let delay = clamped_idx * 0.017;
            let local = (((t - 0.38) - delay) / 0.34).clamp(0.0, 1.0);
            let inv = 1.0 - local;
            let ease = inv * inv * inv;
            (-ease * 90.0, local.sqrt().clamp(0.0, 1.0))
        }
    }

    /// Which tab's content is currently visible during a Waterfall transition.
    pub fn display_tab(&self) -> NavTab {
        if let Some(prev) = self.prev_tab
            && self.theme_cfg.waterfall_transitions
            && !self.is_lite_effective()
            && self.tab_transition < 0.38
        {
            prev
        } else {
            self.active_tab
        }
    }

    pub fn mark_dirty(&mut self) {
        if self.dirty_since.is_none() {
            self.dirty_since = Some(Instant::now());
        }
        if self.settings.profile.signed_in {
            self.cloud_sync_dirty_since = Some(Instant::now());
        }
    }

    pub fn flush_dirty(&mut self, force: bool) {
        let should_flush = match self.dirty_since {
            Some(ts) => force || ts.elapsed().as_millis() >= 550,
            None => false,
        };
        if should_flush {
            self.persist_all();
            self.dirty_since = None;
        }
    }

    pub fn persist_all(&self) {
        if let Some(store) = &self.store {
            let _ = store.save_settings(&self.settings);
            if let Ok(toml_str) = self.theme_cfg.to_toml() {
                let _ = store.save_kv("theme_config_toml", &toml_str);
            }
        }
    }
}

pub fn load_wallpaper_texture(path: &Path, version: u64) -> Result<WallpaperTexture, String> {
    let img = image::open(path).map_err(|e| format!("Görsel açılamadı: {e}"))?;
    let max_dim = 1280u32;
    let resized = if img.width() > max_dim || img.height() > max_dim {
        img.resize(max_dim, max_dim, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(WallpaperTexture {
        version,
        width,
        height,
        rgba: Arc::new(rgba.into_raw()),
    })
}
