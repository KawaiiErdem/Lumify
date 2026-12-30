use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use iced::widget::{container, progress_bar, scrollable, text_input, toggler};
use iced::{Background, Border, Color, Font, Shadow, Vector, font};
use lumify_theme::{ColorMode, FontChoice, MaterialScheme, Rgba, ThemeConfig, ThemeStyle};

static LITE_RENDERER: AtomicBool = AtomicBool::new(false);

pub fn set_lite_renderer(lite: bool) {
    LITE_RENDERER.store(lite, Ordering::Relaxed);
}

pub fn is_lite_renderer() -> bool {
    LITE_RENDERER.load(Ordering::Relaxed)
}

/// Extracts a vibrant dominant accent color (`#RRGGBB`) from a cached album cover image
/// for Dynamic Color Mode.
pub fn extract_dominant_color_hex(path: &Path) -> Option<String> {
    let img = image::open(path).ok()?;
    let small = img.resize_exact(28, 28, image::imageops::FilterType::Triangle);
    let rgb = small.to_rgb8();

    let mut sum_r = 0.0_f64;
    let mut sum_g = 0.0_f64;
    let mut sum_b = 0.0_f64;
    let mut total_w = 0.0_f64;

    for px in rgb.pixels() {
        let r = px[0] as f64 / 255.0;
        let g = px[1] as f64 / 255.0;
        let b = px[2] as f64 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = (max + min) * 0.5;
        let d = max - min;
        let sat = if d < 1e-4 {
            0.0
        } else if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        // Weight vibrant mid-luminance colors strongly, downweight pure black/white/gray
        if l > 0.10 && l < 0.90 {
            let w = (sat * sat * 3.0 + 0.08) * (1.0 - (l - 0.52).abs() * 1.3).max(0.1);
            sum_r += r * w;
            sum_g += g * w;
            sum_b += b * w;
            total_w += w;
        }
    }

    if total_w < 0.01 {
        return None;
    }

    let rr = ((sum_r / total_w).clamp(0.0, 1.0) * 255.0).round() as u8;
    let gg = ((sum_g / total_w).clamp(0.0, 1.0) * 255.0).round() as u8;
    let bb = ((sum_b / total_w).clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(format!("#{rr:02X}{gg:02X}{bb:02X}"))
}

pub fn to_iced(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

/// Plump, rounded kawaii Fredoka display font for the Lumify brand wordmark.
pub fn lumify_brand_font() -> Font {
    Font {
        family: font::Family::Name("Fredoka"),
        weight: font::Weight::Semibold,
        ..Font::DEFAULT
    }
}

/// M PLUS Rounded 1c font for the Lumi Studio signature.
pub fn lumi_studio_font() -> Font {
    Font {
        family: font::Family::Name("Rounded Mplus 1c"),
        weight: font::Weight::Medium,
        ..Font::DEFAULT
    }
}

pub fn resolve_font(choice: &FontChoice) -> Font {
    match choice {
        FontChoice::Outfit => Font {
            family: font::Family::Name("Outfit"),
            weight: font::Weight::Normal,
            ..Font::DEFAULT
        },
        FontChoice::RoundedMplus => lumi_studio_font(),
        FontChoice::Fredoka => lumify_brand_font(),
        FontChoice::SystemSans => Font::DEFAULT,
        FontChoice::SerifEditorial => Font {
            family: font::Family::Serif,
            ..Font::DEFAULT
        },
        FontChoice::MonoTechnical => Font::MONOSPACE,
        FontChoice::CustomFile { family_name, .. } => {
            let leaked: &'static str = Box::leak(family_name.clone().into_boxed_str());
            Font::with_name(leaked)
        }
    }
}

pub fn resolve_font_semibold(choice: &FontChoice) -> Font {
    let mut f = resolve_font(choice);
    if matches!(choice, FontChoice::Outfit | FontChoice::Fredoka) {
        f.weight = font::Weight::Semibold;
    }
    f
}

pub fn surface_card_style(
    scheme: MaterialScheme,
    cfg: &ThemeConfig,
    glass_mix: f32,
    elevated: bool,
    lite_mode: bool,
) -> container::Style {
    let effective_lite = lite_mode || is_lite_renderer();
    let g = if effective_lite {
        0.0
    } else {
        glass_mix.clamp(0.0, 1.0)
    };
    let is_manga = cfg.style == ThemeStyle::MangaPaper;
    let base_m3 = if elevated {
        scheme.surface_container_high
    } else {
        scheme.surface_container
    };
    let glass_alpha = (cfg.glass_opacity + if elevated { 0.06 } else { 0.0 }).clamp(0.10, 0.94);
    let m3_alpha = if matches!(cfg.background, lumify_theme::BackgroundSource::CustomImage(_))
        && !effective_lite
    {
        0.82
    } else if is_manga {
        0.97
    } else {
        0.93
    };
    let alpha = m3_alpha + (glass_alpha - m3_alpha) * g;

    let rim_base = match cfg.color_mode {
        ColorMode::Dark => Rgba::new(1.0, 1.0, 1.0, 0.18 + cfg.glass_rim_glow * 0.28),
        ColorMode::Light => Rgba::new(1.0, 1.0, 1.0, 0.65),
    };
    let border_color = if is_manga {
        scheme.outline_variant.with_alpha(0.88)
    } else {
        scheme.outline_variant.with_alpha(0.45).lerp(rim_base, g)
    };
    let radius = if is_manga {
        6.0
    } else {
        cfg.corner_radius
    };

    container::Style {
        text_color: Some(to_iced(scheme.on_surface)),
        background: Some(Background::Color(to_iced(base_m3.with_alpha(alpha)))),
        border: Border {
            color: to_iced(border_color),
            width: if is_manga {
                2.0
            } else {
                cfg.border_width.clamp(0.0, 2.5)
            },
            radius: radius.into(),
        },
        shadow: if effective_lite {
            Shadow::default()
        } else if is_manga {
            Shadow {
                color: to_iced(scheme.outline_variant.with_alpha(0.42)),
                offset: Vector::new(4.0, 4.0),
                blur_radius: 0.0,
            }
        } else {
            Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.14 + g * 0.16),
                offset: Vector::new(0.0, 8.0 + g * 4.0),
                blur_radius: 22.0 + g * 12.0,
            }
        },
        snap: false,
    }
}

pub fn sidebar_style(
    scheme: MaterialScheme,
    cfg: &ThemeConfig,
    glass_mix: f32,
    lite_mode: bool,
) -> container::Style {
    let effective_lite = lite_mode || is_lite_renderer();
    let g = if effective_lite {
        0.0
    } else {
        glass_mix.clamp(0.0, 1.0)
    };
    let is_manga = cfg.style == ThemeStyle::MangaPaper;
    let alpha = if is_manga {
        0.97
    } else {
        0.92 + (cfg.glass_opacity.clamp(0.12, 0.58) - 0.92) * g
    };
    let border_col = if is_manga {
        scheme.outline_variant.with_alpha(0.85)
    } else {
        scheme
            .outline_variant
            .with_alpha(0.38)
            .lerp(Rgba::new(1.0, 1.0, 1.0, 0.24 * cfg.glass_rim_glow), g)
    };
    container::Style {
        text_color: Some(to_iced(scheme.on_surface)),
        background: Some(Background::Color(to_iced(
            scheme.surface_container_low.with_alpha(alpha),
        ))),
        border: Border {
            color: to_iced(border_col),
            width: if is_manga {
                2.0
            } else {
                cfg.border_width.clamp(0.0, 2.5)
            },
            radius: (if is_manga { 6.0 } else { cfg.corner_radius + 2.0 }).into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn input_style(
    scheme: MaterialScheme,
    glass_mix: f32,
    status: text_input::Status,
) -> text_input::Style {
    let border_col = match status {
        text_input::Status::Focused { .. } => scheme.primary,
        text_input::Status::Hovered => scheme.outline,
        _ => scheme
            .outline_variant
            .lerp(Rgba::new(1.0, 1.0, 1.0, 0.28), glass_mix),
    };
    text_input::Style {
        background: Background::Color(to_iced(
            scheme
                .surface_container_highest
                .with_alpha(0.78 - glass_mix * 0.32),
        )),
        border: Border {
            color: to_iced(border_col),
            width: 1.2,
            radius: 14.0.into(),
        },
        icon: to_iced(scheme.on_surface_variant),
        placeholder: to_iced(scheme.on_surface_variant.with_alpha(0.7)),
        value: to_iced(scheme.on_surface),
        selection: to_iced(scheme.primary.with_alpha(0.35)),
    }
}

pub fn progress_bar_style(scheme: MaterialScheme) -> progress_bar::Style {
    progress_bar::Style {
        background: Background::Color(to_iced(scheme.surface_container_highest.with_alpha(0.65))),
        bar: Background::Color(to_iced(scheme.primary)),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
    }
}

pub fn toggler_style(scheme: MaterialScheme, status: toggler::Status) -> toggler::Style {
    let is_toggled = matches!(
        status,
        toggler::Status::Active { is_toggled: true }
            | toggler::Status::Hovered { is_toggled: true }
            | toggler::Status::Disabled { is_toggled: true }
    );
    let bg = if is_toggled {
        scheme.primary
    } else {
        scheme.surface_container_highest
    };
    let fg = if is_toggled {
        scheme.on_primary
    } else {
        scheme.on_surface_variant
    };
    toggler::Style {
        background: Background::Color(to_iced(bg)),
        background_border_width: 1.0,
        background_border_color: to_iced(if is_toggled {
            scheme.primary
        } else {
            scheme.outline_variant
        }),
        foreground: Background::Color(to_iced(fg)),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        border_radius: Some(999.0.into()),
        padding_ratio: 0.16,
        text_color: Some(to_iced(scheme.on_surface)),
    }
}

pub fn thin_scrollable_style(
    scheme: MaterialScheme,
    status: scrollable::Status,
) -> scrollable::Style {
    let hovered = matches!(
        status,
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered: true,
            ..
        } | scrollable::Status::Dragged {
            is_vertical_scrollbar_dragged: true,
            ..
        }
    );
    let scroller_alpha = if hovered { 0.55 } else { 0.22 };
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: Background::Color(to_iced(scheme.on_surface.with_alpha(scroller_alpha))),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: Background::Color(Color::TRANSPARENT),
            border: Border::default(),
            shadow: Shadow::default(),
            icon: to_iced(scheme.on_surface_variant),
        },
    }
}
