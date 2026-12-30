use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use lumify_audio::AudioEngine;
use lumify_core::{
    AppSettings, LumifyStore, PerformanceMode, PlaybackStatus, ProviderKind, RepeatMode,
    SyncedLyricLine, Track,
};
use lumify_discord::{DiscordPresenceManager, PresenceSnapshot};
use lumify_i18n::{Language, Strings, strings};
use lumify_theme::{
    BlurLayout, CoverPlacement, DockLayout, FontChoice, MaterialScheme, NavLayout, Spring,
    SpringConfig, ThemeConfig, ThemeStyle,
};
use lumify_updater::ReleaseInfo;

use crate::shaders::WallpaperTexture;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Home,
    Library,
    NowPlaying,
    Appearance,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioTab {
    Surface,
    Colors,
    Backdrop,
    Fonts,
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
    WindowEvent {
        cursor: Option<(f32, f32)>,
        released: bool,
        resized: Option<(f32, f32)>,
    },

    // Navigation & Language & Onboarding
    SelectTab(NavTab),
    SelectStudioTab(StudioTab),
    SelectLanguage(Language),
    OnboardingNext,
    OnboardingPrev,
    CompleteOnboarding,
    ReopenOnboarding,

    // Interactive Layout Editor
    ToggleEditLayout,
    SetCoverPlacement(CoverPlacement),
    SetCoverSize(f32),
    BeginCoverDrag,
    SetNavLayout(NavLayout),
    SetDockLayout(DockLayout),
    SetDockScale(f32),
    ResetLayout,

    // Audio & Queue
    PlayTrackByIndex(usize),
    PlayDemoSoundcheck,
    TogglePlayPause,
    NextTrack,
    PrevTrack,
    SeekToRatio(f32),
    SetVolume(f32),
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,

    // Library & Sources
    SearchChanged(String),
    FilterProvider(Option<ProviderKind>),
    PickMusicFolder,
    MusicFolderPicked(Option<String>),
    RescanLibrary,
    SpotifyUsernameChanged(String),
    ConnectSpotifyPremium,
    DisconnectSpotifyPremium,

    // Surface Theme & Glass / Custom Controls
    SetThemeStyle(ThemeStyle),
    ToggleColorMode,
    TogglePrismBorder(bool),
    SetGlassRefraction(f32),
    SetGlassDispersion(f32),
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
    CheckForUpdates,
    UpdateCheckFinished(Result<Option<ReleaseInfo>, String>),
    ClearNotice,
}

pub struct SpringBank {
    pub glass_mix: Spring,
    pub play_morph: Spring,
    pub press_pulse: Spring,
    pub step_progress: Spring,
    pub audio_energy: Spring,
    pub cover_size: Spring,
    pub cover_x: Spring,
    pub cover_y: Spring,
    pub dock_scale: Spring,
    pub edit_bar: Spring,
}

impl SpringBank {
    pub fn new(initial_glass: f32, cover_size: f32, cover_uv: [f32; 2], dock_scale: f32) -> Self {
        Self {
            glass_mix: Spring::new(initial_glass, SpringConfig::FLUID),
            play_morph: Spring::new(0.0, SpringConfig::BOUNCY),
            press_pulse: Spring::new(0.0, SpringConfig::SNAPPY),
            step_progress: Spring::new(0.0, SpringConfig::FLUID),
            audio_energy: Spring::new(0.0, SpringConfig::GENTLE),
            cover_size: Spring::new(cover_size, SpringConfig::BOUNCY),
            cover_x: Spring::new(cover_uv[0], SpringConfig::FLUID),
            cover_y: Spring::new(cover_uv[1], SpringConfig::FLUID),
            dock_scale: Spring::new(dock_scale, SpringConfig::FLUID),
            edit_bar: Spring::new(0.0, SpringConfig::SNAPPY),
        }
    }

    pub fn any_active(&self) -> bool {
        !self.glass_mix.is_settled()
            || !self.play_morph.is_settled()
            || !self.press_pulse.is_settled()
            || !self.step_progress.is_settled()
            || !self.audio_energy.is_settled()
            || !self.cover_size.is_settled()
            || !self.cover_x.is_settled()
            || !self.cover_y.is_settled()
            || !self.dock_scale.is_settled()
            || !self.edit_bar.is_settled()
    }

    pub fn step(&mut self, dt: f32, intensity: f32) {
        self.glass_mix.step(dt, intensity);
        self.play_morph.step(dt, intensity);
        self.press_pulse.step(dt, intensity);
        self.step_progress.step(dt, intensity);
        self.audio_energy.step(dt, intensity);
        self.cover_size.step(dt, intensity);
        self.cover_x.step(dt, intensity);
        self.cover_y.step(dt, intensity);
        self.dock_scale.step(dt, intensity);
        self.edit_bar.step(dt, intensity);
    }
}

pub struct LumifyApp {
    pub store: Option<LumifyStore>,
    pub settings: AppSettings,
    pub language: Language,
    pub theme_cfg: ThemeConfig,
    pub active_scheme: MaterialScheme,
    pub target_scheme: MaterialScheme,
    pub springs: SpringBank,

    pub is_lite_runtime: bool,
    pub pending_restart_for_mode: bool,
    pub active_tab: NavTab,
    pub studio_tab: StudioTab,
    pub onboarding_active: bool,
    pub onboarding_step: OnboardingStep,

    pub edit_layout_mode: bool,
    pub dragging_cover: bool,
    pub window_size: (f32, f32),

    pub audio: AudioEngine,
    pub tracks: Vec<Track>,
    pub current_track_index: Option<usize>,
    pub playback_status: PlaybackStatus,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub pre_mute_volume: f32,
    pub shuffle: bool,
    pub repeat: RepeatMode,

    pub search_query: String,
    pub provider_filter: Option<ProviderKind>,
    pub spotify_username_input: String,

    pub lyrics: Vec<SyncedLyricLine>,
    pub active_lyric_index: Option<usize>,
    pub discord: DiscordPresenceManager,
    pub discord_preview: Option<PresenceSnapshot>,

    pub wallpaper: Option<WallpaperTexture>,
    pub wallpaper_version: u64,
    pub notice: Option<String>,
    pub latest_release: Option<ReleaseInfo>,
    pub checking_updates: bool,

    pub last_frame: Instant,
    pub shader_time: f32,
}

impl LumifyApp {
    pub fn tr(&self) -> &'static Strings {
        strings(self.language)
    }

    pub fn is_lite_effective(&self) -> bool {
        self.is_lite_runtime || self.settings.performance_mode.is_lite()
    }

    pub fn current_track(&self) -> Option<&Track> {
        self.current_track_index.and_then(|i| self.tracks.get(i))
    }

    pub fn filtered_tracks(&self) -> Vec<(usize, &Track)> {
        let q = self.search_query.trim().to_lowercase();
        self.tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                if let Some(pf) = self.provider_filter
                    && t.provider != pf
                {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                t.title.to_lowercase().contains(&q)
                    || t.artist.to_lowercase().contains(&q)
                    || t.album.to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn active_lyric_text(&self) -> Option<&str> {
        self.active_lyric_index
            .and_then(|i| self.lyrics.get(i))
            .map(|l| l.text.as_str())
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
