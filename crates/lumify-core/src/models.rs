use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProviderKind {
    Local,
    YouTubeMusic,
    SoundCloud,
    SpotifyPremium,
}

impl ProviderKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Local => "Yerel",
            Self::YouTubeMusic => "YouTube Music",
            Self::SoundCloud => "SoundCloud",
            Self::SpotifyPremium => "Spotify Premium",
        }
    }

    pub fn supports_offline_download(self) -> bool {
        matches!(self, Self::YouTubeMusic | Self::SoundCloud | Self::Local)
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
pub struct SyncedLyricLine {
    pub timestamp_ms: u64,
    pub text: String,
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
            client_id: "1324567890123456789".to_string(),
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
            github_repo: "KawaiiErdem/lumify".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    pub onboarding_completed: bool,
    #[serde(default = "default_language")]
    pub language: String,
    pub performance_mode: PerformanceMode,
    pub music_folders: Vec<String>,
    pub discord: DiscordConfig,
    pub spotify: SpotifyAccountConfig,
    pub updater: UpdaterConfig,
    pub volume: f32,
    pub show_ram_telemetry: bool,
    pub downloads_dir: Option<String>,
}

fn default_language() -> String {
    "tr".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        let mut folders = Vec::new();
        if let Some(audio_dir) = dirs::audio_dir()
            && audio_dir.exists()
        {
            folders.push(audio_dir.to_string_lossy().to_string());
        }
        let downloads_dir = dirs::audio_dir()
            .or_else(dirs::data_local_dir)
            .map(|p| p.join("Lumify Downloads").to_string_lossy().to_string());

        Self {
            onboarding_completed: false,
            language: default_language(),
            performance_mode: PerformanceMode::Full,
            music_folders: folders,
            discord: DiscordConfig::default(),
            spotify: SpotifyAccountConfig::default(),
            updater: UpdaterConfig::default(),
            volume: 0.85,
            show_ram_telemetry: false,
            downloads_dir,
        }
    }
}
