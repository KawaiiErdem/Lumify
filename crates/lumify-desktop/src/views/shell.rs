use iced::widget::{
    Column, Row, Space, button, column, container, row, scrollable, shader, slider, stack, text,
    text_input, toggler,
};
use iced::{Alignment, Element, Fill, Length};
use lumify_core::{
    PerformanceMode, PlaybackStatus, ProviderKind, RepeatMode, format_duration_ms,
};
use lumify_providers::describe_providers;
use lumify_theme::{BackgroundSource, ColorMode, FontChoice, SEED_PRESETS, ThemeStyle};

use crate::shaders::LiquidGlassProgram;
use crate::state::{LumifyApp, Message, NavTab};
use crate::style::{
    chip_style, input_style, nav_item_button, primary_button, resolve_font, sidebar_style,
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
        let g = effective_glass(app);
        let font = resolve_font(&cfg.font);
        let toast = container(
            row![
                text(notice).size(13).font(font).color(to_iced(scheme.on_surface)).width(Fill),
                button(text("Kapat").size(12).font(font))
                    .padding([4, 10])
                    .style(move |_, st| tonal_button(scheme, g, false, 8.0, st))
                    .on_press(Message::ClearNotice),
            ]
            .align_y(Alignment::Center)
            .spacing(10),
        )
        .padding([10, 14])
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
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    let next_style = match cfg.style {
        ThemeStyle::Material3 => ThemeStyle::LiquidGlass,
        ThemeStyle::LiquidGlass => ThemeStyle::Material3,
    };

    let nav_items = column![
        nav_btn("Kutuphane", NavTab::Library, app),
        nav_btn("Sarki Sozleri", NavTab::NowPlaying, app),
        nav_btn("Tema Atolyesi", NavTab::ThemeStudio, app),
        nav_btn("Ayarlar", NavTab::Settings, app),
    ]
    .spacing(6);

    let mode_badge = if app.is_lite_effective() {
        format!("Lite (tiny-skia) | {:.1} MB", app.memory.rss_mb())
    } else {
        format!("Full (wgpu) | {:.1} MB", app.memory.rss_mb())
    };

    let content = column![
        column![
            text("Lumify")
                .size(22)
                .font(font)
                .color(to_iced(scheme.on_surface)),
            text(cfg.style.label())
                .size(12)
                .font(font)
                .color(to_iced(scheme.primary)),
        ]
        .spacing(2),
        nav_items,
        Space::new().height(Fill),
        button(
            text(match next_style {
                ThemeStyle::LiquidGlass => "Liquid Glass'a Gec",
                ThemeStyle::Material3 => "Material 3'e Gec",
            })
            .size(12)
            .font(font)
        )
        .padding([10, 12])
        .width(Fill)
        .style(move |_, st| tonal_button(scheme, g, false, 12.0, st))
        .on_press(Message::SetThemeStyle(next_style)),
        if app.settings.show_ram_telemetry {
            Element::from(
                container(
                    text(mode_badge)
                        .size(11)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                )
                .padding([7, 10])
                .width(Fill)
                .style(move |_| chip_style(scheme, false)),
            )
        } else {
            Element::from(Space::new().height(Length::Fixed(0.0)))
        }
    ]
    .spacing(14)
    .height(Fill);

    container(content)
        .padding(16)
        .width(Length::Fixed(224.0))
        .height(Fill)
        .style(move |_| sidebar_style(scheme, cfg, g, app.is_lite_effective()))
        .into()
}

fn nav_btn<'a>(label: &'a str, tab: NavTab, app: &'a LumifyApp) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let g = effective_glass(app);
    let selected = app.active_tab == tab;
    let font = resolve_font(&app.theme_cfg.font);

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
        NavTab::ThemeStudio => page_theme_studio(app),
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
    let g = effective_glass(app);
    let font = resolve_font(&app.theme_cfg.font);

    let filtered = app.filtered_tracks();

    let filters = row![
        filter_chip("Tumu", None, app),
        filter_chip("Yerel", Some(ProviderKind::Local), app),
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
                    text("Aramaya uygun parca bulunamadi")
                        .size(16)
                        .font(font)
                        .color(to_iced(scheme.on_surface)),
                    text("Kendi muzik klasorunu ekleyebilir ya da dahili Soundcheck parcasini hemen calabilirsin.")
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
                format!("{} • Cevrimdisi", track.provider.display_name())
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
                        .font(font)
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
                            .font(font)
                            .color(to_iced(if is_current {
                                scheme.primary
                            } else {
                                scheme.on_surface
                            })),
                        text(format!("{} - {}", track.artist, track.album))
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
                text("Kutuphane")
                    .size(26)
                    .font(font)
                    .color(to_iced(scheme.on_surface)),
                text(format!("{} parca dizinlendi", app.tracks.len()))
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(2)
            .width(Fill),
            button(text("Klasor Ekle").size(13).font(font))
                .padding([10, 16])
                .style(move |_, st| primary_button(scheme, g, 14.0, st))
                .on_press(Message::PickMusicFolder),
            button(text("Yeniden Tara").size(13).font(font))
                .padding([10, 16])
                .style(move |_, st| tonal_button(scheme, g, false, 14.0, st))
                .on_press(Message::RescanLibrary),
            button(text("Soundcheck").size(13).font(font))
                .padding([10, 16])
                .style(move |_, st| tonal_button(scheme, g, false, 14.0, st))
                .on_press(Message::PlayDemoSoundcheck),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text_input("Sarki, sanatci veya album ara...", &app.search_query)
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
        .padding([6, 12])
        .style(move |_, st| tonal_button(scheme, g, selected, 999.0, st))
        .on_press(Message::FilterProvider(kind))
        .into()
}

fn page_now_playing(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    let (title, subtitle) = match app.current_track() {
        Some(t) => (t.title.clone(), format!("{} — {}", t.artist, t.album)),
        None => (
            "Henuz bir parca calmiyor".into(),
            "Kutuphaneden bir sarki sec veya Soundcheck baslat".into(),
        ),
    };

    let mut lyrics_col = Column::new().spacing(12);
    if app.lyrics.is_empty() {
        lyrics_col = lyrics_col.push(
            text("Bu parca icin zaman damgali LRC soz bulunamadi. Soundcheck parcasini calarak canli senkronize sarki sozu akisini deneyebilirsin.")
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
                scheme.on_surface_variant.with_alpha(0.55)
            } else {
                scheme.on_surface.with_alpha(0.82)
            };
            lyrics_col = lyrics_col.push(
                text(&line.text)
                    .size(if is_active { 24 } else { 17 })
                    .font(font)
                    .color(to_iced(col)),
            );
        }
    }

    let discord_card = container(
        column![
            row![
                text("Discord Canli Durum Onizlemesi")
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.primary))
                    .width(Fill),
                text(if app.discord.is_connected() {
                    "IPC Bagli"
                } else {
                    "Discord Bekleniyor"
                })
                .size(11)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
            ],
            text(
                app.discord_preview
                    .as_ref()
                    .map(|p| p.details.as_str())
                    .unwrap_or("Dinleniyor: Lumify")
            )
            .size(14)
            .font(font)
            .color(to_iced(scheme.on_surface)),
            text(
                app.discord_preview
                    .as_ref()
                    .map(|p| p.state.as_str())
                    .unwrap_or("Canli sarki sozu otomatik aktarilir")
            )
            .size(13)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
        ]
        .spacing(4),
    )
    .padding(14)
    .width(Fill)
    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));

    let visualizer_section: Element<'_, Message> = if app.is_lite_effective() {
        container(
            text("Ultra-Lite Mod: Gorsellestirici bellek tasarrufu icin kapali.")
                .size(12)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
        )
        .padding(10)
        .into()
    } else {
        visualizer_widget(
            app.shader_time,
            app.springs.audio_energy.value,
            app.playback_status == PlaybackStatus::Playing,
            scheme,
            g,
        )
    };

    column![
        row![
            column![
                text(title).size(28).font(font).color(to_iced(scheme.on_surface)),
                text(subtitle)
                    .size(14)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(4)
            .width(Fill),
            button(text("Soundcheck").size(13).font(font))
                .padding([10, 16])
                .style(move |_, st| tonal_button(scheme, g, false, 12.0, st))
                .on_press(Message::PlayDemoSoundcheck),
        ]
        .align_y(Alignment::Center),
        visualizer_section,
        scrollable(container(lyrics_col).padding([8, 4]).width(Fill)).height(Fill),
        discord_card,
    ]
    .spacing(16)
    .height(Fill)
    .into()
}

fn page_theme_studio(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    let mut preset_row = Row::new().spacing(8);
    for (i, preset) in app.presets.iter().enumerate() {
        let selected = cfg.name == preset.name;
        preset_row = preset_row.push(
            button(text(&preset.name).size(12).font(font))
                .padding([9, 13])
                .style(move |_, st| tonal_button(scheme, g, selected, 14.0, st))
                .on_press(Message::ApplyPreset(i)),
        );
    }

    let mut seed_row = Row::new().spacing(8);
    for preset in SEED_PRESETS {
        let selected = cfg.seed_hex.eq_ignore_ascii_case(preset.hex);
        let hex = preset.hex.to_string();
        seed_row = seed_row.push(
            button(text(preset.name).size(12).font(font))
                .padding([8, 12])
                .style(move |_, st| tonal_button(scheme, g, selected, 999.0, st))
                .on_press(Message::SetSeedHex(hex)),
        );
    }

    let bg_desc = match &cfg.background {
        BackgroundSource::None => "Saf Material 3 tonal yuzey",
        BackgroundSource::DynamicCover => "Dinamik GPU ortam isigi",
        BackgroundSource::CustomImage(p) => p.as_str(),
        BackgroundSource::CustomVideo(p) => p.as_str(),
    };

    let content = column![
        row![
            column![
                text("Tema & Gorunum Atolyesi")
                    .size(26)
                    .font(font)
                    .color(to_iced(scheme.on_surface)),
                text("Material 3, Liquid Glass, ozel arka plan, blur, karanlik, yazi tipi ve yay fizigi ayarlari.")
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(2)
            .width(Fill),
            button(text("Temayi .toml Disa Aktar").size(13).font(font))
                .padding([10, 16])
                .style(move |_, st| tonal_button(scheme, g, false, 12.0, st))
                .on_press(Message::ExportThemeToml),
        ]
        .align_y(Alignment::Center),
        column![
            text("Hazir Temalar").size(13).font(font).color(to_iced(scheme.on_surface_variant)),
            scrollable(preset_row).direction(iced::widget::scrollable::Direction::Horizontal(
                iced::widget::scrollable::Scrollbar::hidden(),
            )),
        ]
        .spacing(8),
        row![
            button(text("Material 3").size(14).font(font))
                .padding([12, 18])
                .width(Fill)
                .style(move |_, st| tonal_button(
                    scheme,
                    g,
                    cfg.style == ThemeStyle::Material3,
                    14.0,
                    st
                ))
                .on_press(Message::SetThemeStyle(ThemeStyle::Material3)),
            button(text("Liquid Glass").size(14).font(font))
                .padding([12, 18])
                .width(Fill)
                .style(move |_, st| tonal_button(
                    scheme,
                    g,
                    cfg.style == ThemeStyle::LiquidGlass,
                    14.0,
                    st
                ))
                .on_press(Message::SetThemeStyle(ThemeStyle::LiquidGlass)),
            button(text(format!("Renk Modu: {}", cfg.color_mode.label())).size(14).font(font))
                .padding([12, 18])
                .style(move |_, st| tonal_button(scheme, g, false, 14.0, st))
                .on_press(Message::ToggleColorMode),
        ]
        .spacing(10),
        container(
            column![
                text("Renk Tohumu (Material You)").size(14).font(font).color(to_iced(scheme.on_surface)),
                seed_row,
                row![
                    text_input("#C86D51", &app.seed_hex_input)
                        .on_input(Message::SetSeedHex)
                        .padding(10)
                        .width(Length::Fixed(160.0))
                        .style(move |_, st| input_style(scheme, g, st)),
                    text("Ozel HEX kodu yazarak anlik dinamik palet olusturabilirsin.")
                        .size(12)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            ]
            .spacing(10)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        container(
            column![
                row![
                    column![
                        text("Arka Plan Gorseli & Atmosfer").size(15).font(font).color(to_iced(scheme.on_surface)),
                        text(bg_desc).size(12).font(font).color(to_iced(scheme.on_surface_variant)),
                    ]
                    .spacing(2)
                    .width(Fill),
                    button(text("Gorsel Yukle").size(13).font(font))
                        .padding([9, 16])
                        .style(move |_, st| primary_button(scheme, g, 12.0, st))
                        .on_press(Message::PickBackgroundImage),
                    button(text("Temizle").size(13).font(font))
                        .padding([9, 14])
                        .style(move |_, st| tonal_button(scheme, g, false, 12.0, st))
                        .on_press(Message::ClearBackgroundImage),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                studio_slider("Blur Siddeti", format!("{:.0}%", cfg.blur_intensity * 100.0), 0.0..=1.0, cfg.blur_intensity, 0.01, Message::SetBlur, app),
                studio_slider("Karanlik / Karartma", format!("{:.0}%", cfg.darkness * 100.0), 0.0..=0.92, cfg.darkness, 0.01, Message::SetDarkness, app),
                studio_slider("Liquid Glass Kirilma & Parilti", format!("{:.0}%", cfg.glass_refraction * 100.0), 0.0..=1.0, cfg.glass_refraction, 0.01, Message::SetGlassRefraction, app),
                studio_slider("Cam Yuzey Saydamligi", format!("{:.0}%", cfg.glass_opacity * 100.0), 0.10..=0.85, cfg.glass_opacity, 0.01, Message::SetGlassOpacity, app),
                studio_slider("Kose Yuvarlakligi", format!("{:.0} px", cfg.corner_radius), 8.0..=30.0, cfg.corner_radius, 1.0, Message::SetCornerRadius, app),
                studio_slider("Yay Animasyon Siddeti", format!("{:.2}x", cfg.animation_intensity), 0.5..=1.5, cfg.animation_intensity, 0.05, Message::SetAnimationIntensity, app),
            ]
            .spacing(12)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        container(
            column![
                text(format!("Yazi Tipi — {}", cfg.font.label())).size(14).font(font).color(to_iced(scheme.on_surface)),
                row![
                    font_choice_btn("Fira Sans", FontChoice::FiraSans, app),
                    font_choice_btn("Sistem Sans", FontChoice::SystemSans, app),
                    font_choice_btn("Editorial Serif", FontChoice::SerifEditorial, app),
                    font_choice_btn("Teknik Mono", FontChoice::MonoTechnical, app),
                    button(text("Ozel .ttf / .otf Yukle").size(12).font(font))
                        .padding([8, 14])
                        .style(move |_, st| primary_button(scheme, g, 12.0, st))
                        .on_press(Message::PickCustomFont),
                ]
                .spacing(8),
            ]
            .spacing(10)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
    ]
    .spacing(14);

    scrollable(content).height(Fill).into()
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
            text(label).size(13).font(font).color(to_iced(scheme.on_surface)),
            Space::new().width(Fill),
            text(val_label).size(12).font(font).color(to_iced(scheme.primary)),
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
        .padding([8, 12])
        .style(move |_, st| tonal_button(scheme, g, selected, 12.0, st))
        .on_press(Message::SelectFont(choice))
        .into()
}

fn page_settings(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    let providers = describe_providers(app.settings.spotify.connected);
    let mut provider_list = Column::new().spacing(8);
    for p in providers {
        provider_list = provider_list.push(
            row![
                text(p.kind.display_name())
                    .size(14)
                    .font(font)
                    .color(to_iced(scheme.on_surface))
                    .width(Length::Fixed(160.0)),
                text(p.status_summary)
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .align_y(Alignment::Center),
        );
    }

    let update_status = if app.checking_updates {
        "GitHub Releases denetleniyor...".to_string()
    } else if let Some(rel) = &app.latest_release {
        if rel.is_newer {
            format!("Yeni surum mevcut: {} ({})", rel.tag_name, rel.html_url)
        } else {
            format!("Guncelsin! En son surum: {}", rel.tag_name)
        }
    } else {
        format!(
            "Mevcut surum: v{} | Repo: {}",
            env!("CARGO_PKG_VERSION"),
            app.settings.updater.github_repo
        )
    };

    let content = column![
        text("Ayarlar & Entegrasyonlar")
            .size(26)
            .font(font)
            .color(to_iced(scheme.on_surface)),
        container(
            column![
                text("Performans & Bellek Modu")
                    .size(16)
                    .font(font)
                    .color(to_iced(scheme.on_surface)),
                text(format!(
                    "Anlik bellek kullanimi: {:.1} MB RSS | Aktif cizici: {}",
                    app.memory.rss_mb(),
                    if app.is_lite_runtime {
                        "tiny-skia (CPU, 0 MB VRAM)"
                    } else {
                        "wgpu (GPU Shader)"
                    }
                ))
                .size(13)
                .font(font)
                .color(to_iced(scheme.primary)),
                row![
                    button(text("Full Mod (<= 250 MB)").size(13).font(font))
                        .padding([10, 16])
                        .style(move |_, st| tonal_button(
                            scheme,
                            g,
                            app.settings.performance_mode == PerformanceMode::Full,
                            12.0,
                            st
                        ))
                        .on_press(Message::SetPerformanceMode(PerformanceMode::Full)),
                    button(text("Ultra-Lite Mod (~50 MB)").size(13).font(font))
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
                            button(text("Motoru Degistir & Yeniden Baslat").size(13).font(font))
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
                    .label("Kenar cubugunda canli RAM kullanimini goster")
                    .on_toggle(Message::ToggleRamTelemetry),
            ]
            .spacing(10)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        container(
            column![
                text("Discord Rich Presence & Canli Sarki Sozu")
                    .size(16)
                    .font(font)
                    .color(to_iced(scheme.on_surface)),
                toggler(app.settings.discord.enabled)
                    .label("Discord entegrasyonunu etkinlestir")
                    .on_toggle(Message::ToggleDiscordEnabled),
                toggler(app.settings.discord.show_live_lyrics)
                    .label("Discord durumunda o anki sarki sozunu goster")
                    .on_toggle(Message::ToggleDiscordLyrics),
            ]
            .spacing(10)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        container(
            column![
                text("Muzik Saglayicilari & Spotify Premium")
                    .size(16)
                    .font(font)
                    .color(to_iced(scheme.on_surface)),
                provider_list,
                row![
                    text_input("Spotify Premium kullanici adi", &app.spotify_username_input)
                        .on_input(Message::SpotifyUsernameChanged)
                        .padding(10)
                        .width(Fill)
                        .style(move |_, st| input_style(scheme, g, st)),
                    if app.settings.spotify.connected {
                        button(text("Baglantiyi Kes").size(13).font(font))
                            .padding([10, 16])
                            .style(move |_, st| tonal_button(scheme, g, false, 12.0, st))
                            .on_press(Message::DisconnectSpotifyPremium)
                    } else {
                        button(text("Spotify Bagla").size(13).font(font))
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
                    text("Uygulama Ici Guncelleme")
                        .size(16)
                        .font(font)
                        .color(to_iced(scheme.on_surface)),
                    text(update_status)
                        .size(13)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(4)
                .width(Fill),
                button(text("Guncellemeleri Denetle").size(13).font(font))
                    .padding([10, 16])
                    .style(move |_, st| primary_button(scheme, g, 12.0, st))
                    .on_press(Message::CheckForUpdates),
                button(text("Tanitimi Tekrar Ac").size(13).font(font))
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
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    let (title, sub) = match app.current_track() {
        Some(t) => {
            let line = app
                .active_lyric_text()
                .map(|l| format!("{}  |  \"{}\"", t.artist, l))
                .unwrap_or_else(|| format!("{} — {}", t.artist, t.album));
            (t.title.clone(), line)
        }
        None => (
            "Calinmaya Hazir".into(),
            "Bir parca sec veya Soundcheck baslat".into(),
        ),
    };

    // Expressive Material 3 / Liquid Glass spring morph: circle <-> squircle on play/pause
    let morph = app.springs.play_morph.value.clamp(0.0, 1.0);
    let play_radius = 24.0 - morph * 9.0;
    let play_label = if app.playback_status == PlaybackStatus::Playing {
        "Duraklat"
    } else {
        "Oynat"
    };

    let progress_ratio = if app.duration_ms > 0 {
        (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let repeat_label = match app.repeat {
        RepeatMode::Off => "Tekrar: Kapali",
        RepeatMode::All => "Tekrar: Liste",
        RepeatMode::One => "Tekrar: Tek",
    };

    let dock_inner = container(
        row![
            column![
                text(title).size(15).font(font).color(to_iced(scheme.on_surface)),
                text(sub).size(12).font(font).color(to_iced(scheme.primary)),
            ]
            .spacing(3)
            .width(Length::Fixed(280.0)),
            column![
                row![
                    button(text(if app.shuffle { "Karisik: Acik" } else { "Karisik" }).size(11).font(font))
                        .padding([7, 10])
                        .style(move |_, st| tonal_button(scheme, g, app.shuffle, 12.0, st))
                        .on_press(Message::ToggleShuffle),
                    button(text("Onceki").size(12).font(font))
                        .padding([8, 12])
                        .style(move |_, st| tonal_button(scheme, g, false, 14.0, st))
                        .on_press(Message::PrevTrack),
                    button(text(play_label).size(13).font(font))
                        .padding([10, 22])
                        .style(move |_, st| primary_button(scheme, g, play_radius, st))
                        .on_press(Message::TogglePlayPause),
                    button(text("Sonraki").size(12).font(font))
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
                text(format!("Ses {:>3}%", (app.settings.volume * 100.0).round() as u32))
                    .size(11)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
                slider(0.0..=1.0, app.settings.volume, Message::SetVolume)
                    .step(0.01_f32)
                    .width(Length::Fixed(110.0))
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

    if !app.is_lite_effective() && g > 0.08 {
        let glass = shader(LiquidGlassProgram {
            corner_radius: cfg.corner_radius,
            glass_mix: g,
            refraction: cfg.glass_refraction,
            opacity: cfg.glass_opacity,
            press_spring: app.springs.press_pulse.value.clamp(0.0, 1.0),
            time: app.shader_time,
            surface_color: scheme.surface_container_high,
            primary_color: scheme.primary,
            rim_color: match cfg.color_mode {
                ColorMode::Dark => lumify_theme::Rgba::rgb(1.0, 1.0, 1.0),
                ColorMode::Light => lumify_theme::Rgba::rgb(0.95, 0.98, 1.0),
            },
        })
        .width(Fill)
        .height(Length::Fixed(92.0));

        stack![glass, dock_inner].into()
    } else {
        dock_inner.into()
    }
}
