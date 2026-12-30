use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::color::MaterialScheme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeStyle {
    /// Clean, tactile Material 3 starting theme.
    #[default]
    Material3,
    /// GPU WGSL Liquid Glass with refraction, Fresnel rim, and Dual-Kawase blur.
    LiquidGlass,
}

impl ThemeStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Material3 => "Material 3",
            Self::LiquidGlass => "Liquid Glass",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ColorMode {
    #[default]
    Dark,
    Light,
}

impl ColorMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Koyu",
            Self::Light => "Acik",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BackgroundSource {
    /// Pure tonal surface (no backdrop texture).
    None,
    /// Smooth ambient gradient derived from seed / active cover art.
    #[default]
    DynamicCover,
    /// User-selected custom wallpaper image (PNG/JPG/WebP).
    CustomImage(String),
    /// User-selected looping ambient video (MP4/WebM, Full mode).
    CustomVideo(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FontChoice {
    #[default]
    FiraSans,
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
            Self::FiraSans => "Fira Sans (Varsayilan)".into(),
            Self::SystemSans => "Sistem Sans".into(),
            Self::SerifEditorial => "Editorial Serif".into(),
            Self::MonoTechnical => "Teknik Mono".into(),
            Self::CustomFile { family_name, .. } => format!("Ozel: {family_name}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeConfig {
    pub name: String,
    pub style: ThemeStyle,
    pub color_mode: ColorMode,
    pub seed_hex: String,
    pub background: BackgroundSource,
    /// 0.0 (sharp) to 1.0 (heavy frosted blur).
    pub blur_intensity: f32,
    /// 0.0 (bright background) to 0.92 (deep scrim dimming).
    pub darkness: f32,
    /// 0.0 to 1.0 optical Liquid Glass refraction & rim highlight strength.
    pub glass_refraction: f32,
    /// Panel fill opacity in Liquid Glass / textured modes.
    pub glass_opacity: f32,
    /// Corner radius in logical pixels.
    pub corner_radius: f32,
    /// Spring animation liveliness multiplier (0.5..=1.5).
    pub animation_intensity: f32,
    pub font: FontChoice,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self::material3_default()
    }
}

impl ThemeConfig {
    /// Default first-launch Material 3 theme (Terracotta Clay).
    pub fn material3_default() -> Self {
        Self {
            name: "Material 3 - Terracotta".into(),
            style: ThemeStyle::Material3,
            color_mode: ColorMode::Dark,
            seed_hex: "#C86D51".into(),
            background: BackgroundSource::DynamicCover,
            blur_intensity: 0.35,
            darkness: 0.72,
            glass_refraction: 0.0,
            glass_opacity: 0.92,
            corner_radius: 20.0,
            animation_intensity: 1.15,
            font: FontChoice::FiraSans,
        }
    }

    pub fn material3_light_editorial() -> Self {
        Self {
            name: "Material 3 - Kagit Acik".into(),
            style: ThemeStyle::Material3,
            color_mode: ColorMode::Light,
            seed_hex: "#588B76".into(),
            background: BackgroundSource::None,
            blur_intensity: 0.2,
            darkness: 0.08,
            glass_refraction: 0.0,
            glass_opacity: 0.96,
            corner_radius: 22.0,
            animation_intensity: 1.1,
            font: FontChoice::SerifEditorial,
        }
    }

    pub fn liquid_glass_crystal() -> Self {
        Self {
            name: "Liquid Glass - Kristal".into(),
            style: ThemeStyle::LiquidGlass,
            color_mode: ColorMode::Dark,
            seed_hex: "#4C7BB3".into(),
            background: BackgroundSource::DynamicCover,
            blur_intensity: 0.68,
            darkness: 0.46,
            glass_refraction: 0.85,
            glass_opacity: 0.20,
            corner_radius: 24.0,
            animation_intensity: 1.30,
            font: FontChoice::FiraSans,
        }
    }

    pub fn liquid_glass_amber() -> Self {
        Self {
            name: "Liquid Glass - Kehribar Plak".into(),
            style: ThemeStyle::LiquidGlass,
            color_mode: ColorMode::Dark,
            seed_hex: "#C7923E".into(),
            background: BackgroundSource::DynamicCover,
            blur_intensity: 0.56,
            darkness: 0.54,
            glass_refraction: 0.75,
            glass_opacity: 0.24,
            corner_radius: 22.0,
            animation_intensity: 1.25,
            font: FontChoice::FiraSans,
        }
    }

    pub fn liquid_glass_rose() -> Self {
        Self {
            name: "Liquid Glass - Gul Sisi".into(),
            style: ThemeStyle::LiquidGlass,
            color_mode: ColorMode::Dark,
            seed_hex: "#B55D75".into(),
            background: BackgroundSource::DynamicCover,
            blur_intensity: 0.76,
            darkness: 0.50,
            glass_refraction: 0.92,
            glass_opacity: 0.18,
            corner_radius: 26.0,
            animation_intensity: 1.35,
            font: FontChoice::FiraSans,
        }
    }

    pub fn builtin_presets() -> Vec<Self> {
        vec![
            Self::material3_default(),
            Self::material3_light_editorial(),
            Self::liquid_glass_crystal(),
            Self::liquid_glass_amber(),
            Self::liquid_glass_rose(),
        ]
    }

    pub fn scheme(&self) -> MaterialScheme {
        MaterialScheme::from_seed(&self.seed_hex, self.color_mode)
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
    fn theme_toml_roundtrip() {
        let cfg = ThemeConfig::liquid_glass_crystal();
        let encoded = cfg.to_toml().expect("encode toml");
        let decoded = ThemeConfig::from_toml(&encoded).expect("decode toml");
        assert_eq!(cfg, decoded);
    }
}
