use iced::widget::{button, container, slider, text_input};
use iced::{Background, Border, Color, Font, Shadow, Vector, font};
use lumify_theme::{ColorMode, FontChoice, MaterialScheme, Rgba, ThemeConfig};

pub fn to_iced(c: Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a)
}

pub fn resolve_font(choice: &FontChoice) -> Font {
    match choice {
        FontChoice::FiraSans => Font::with_name("Fira Sans"),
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

/// Surface card styling that smoothly morphs between authentic Material 3 tonal elevation
/// and translucent Liquid Glass with Fresnel rim highlights.
pub fn surface_card_style(
    scheme: MaterialScheme,
    cfg: &ThemeConfig,
    glass_mix: f32,
    elevated: bool,
    lite_mode: bool,
) -> container::Style {
    let g = if lite_mode { 0.0 } else { glass_mix.clamp(0.0, 1.0) };
    let base_m3 = if elevated {
        scheme.surface_container_high
    } else {
        scheme.surface_container
    };
    let glass_alpha = (cfg.glass_opacity + if elevated { 0.08 } else { 0.0 }).clamp(0.10, 0.88);
    let m3_alpha = if matches!(cfg.background, lumify_theme::BackgroundSource::CustomImage(_))
        && !lite_mode
    {
        0.84
    } else {
        0.96
    };
    let alpha = m3_alpha + (glass_alpha - m3_alpha) * g;

    let rim_base = match cfg.color_mode {
        ColorMode::Dark => Rgba::new(1.0, 1.0, 1.0, 0.24 + cfg.glass_refraction * 0.22),
        ColorMode::Light => Rgba::new(1.0, 1.0, 1.0, 0.65),
    };
    let border_color = scheme.outline_variant.with_alpha(0.55).lerp(rim_base, g);

    container::Style {
        text_color: Some(to_iced(scheme.on_surface)),
        background: Some(Background::Color(to_iced(base_m3.with_alpha(alpha)))),
        border: Border {
            color: to_iced(border_color),
            width: 1.0 + g * 0.35,
            radius: cfg.corner_radius.into(),
        },
        shadow: if lite_mode {
            Shadow::default()
        } else {
            Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.16 + g * 0.18),
                offset: Vector::new(0.0, 8.0 + g * 4.0),
                blur_radius: 22.0 + g * 14.0,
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
    let g = if lite_mode { 0.0 } else { glass_mix.clamp(0.0, 1.0) };
    let alpha = 0.94 + (cfg.glass_opacity.clamp(0.12, 0.55) - 0.94) * g;
    let border_col = scheme
        .outline_variant
        .with_alpha(0.42)
        .lerp(Rgba::new(1.0, 1.0, 1.0, 0.26), g);
    container::Style {
        text_color: Some(to_iced(scheme.on_surface)),
        background: Some(Background::Color(to_iced(
            scheme.surface_container_low.with_alpha(alpha),
        ))),
        border: Border {
            color: to_iced(border_col),
            width: 1.0,
            radius: (cfg.corner_radius + 2.0).into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn chip_style(scheme: MaterialScheme, active: bool) -> container::Style {
    let bg = if active {
        scheme.primary_container
    } else {
        scheme.surface_container_highest.with_alpha(0.65)
    };
    let fg = if active {
        scheme.on_primary_container
    } else {
        scheme.on_surface_variant
    };
    container::Style {
        text_color: Some(to_iced(fg)),
        background: Some(Background::Color(to_iced(bg))),
        border: Border {
            color: to_iced(scheme.outline_variant.with_alpha(0.5)),
            width: 1.0,
            radius: 999.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Primary tactile button (Material 3 filled pill / Liquid Glass luminous pill).
pub fn primary_button(
    scheme: MaterialScheme,
    glass_mix: f32,
    radius: f32,
    status: button::Status,
) -> button::Style {
    let (bg, fg, border_w) = match status {
        button::Status::Active => (scheme.primary, scheme.on_primary, 1.0),
        button::Status::Hovered => (
            scheme.primary.lerp(Rgba::rgb(1.0, 1.0, 1.0), 0.14),
            scheme.on_primary,
            1.5,
        ),
        button::Status::Pressed => (
            scheme.primary.lerp(scheme.primary_container, 0.28),
            scheme.on_primary,
            1.0,
        ),
        button::Status::Disabled => (
            scheme.surface_container_high,
            scheme.on_surface_variant.with_alpha(0.5),
            0.0,
        ),
    };
    button::Style {
        background: Some(Background::Color(to_iced(bg))),
        text_color: to_iced(fg),
        border: Border {
            color: to_iced(Rgba::new(1.0, 1.0, 1.0, 0.18 + glass_mix * 0.32)),
            width: border_w,
            radius: radius.into(),
        },
        shadow: Shadow {
            color: to_iced(scheme.primary.with_alpha(0.24)),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        snap: false,
    }
}

/// Tonal / Glass secondary button with lively hover elevation.
pub fn tonal_button(
    scheme: MaterialScheme,
    glass_mix: f32,
    selected: bool,
    radius: f32,
    status: button::Status,
) -> button::Style {
    let base_bg = if selected {
        scheme.primary_container
    } else {
        scheme
            .surface_container_high
            .with_alpha(0.86 - glass_mix * 0.42)
    };
    let fg = if selected {
        scheme.on_primary_container
    } else {
        scheme.on_surface
    };

    let bg = match status {
        button::Status::Active => base_bg,
        button::Status::Hovered => base_bg.lerp(scheme.primary, 0.16),
        button::Status::Pressed => base_bg.lerp(scheme.primary, 0.28),
        button::Status::Disabled => scheme.surface_container_low.with_alpha(0.45),
    };
    let border_col = if selected {
        scheme.primary.with_alpha(0.65)
    } else {
        scheme
            .outline_variant
            .with_alpha(0.55)
            .lerp(Rgba::new(1.0, 1.0, 1.0, 0.34), glass_mix)
    };

    button::Style {
        background: Some(Background::Color(to_iced(bg))),
        text_color: to_iced(fg),
        border: Border {
            color: to_iced(border_col),
            width: if selected { 1.4 } else { 1.0 },
            radius: radius.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn nav_item_button(
    scheme: MaterialScheme,
    glass_mix: f32,
    selected: bool,
    status: button::Status,
) -> button::Style {
    let bg = if selected {
        scheme
            .primary_container
            .with_alpha(0.95 - glass_mix * 0.25)
    } else {
        match status {
            button::Status::Hovered => scheme.surface_container_highest.with_alpha(0.55),
            button::Status::Pressed => scheme.primary_container.with_alpha(0.45),
            _ => Rgba::new(0.0, 0.0, 0.0, 0.0),
        }
    };
    let fg = if selected {
        scheme.on_primary_container
    } else {
        scheme.on_surface_variant
    };
    button::Style {
        background: Some(Background::Color(to_iced(bg))),
        text_color: to_iced(fg),
        border: Border {
            color: if selected && glass_mix > 0.25 {
                to_iced(Rgba::new(1.0, 1.0, 1.0, 0.32 * glass_mix))
            } else {
                Color::TRANSPARENT
            },
            width: if selected { 1.0 } else { 0.0 },
            radius: 14.0.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn track_row_button(
    scheme: MaterialScheme,
    glass_mix: f32,
    playing: bool,
    status: button::Status,
) -> button::Style {
    let bg = if playing {
        scheme
            .primary_container
            .with_alpha(0.68 - glass_mix * 0.20)
    } else {
        match status {
            button::Status::Hovered => scheme
                .surface_container_high
                .with_alpha(0.75 - glass_mix * 0.30),
            button::Status::Pressed => scheme.primary_container.with_alpha(0.45),
            _ => scheme
                .surface_container_low
                .with_alpha(0.40 - glass_mix * 0.22),
        }
    };
    button::Style {
        background: Some(Background::Color(to_iced(bg))),
        text_color: to_iced(scheme.on_surface),
        border: Border {
            color: if playing {
                to_iced(scheme.primary.with_alpha(0.55))
            } else {
                Color::TRANSPARENT
            },
            width: if playing { 1.2 } else { 0.0 },
            radius: 14.0.into(),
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
                .with_alpha(0.80 - glass_mix * 0.35),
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

pub fn slider_style(scheme: MaterialScheme, status: slider::Status) -> slider::Style {
    let handle_radius = match status {
        slider::Status::Active => 7.0,
        slider::Status::Hovered => 9.5,
        slider::Status::Dragged => 11.0,
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(to_iced(scheme.primary)),
                Background::Color(to_iced(scheme.outline_variant.with_alpha(0.6))),
            ),
            width: 5.0,
            border: Border {
                radius: 999.0.into(),
                width: 0.0,
                color: Color::TRANSPARENT,
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle {
                radius: handle_radius,
            },
            background: Background::Color(to_iced(scheme.primary)),
            border_width: 2.0,
            border_color: to_iced(scheme.on_primary),
        },
    }
}
