use iced::widget::{
    Column, Row, Space, button, column, container, progress_bar, row, scrollable, shader, stack,
    text, text_input,
};
use iced::{Alignment, Element, Fill, Length};
use lumify_core::PlaybackStatus;
use lumify_i18n::Language;
use lumify_theme::{COLOR_PALETTES, ColorMode, Rgba, ThemeStyle};

use crate::shaders::LiquidGlassProgram;
use crate::state::{LumifyApp, Message, OnboardingStep};
use crate::style::{
    color_swatch_button, input_style, lumi_studio_font, lumify_brand_font, primary_button,
    resolve_font, resolve_font_semibold, surface_card_style, to_iced, tonal_button,
};

pub fn view_onboarding(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let font = resolve_font(&cfg.font);

    let progress = ((app.springs.step_progress.value + 1.0) / 4.0).clamp(0.25, 1.0);

    let top_bar = row![
        progress_bar(0.0..=1.0, progress).girth(4).length(Length::Fixed(180.0)),
        Space::new().width(Fill),
        button(text(tr.skip).size(13).font(font))
            .padding([7, 14])
            .style(move |_, status| tonal_button(scheme, g, false, 999.0, status))
            .on_press(Message::CompleteOnboarding),
    ]
    .align_y(Alignment::Center);

    let body: Element<'_, Message> = match app.onboarding_step {
        OnboardingStep::Welcome => step_welcome(app),
        OnboardingStep::Appearance => step_appearance(app),
        OnboardingStep::Sources => step_sources(app),
        OnboardingStep::Ready => step_ready(app),
    };

    let footer = row![
        if app.onboarding_step.prev().is_some() {
            Element::from(
                button(text(tr.back).size(14).font(font))
                    .padding([12, 22])
                    .style(move |_, status| tonal_button(scheme, g, false, 999.0, status))
                    .on_press(Message::OnboardingPrev),
            )
        } else {
            Element::from(Space::new().width(Length::Fixed(1.0)))
        },
        Space::new().width(Fill),
        if app.onboarding_step.next().is_some() {
            button(text(tr.continue_btn).size(15).font(resolve_font_semibold(&cfg.font)))
                .padding([12, 30])
                .style(move |_, status| primary_button(scheme, g, 999.0, status))
                .on_press(Message::OnboardingNext)
        } else {
            button(text(tr.open_lumify).size(15).font(resolve_font_semibold(&cfg.font)))
                .padding([12, 34])
                .style(move |_, status| primary_button(scheme, g, 999.0, status))
                .on_press(Message::CompleteOnboarding)
        },
    ]
    .align_y(Alignment::Center);

    let card_w = 820.0_f32;
    let card_h = 600.0_f32;

    let card_content = container(
        column![
            top_bar,
            scrollable(
                container(body)
                    .center_x(Fill)
                    .padding([12, 10])
                    .width(Fill)
            )
            .height(Fill),
            footer,
        ]
        .spacing(18)
        .height(Fill),
    )
    .padding(32)
    .width(Length::Fixed(card_w))
    .height(Length::Fixed(card_h))
    .style(move |_| surface_card_style(scheme, cfg, g, false, app.is_lite_effective()));

    let card_layer: Element<'_, Message> = if !app.is_lite_effective() && g > 0.12 {
        let glass_bg = shader(LiquidGlassProgram {
            corner_radius: cfg.corner_radius,
            glass_mix: g,
            refraction: cfg.glass_refraction,
            dispersion: cfg.glass_dispersion,
            rim_glow: cfg.glass_rim_glow,
            opacity: cfg.glass_opacity,
            border_width: cfg.border_width,
            press_spring: app.springs.press_pulse.value.clamp(0.0, 1.0),
            time: app.shader_time,
            surface_color: scheme.surface_container,
            primary_color: scheme.primary,
            rim_color: match cfg.color_mode {
                ColorMode::Dark => Rgba::rgb(1.0, 1.0, 1.0),
                ColorMode::Light => Rgba::rgb(0.95, 0.98, 1.0),
            },
        })
        .width(Length::Fixed(card_w))
        .height(Length::Fixed(card_h));

        stack![glass_bg, card_content].into()
    } else {
        card_content.into()
    };

    container(card_layer)
        .center_x(Fill)
        .center_y(Fill)
        .padding(24)
        .into()
}

fn step_welcome(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let ui_font = resolve_font(&cfg.font);

    // Compact 22-language grid (6 per row)
    let mut lang_rows = Column::new().spacing(8).align_x(Alignment::Center);
    for chunk in Language::ALL.chunks(6) {
        let mut r = Row::new().spacing(8);
        for &lang in chunk {
            let selected = app.language == lang;
            r = r.push(
                button(text(lang.native_name()).size(13).font(ui_font))
                    .padding([8, 14])
                    .style(move |_, status| tonal_button(scheme, g, selected, 999.0, status))
                    .on_press(Message::SelectLanguage(lang)),
            );
        }
        lang_rows = lang_rows.push(r);
    }

    column![
        Space::new().height(Length::Fixed(10.0)),
        text("Lumify")
            .size(72)
            .font(lumify_brand_font())
            .color(to_iced(scheme.primary)),
        text("Lumi Studio")
            .size(18)
            .font(lumi_studio_font())
            .color(to_iced(scheme.on_surface_variant)),
        Space::new().height(Length::Fixed(6.0)),
        text(tr.welcome_tagline)
            .size(16)
            .font(ui_font)
            .color(to_iced(scheme.on_surface)),
        Space::new().height(Length::Fixed(18.0)),
        text(tr.choose_language)
            .size(13)
            .font(ui_font)
            .color(to_iced(scheme.on_surface_variant)),
        lang_rows,
    ]
    .spacing(8)
    .align_x(Alignment::Center)
    .width(Fill)
    .into()
}

fn step_appearance(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let mut style_row = Row::new().spacing(8);
    for &st in &[
        ThemeStyle::Material3,
        ThemeStyle::LiquidGlass,
        ThemeStyle::Frosted,
        ThemeStyle::SoftPaper,
        ThemeStyle::Velvet,
    ] {
        let selected = cfg.style == st;
        style_row = style_row.push(
            button(text(st.label()).size(13).font(font))
                .padding([10, 16])
                .style(move |_, status| tonal_button(scheme, g, selected, 14.0, status))
                .on_press(Message::SetThemeStyle(st)),
        );
    }

    // Quick curated palette row (Sakura first + 7 favorites; all 20 + Custom live in Appearance)
    let featured_indices = [0usize, 1, 2, 3, 4, 6, 9, 19];
    let mut color_row = Row::new().spacing(8);
    for &idx in &featured_indices {
        let preset = &COLOR_PALETTES[idx];
        let fill = Rgba::from_hex(preset.primary_hex).unwrap_or(scheme.primary);
        let selected = !cfg.use_custom_palette && cfg.palette_index == idx;
        color_row = color_row.push(
            button(text(preset.name).size(12).font(font_bold))
                .padding([9, 13])
                .style(move |_, status| {
                    color_swatch_button(fill, selected, scheme.on_surface, status)
                })
                .on_press(Message::SelectPalette(idx)),
        );
    }

    column![
        Space::new().height(Length::Fixed(10.0)),
        text(tr.step_appearance_q)
            .size(30)
            .font(font_bold)
            .color(to_iced(scheme.on_surface)),
        container(
            column![
                text("Lumi Studio")
                    .size(13)
                    .font(lumi_studio_font())
                    .color(to_iced(scheme.primary)),
                text(tr.lumi_sakura_note)
                    .size(14)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(4)
            .align_x(Alignment::Center)
        )
        .padding([14, 22])
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        Space::new().height(Length::Fixed(8.0)),
        style_row,
        row![
            button(text(tr.dark_mode).size(13).font(font))
                .padding([9, 20])
                .style(move |_, status| tonal_button(
                    scheme,
                    g,
                    cfg.color_mode == ColorMode::Dark,
                    999.0,
                    status
                ))
                .on_press(if cfg.color_mode == ColorMode::Dark {
                    Message::ClearNotice
                } else {
                    Message::ToggleColorMode
                }),
            button(text(tr.light_mode).size(13).font(font))
                .padding([9, 20])
                .style(move |_, status| tonal_button(
                    scheme,
                    g,
                    cfg.color_mode == ColorMode::Light,
                    999.0,
                    status
                ))
                .on_press(if cfg.color_mode == ColorMode::Light {
                    Message::ClearNotice
                } else {
                    Message::ToggleColorMode
                }),
        ]
        .spacing(10),
        Space::new().height(Length::Fixed(6.0)),
        scrollable(color_row).direction(iced::widget::scrollable::Direction::Horizontal(
            iced::widget::scrollable::Scrollbar::hidden(),
        )),
    ]
    .spacing(14)
    .align_x(Alignment::Center)
    .width(Fill)
    .into()
}

fn step_sources(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let folder_count = app.settings.music_folders.len();

    column![
        Space::new().height(Length::Fixed(10.0)),
        text(tr.step_sources_q)
            .size(30)
            .font(font_bold)
            .color(to_iced(scheme.on_surface)),
        text(tr.spotify_free_note)
            .size(14)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
        Space::new().height(Length::Fixed(8.0)),
        container(
            row![
                column![
                    text(tr.local_source)
                        .size(16)
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface)),
                    text(format!(
                        "{} {} • {} {}",
                        folder_count,
                        tr.add_folder,
                        app.tracks.len(),
                        tr.tracks_indexed
                    ))
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(4)
                .width(Fill),
                button(text(tr.add_folder).size(13).font(font_bold))
                    .padding([10, 20])
                    .style(move |_, status| primary_button(scheme, g, 999.0, status))
                    .on_press(Message::PickMusicFolder),
            ]
            .align_y(Alignment::Center)
            .spacing(12)
        )
        .padding(18)
        .width(Length::Fixed(640.0))
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        container(
            column![
                text(tr.spotify_section)
                    .size(15)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
                row![
                    text_input("Spotify Premium", &app.spotify_username_input)
                        .on_input(Message::SpotifyUsernameChanged)
                        .padding(10)
                        .width(Fill)
                        .style(move |_, status| input_style(scheme, g, status)),
                    if app.settings.spotify.connected {
                        button(text(tr.spotify_disconnect).size(13).font(font))
                            .padding([10, 18])
                            .style(move |_, status| tonal_button(scheme, g, false, 999.0, status))
                            .on_press(Message::DisconnectSpotifyPremium)
                    } else {
                        button(text(tr.spotify_connect).size(13).font(font_bold))
                            .padding([10, 18])
                            .style(move |_, status| primary_button(scheme, g, 999.0, status))
                            .on_press(Message::ConnectSpotifyPremium)
                    }
                ]
                .spacing(10),
            ]
            .spacing(10)
        )
        .padding(18)
        .width(Length::Fixed(640.0))
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
    ]
    .spacing(14)
    .align_x(Alignment::Center)
    .width(Fill)
    .into()
}

fn step_ready(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let sound_btn = if app.playback_status == PlaybackStatus::Playing {
        tr.pause
    } else {
        tr.soundcheck_short
    };

    column![
        Space::new().height(Length::Fixed(24.0)),
        text("Lumify")
            .size(60)
            .font(lumify_brand_font())
            .color(to_iced(scheme.primary)),
        text("Lumi Studio")
            .size(16)
            .font(lumi_studio_font())
            .color(to_iced(scheme.on_surface_variant)),
        Space::new().height(Length::Fixed(10.0)),
        text(tr.step_ready_title)
            .size(28)
            .font(font_bold)
            .color(to_iced(scheme.on_surface)),
        container(
            text(tr.step_ready_desc)
                .size(15)
                .font(font)
                .color(to_iced(scheme.on_surface_variant))
        )
        .max_width(560.0),
        Space::new().height(Length::Fixed(12.0)),
        button(text(sound_btn).size(14).font(font))
            .padding([10, 22])
            .style(move |_, status| tonal_button(scheme, g, false, 999.0, status))
            .on_press(if app.playback_status == PlaybackStatus::Playing {
                Message::TogglePlayPause
            } else {
                Message::PlayDemoSoundcheck
            }),
        if let Some(lyric) = app.active_lyric_text() {
            Element::from(
                text(lyric)
                    .size(14)
                    .font(font)
                    .color(to_iced(scheme.primary)),
            )
        } else {
            Element::from(Space::new().height(Length::Fixed(0.0)))
        }
    ]
    .spacing(10)
    .align_x(Alignment::Center)
    .width(Fill)
    .into()
}
