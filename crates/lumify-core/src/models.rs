use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProviderKind {
    Local,
    YouTubeMusic,
    SoundCloud,
    SpotifyPremium,
    Deezer,
    AppleMusic,
}

impl ProviderKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Local => "Yerel",
            Self::YouTubeMusic => "YouTube Music",
            Self::SoundCloud => "SoundCloud",
            Self::SpotifyPremium => "Spotify",
            Self::Deezer => "Deezer",
            Self::AppleMusic => "Apple Music",
        }
    }

    pub fn supports_offline_download(self) -> bool {
        matches!(
            self,
            Self::YouTubeMusic
                | Self::SoundCloud
                | Self::Deezer
                | Self::AppleMusic
                | Self::SpotifyPremium
                | Self::Local
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub provider: ProviderKind,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub source_uri: String,
    pub cover_path: Option<String>,
    pub cover_url: Option<String>,
    pub is_downloaded: bool,
    pub has_video: bool,
}

impl Track {
    pub fn formatted_duration(&self) -> String {
        format_duration_ms(self.duration_ms)
    }
}

pub fn format_duration_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins}:{secs:02}")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub description: String,
    pub track_ids: Vec<String>,
    #[serde(default)]
    pub cover_path: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PlaybackStatus {
    #[default]
    Stopped,
    Playing,
    Paused,
    Buffering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ShuffleMode {
    #[default]
    Off,
    /// Standard random shuffle.
    Normal,
    /// Spotify-style Smart Shuffle (weaves AI-recommended similar songs into the queue).
    SmartAi,
}

impl ShuffleMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Normal,
            Self::Normal => Self::SmartAi,
            Self::SmartAi => Self::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PerformanceMode {
    /// Full GPU mode (wgpu shaders, Liquid Glass, Dual-Kawase blur, video backgrounds, <= 250 MB RAM).
    #[default]
    Full,
    /// Ultra-Lite mode (tiny-skia software backend, 0 MB VRAM, basic animations only, ~50 MB RAM).
    UltraLite,
}

impl PerformanceMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "Full Mod (<= 250 MB)",
            Self::UltraLite => "Ultra-Lite Mod (~50 MB)",
        }
    }

    pub fn is_lite(self) -> bool {
        matches!(self, Self::UltraLite)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordTiming {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncedLyricLine {
    pub timestamp_ms: u64,
    pub text: String,
    #[serde(default)]
    pub words: Vec<WordTiming>,
    #[serde(default = "default_true")]
    pub is_synced: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct UserProfile {
    #[serde(default)]
    pub signed_in: bool,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub avatar_path: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub last_synced_at: Option<String>,
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub token_expires_at: u64,
    #[serde(default)]
    pub auth_provider: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SpotifyAccountConfig {
    pub connected: bool,
    pub username: Option<String>,
    pub client_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscordConfig {
    pub enabled: bool,
    pub show_live_lyrics: bool,
    pub client_id: String,
}

impl Default for DiscordConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            show_live_lyrics: true,
            client_id: "1588125004761927682".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdaterConfig {
    pub auto_check: bool,
    pub github_repo: String,
}

impl Default for UpdaterConfig {
    fn default() -> Self {
        Self {
            auto_check: true,
            github_repo: "KawaiiErdem/Lumify".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum EqPreset {
    #[default]
    Flat,
    BassBoost,
    DeepBass,
    Vocal,
    Night,
    Rock,
    Electronic,
    LoFi,
    Acoustic,
    Custom,
}

impl EqPreset {
    pub const ALL: &'static [Self] = &[
        Self::Flat,
        Self::BassBoost,
        Self::DeepBass,
        Self::Vocal,
        Self::Night,
        Self::Rock,
        Self::Electronic,
        Self::LoFi,
        Self::Acoustic,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Flat => "Dengeli",
            Self::BassBoost => "Bass Boost",
            Self::DeepBass => "Derin Bass",
            Self::Vocal => "Vokal",
            Self::Night => "Gece Modu",
            Self::Rock => "Rock",
            Self::Electronic => "Elektronik",
            Self::LoFi => "Lo-Fi",
            Self::Acoustic => "Akustik",
            Self::Custom => "Özel",
        }
    }

    /// 5-band smooth mastering gains in dB: [60 Hz, 230 Hz, 910 Hz, 3.6 kHz, 14 kHz]
    /// Carefully balanced to avoid muddiness and digital clipping.
    pub fn bands_db(self) -> [f32; 5] {
        match self {
            Self::Flat => [0.0, 0.0, 0.0, 0.0, 0.0],
            Self::BassBoost => [3.8, 2.0, -0.5, 0.8, 1.5],
            Self::DeepBass => [5.0, 2.4, -1.2, 0.6, 1.8],
            Self::Vocal => [-1.5, 0.5, 2.8, 2.4, 1.0],
            Self::Night => [1.8, 1.0, 0.0, -1.8, -3.0],
            Self::Rock => [3.0, 1.2, -0.8, 2.4, 3.2],
            Self::Electronic => [4.0, 1.6, -0.4, 2.0, 3.2],
            Self::LoFi => [2.2, 1.8, 0.6, -2.5, -4.5],
            Self::Acoustic => [1.4, 1.0, 1.2, 1.8, 2.2],
            Self::Custom => [0.0, 0.0, 0.0, 0.0, 0.0],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub preset: EqPreset,
    /// 5-band dB gains (-12.0 ..= +12.0): 60Hz, 230Hz, 910Hz, 3.6kHz, 14kHz
    #[serde(default)]
    pub bands_db: [f32; 5],
    /// Extra low-shelf bass boost (0.0 ..= 10.0 dB)
    #[serde(default)]
    pub bass_boost_db: f32,
    /// Preamp gain (-6.0 ..= +6.0 dB)
    #[serde(default)]
    pub preamp_db: f32,
}

impl Default for EqSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: EqPreset::Flat,
            bands_db: [0.0; 5],
            bass_boost_db: 0.0,
            preamp_db: 0.0,
        }
    }
}

impl EqSettings {
    pub fn apply_preset(&mut self, preset: EqPreset) {
        self.preset = preset;
        if preset != EqPreset::Custom {
            self.bands_db = preset.bands_db();
            self.bass_boost_db = match preset {
                EqPreset::BassBoost => 1.5,
                EqPreset::DeepBass => 2.5,
                _ => 0.0,
            };
        }
        self.enabled = preset != EqPreset::Flat || self.bass_boost_db > 0.1;
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    pub onboarding_completed: bool,
    #[serde(default = "default_language")]
    pub language: String,
    pub performance_mode: PerformanceMode,
    #[serde(default)]
    pub music_folders: Vec<String>,
    pub discord: DiscordConfig,
    pub spotify: SpotifyAccountConfig,
    pub updater: UpdaterConfig,
    pub volume: f32,
    #[serde(default)]
    pub show_ram_telemetry: bool,
    pub downloads_dir: Option<String>,
    #[serde(default)]
    pub eq: EqSettings,
    #[serde(default = "default_true")]
    pub ai_smart_mix: bool,
    #[serde(default = "default_true")]
    pub auto_play_similar: bool,
    #[serde(default = "default_true")]
    pub lyrics_panel_open: bool,
    #[serde(default = "default_true")]
    pub lyrics_blur_inactive: bool,
    #[serde(default)]
    pub lyrics_translate_enabled: bool,
    #[serde(default = "default_language")]
    pub lyrics_translate_lang: String,
    #[serde(default)]
    pub lyrics_offset_ms: i32,
    #[serde(default)]
    pub lyrics_track_offsets_ms: std::collections::HashMap<String, i32>,
    #[serde(default)]
    pub better_lyrics_api_key: String,
    #[serde(default)]
    pub fullscreen_visualizer_mode: u8,
    #[serde(default = "default_effect_strength")]
    pub fullscreen_effect_strength: f32,
    #[serde(default = "default_true")]
    pub normalize_volume: bool,
    #[serde(default)]
    pub crossfade_secs: f32,
    #[serde(default = "default_audio_quality")]
    pub audio_quality: String,
    #[serde(default)]
    pub profile: UserProfile,
    #[serde(default)]
    pub supabase_url: String,
    #[serde(default)]
    pub supabase_anon_key: String,
}

fn default_effect_strength() -> f32 {
    1.45
}

fn default_language() -> String {
    "tr".to_string()
}

fn default_true() -> bool {
    true
}

fn default_audio_quality() -> String {
    "En Yüksek (Opus/FLAC)".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        let downloads_dir = dirs::audio_dir()
            .or_else(dirs::data_local_dir)
            .map(|p| p.join("Lumify Downloads").to_string_lossy().to_string());

        Self {
            onboarding_completed: false,
            language: default_language(),
            performance_mode: PerformanceMode::Full,
            music_folders: Vec::new(),
            discord: DiscordConfig::default(),
            spotify: SpotifyAccountConfig::default(),
            updater: UpdaterConfig::default(),
            volume: 0.85,
            show_ram_telemetry: false,
            downloads_dir,
            eq: EqSettings::default(),
            ai_smart_mix: true,
            auto_play_similar: true,
            lyrics_panel_open: true,
            lyrics_blur_inactive: true,
            lyrics_translate_enabled: false,
            lyrics_translate_lang: default_language(),
            lyrics_offset_ms: 0,
            lyrics_track_offsets_ms: std::collections::HashMap::new(),
            better_lyrics_api_key: String::new(),
            fullscreen_visualizer_mode: 0,
            fullscreen_effect_strength: default_effect_strength(),
            normalize_volume: true,
            crossfade_secs: 0.0,
            audio_quality: default_audio_quality(),
            profile: UserProfile::default(),
            supabase_url: String::new(),
            supabase_anon_key: String::new(),
        }
    }
}
