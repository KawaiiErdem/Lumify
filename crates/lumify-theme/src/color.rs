use serde::{Deserialize, Serialize};

use crate::config::ColorMode;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let s = hex.trim().trim_start_matches('#');
        match s.len() {
            6 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()? as f32 / 255.0;
                let g = u8::from_str_radix(&s[2..4], 16).ok()? as f32 / 255.0;
                let b = u8::from_str_radix(&s[4..6], 16).ok()? as f32 / 255.0;
                Some(Self::rgb(r, g, b))
            }
            8 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()? as f32 / 255.0;
                let g = u8::from_str_radix(&s[2..4], 16).ok()? as f32 / 255.0;
                let b = u8::from_str_radix(&s[4..6], 16).ok()? as f32 / 255.0;
                let a = u8::from_str_radix(&s[6..8], 16).ok()? as f32 / 255.0;
                Some(Self::new(r, g, b, a))
            }
            _ => None,
        }
    }

    pub fn to_hex(self) -> String {
        let r = (self.r.clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (self.g.clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (self.b.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{r:02X}{g:02X}{b:02X}")
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self {
            a: a.clamp(0.0, 1.0),
            ..self
        }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

fn rgb_to_hsl(c: Rgba) -> (f32, f32, f32) {
    let max = c.r.max(c.g).max(c.b);
    let min = c.r.min(c.g).min(c.b);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d.abs() < 1e-5 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let mut h = if (max - c.r).abs() < 1e-5 {
        (c.g - c.b) / d + if c.g < c.b { 6.0 } else { 0.0 }
    } else if (max - c.g).abs() < 1e-5 {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    };
    h /= 6.0;
    (h, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> Rgba {
    let h = h.rem_euclid(1.0);
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    if s.abs() < 1e-5 {
        return Rgba::rgb(l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue_to_rgb = |t: f32| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    Rgba::rgb(
        hue_to_rgb(h + 1.0 / 3.0),
        hue_to_rgb(h),
        hue_to_rgb(h - 1.0 / 3.0),
    )
}

#[derive(Debug, Clone, Copy)]
pub struct SeedPreset {
    pub name: &'static str,
    pub hex: &'static str,
}

/// Curated editorial Material 3 seed palette (avoids generic neon defaults).
pub const SEED_PRESETS: &[SeedPreset] = &[
    SeedPreset {
        name: "Terracotta",
        hex: "#C86D51",
    },
    SeedPreset {
        name: "Adaçayi",
        hex: "#588B76",
    },
    SeedPreset {
        name: "Kobalt",
        hex: "#4C7BB3",
    },
    SeedPreset {
        name: "Kehribar",
        hex: "#C7923E",
    },
    SeedPreset {
        name: "Gul Kurusu",
        hex: "#B55D75",
    },
    SeedPreset {
        name: "Arduvaz",
        hex: "#7E8790",
    },
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialScheme {
    pub background: Rgba,
    pub surface: Rgba,
    pub surface_container_lowest: Rgba,
    pub surface_container_low: Rgba,
    pub surface_container: Rgba,
    pub surface_container_high: Rgba,
    pub surface_container_highest: Rgba,
    pub primary: Rgba,
    pub on_primary: Rgba,
    pub primary_container: Rgba,
    pub on_primary_container: Rgba,
    pub secondary: Rgba,
    pub secondary_container: Rgba,
    pub on_secondary_container: Rgba,
    pub tertiary: Rgba,
    pub on_surface: Rgba,
    pub on_surface_variant: Rgba,
    pub outline: Rgba,
    pub outline_variant: Rgba,
    pub error: Rgba,
}

impl MaterialScheme {
    pub fn from_seed(seed_hex: &str, mode: ColorMode) -> Self {
        let seed = Rgba::from_hex(seed_hex).unwrap_or_else(|| Rgba::from_hex("#C86D51").unwrap());
        let (h, s, _) = rgb_to_hsl(seed);
        let neutral_sat = (s * 0.16).clamp(0.03, 0.12);
        let primary_sat = s.clamp(0.28, 0.72);
        let secondary_h = (h + 0.055).rem_euclid(1.0);
        let tertiary_h = (h + 0.14).rem_euclid(1.0);

        match mode {
            ColorMode::Dark => Self {
                background: hsl_to_rgb(h, neutral_sat, 0.075),
                surface: hsl_to_rgb(h, neutral_sat, 0.09),
                surface_container_lowest: hsl_to_rgb(h, neutral_sat, 0.06),
                surface_container_low: hsl_to_rgb(h, neutral_sat, 0.11),
                surface_container: hsl_to_rgb(h, neutral_sat * 1.15, 0.135),
                surface_container_high: hsl_to_rgb(h, neutral_sat * 1.25, 0.165),
                surface_container_highest: hsl_to_rgb(h, neutral_sat * 1.35, 0.205),
                primary: hsl_to_rgb(h, primary_sat, 0.76),
                on_primary: hsl_to_rgb(h, primary_sat, 0.14),
                primary_container: hsl_to_rgb(h, primary_sat * 0.78, 0.28),
                on_primary_container: hsl_to_rgb(h, primary_sat * 0.65, 0.92),
                secondary: hsl_to_rgb(secondary_h, primary_sat * 0.48, 0.74),
                secondary_container: hsl_to_rgb(secondary_h, primary_sat * 0.40, 0.24),
                on_secondary_container: hsl_to_rgb(secondary_h, primary_sat * 0.35, 0.90),
                tertiary: hsl_to_rgb(tertiary_h, primary_sat * 0.52, 0.72),
                on_surface: hsl_to_rgb(h, neutral_sat * 0.6, 0.92),
                on_surface_variant: hsl_to_rgb(h, neutral_sat * 0.9, 0.70),
                outline: hsl_to_rgb(h, neutral_sat * 1.1, 0.46),
                outline_variant: hsl_to_rgb(h, neutral_sat * 1.0, 0.25),
                error: Rgba::rgb(0.95, 0.46, 0.44),
            },
            ColorMode::Light => Self {
                background: hsl_to_rgb(h, neutral_sat * 0.9, 0.975),
                surface: hsl_to_rgb(h, neutral_sat * 0.9, 0.965),
                surface_container_lowest: hsl_to_rgb(h, neutral_sat * 0.4, 0.995),
                surface_container_low: hsl_to_rgb(h, neutral_sat * 1.0, 0.945),
                surface_container: hsl_to_rgb(h, neutral_sat * 1.1, 0.918),
                surface_container_high: hsl_to_rgb(h, neutral_sat * 1.15, 0.888),
                surface_container_highest: hsl_to_rgb(h, neutral_sat * 1.25, 0.855),
                primary: hsl_to_rgb(h, primary_sat * 0.92, 0.40),
                on_primary: Rgba::rgb(0.99, 0.99, 0.99),
                primary_container: hsl_to_rgb(h, primary_sat * 0.80, 0.87),
                on_primary_container: hsl_to_rgb(h, primary_sat * 0.85, 0.16),
                secondary: hsl_to_rgb(secondary_h, primary_sat * 0.45, 0.38),
                secondary_container: hsl_to_rgb(secondary_h, primary_sat * 0.45, 0.86),
                on_secondary_container: hsl_to_rgb(secondary_h, primary_sat * 0.50, 0.18),
                tertiary: hsl_to_rgb(tertiary_h, primary_sat * 0.52, 0.42),
                on_surface: hsl_to_rgb(h, neutral_sat * 0.8, 0.12),
                on_surface_variant: hsl_to_rgb(h, neutral_sat * 0.9, 0.34),
                outline: hsl_to_rgb(h, neutral_sat * 0.9, 0.52),
                outline_variant: hsl_to_rgb(h, neutral_sat * 0.8, 0.78),
                error: Rgba::rgb(0.73, 0.18, 0.18),
            },
        }
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            background: self.background.lerp(other.background, t),
            surface: self.surface.lerp(other.surface, t),
            surface_container_lowest: self
                .surface_container_lowest
                .lerp(other.surface_container_lowest, t),
            surface_container_low: self
                .surface_container_low
                .lerp(other.surface_container_low, t),
            surface_container: self.surface_container.lerp(other.surface_container, t),
            surface_container_high: self
                .surface_container_high
                .lerp(other.surface_container_high, t),
            surface_container_highest: self
                .surface_container_highest
                .lerp(other.surface_container_highest, t),
            primary: self.primary.lerp(other.primary, t),
            on_primary: self.on_primary.lerp(other.on_primary, t),
            primary_container: self.primary_container.lerp(other.primary_container, t),
            on_primary_container: self
                .on_primary_container
                .lerp(other.on_primary_container, t),
            secondary: self.secondary.lerp(other.secondary, t),
            secondary_container: self.secondary_container.lerp(other.secondary_container, t),
            on_secondary_container: self
                .on_secondary_container
                .lerp(other.on_secondary_container, t),
            tertiary: self.tertiary.lerp(other.tertiary, t),
            on_surface: self.on_surface.lerp(other.on_surface, t),
            on_surface_variant: self.on_surface_variant.lerp(other.on_surface_variant, t),
            outline: self.outline.lerp(other.outline, t),
            outline_variant: self.outline_variant.lerp(other.outline_variant, t),
            error: self.error.lerp(other.error, t),
        }
    }
}
