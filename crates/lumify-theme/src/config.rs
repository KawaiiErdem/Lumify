use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::color::{COLOR_PALETTES, MaterialScheme};

/// Visual surface style — completely independent of color palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeStyle {
    /// Clean, tactile Material 3 starting surface.
    #[default]
    Material3,
    /// Optical refractive glass with chromatic rim dispersion & Fresnel shine.
    LiquidGlass,
    /// Soft frosted matte translucent surfaces without heavy refraction.
    Frosted,
    /// Warm minimalist editorial paper surfaces.
    SoftPaper,
    /// High-contrast deep velvet dark surfaces.
    Velvet,
    /// User-controlled custom surface parameters.
    Custom,
}

impl ThemeStyle {
    pub const ALL: &'static [Self] = &[
        Self::Material3,
        Self::LiquidGlass,
        Self::Frosted,
        Self::SoftPaper,
        Self::Velvet,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Material3 => "Material 3",
            Self::LiquidGlass => "Sıvı Cam",
            Self::Frosted => "Buzlu Cam",
            Self::SoftPaper => "Yumuşak Kâğıt",
            Self::Velvet => "Gece Kadifesi",
            Self::Custom => "Özel Stil",
        }
    }
}

/// Animated, music-reactive blur & ambient glow placement layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BlurLayout {
    /// Full-window smooth flowing blur.
    FullCanvas,
    /// Glow & blur centered around the right/center cover stage, breathing with music.
    CoverHalo,
    /// Soft upper-left blur counter-balanced by animated glow around the right cover area.
    #[default]
    DualDiagonal,
    /// Clean left workspace with deep animated blur stage on the right.
    SplitStage,
    /// Cinematic blur & glow flowing inward from all four edges.
    AmbientFrame,
    /// Soft light & blur rising upward from the bottom player dock.
    DockBloom,
    /// Drifting organic silk blur clouds moving to the beat across the screen.
    DriftingOrbs,
    /// Freeform custom X/Y anchor position & spread controls.
    CustomAnchor,
}

impl BlurLayout {
    pub const ALL: &'static [Self] = &[
        Self::FullCanvas,
        Self::CoverHalo,
        Self::DualDiagonal,
        Self::SplitStage,
        Self::AmbientFrame,
        Self::DockBloom,
        Self::DriftingOrbs,
        Self::CustomAnchor,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::FullCanvas => "Tüm Ekran",
            Self::CoverHalo => "Kapak Etrafı Hale",
            Self::DualDiagonal => "Sol Üst + Sağ Kapak",
            Self::SplitStage => "Bölünmüş Sahne",
            Self::AmbientFrame => "Kenar Çerçevesi",
            Self::DockBloom => "Alt Oynatıcı Işığı",
            Self::DriftingOrbs => "Sürüklenen Bulutlar",
            Self::CustomAnchor => "Özel Konum (X/Y)",
        }
    }

    pub fn shader_id(self) -> u32 {
        match self {
            Self::FullCanvas => 0,
            Self::CoverHalo => 1,
            Self::DualDiagonal => 2,
            Self::SplitStage => 3,
            Self::AmbientFrame => 4,
            Self::DockBloom => 5,
            Self::DriftingOrbs => 6,
            Self::CustomAnchor => 7,
        }
    }
}

/// Dynamic placement of the persistent Now-Playing album cover card.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub enum CoverPlacement {
    /// Just right of the left navigation at the top-left of the home canvas (default).
    #[default]
    TopLeft,
    /// Anchored at top-right; header and quick picks flow dynamically on the left.
    TopRight,
    /// Tall stage column on the left of the main workspace.
    LeftStage,
    /// Tall stage column on the right of the main workspace.
    RightStage,
    /// Centered hero showcase above the track list.
    CenterHero,
    /// Freely dragged anywhere in the window (normalized 0.0..=1.0 coordinates).
    FreeFloat { x: f32, y: f32 },
}

impl CoverPlacement {
    pub fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "Sol Üst",
            Self::TopRight => "Sağ Üst",
            Self::LeftStage => "Sol Sahne",
            Self::RightStage => "Sağ Sahne",
            Self::CenterHero => "Orta",
            Self::FreeFloat { .. } => "Serbest",
        }
    }

    /// Approximate normalized screen UV of the cover center so the GPU blur halo tracks it live.
    pub fn approximate_uv(self) -> [f32; 2] {
        match self {
            Self::TopLeft => [0.22, 0.24],
            Self::TopRight => [0.82, 0.24],
            Self::LeftStage => [0.24, 0.46],
            Self::RightStage => [0.78, 0.46],
            Self::CenterHero => [0.52, 0.30],
            Self::FreeFloat { x, y } => [x.clamp(0.08, 0.92), y.clamp(0.08, 0.88)],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NavLayout {
    /// Ultra-clean minimal icon rail (default).
    #[default]
    CompactRail,
    /// Icon + text left sidebar.
    ExpandedSidebar,
    /// Top horizontal floating pill bar (no left sidebar).
    TopBar,
}

impl NavLayout {
    pub fn label(self) -> &'static str {
        match self {
            Self::CompactRail => "İkon Çubuğu",
            Self::ExpandedSidebar => "Sol Menü",
            Self::TopBar => "Üst Çubuk",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DockLayout {
    /// Centered floating capsule (Apple Music / One UI style).
    #[default]
    FloatingIsland,
    /// Full-width bottom player bar (Spotify style).
    FullWidth,
    /// Compact centered mini player.
    CompactMini,
}

impl DockLayout {
    pub fn label(self) -> &'static str {
        match self {
            Self::FloatingIsland => "Yüzen Ada",
            Self::FullWidth => "Tam Genişlik",
            Self::CompactMini => "Kompakt",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LayoutConfig {
    pub cover_placement: CoverPlacement,
    /// Logical pixel size of the square album cover card (128..=340).
    pub cover_size: f32,
    pub nav_layout: NavLayout,
    pub dock_layout: DockLayout,
    /// Scale multiplier for the bottom player dock (0.85..=1.20).
    pub dock_scale: f32,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        Self {
            cover_placement: CoverPlacement::TopLeft,
            cover_size: 184.0,
            nav_layout: NavLayout::CompactRail,
            dock_layout: DockLayout::FloatingIsland,
            dock_scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ColorMode {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BackgroundSource {
    None,
    #[default]
    DynamicCover,
    CustomImage(String),
    CustomVideo(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FontChoice {
    #[default]
    Outfit,
    RoundedMplus,
    Fredoka,
    SystemSans,
    SerifEditorial,
    MonoTechnical,
    CustomFile {
        path: String,
        family_name: String,
    },
}

impl FontChoice {
    pub fn label(&self) -> String {
        match self {
            Self::Outfit => "Outfit (Varsayılan)".into(),
            Self::RoundedMplus => "M PLUS Rounded 1c".into(),
            Self::Fredoka => "Fredoka".into(),
            Self::SystemSans => "Sistem Sans".into(),
            Self::SerifEditorial => "Editorial Serif".into(),
            Self::MonoTechnical => "Teknik Mono".into(),
            Self::CustomFile { family_name, .. } => format!("Özel: {family_name}"),
        }
    }
}

/// Fully independent custom color palette editable by users.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomPalette {
    pub primary_hex: String,
    pub secondary_hex: String,
    pub tertiary_hex: String,
    pub background_hex: String,
    pub surface_hex: String,
}

impl Default for CustomPalette {
    fn default() -> Self {
        Self {
            primary_hex: "#F29BB2".into(),
            secondary_hex: "#E8B4C8".into(),
            tertiary_hex: "#F7C6B6".into(),
            background_hex: "#171115".into(),
            surface_hex: "#241A20".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeConfig {
    pub name: String,
    pub style: ThemeStyle,
    pub color_mode: ColorMode,
    /// Selected index into `COLOR_PALETTES` (0 = Sakura, Lumi's signature primary color).
    #[serde(default)]
    pub palette_index: usize,
    /// When true, uses `custom_palette` instead of `COLOR_PALETTES[palette_index]`.
    #[serde(default)]
    pub use_custom_palette: bool,
    #[serde(default)]
    pub custom_palette: CustomPalette,

    // Backdrop & Animated Music-Reactive Blur Engine
    pub background: BackgroundSource,
    #[serde(default)]
    pub blur_layout: BlurLayout,
    pub blur_intensity: f32,
    pub darkness: f32,
    #[serde(default = "default_anchor_x")]
    pub blur_anchor_x: f32,
    #[serde(default = "default_anchor_y")]
    pub blur_anchor_y: f32,
    #[serde(default = "default_blur_spread")]
    pub blur_spread: f32,
    #[serde(default = "default_motion_speed")]
    pub blur_motion_speed: f32,
    #[serde(default = "default_reactivity")]
    pub music_reactivity: f32,

    // Surface & Liquid Glass / Custom Optics
    pub glass_refraction: f32,
    #[serde(default)]
    pub prism_border: bool,
    #[serde(default)]
    pub glass_dispersion: f32,
    #[serde(default = "default_rim_glow")]
    pub glass_rim_glow: f32,
    pub glass_opacity: f32,
    #[serde(default = "default_border_width")]
    pub border_width: f32,
    pub corner_radius: f32,
    pub animation_intensity: f32,
    pub font: FontChoice,
    #[serde(default)]
    pub layout: LayoutConfig,
}

fn default_anchor_x() -> f32 {
    0.72
}
fn default_anchor_y() -> f32 {
    0.42
}
fn default_blur_spread() -> f32 {
    0.62
}
fn default_motion_speed() -> f32 {
    0.85
}
fn default_reactivity() -> f32 {
    0.80
}
fn default_rim_glow() -> f32 {
    0.65
}
fn default_border_width() -> f32 {
    1.1
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self::material3_sakura()
    }
}

impl ThemeConfig {
    /// Default starting theme: clean Material 3 with Lumi's signature Sakura color.
    pub fn material3_sakura() -> Self {
        Self {
            name: "Material 3".into(),
            style: ThemeStyle::Material3,
            color_mode: ColorMode::Dark,
            palette_index: 0, // Sakura
            use_custom_palette: false,
            custom_palette: CustomPalette::default(),
            background: BackgroundSource::DynamicCover,
            blur_layout: BlurLayout::CoverHalo,
            blur_intensity: 0.48,
            darkness: 0.62,
            blur_anchor_x: 0.22,
            blur_anchor_y: 0.24,
            blur_spread: 0.62,
            blur_motion_speed: 0.85,
            music_reactivity: 0.85,
            glass_refraction: 0.0,
            prism_border: false,
            glass_dispersion: 0.0,
            glass_rim_glow: 0.22,
            glass_opacity: 0.92,
            border_width: 1.0,
            corner_radius: 22.0,
            animation_intensity: 1.20,
            font: FontChoice::Outfit,
            layout: LayoutConfig::default(),
        }
    }

    /// Applies optical defaults for a chosen surface style WITHOUT wiping the user's color palette!
    pub fn apply_surface_style(&mut self, style: ThemeStyle) {
        self.style = style;
        self.name = style.label().to_string();
        match style {
            ThemeStyle::Material3 => {
                self.glass_refraction = 0.0;
                self.glass_dispersion = 0.0;
                self.glass_rim_glow = 0.20;
                self.glass_opacity = 0.92;
                self.border_width = 1.0;
                self.corner_radius = 22.0;
            }
            ThemeStyle::LiquidGlass => {
                // Pure crystal white/silver Apple-style optical glass by default (no neon rainbow!)
                self.glass_refraction = 0.88;
                if !self.prism_border {
                    self.glass_dispersion = 0.0;
                }
                self.glass_rim_glow = 0.86;
                self.glass_opacity = 0.18;
                self.border_width = 1.25;
                self.corner_radius = 26.0;
            }
            ThemeStyle::Frosted => {
                self.glass_refraction = 0.18;
                self.glass_dispersion = 0.08;
                self.glass_rim_glow = 0.36;
                self.glass_opacity = 0.44;
                self.border_width = 1.0;
                self.corner_radius = 22.0;
            }
            ThemeStyle::SoftPaper => {
                self.glass_refraction = 0.0;
                self.glass_dispersion = 0.0;
                self.glass_rim_glow = 0.10;
                self.glass_opacity = 0.98;
                self.border_width = 1.0;
                self.corner_radius = 16.0;
            }
            ThemeStyle::Velvet => {
                self.glass_refraction = 0.10;
                self.glass_dispersion = 0.0;
                self.glass_rim_glow = 0.28;
                self.glass_opacity = 0.96;
                self.border_width = 0.8;
                self.corner_radius = 18.0;
            }
            ThemeStyle::Custom => {}
        }
    }

    pub fn target_glass_mix(&self) -> f32 {
        match self.style {
            ThemeStyle::Material3 | ThemeStyle::SoftPaper => 0.0,
            ThemeStyle::Velvet => 0.14,
            ThemeStyle::Frosted => 0.52,
            ThemeStyle::LiquidGlass => 1.0,
            ThemeStyle::Custom => (self.glass_refraction * 0.65 + (1.0 - self.glass_opacity) * 0.45)
                .clamp(0.0, 1.0),
        }
    }

    pub fn scheme(&self) -> MaterialScheme {
        if self.use_custom_palette {
            let mut s = MaterialScheme::from_custom(&self.custom_palette, self.color_mode);
            if self.style == ThemeStyle::Velvet && self.color_mode == ColorMode::Dark {
                s.background = crate::color::Rgba::rgb(0.032, 0.028, 0.036);
                s.surface_container = crate::color::Rgba::rgb(0.068, 0.058, 0.072);
                s.surface_container_low = crate::color::Rgba::rgb(0.050, 0.044, 0.054);
                s.surface_container_high = crate::color::Rgba::rgb(0.095, 0.082, 0.100);
            }
            return s;
        }

        let preset = COLOR_PALETTES
            .get(self.palette_index)
            .unwrap_or(&COLOR_PALETTES[0]);
        let mut s = MaterialScheme::from_palette(
            preset.primary_hex,
            Some(preset.secondary_hex),
            Some(preset.tertiary_hex),
            self.color_mode,
        );
        if self.style == ThemeStyle::Velvet && self.color_mode == ColorMode::Dark {
            s.background = crate::color::Rgba::rgb(0.032, 0.028, 0.036);
            s.surface_container = crate::color::Rgba::rgb(0.068, 0.058, 0.072);
            s.surface_container_low = crate::color::Rgba::rgb(0.050, 0.044, 0.054);
            s.surface_container_high = crate::color::Rgba::rgb(0.095, 0.082, 0.100);
        }
        s
    }

    pub fn to_toml(&self) -> Result<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    pub fn from_toml(src: &str) -> Result<Self> {
        Ok(toml::from_str(src)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_twenty_palettes_starting_with_sakura() {
        assert_eq!(COLOR_PALETTES.len(), 20);
        assert_eq!(COLOR_PALETTES[0].id, "sakura");
        let cfg = ThemeConfig::material3_sakura();
        assert_eq!(cfg.palette_index, 0);
        assert_eq!(cfg.style, ThemeStyle::Material3);
    }

    #[test]
    fn theme_toml_roundtrip() {
        let mut cfg = ThemeConfig::material3_sakura();
        cfg.apply_surface_style(ThemeStyle::LiquidGlass);
        cfg.blur_layout = BlurLayout::CoverHalo;
        let encoded = cfg.to_toml().expect("encode toml");
        let decoded = ThemeConfig::from_toml(&encoded).expect("decode toml");
        assert_eq!(cfg, decoded);
    }
}
