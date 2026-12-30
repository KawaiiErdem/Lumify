use iced::widget::{
    Column, Row, Space, button, column, container, row, scrollable, shader, slider, stack, text,
    text_input, toggler,
};
use iced::{Alignment, Element, Fill, Length};
use lumify_core::{
    PerformanceMode, PlaybackStatus, ProviderKind, RepeatMode, format_duration_ms,
};
use lumify_i18n::Language;
use lumify_theme::{
    BackgroundSource, BlurLayout, COLOR_PALETTES, ColorMode, FontChoice, Rgba, ThemeStyle,
};

use crate::shaders::LiquidGlassProgram;
use crate::state::{LumifyApp, Message, NavTab, StudioTab};
use crate::style::{
    chip_style, color_swatch_button, input_style, lumi_studio_font, lumify_brand_font,
    nav_item_button, primary_button, resolve_font, resolve_font_semibold, sidebar_style,
    slider_style, surface_card_style, to_iced, tonal_button, track_row_button,
};
use crate::visualizer::visualizer_widget;

pub fn view_shell(app: &LumifyApp) -> Element<'_, Message> {
    let main_area = row![view_sidebar(app), view_active_page(app)]
        .spacing(16)
        .height(Fill);

    let root = if let Some(notice) = &app.notice {
        let scheme = app.active_scheme;
        let cfg = &app.theme_cfg;
        let tr = app.tr();
        let g = effective_glass(app);
        let font = resolve_font(&cfg.font);
        let toast = container(
            row![
                text(notice)
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.on_surface))
                    .width(Fill),
                button(text(tr.close).size(12).font(font))
                    .padding([5, 12])
                    .style(move |_, st| tonal_button(scheme, g, false, 999.0, st))
                    .on_press(Message::ClearNotice),
            ]
            .align_y(Alignment::Center)
            .spacing(10),
        )
        .padding([10, 16])
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));

        column![toast, main_area, view_player_dock(app)].spacing(12)
    } else {
        column![main_area, view_player_dock(app)].spacing(14)
    };

    container(root).padding(18).width(Fill).height(Fill).into()
}

fn effective_glass(app: &LumifyApp) -> f32 {
    if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    }
}

fn view_sidebar(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    let nav_items = column![
        nav_btn(tr.nav_library, NavTab::Library, app),
        nav_btn(tr.nav_lyrics, NavTab::NowPlaying, app),
        nav_btn(tr.nav_appearance, NavTab::Appearance, app),
        nav_btn(tr.nav_settings, NavTab::Settings, app),
    ]
    .spacing(6);

    let content = column![
        column![
            text("Lumify")
                .size(34)
                .font(lumify_brand_font())
                .color(to_iced(scheme.primary)),
            text("Lumi Studio")
                .size(12)
                .font(lumi_studio_font())
                .color(to_iced(scheme.on_surface_variant)),
        ]
        .spacing(1)
        .padding([4, 6]),
        Space::new().height(Length::Fixed(6.0)),
        nav_items,
        Space::new().height(Fill),
        if app.settings.show_ram_telemetry {
            let mode_badge = if app.is_lite_effective() {
                format!("Lite • {:.1} MB", app.memory.rss_mb())
            } else {
                format!("{:.1} MB", app.memory.rss_mb())
            };
            Element::from(
                container(
                    text(mode_badge)
                        .size(11)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                )
                .padding([7, 12])
                .width(Fill)
                .style(move |_| chip_style(scheme, false)),
            )
        } else {
            Element::from(Space::new().height(Length::Fixed(0.0)))
        }
    ]
    .spacing(10)
    .height(Fill);

    container(content)
        .padding(16)
        .width(Length::Fixed(226.0))
        .height(Fill)
        .style(move |_| sidebar_style(scheme, cfg, g, app.is_lite_effective()))
        .into()
}

fn nav_btn<'a>(label: &'a str, tab: NavTab, app: &'a LumifyApp) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let g = effective_glass(app);
    let selected = app.active_tab == tab;
    let font = if selected {
        resolve_font_semibold(&app.theme_cfg.font)
    } else {
        resolve_font(&app.theme_cfg.font)
    };

    button(text(label).size(14).font(font))
        .padding([11, 14])
        .width(Fill)
        .style(move |_, st| nav_item_button(scheme, g, selected, st))
        .on_press(Message::SelectTab(tab))
        .into()
}

fn view_active_page(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);

    let inner = match app.active_tab {
        NavTab::Library => page_library(app),
        NavTab::NowPlaying => page_now_playing(app),
        NavTab::Appearance => page_appearance(app),
        NavTab::Settings => page_settings(app),
    };

    container(inner)
        .padding(22)
        .width(Fill)
        .height(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, false, app.is_lite_effective()))
        .into()
}

fn page_library(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&app.theme_cfg.font);
    let font_bold = resolve_font_semibold(&app.theme_cfg.font);

    let filtered = app.filtered_tracks();

    let filters = row![
        filter_chip(tr.all_sources, None, app),
        filter_chip(tr.local_source, Some(ProviderKind::Local), app),
        filter_chip("YouTube Music", Some(ProviderKind::YouTubeMusic), app),
        filter_chip("SoundCloud", Some(ProviderKind::SoundCloud), app),
        filter_chip("Spotify Premium", Some(ProviderKind::SpotifyPremium), app),
    ]
    .spacing(8);

    let mut list = Column::new().spacing(8);
    if filtered.is_empty() {
        list = list.push(
            container(
                column![
                    text(tr.ready_to_play)
                        .size(16)
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface)),
                    text(tr.pick_or_soundcheck)
                        .size(13)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(6),
            )
            .padding(24)
            .width(Fill),
        );
    } else {
        for (idx, track) in filtered {
            let is_current = app.current_track_index == Some(idx);
            let badge = if track.is_downloaded {
                format!("{} • {}", track.provider.display_name(), tr.offline_tag)
            } else {
                track.provider.display_name().to_string()
            };

            let row_btn = button(
                row![
                    container(
                        text(if is_current && app.playback_status == PlaybackStatus::Playing {
                            "||"
                        } else {
                            ">"
                        })
                        .size(13)
                        .font(font_bold)
                        .color(to_iced(if is_current {
                            scheme.on_primary
                        } else {
                            scheme.on_surface
                        }))
                    )
                    .center_x(Length::Fixed(34.0))
                    .center_y(Length::Fixed(34.0))
                    .style(move |_| {
                        let mut st = chip_style(scheme, is_current);
                        if is_current {
                            st.background = Some(iced::Background::Color(to_iced(scheme.primary)));
                        }
                        st
                    }),
                    column![
                        text(&track.title)
                            .size(14)
                            .font(font_bold)
                            .color(to_iced(if is_current {
                                scheme.primary
                            } else {
                                scheme.on_surface
                            })),
                        text(format!("{} — {}", track.artist, track.album))
                            .size(12)
                            .font(font)
                            .color(to_iced(scheme.on_surface_variant)),
                    ]
                    .spacing(2)
                    .width(Fill),
                    container(
                        text(badge)
                            .size(11)
                            .font(font)
                            .color(to_iced(scheme.on_surface_variant))
                    )
                    .padding([4, 10])
                    .style(move |_| chip_style(scheme, false)),
                    text(track.formatted_duration())
                        .size(12)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding([10, 14])
            .width(Fill)
            .style(move |_, st| track_row_button(scheme, g, is_current, st))
            .on_press(Message::PlayTrackByIndex(idx));

            list = list.push(row_btn);
        }
    }

    column![
        row![
            column![
                text(tr.nav_library)
                    .size(26)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
                text(format!("{} {}", app.tracks.len(), tr.tracks_indexed))
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(2)
            .width(Fill),
            button(text(tr.add_folder).size(13).font(font_bold))
                .padding([10, 16])
                .style(move |_, st| primary_button(scheme, g, 999.0, st))
                .on_press(Message::PickMusicFolder),
            button(text(tr.rescan).size(13).font(font))
                .padding([10, 16])
                .style(move |_, st| tonal_button(scheme, g, false, 999.0, st))
                .on_press(Message::RescanLibrary),
            button(text(tr.soundcheck_short).size(13).font(font))
                .padding([10, 16])
                .style(move |_, st| tonal_button(scheme, g, false, 999.0, st))
                .on_press(Message::PlayDemoSoundcheck),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text_input(tr.search_placeholder, &app.search_query)
            .on_input(Message::SearchChanged)
            .padding(12)
            .style(move |_, st| input_style(scheme, g, st)),
        filters,
        scrollable(list).height(Fill),
    ]
    .spacing(14)
    .height(Fill)
    .into()
}

fn filter_chip<'a>(
    label: &'a str,
    kind: Option<ProviderKind>,
    app: &'a LumifyApp,
) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let g = effective_glass(app);
    let selected = app.provider_filter == kind;
    let font = resolve_font(&app.theme_cfg.font);
    button(text(label).size(12).font(font))
        .padding([6, 13])
        .style(move |_, st| tonal_button(scheme, g, selected, 999.0, st))
        .on_press(Message::FilterProvider(kind))
        .into()
}

fn page_now_playing(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let (title, artist, album) = match app.current_track() {
        Some(t) => (t.title.clone(), t.artist.clone(), t.album.clone()),
        None => (
            tr.ready_to_play.to_string(),
            tr.pick_or_soundcheck.to_string(),
            "Lumi Studio".to_string(),
        ),
    };

    let mut lyrics_col = Column::new().spacing(14);
    if app.lyrics.is_empty() {
        lyrics_col = lyrics_col.push(
            text(tr.no_lyrics_yet)
                .size(14)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
        );
    } else {
        for (i, line) in app.lyrics.iter().enumerate() {
            let is_active = app.active_lyric_index == Some(i);
            let is_past = app.active_lyric_index.is_some_and(|a| i < a);
            let col = if is_active {
                scheme.primary
            } else if is_past {
                scheme.on_surface_variant.with_alpha(0.50)
            } else {
                scheme.on_surface.with_alpha(0.84)
            };
            lyrics_col = lyrics_col.push(
                text(&line.text)
                    .size(if is_active { 24 } else { 17 })
                    .font(if is_active { font_bold } else { font })
                    .color(to_iced(col)),
            );
        }
    }

    let left_lyrics = column![
        text(tr.nav_lyrics)
            .size(14)
            .font(font_bold)
            .color(to_iced(scheme.primary)),
        scrollable(container(lyrics_col).padding([8, 4]).width(Fill)).height(Fill),
        container(
            column![
                text(tr.discord_preview)
                    .size(12)
                    .font(font_bold)
                    .color(to_iced(scheme.primary)),
                text(
                    app.discord_preview
                        .as_ref()
                        .map(|p| p.details.as_str())
                        .unwrap_or("Lumify")
                )
                .size(13)
                .font(font)
                .color(to_iced(scheme.on_surface)),
                text(
                    app.discord_preview
                        .as_ref()
                        .map(|p| p.state.as_str())
                        .unwrap_or(tr.pick_or_soundcheck)
                )
                .size(12)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(3),
        )
        .padding(14)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
    ]
    .spacing(12)
    .width(Fill)
    .height(Fill);

    // Right cover art stage — pairs directly with CoverHalo / DualDiagonal / SplitStage blur
    let visualizer_section: Element<'_, Message> = if app.is_lite_effective() {
        Space::new().height(Length::Fixed(12.0)).into()
    } else {
        visualizer_widget(
            app.shader_time,
            app.springs.audio_energy.value,
            app.playback_status == PlaybackStatus::Playing,
            scheme,
            g,
        )
    };

    let right_stage = container(
        column![
            container(
                column![
                    text("Lumify")
                        .size(40)
                        .font(lumify_brand_font())
                        .color(to_iced(scheme.on_primary_container)),
                    text(album)
                        .size(13)
                        .font(lumi_studio_font())
                        .color(to_iced(scheme.on_primary_container.with_alpha(0.75))),
                ]
                .spacing(6)
                .align_x(Alignment::Center)
            )
            .center_x(Length::Fixed(240.0))
            .center_y(Length::Fixed(240.0))
            .style(move |_| {
                let mut st = surface_card_style(scheme, cfg, g, true, app.is_lite_effective());
                st.background = Some(iced::Background::Color(to_iced(
                    scheme.primary_container.with_alpha(0.78 - g * 0.28),
                )));
                st
            }),
            column![
                text(title)
                    .size(22)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
                text(artist)
                    .size(14)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(4)
            .align_x(Alignment::Center),
            visualizer_section,
            button(text(tr.soundcheck_short).size(13).font(font))
                .padding([9, 18])
                .style(move |_, st| tonal_button(scheme, g, false, 999.0, st))
                .on_press(Message::PlayDemoSoundcheck),
        ]
        .spacing(16)
        .align_x(Alignment::Center),
    )
    .padding(22)
    .width(Length::Fixed(340.0))
    .center_y(Fill)
    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));

    row![left_lyrics, right_stage]
        .spacing(18)
        .height(Fill)
        .into()
}

fn page_appearance(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&app.theme_cfg.font);
    let font_bold = resolve_font_semibold(&app.theme_cfg.font);

    let tabs = row![
        studio_tab_btn(tr.studio_tab_style, StudioTab::Surface, app),
        studio_tab_btn(tr.studio_tab_colors, StudioTab::Colors, app),
        studio_tab_btn(tr.studio_tab_backdrop, StudioTab::Backdrop, app),
        studio_tab_btn(tr.studio_tab_fonts, StudioTab::Fonts, app),
    ]
    .spacing(8);

    let body: Element<'_, Message> = match app.studio_tab {
        StudioTab::Surface => studio_surface_panel(app),
        StudioTab::Colors => studio_colors_panel(app),
        StudioTab::Backdrop => studio_backdrop_panel(app),
        StudioTab::Fonts => studio_fonts_panel(app),
    };

    column![
        row![
            text(tr.nav_appearance)
                .size(26)
                .font(font_bold)
                .color(to_iced(scheme.on_surface))
                .width(Fill),
            button(text(tr.export_theme).size(13).font(font))
                .padding([9, 16])
                .style(move |_, st| tonal_button(scheme, g, false, 999.0, st))
                .on_press(Message::ExportThemeToml),
        ]
        .align_y(Alignment::Center),
        tabs,
        scrollable(body).height(Fill),
    ]
    .spacing(14)
    .height(Fill)
    .into()
}

fn studio_tab_btn<'a>(
    label: &'a str,
    tab: StudioTab,
    app: &'a LumifyApp,
) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let g = effective_glass(app);
    let selected = app.studio_tab == tab;
    let font = resolve_font(&app.theme_cfg.font);
    button(text(label).size(13).font(font))
        .padding([9, 16])
        .style(move |_, st| tonal_button(scheme, g, selected, 999.0, st))
        .on_press(Message::SelectStudioTab(tab))
        .into()
}

fn studio_surface_panel(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    let mut style_grid = Column::new().spacing(10);
    for chunk in ThemeStyle::ALL.chunks(3) {
        let mut r = Row::new().spacing(10);
        for &st in chunk {
            let selected = cfg.style == st;
            r = r.push(
                button(text(st.label()).size(14).font(font))
                    .padding([14, 18])
                    .width(Fill)
                    .style(move |_, s| tonal_button(scheme, g, selected, 16.0, s))
                    .on_press(Message::SetThemeStyle(st)),
            );
        }
        style_grid = style_grid.push(r);
    }

    column![
        style_grid,
        container(
            column![
                studio_slider(tr.glass_refraction, format!("{:.0}%", cfg.glass_refraction * 100.0), 0.0..=1.0, cfg.glass_refraction, 0.01, Message::SetGlassRefraction, app),
                studio_slider(tr.glass_dispersion, format!("{:.0}%", cfg.glass_dispersion * 100.0), 0.0..=1.0, cfg.glass_dispersion, 0.01, Message::SetGlassDispersion, app),
                studio_slider(tr.glass_rim_glow, format!("{:.0}%", cfg.glass_rim_glow * 100.0), 0.0..=1.0, cfg.glass_rim_glow, 0.01, Message::SetGlassRimGlow, app),
                studio_slider(tr.surface_opacity, format!("{:.0}%", cfg.glass_opacity * 100.0), 0.10..=0.96, cfg.glass_opacity, 0.01, Message::SetGlassOpacity, app),
                studio_slider(tr.border_thickness, format!("{:.1} px", cfg.border_width), 0.0..=2.5, cfg.border_width, 0.1, Message::SetBorderWidth, app),
                studio_slider(tr.corner_roundness, format!("{:.0} px", cfg.corner_radius), 8.0..=30.0, cfg.corner_radius, 1.0, Message::SetCornerRadius, app),
                studio_slider(tr.animation_feel, format!("{:.2}x", cfg.animation_intensity), 0.4..=1.6, cfg.animation_intensity, 0.05, Message::SetAnimationIntensity, app),
            ]
            .spacing(12)
        )
        .padding(18)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
    ]
    .spacing(14)
    .into()
}

fn studio_colors_panel(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    // 4x5 grid of all 20 curated color palettes
    let mut palette_grid = Column::new().spacing(10);
    for (row_idx, chunk) in COLOR_PALETTES.chunks(5).enumerate() {
        let mut r = Row::new().spacing(10);
        for (col_idx, preset) in chunk.iter().enumerate() {
            let idx = row_idx * 5 + col_idx;
            let fill = Rgba::from_hex(preset.primary_hex).unwrap_or(scheme.primary);
            let selected = !cfg.use_custom_palette && cfg.palette_index == idx;
            r = r.push(
                button(
                    column![
                        text(preset.name).size(12).font(font_bold),
                        text(preset.primary_hex).size(10).font(font),
                    ]
                    .spacing(2),
                )
                .padding([10, 12])
                .width(Fill)
                .style(move |_, st| color_swatch_button(fill, selected, scheme.on_surface, st))
                .on_press(Message::SelectPalette(idx)),
            );
        }
        palette_grid = palette_grid.push(r);
    }

    let custom_editor: Element<'_, Message> = if cfg.use_custom_palette {
        container(
            column![
                custom_hex_row("Ana Renk (Primary)", &cfg.custom_palette.primary_hex, Message::CustomPrimaryChanged, app),
                custom_hex_row("İkincil Renk (Secondary)", &cfg.custom_palette.secondary_hex, Message::CustomSecondaryChanged, app),
                custom_hex_row("Üçüncül / Hale (Tertiary)", &cfg.custom_palette.tertiary_hex, Message::CustomTertiaryChanged, app),
                custom_hex_row("Arka Plan (Background)", &cfg.custom_palette.background_hex, Message::CustomBackgroundChanged, app),
                custom_hex_row("Kart Yüzeyi (Surface)", &cfg.custom_palette.surface_hex, Message::CustomSurfaceChanged, app),
            ]
            .spacing(10),
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()))
        .into()
    } else {
        Space::new().height(Length::Fixed(0.0)).into()
    };

    column![
        container(
            row![
                column![
                    text("Lumi Studio")
                        .size(13)
                        .font(lumi_studio_font())
                        .color(to_iced(scheme.primary)),
                    text(tr.lumi_sakura_note)
                        .size(13)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(3)
                .width(Fill),
                button(text(match cfg.color_mode {
                    ColorMode::Dark => tr.dark_mode,
                    ColorMode::Light => tr.light_mode,
                }).size(13).font(font_bold))
                    .padding([9, 18])
                    .style(move |_, st| tonal_button(scheme, g, false, 999.0, st))
                    .on_press(Message::ToggleColorMode),
            ]
            .align_y(Alignment::Center)
            .spacing(12)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        palette_grid,
        toggler(cfg.use_custom_palette)
            .label(tr.custom_colors_toggle)
            .on_toggle(Message::ToggleCustomPalette),
        custom_editor,
    ]
    .spacing(14)
    .into()
}

fn custom_hex_row<'a>(
    label: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
    app: &'a LumifyApp,
) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let g = effective_glass(app);
    let font = resolve_font(&app.theme_cfg.font);
    let preview_col = Rgba::from_hex(value).unwrap_or(scheme.primary);
    row![
        container(Space::new().width(Length::Fixed(24.0)).height(Length::Fixed(24.0)))
            .style(move |_| iced::widget::container::Style {
                background: Some(iced::Background::Color(to_iced(preview_col))),
                border: iced::Border {
                    radius: 8.0.into(),
                    width: 1.0,
                    color: to_iced(scheme.outline),
                },
                ..Default::default()
            }),
        text(label)
            .size(13)
            .font(font)
            .color(to_iced(scheme.on_surface))
            .width(Length::Fixed(210.0)),
        text_input("#F29BB2", value)
            .on_input(on_input)
            .padding(9)
            .width(Length::Fixed(160.0))
            .style(move |_, st| input_style(scheme, g, st)),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

fn studio_backdrop_panel(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let bg_desc = match &cfg.background {
        BackgroundSource::None => "Saf renk",
        BackgroundSource::DynamicCover => "Dinamik müzik ortamı",
        BackgroundSource::CustomImage(p) => p.as_str(),
        BackgroundSource::CustomVideo(p) => p.as_str(),
    };

    let mut layout_grid = Column::new().spacing(8);
    for chunk in BlurLayout::ALL.chunks(4) {
        let mut r = Row::new().spacing(8);
        for &lay in chunk {
            let selected = cfg.blur_layout == lay;
            r = r.push(
                button(text(lay.label()).size(12).font(font))
                    .padding([10, 12])
                    .width(Fill)
                    .style(move |_, st| tonal_button(scheme, g, selected, 14.0, st))
                    .on_press(Message::SetBlurLayout(lay)),
            );
        }
        layout_grid = layout_grid.push(r);
    }

    column![
        container(
            row![
                column![
                    text(tr.studio_tab_backdrop)
                        .size(15)
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface)),
                    text(bg_desc)
                        .size(12)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(3)
                .width(Fill),
                button(text(tr.upload_image).size(13).font(font_bold))
                    .padding([9, 16])
                    .style(move |_, st| primary_button(scheme, g, 999.0, st))
                    .on_press(Message::PickBackgroundImage),
                button(text(tr.clear_btn).size(13).font(font))
                    .padding([9, 14])
                    .style(move |_, st| tonal_button(scheme, g, false, 999.0, st))
                    .on_press(Message::ClearBackgroundImage),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        container(
            column![
                text(tr.blur_placement_title)
                    .size(14)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
                layout_grid,
            ]
            .spacing(10)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        container(
            column![
                studio_slider(tr.blur_strength, format!("{:.0}%", cfg.blur_intensity * 100.0), 0.0..=1.0, cfg.blur_intensity, 0.01, Message::SetBlur, app),
                studio_slider(tr.darkness_level, format!("{:.0}%", cfg.darkness * 100.0), 0.0..=0.92, cfg.darkness, 0.01, Message::SetDarkness, app),
                studio_slider(tr.blur_spread, format!("{:.0}%", cfg.blur_spread * 100.0), 0.15..=1.0, cfg.blur_spread, 0.01, Message::SetBlurSpread, app),
                studio_slider(tr.blur_motion_speed, format!("{:.0}%", cfg.blur_motion_speed * 100.0), 0.0..=2.0, cfg.blur_motion_speed, 0.02, Message::SetBlurMotionSpeed, app),
                studio_slider(tr.music_reactivity, format!("{:.0}%", cfg.music_reactivity * 100.0), 0.0..=1.5, cfg.music_reactivity, 0.02, Message::SetMusicReactivity, app),
                studio_slider("Özel Konum X (Sol <-> Sağ)", format!("{:.0}%", cfg.blur_anchor_x * 100.0), 0.0..=1.0, cfg.blur_anchor_x, 0.01, Message::SetBlurAnchorX, app),
                studio_slider("Özel Konum Y (Üst <-> Alt)", format!("{:.0}%", cfg.blur_anchor_y * 100.0), 0.0..=1.0, cfg.blur_anchor_y, 0.01, Message::SetBlurAnchorY, app),
            ]
            .spacing(12)
        )
        .padding(18)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
    ]
    .spacing(14)
    .into()
}

fn studio_fonts_panel(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font_bold = resolve_font_semibold(&cfg.font);

    container(
        column![
            text(cfg.font.label())
                .size(16)
                .font(font_bold)
                .color(to_iced(scheme.on_surface)),
            row![
                font_choice_btn("Outfit", FontChoice::Outfit, app),
                font_choice_btn("M PLUS Rounded 1c", FontChoice::RoundedMplus, app),
                font_choice_btn("Fredoka", FontChoice::Fredoka, app),
                font_choice_btn("Sistem", FontChoice::SystemSans, app),
                font_choice_btn("Serif", FontChoice::SerifEditorial, app),
                font_choice_btn("Mono", FontChoice::MonoTechnical, app),
            ]
            .spacing(8),
            button(text(tr.custom_font_btn).size(13).font(font_bold))
                .padding([10, 18])
                .style(move |_, st| primary_button(scheme, g, 999.0, st))
                .on_press(Message::PickCustomFont),
        ]
        .spacing(14),
    )
    .padding(18)
    .width(Fill)
    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()))
    .into()
}

fn studio_slider<'a>(
    label: &'a str,
    val_label: String,
    range: std::ops::RangeInclusive<f32>,
    val: f32,
    step: f32,
    on_change: impl Fn(f32) -> Message + 'a,
    app: &'a LumifyApp,
) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let font = resolve_font(&app.theme_cfg.font);
    column![
        row![
            text(label)
                .size(13)
                .font(font)
                .color(to_iced(scheme.on_surface)),
            Space::new().width(Fill),
            text(val_label)
                .size(12)
                .font(font)
                .color(to_iced(scheme.primary)),
        ],
        slider(range, val, on_change)
            .step(step)
            .style(move |_, st| slider_style(scheme, st)),
    ]
    .spacing(4)
    .into()
}

fn font_choice_btn<'a>(
    label: &'a str,
    choice: FontChoice,
    app: &'a LumifyApp,
) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let g = effective_glass(app);
    let selected = app.theme_cfg.font == choice;
    let font = resolve_font(&app.theme_cfg.font);
    button(text(label).size(12).font(font))
        .padding([9, 13])
        .style(move |_, st| tonal_button(scheme, g, selected, 12.0, st))
        .on_press(Message::SelectFont(choice))
        .into()
}

fn page_settings(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let mut lang_grid = Column::new().spacing(8);
    for chunk in Language::ALL.chunks(6) {
        let mut r = Row::new().spacing(8);
        for &lang in chunk {
            let selected = app.language == lang;
            r = r.push(
                button(text(lang.native_name()).size(12).font(font))
                    .padding([7, 11])
                    .style(move |_, st| tonal_button(scheme, g, selected, 999.0, st))
                    .on_press(Message::SelectLanguage(lang)),
            );
        }
        lang_grid = lang_grid.push(r);
    }

    let update_status = if app.checking_updates {
        "...".to_string()
    } else if let Some(rel) = &app.latest_release {
        if rel.is_newer {
            format!("{} — {}", rel.tag_name, rel.html_url)
        } else {
            format!("v{} ({})", env!("CARGO_PKG_VERSION"), rel.tag_name)
        }
    } else {
        format!(
            "v{} • {}",
            env!("CARGO_PKG_VERSION"),
            app.settings.updater.github_repo
        )
    };

    let content = column![
        text(tr.settings_title)
            .size(26)
            .font(font_bold)
            .color(to_iced(scheme.on_surface)),
        container(
            column![
                text(tr.language_section)
                    .size(15)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
                lang_grid,
            ]
            .spacing(10)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        container(
            column![
                text(tr.performance_section)
                    .size(15)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
                text(format!(
                    "{:.1} MB RSS • {}",
                    app.memory.rss_mb(),
                    if app.is_lite_runtime {
                        "tiny-skia (CPU)"
                    } else {
                        "wgpu (GPU)"
                    }
                ))
                .size(13)
                .font(font)
                .color(to_iced(scheme.primary)),
                row![
                    button(text(tr.full_mode).size(13).font(font))
                        .padding([10, 16])
                        .style(move |_, st| tonal_button(
                            scheme,
                            g,
                            app.settings.performance_mode == PerformanceMode::Full,
                            12.0,
                            st
                        ))
                        .on_press(Message::SetPerformanceMode(PerformanceMode::Full)),
                    button(text(tr.lite_mode).size(13).font(font))
                        .padding([10, 16])
                        .style(move |_, st| tonal_button(
                            scheme,
                            g,
                            app.settings.performance_mode == PerformanceMode::UltraLite,
                            12.0,
                            st
                        ))
                        .on_press(Message::SetPerformanceMode(PerformanceMode::UltraLite)),
                    if app.pending_restart_for_mode {
                        Element::from(
                            button(text(tr.apply_restart).size(13).font(font_bold))
                                .padding([10, 16])
                                .style(move |_, st| primary_button(scheme, g, 12.0, st))
                                .on_press(Message::RelaunchForRenderer),
                        )
                    } else {
                        Element::from(Space::new().width(Length::Fixed(1.0)))
                    }
                ]
                .spacing(10),
                toggler(app.settings.show_ram_telemetry)
                    .label("RAM göstergesi")
                    .on_toggle(Message::ToggleRamTelemetry),
            ]
            .spacing(10)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        container(
            column![
                text(tr.discord_section)
                    .size(15)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
                toggler(app.settings.discord.enabled)
                    .label(tr.discord_enable)
                    .on_toggle(Message::ToggleDiscordEnabled),
                toggler(app.settings.discord.show_live_lyrics)
                    .label(tr.discord_live_lyrics)
                    .on_toggle(Message::ToggleDiscordLyrics),
            ]
            .spacing(10)
        )
        .padding(16)
        .width(Fill)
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
                        .style(move |_, st| input_style(scheme, g, st)),
                    if app.settings.spotify.connected {
                        button(text(tr.spotify_disconnect).size(13).font(font))
                            .padding([10, 16])
                            .style(move |_, st| tonal_button(scheme, g, false, 12.0, st))
                            .on_press(Message::DisconnectSpotifyPremium)
                    } else {
                        button(text(tr.spotify_connect).size(13).font(font_bold))
                            .padding([10, 16])
                            .style(move |_, st| primary_button(scheme, g, 12.0, st))
                            .on_press(Message::ConnectSpotifyPremium)
                    }
                ]
                .spacing(10),
            ]
            .spacing(10)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        container(
            row![
                column![
                    text(tr.updates_section)
                        .size(15)
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface)),
                    text(update_status)
                        .size(12)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(3)
                .width(Fill),
                button(text(tr.check_updates).size(13).font(font_bold))
                    .padding([10, 16])
                    .style(move |_, st| primary_button(scheme, g, 12.0, st))
                    .on_press(Message::CheckForUpdates),
                button(text(tr.replay_onboarding).size(13).font(font))
                    .padding([10, 16])
                    .style(move |_, st| tonal_button(scheme, g, false, 12.0, st))
                    .on_press(Message::ReopenOnboarding),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
    ]
    .spacing(14);

    scrollable(content).height(Fill).into()
}

fn view_player_dock(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let (title, sub) = match app.current_track() {
        Some(t) => {
            let line = app
                .active_lyric_text()
                .map(|l| format!("{}  •  \"{}\"", t.artist, l))
                .unwrap_or_else(|| format!("{} — {}", t.artist, t.album));
            (t.title.clone(), line)
        }
        None => (
            tr.ready_to_play.to_string(),
            tr.pick_or_soundcheck.to_string(),
        ),
    };

    let morph = app.springs.play_morph.value.clamp(0.0, 1.0);
    let play_radius = 24.0 - morph * 9.0;
    let play_label = if app.playback_status == PlaybackStatus::Playing {
        tr.pause
    } else {
        tr.play
    };

    let progress_ratio = if app.duration_ms > 0 {
        (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let repeat_label = match app.repeat {
        RepeatMode::Off => tr.repeat_off,
        RepeatMode::All => tr.repeat_all,
        RepeatMode::One => tr.repeat_one,
    };

    let dock_inner = container(
        row![
            column![
                text(title).size(15).font(font_bold).color(to_iced(scheme.on_surface)),
                text(sub).size(12).font(font).color(to_iced(scheme.primary)),
            ]
            .spacing(3)
            .width(Length::Fixed(276.0)),
            column![
                row![
                    button(text(tr.shuffle).size(11).font(font))
                        .padding([7, 10])
                        .style(move |_, st| tonal_button(scheme, g, app.shuffle, 12.0, st))
                        .on_press(Message::ToggleShuffle),
                    button(text(tr.previous).size(12).font(font))
                        .padding([8, 12])
                        .style(move |_, st| tonal_button(scheme, g, false, 14.0, st))
                        .on_press(Message::PrevTrack),
                    button(text(play_label).size(13).font(font_bold))
                        .padding([10, 22])
                        .style(move |_, st| primary_button(scheme, g, play_radius, st))
                        .on_press(Message::TogglePlayPause),
                    button(text(tr.next).size(12).font(font))
                        .padding([8, 12])
                        .style(move |_, st| tonal_button(scheme, g, false, 14.0, st))
                        .on_press(Message::NextTrack),
                    button(text(repeat_label).size(11).font(font))
                        .padding([7, 10])
                        .style(move |_, st| tonal_button(
                            scheme,
                            g,
                            app.repeat != RepeatMode::Off,
                            12.0,
                            st
                        ))
                        .on_press(Message::CycleRepeat),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                row![
                    text(format_duration_ms(app.position_ms))
                        .size(11)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                    slider(0.0..=1.0, progress_ratio, Message::SeekToRatio)
                        .step(0.002_f32)
                        .style(move |_, st| slider_style(scheme, st)),
                    text(format_duration_ms(app.duration_ms))
                        .size(11)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            ]
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Fill),
            row![
                text(format!(
                    "{} {:>3}%",
                    tr.volume_label,
                    (app.settings.volume * 100.0).round() as u32
                ))
                .size(11)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
                slider(0.0..=1.0, app.settings.volume, Message::SetVolume)
                    .step(0.01_f32)
                    .width(Length::Fixed(108.0))
                    .style(move |_, st| slider_style(scheme, st)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(18)
        .align_y(Alignment::Center),
    )
    .padding([12, 20])
    .width(Fill)
    .height(Length::Fixed(92.0))
    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));

    if !app.is_lite_effective() && g > 0.12 {
        let glass = shader(LiquidGlassProgram {
            corner_radius: cfg.corner_radius,
            glass_mix: g,
            refraction: cfg.glass_refraction,
            dispersion: cfg.glass_dispersion,
            rim_glow: cfg.glass_rim_glow,
            opacity: cfg.glass_opacity,
            border_width: cfg.border_width,
            press_spring: app.springs.press_pulse.value.clamp(0.0, 1.0),
            time: app.shader_time,
            surface_color: scheme.surface_container_high,
            primary_color: scheme.primary,
            rim_color: match cfg.color_mode {
                ColorMode::Dark => Rgba::rgb(1.0, 1.0, 1.0),
                ColorMode::Light => Rgba::rgb(0.95, 0.98, 1.0),
            },
        })
        .width(Fill)
        .height(Length::Fixed(92.0));

        stack![glass, dock_inner].into()
    } else {
        dock_inner.into()
    }
}
