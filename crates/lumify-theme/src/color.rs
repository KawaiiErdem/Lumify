use serde::{Deserialize, Serialize};

use crate::config::{ColorMode, CustomPalette};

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
pub struct ColorPalettePreset {
    pub id: &'static str,
    pub name: &'static str,
    pub primary_hex: &'static str,
    pub secondary_hex: &'static str,
    pub tertiary_hex: &'static str,
}

impl ColorPalettePreset {
    pub fn name_localized(&self, is_tr: bool) -> &'static str {
        if is_tr {
            return self.name;
        }
        match self.id {
            "sakura" => "Sakura",
            "peach" => "Peach Cloud",
            "lavender" => "Lavender Mist",
            "matcha" => "Matcha Leaf",
            "sky" => "Sky Blue",
            "terracotta" => "Terracotta",
            "amber" => "Amber Vinyl",
            "dusty_rose" => "Dusty Rose",
            "sage" => "Sage",
            "cobalt" => "Cobalt Night",
            "cream" => "Cream Vanilla",
            "mint" => "Mint Ice",
            "plum" => "Velvet Plum",
            "coral" => "Coral",
            "yuzu" => "Yuzu Blossom",
            "teal" => "Ocean Teal",
            "berry" => "Berry",
            "pine" => "Pine Forest",
            "slate" => "Slate Gray",
            "mono" => "Pure Mono",
            _ => self.name,
        }
    }
}

/// 20 curated color palettes independent of surface theme.
/// Index 0 is Sakura — Lumi's signature primary color.
pub const COLOR_PALETTES: &[ColorPalettePreset] = &[
    ColorPalettePreset { id: "sakura", name: "Sakura", primary_hex: "#F29BB2", secondary_hex: "#E8B4C8", tertiary_hex: "#F7C6B6" },
    ColorPalettePreset { id: "peach", name: "Şeftali Bulutu", primary_hex: "#F2A384", secondary_hex: "#E8B89C", tertiary_hex: "#F09BB0" },
    ColorPalettePreset { id: "lavender", name: "Lavanta Sisi", primary_hex: "#B89EE6", secondary_hex: "#CEB8EC", tertiary_hex: "#E8A2C4" },
    ColorPalettePreset { id: "matcha", name: "Matcha Yaprağı", primary_hex: "#88BA9B", secondary_hex: "#A8C9A6", tertiary_hex: "#D6C58D" },
    ColorPalettePreset { id: "sky", name: "Gökyüzü", primary_hex: "#7FB6E6", secondary_hex: "#A3C8EC", tertiary_hex: "#B6A8E6" },
    ColorPalettePreset { id: "terracotta", name: "Terracotta", primary_hex: "#CE7256", secondary_hex: "#D69478", tertiary_hex: "#C9A16B" },
    ColorPalettePreset { id: "amber", name: "Kehribar Plak", primary_hex: "#D89E44", secondary_hex: "#DFB874", tertiary_hex: "#D17E66" },
    ColorPalettePreset { id: "dusty_rose", name: "Gül Kurusu", primary_hex: "#C96E88", secondary_hex: "#D896A8", tertiary_hex: "#B884B5" },
    ColorPalettePreset { id: "sage", name: "Adaçayı", primary_hex: "#619380", secondary_hex: "#89B0A0", tertiary_hex: "#B0A97E" },
    ColorPalettePreset { id: "cobalt", name: "Kobalt Gece", primary_hex: "#5C89CC", secondary_hex: "#84A7D9", tertiary_hex: "#9B86CC" },
    ColorPalettePreset { id: "cream", name: "Krem Vanilya", primary_hex: "#DCBE8E", secondary_hex: "#E4CFA8", tertiary_hex: "#DF9FA8" },
    ColorPalettePreset { id: "mint", name: "Nane Buz", primary_hex: "#6CC7BA", secondary_hex: "#95D6CC", tertiary_hex: "#88B6DE" },
    ColorPalettePreset { id: "plum", name: "Mürdüm Kadife", primary_hex: "#AC72AB", secondary_hex: "#C598C4", tertiary_hex: "#DE8FA4" },
    ColorPalettePreset { id: "coral", name: "Mercan", primary_hex: "#E87D6D", secondary_hex: "#EEA294", tertiary_hex: "#E6B472" },
    ColorPalettePreset { id: "yuzu", name: "Yuzu Çiçeği", primary_hex: "#E0C460", secondary_hex: "#E8D38A", tertiary_hex: "#98C48E" },
    ColorPalettePreset { id: "teal", name: "Okyanus", primary_hex: "#4FA0AC", secondary_hex: "#7FB9C2", tertiary_hex: "#7FA0CC" },
    ColorPalettePreset { id: "berry", name: "Böğürtlen", primary_hex: "#C45B82", secondary_hex: "#D689A6", tertiary_hex: "#9E78C2" },
    ColorPalettePreset { id: "pine", name: "Çam Ormanı", primary_hex: "#6D9C6A", secondary_hex: "#93B88F", tertiary_hex: "#8AA8A0" },
    ColorPalettePreset { id: "slate", name: "Arduvaz Gri", primary_hex: "#8F99A6", secondary_hex: "#AAB2BC", tertiary_hex: "#9EAAB8" },
    ColorPalettePreset { id: "mono", name: "Saf Monokrom", primary_hex: "#C8C8CE", secondary_hex: "#A6A6AE", tertiary_hex: "#8A8A94" },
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
    pub fn from_palette(
        primary_hex: &str,
        secondary_hex: Option<&str>,
        tertiary_hex: Option<&str>,
        mode: ColorMode,
    ) -> Self {
        let seed = Rgba::from_hex(primary_hex).unwrap_or_else(|| Rgba::from_hex("#F29BB2").unwrap());
        let (h, s, _) = rgb_to_hsl(seed);
        let neutral_sat = (s * 0.17).clamp(0.02, 0.14);
        let primary_sat = s.clamp(0.10, 0.78);

        let sec_seed = secondary_hex.and_then(Rgba::from_hex);
        let ter_seed = tertiary_hex.and_then(Rgba::from_hex);
        let (sec_h, sec_s) = sec_seed
            .map(|c| {
                let (hh, ss, _) = rgb_to_hsl(c);
                (hh, ss.clamp(0.10, 0.65))
            })
            .unwrap_or(((h + 0.055).rem_euclid(1.0), primary_sat * 0.55));
        let (ter_h, ter_s) = ter_seed
            .map(|c| {
                let (hh, ss, _) = rgb_to_hsl(c);
                (hh, ss.clamp(0.10, 0.65))
            })
            .unwrap_or(((h + 0.12).rem_euclid(1.0), primary_sat * 0.60));

        match mode {
            ColorMode::Dark => Self {
                background: hsl_to_rgb(h, neutral_sat, 0.072),
                surface: hsl_to_rgb(h, neutral_sat, 0.090),
                surface_container_lowest: hsl_to_rgb(h, neutral_sat, 0.055),
                surface_container_low: hsl_to_rgb(h, neutral_sat * 1.05, 0.112),
                surface_container: hsl_to_rgb(h, neutral_sat * 1.15, 0.138),
                surface_container_high: hsl_to_rgb(h, neutral_sat * 1.25, 0.170),
                surface_container_highest: hsl_to_rgb(h, neutral_sat * 1.35, 0.212),
                primary: hsl_to_rgb(h, primary_sat, 0.78),
                on_primary: hsl_to_rgb(h, primary_sat, 0.14),
                primary_container: hsl_to_rgb(h, primary_sat * 0.62, 0.25),
                on_primary_container: hsl_to_rgb(h, primary_sat * 0.55, 0.94),
                secondary: hsl_to_rgb(sec_h, sec_s, 0.76),
                secondary_container: hsl_to_rgb(sec_h, sec_s * 0.55, 0.23),
                on_secondary_container: hsl_to_rgb(sec_h, sec_s * 0.45, 0.92),
                tertiary: hsl_to_rgb(ter_h, ter_s, 0.76),
                on_surface: hsl_to_rgb(h, neutral_sat * 0.55, 0.94),
                on_surface_variant: hsl_to_rgb(h, neutral_sat * 0.85, 0.72),
                outline: hsl_to_rgb(h, neutral_sat * 1.1, 0.48),
                outline_variant: hsl_to_rgb(h, neutral_sat * 1.0, 0.27),
                error: Rgba::rgb(0.95, 0.48, 0.48),
            },
            ColorMode::Light => Self {
                background: hsl_to_rgb(h, neutral_sat * 1.1, 0.978),
                surface: hsl_to_rgb(h, neutral_sat * 1.0, 0.968),
                surface_container_lowest: Rgba::rgb(0.996, 0.994, 0.995),
                surface_container_low: hsl_to_rgb(h, neutral_sat * 1.15, 0.948),
                surface_container: hsl_to_rgb(h, neutral_sat * 1.25, 0.922),
                surface_container_high: hsl_to_rgb(h, neutral_sat * 1.30, 0.892),
                surface_container_highest: hsl_to_rgb(h, neutral_sat * 1.35, 0.858),
                primary: hsl_to_rgb(h, (primary_sat * 0.95).clamp(0.10, 0.72), 0.46),
                on_primary: Rgba::rgb(0.99, 0.99, 0.99),
                primary_container: hsl_to_rgb(h, primary_sat * 0.82, 0.89),
                on_primary_container: hsl_to_rgb(h, primary_sat * 0.78, 0.18),
                secondary: hsl_to_rgb(sec_h, sec_s * 0.75, 0.44),
                secondary_container: hsl_to_rgb(sec_h, sec_s * 0.60, 0.88),
                on_secondary_container: hsl_to_rgb(sec_h, sec_s * 0.60, 0.20),
                tertiary: hsl_to_rgb(ter_h, ter_s * 0.75, 0.46),
                on_surface: hsl_to_rgb(h, neutral_sat * 0.75, 0.13),
                on_surface_variant: hsl_to_rgb(h, neutral_sat * 0.85, 0.36),
                outline: hsl_to_rgb(h, neutral_sat * 0.85, 0.54),
                outline_variant: hsl_to_rgb(h, neutral_sat * 0.75, 0.80),
                error: Rgba::rgb(0.76, 0.20, 0.24),
            },
        }
    }

    pub fn from_custom(custom: &CustomPalette, mode: ColorMode) -> Self {
        let mut base = Self::from_palette(
            &custom.primary_hex,
            Some(&custom.secondary_hex),
            Some(&custom.tertiary_hex),
            mode,
        );
        if let Some(bg) = Rgba::from_hex(&custom.background_hex) {
            base.background = bg;
            base.surface = bg.lerp(base.surface, 0.25);
        }
        if let Some(surf) = Rgba::from_hex(&custom.surface_hex) {
            base.surface_container = surf;
            base.surface_container_low = surf.lerp(base.background, 0.35);
            base.surface_container_high = surf.lerp(base.on_surface, 0.06);
            base.surface_container_highest = surf.lerp(base.on_surface, 0.12);
        }
        base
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
