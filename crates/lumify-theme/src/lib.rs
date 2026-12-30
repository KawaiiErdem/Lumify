pub mod color;
pub mod config;
pub mod spring;

pub use color::{COLOR_PALETTES, ColorPalettePreset, MaterialScheme, Rgba};
pub use config::{
    BackgroundSource, BlurLayout, ColorMode, CoverPlacement, CustomPalette, DockLayout, FontChoice,
    LayoutConfig, NavLayout, ThemeConfig, ThemeStyle,
};
pub use spring::{Spring, SpringConfig};
