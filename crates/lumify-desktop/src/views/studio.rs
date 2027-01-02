use iced::widget::{
    Column, Row, Space, column, container, row, text, text_input, toggler,
};
use iced::{Alignment, Background, Border, Element, Fill, Length};
use lumify_core::{EqPreset, PerformanceMode};
use lumify_i18n::Language;
use lumify_providers::SPOTIFY_REDIRECT_URI;
use lumify_theme::{
    BackgroundSource, BlurLayout, COLOR_PALETTES, ColorMode, FontChoice, Rgba, ThemeStyle,
};

use crate::state::{LumifyApp, Message, SettingsTab, StudioTab};
use crate::style::{
    input_style, lumi_studio_font, resolve_font, resolve_font_semibold, surface_card_style,
    to_iced, toggler_style,
};
use crate::widgets::{
    ButtonVariant, expanding_slider, fade_veil, horizontal_wheel_row, motion_button,
    waterfall_item,
};

fn effective_glass(app: &LumifyApp) -> f32 {
    if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    }
}

// ---------------------------------------------------------------------------
// Appearance Studio ("Görünüm" — Surface, Colors, Dynamic Color, Backdrop, Fonts)
// ---------------------------------------------------------------------------

pub fn view_appearance(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let sub_tabs = [
        (tr.studio_tab_style, StudioTab::Surface),
        (tr.studio_tab_colors, StudioTab::Colors),
        (tr.studio_tab_backdrop, StudioTab::Backdrop),
        (tr.studio_tab_fonts, StudioTab::Fonts),
    ];

    let mut tab_row = Row::new().spacing(8);
    for (lbl, st) in sub_tabs {
        tab_row = tab_row.push(
            motion_button(text(lbl).size(13).font(font_bold), scheme, g)
                .variant(ButtonVariant::Surface {
                    selected: app.studio_tab == st,
                })
                .padding([9, 16])
                .radius(999.0)
                .morph_to(14.0)
                .prism(cfg.prism_border)
                .on_press(Message::SelectStudioTab(st)),
        );
    }

    let body: Element<'_, Message> = match app.studio_tab {
        StudioTab::Surface => studio_surface(app),
        StudioTab::Colors => studio_colors(app),
        StudioTab::Backdrop => studio_backdrop(app),
        StudioTab::Fonts => studio_fonts(app),
    };

    // True smooth Fade transition between Görünüm sub-tabs (NO abrupt snap!)
    let fade = app.springs.studio_fade.value.clamp(0.0, 1.0);
    let faded_body = fade_veil(body, fade, scheme.surface_container, cfg.corner_radius);

    column![
        waterfall_item(
            row![
                text(tr.nav_appearance)
                    .size(28)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface))
                    .width(Fill),
                motion_button(text(tr.export_theme).size(12).font(font), scheme, g)
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([8, 14])
                    .radius(999.0)
                    .on_press(Message::ExportThemeToml),
            ]
            .align_y(Alignment::Center),
            app.waterfall_motion(0),
            scheme.surface_container,
        ),
        waterfall_item(tab_row, app.waterfall_motion(1), scheme.surface_container),
        waterfall_item(faded_body, app.waterfall_motion(2), scheme.surface_container),
    ]
    .spacing(16)
    .width(Fill)
    .into()
}

fn studio_surface(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let mut style_grid = Column::new().spacing(8).width(Fill);
    for chunk in ThemeStyle::ALL.chunks(4) {
        let mut r = Row::new().spacing(8).width(Fill);
        for &st in chunk {
            let sel = cfg.style == st;
            let preview_g = if st == ThemeStyle::LiquidGlass {
                g.max(0.85)
            } else {
                g
            };
            r = r.push(
                motion_button(
                    container(text(st.label_localized(app.is_tr())).size(12).font(font_bold))
                        .center_x(Fill)
                        .center_y(Fill),
                    scheme,
                    preview_g,
                )
                    .variant(ButtonVariant::Surface { selected: sel })
                    .padding([8, 10])
                    .width(Fill)
                    .height(Length::Fixed(42.0))
                    .radius(14.0)
                    .morph_to(20.0)
                    .prism(cfg.prism_border)
                    .on_press(Message::SetThemeStyle(st)),
            );
        }
        style_grid = style_grid.push(r);
    }

    column![
        section_card(
            app,
            app.l("Yüzey & Tema Materyali", "Surface & Theme Material"),
            column![
                style_grid,
                row![
                    motion_button(text(tr.dark_mode).size(13).font(font), scheme, g)
                        .variant(ButtonVariant::Surface {
                            selected: cfg.color_mode == ColorMode::Dark,
                        })
                        .padding([8, 18])
                        .radius(999.0)
                        .on_press(if cfg.color_mode == ColorMode::Dark {
                            Message::ClearNotice
                        } else {
                            Message::ToggleColorMode
                        }),
                    motion_button(text(tr.light_mode).size(13).font(font), scheme, g)
                        .variant(ButtonVariant::Surface {
                            selected: cfg.color_mode == ColorMode::Light,
                        })
                        .padding([8, 18])
                        .radius(999.0)
                        .on_press(if cfg.color_mode == ColorMode::Light {
                            Message::ClearNotice
                        } else {
                            Message::ToggleColorMode
                        }),
                    Space::new().width(Fill),
                    toggler(cfg.sakura_petals)
                        .label(app.l("Sakura Yaprakları", "Sakura Petals"))
                        .style(move |_, s| toggler_style(scheme, s))
                        .on_toggle(Message::ToggleSakuraPetals),
                    toggler(cfg.prism_border)
                        .label(app.l("Prizma Kenar", "Prism Border"))
                        .style(move |_, s| toggler_style(scheme, s))
                        .on_toggle(Message::TogglePrismBorder),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            ]
            .spacing(14),
        ),
        section_card(
            app,
            app.l("Liquid Glass & Özel Yüzey Ayarları", "Liquid Glass & Surface Controls"),
            column![
                slider_row(app, tr.glass_refraction, cfg.glass_refraction, 0.0..=1.0, Message::SetGlassRefraction),
                slider_row(app, tr.glass_rim_glow, cfg.glass_rim_glow, 0.0..=1.0, Message::SetGlassRimGlow),
                slider_row(app, tr.surface_opacity, cfg.glass_opacity, 0.10..=0.96, Message::SetGlassOpacity),
                slider_row(app, tr.border_thickness, cfg.border_width, 0.0..=2.5, Message::SetBorderWidth),
                slider_row(app, tr.corner_roundness, cfg.corner_radius, 4.0..=30.0, Message::SetCornerRadius),
                slider_row(app, tr.animation_feel, cfg.animation_intensity, 0.4..=1.6, Message::SetAnimationIntensity),
            ]
            .spacing(10),
        ),
    ]
    .spacing(14)
    .width(Fill)
    .into()
}

fn studio_colors(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let mut palette_grid = Column::new().spacing(8).width(Fill);
    for chunk in COLOR_PALETTES.chunks(5) {
        let mut r = Row::new().spacing(8).width(Fill);
        for preset in chunk {
            let idx = COLOR_PALETTES
                .iter()
                .position(|p| p.id == preset.id)
                .unwrap_or(0);
            let fill = Rgba::from_hex(preset.primary_hex).unwrap_or(scheme.primary);
            let sel = !cfg.use_custom_palette && !cfg.dynamic_color_mode && cfg.palette_index == idx;
            r = r.push(
                motion_button(text(preset.name_localized(app.is_tr())).size(12).font(font_bold), scheme, g)
                    .variant(ButtonVariant::Swatch { fill, selected: sel })
                    .padding([10, 10])
                    .width(Fill)
                    .radius(14.0)
                    .on_press(Message::SelectPalette(idx)),
            );
        }
        palette_grid = palette_grid.push(r);
    }

    column![
        section_card(
            app,
            app.l("Dinamik Kapak Rengi & Lumi Sakura", "Dynamic Cover Color & Lumi Sakura"),
            column![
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
                    toggler(cfg.dynamic_color_mode)
                        .label(app.l("Şarkıya Göre Dinamik Renk", "Dynamic Color From Cover"))
                        .style(move |_, s| toggler_style(scheme, s))
                        .on_toggle(Message::ToggleDynamicColor),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            ]
            .spacing(8),
        ),
        section_card(app, app.l("20 Hazır Renk Paleti", "20 Curated Color Palettes"), palette_grid),
        section_card(
            app,
            tr.custom_colors_toggle,
            column![
                toggler(cfg.use_custom_palette)
                    .label(app.l("Özel HEX Paletini Etkinleştir", "Enable Custom HEX Palette"))
                    .style(move |_, s| toggler_style(scheme, s))
                    .on_toggle(Message::ToggleCustomPalette),
                row![
                    hex_field(app, app.l("Ana Renk", "Primary"), &cfg.custom_palette.primary_hex, Message::CustomPrimaryChanged),
                    hex_field(app, app.l("İkincil", "Secondary"), &cfg.custom_palette.secondary_hex, Message::CustomSecondaryChanged),
                    hex_field(app, app.l("Vurgu", "Tertiary"), &cfg.custom_palette.tertiary_hex, Message::CustomTertiaryChanged),
                ]
                .spacing(10),
                row![
                    hex_field(app, app.l("Arka Plan", "Background"), &cfg.custom_palette.background_hex, Message::CustomBackgroundChanged),
                    hex_field(app, app.l("Yüzey", "Surface"), &cfg.custom_palette.surface_hex, Message::CustomSurfaceChanged),
                ]
                .spacing(10),
            ]
            .spacing(10),
        ),
    ]
    .spacing(14)
    .width(Fill)
    .into()
}

fn studio_backdrop(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let mut blur_grid = Column::new().spacing(8).width(Fill);
    for chunk in BlurLayout::ALL.chunks(4) {
        let mut r = Row::new().spacing(8).width(Fill);
        for &lay in chunk {
            r = r.push(
                motion_button(text(lay.label_localized(app.is_tr())).size(12).font(font_bold), scheme, g)
                    .variant(ButtonVariant::Surface {
                        selected: cfg.blur_layout == lay,
                    })
                    .padding([10, 10])
                    .width(Fill)
                    .radius(14.0)
                    .on_press(Message::SetBlurLayout(lay)),
            );
        }
        blur_grid = blur_grid.push(r);
    }

    let bg_status = match &cfg.background {
        BackgroundSource::CustomImage(p) => format!("{}: {p}", app.l("Özel Görsel", "Custom Image")),
        _ => app.l("Dinamik Müzik Tepkili Arka Plan", "Dynamic Music-Reactive Backdrop").to_string(),
    };

    column![
        section_card(
            app,
            app.l("Arka Plan Görseli", "Background Image"),
            row![
                text(bg_status)
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant))
                    .width(Fill),
                motion_button(text(tr.upload_image).size(13).font(font_bold), scheme, g)
                    .variant(ButtonVariant::Primary)
                    .padding([9, 18])
                    .radius(999.0)
                    .on_press(Message::PickBackgroundImage),
                motion_button(text(tr.clear_btn).size(13).font(font), scheme, g)
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([9, 16])
                    .radius(999.0)
                    .on_press(Message::ClearBackgroundImage),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ),
        section_card(app, tr.blur_placement_title, blur_grid),
        section_card(
            app,
            app.l("Bulanıklık & Işık Kontrolleri", "Blur & Glow Controls"),
            column![
                slider_row(app, tr.blur_strength, cfg.blur_intensity, 0.0..=1.0, Message::SetBlur),
                slider_row(app, tr.darkness_level, cfg.darkness, 0.0..=0.92, Message::SetDarkness),
                slider_row(app, tr.blur_spread, cfg.blur_spread, 0.15..=1.0, Message::SetBlurSpread),
                slider_row(app, tr.blur_motion_speed, cfg.blur_motion_speed, 0.0..=2.0, Message::SetBlurMotionSpeed),
                slider_row(app, tr.music_reactivity, cfg.music_reactivity, 0.0..=1.5, Message::SetMusicReactivity),
                slider_row(app, app.l("Özel Konum X", "Custom Anchor X"), cfg.blur_anchor_x, 0.0..=1.0, Message::SetBlurAnchorX),
                slider_row(app, app.l("Özel Konum Y", "Custom Anchor Y"), cfg.blur_anchor_y, 0.0..=1.0, Message::SetBlurAnchorY),
            ]
            .spacing(10),
        ),
    ]
    .spacing(14)
    .width(Fill)
    .into()
}

fn studio_fonts(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font_bold = resolve_font_semibold(&cfg.font);

    let choices = [
        FontChoice::Outfit,
        FontChoice::RoundedMplus,
        FontChoice::Fredoka,
        FontChoice::SystemSans,
        FontChoice::SerifEditorial,
        FontChoice::MonoTechnical,
    ];

    let mut ui_row = Row::new().spacing(8).padding([4, 4]);
    for c in &choices {
        ui_row = ui_row.push(
            motion_button(text(c.label_localized(app.is_tr())).size(13).font(resolve_font(c)), scheme, g)
                .variant(ButtonVariant::Surface {
                    selected: &cfg.font == c,
                })
                .padding([10, 16])
                .radius(14.0)
                .on_press(Message::SelectFont(c.clone())),
        );
    }

    let mut lyr_row = Row::new().spacing(8).padding([4, 4]);
    for c in &choices {
        lyr_row = lyr_row.push(
            motion_button(text(c.label_localized(app.is_tr())).size(13).font(resolve_font(c)), scheme, g)
                .variant(ButtonVariant::Surface {
                    selected: &cfg.lyrics_font == c,
                })
                .padding([10, 16])
                .radius(14.0)
                .on_press(Message::SelectLyricsFont(c.clone())),
        );
    }

    column![
        section_card(
            app,
            app.l("Arayüz Yazı Tipi", "Interface Font"),
            column![
                horizontal_wheel_row(ui_row),
                motion_button(text(tr.custom_font_btn).size(13).font(font_bold), scheme, g)
                    .variant(ButtonVariant::Primary)
                    .padding([9, 18])
                    .radius(999.0)
                    .on_press(Message::PickCustomFont),
            ]
            .spacing(12),
        ),
        section_card(
            app,
            app.l("Şarkı Sözleri Yazı Tipi (Bağımsız)", "Lyrics Font (Independent)"),
            horizontal_wheel_row(lyr_row),
        ),
    ]
    .spacing(14)
    .width(Fill)
    .into()
}

// ---------------------------------------------------------------------------
// Deep Categorized Settings ("Ayarlar" — EQ, AI Mix, Lyrics, Perf, Integrations)
// ---------------------------------------------------------------------------

pub fn view_settings(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font_bold = resolve_font_semibold(&cfg.font);

    let tabs = [
        (app.l("Ekolayzır", "Equalizer"), SettingsTab::AudioEq),
        (app.l("Platformlar", "Platforms"), SettingsTab::Algorithm),
        (app.l("Sözler", "Lyrics"), SettingsTab::Lyrics),
        (app.l("Performans", "Performance"), SettingsTab::Performance),
        (app.l("Dil & Diğer", "Language & More"), SettingsTab::Integrations),
    ];

    let mut tab_row = Row::new().spacing(6).padding([4, 2]);
    for (lbl, st) in tabs {
        tab_row = tab_row.push(
            motion_button(text(lbl).size(12).font(font_bold), scheme, g)
                .variant(ButtonVariant::Surface {
                    selected: app.settings_tab == st,
                })
                .padding([8, 13])
                .radius(999.0)
                .morph_to(14.0)
                .prism(cfg.prism_border)
                .on_press(Message::SelectSettingsTab(st)),
        );
    }

    let body: Element<'_, Message> = match app.settings_tab {
        SettingsTab::AudioEq => settings_audio_eq(app),
        SettingsTab::Algorithm => settings_algorithm(app),
        SettingsTab::Lyrics => settings_lyrics(app),
        SettingsTab::Performance => settings_performance(app),
        SettingsTab::Integrations => settings_integrations(app),
    };

    let fade = app.springs.studio_fade.value.clamp(0.0, 1.0);
    let faded_body = fade_veil(body, fade, scheme.surface_container, cfg.corner_radius);

    column![
        waterfall_item(
            text(tr.settings_title)
                .size(28)
                .font(font_bold)
                .color(to_iced(scheme.on_surface)),
            app.waterfall_motion(0),
            scheme.surface_container,
        ),
        waterfall_item(
            horizontal_wheel_row(tab_row),
            app.waterfall_motion(1),
            scheme.surface_container,
        ),
        waterfall_item(faded_body, app.waterfall_motion(2), scheme.surface_container),
    ]
    .spacing(16)
    .width(Fill)
    .into()
}

fn settings_audio_eq(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let eq = &app.settings.eq;
    let g = effective_glass(app);
    let font_bold = resolve_font_semibold(&cfg.font);

    let mut preset_grid = Column::new().spacing(8).width(Fill);
    for chunk in EqPreset::ALL.chunks(5) {
        let mut r = Row::new().spacing(8).width(Fill);
        for &p in chunk {
            r = r.push(
                motion_button(
                    container(text(p.label()).size(12).font(font_bold))
                        .center_x(Fill)
                        .center_y(Fill),
                    scheme,
                    g,
                )
                    .variant(ButtonVariant::Surface {
                        selected: eq.preset == p,
                    })
                    .padding([6, 8])
                    .width(Fill)
                    .height(Length::Fixed(40.0))
                    .radius(14.0)
                    .on_press(Message::SelectEqPreset(p)),
            );
        }
        preset_grid = preset_grid.push(r);
    }

    let font = resolve_font(&cfg.font);
    let band_labels = ["60 Hz (Sub)", "230 Hz (Bass)", "910 Hz (Mid)", "3.6 kHz (Vokal)", "14 kHz (Tiz)"];
    let mut eq_bars = Row::new().spacing(12).align_y(Alignment::End).width(Fill);
    for (idx, lbl) in band_labels.iter().enumerate() {
        let db = eq.bands_db[idx].clamp(-12.0, 12.0);
        let pct = ((db + 12.0) / 24.0).clamp(0.06, 1.0);
        let bar_h = 12.0 + pct * 62.0;
        let active_col = if eq.enabled {
            scheme.primary
        } else {
            scheme.outline_variant
        };
        eq_bars = eq_bars.push(
            column![
                text(format!("{db:+.1}"))
                    .size(11)
                    .font(font_bold)
                    .color(to_iced(if eq.enabled { scheme.primary } else { scheme.on_surface_variant })),
                container(
                    container(Space::new().width(Length::Fixed(16.0)).height(Length::Fixed(bar_h)))
                        .width(Length::Fixed(16.0))
                        .height(Length::Fixed(bar_h))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(to_iced(active_col))),
                            border: Border {
                                radius: 999.0.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        }),
                )
                .width(Length::Fixed(24.0))
                .height(Length::Fixed(78.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::End)
                .style(move |_| container::Style {
                    background: Some(Background::Color(to_iced(scheme.surface_container_highest.with_alpha(0.55)))),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
                text(*lbl)
                    .size(10)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(4)
            .align_x(Alignment::Center)
            .width(Fill),
        );
    }

    let mut bands_col = Column::new().spacing(10).width(Fill);
    for (idx, lbl) in band_labels.iter().enumerate() {
        bands_col = bands_col.push(slider_row(
            app,
            lbl,
            eq.bands_db[idx],
            -12.0..=12.0,
            move |v| Message::SetEqBand(idx, v),
        ));
    }

    column![
        section_card(
            app,
            app.l("Stüdyo Mastering Ekolayzır (Yumuşak Analog DSP)", "Studio Mastering Equalizer (Warm Soft-Clip DSP)"),
            column![
                row![
                    toggler(eq.enabled)
                        .label(app.l("5-Bant Mastering Ekolayzırı Etkinleştir", "Enable 5-Band Mastering Equalizer"))
                        .style(move |_, s| toggler_style(scheme, s))
                        .on_toggle(Message::ToggleEqEnabled),
                    Space::new().width(Fill),
                    motion_button(text(app.l("Sıfırla", "Reset")).size(12).font(font_bold), scheme, g)
                        .variant(ButtonVariant::Ghost { selected: false })
                        .padding([6, 14])
                        .radius(999.0)
                        .on_press(Message::SelectEqPreset(EqPreset::Flat)),
                ]
                .align_y(Alignment::Center),
                container(eq_bars)
                    .padding([12, 16])
                    .width(Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(to_iced(scheme.surface_container.with_alpha(0.65)))),
                        border: Border {
                            radius: 16.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                preset_grid,
                bands_col,
                slider_row(app, app.l("Sıcak Bass Derinliği (dB)", "Warm Bass Shelf (dB)"), eq.bass_boost_db, 0.0..=10.0, Message::SetBassBoost),
                slider_row(app, app.l("Ön Kazanç (Preamp dB — otomatik koruma aktif)", "Preamp Gain (dB — auto headroom active)"), eq.preamp_db, -6.0..=6.0, Message::SetPreamp),
            ]
            .spacing(12),
        ),
        section_card(
            app,
            app.l("Oynatma & Ses Motoru", "Playback & Audio Engine"),
            column![
                toggler(app.settings.normalize_volume)
                    .label(app.l("Ses Seviyesi Normalizasyonu", "Volume Normalization"))
                    .style(move |_, s| toggler_style(scheme, s))
                    .on_toggle(Message::ToggleNormalizeVolume),
                slider_row(app, app.l("Şarkı Geçiş Süresi (Crossfade sn)", "Crossfade Duration (s)"), app.settings.crossfade_secs, 0.0..=12.0, Message::SetCrossfade),
            ]
            .spacing(10),
        ),
    ]
    .spacing(14)
    .width(Fill)
    .into()
}

fn settings_algorithm(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let mut providers_col = Column::new().spacing(8).width(Fill);
    for p in lumify_providers::describe_providers(app.settings.spotify.connected) {
        let badge_txt = if p.available {
            app.l("Aktif", "Active")
        } else {
            app.l("Bağlı Değil", "Disconnected")
        };
        providers_col = providers_col.push(
            row![
                column![
                    text(p.kind.display_name())
                        .size(13)
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface)),
                    text(p.status_summary)
                        .size(11)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(2)
                .width(Fill),
                container(
                    text(badge_txt)
                        .size(11)
                        .font(font_bold)
                        .color(to_iced(if p.available {
                            scheme.on_primary_container
                        } else {
                            scheme.on_surface_variant
                        })),
                )
                .padding([4, 10])
                .style(move |_| container::Style {
                    background: Some(Background::Color(to_iced(if p.available {
                        scheme.primary_container
                    } else {
                        scheme.surface_container_highest
                    }))),
                    border: Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
    }

    column![
        section_card(
            app,
            app.l("Müzik Platformları (5)", "Music Platforms (5)"),
            providers_col,
        ),
        section_card(
            app,
            app.l("Öneriler & Dinleme Geçmişi", "Recommendations & History"),
            column![
                toggler(app.settings.auto_play_similar)
                    .label(app.l("Sıra bitince benzer parçaları otomatik çal", "Auto-play similar tracks when queue ends"))
                    .style(move |_, s| toggler_style(scheme, s))
                    .on_toggle(Message::ToggleAutoPlaySimilar),
                row![
                    motion_button(text(app.l("Önerileri Şimdi Yenile", "Refresh Recommendations")).size(13).font(font_bold), scheme, g)
                        .variant(ButtonVariant::Primary)
                        .padding([9, 18])
                        .radius(999.0)
                        .on_press(Message::RefreshRecommendations),
                    motion_button(text(app.l("Dinleme Geçmişini Temizle", "Clear Listening History")).size(13).font(font), scheme, g)
                        .variant(ButtonVariant::Surface { selected: false })
                        .padding([9, 16])
                        .radius(999.0)
                        .on_press(Message::ClearListeningHistory),
                ]
                .spacing(10),
            ]
            .spacing(12),
        ),
        section_card(
            app,
            app.l("Spotify Hesabı & Çalma Listesi Aktarımı", "Spotify Account & Playlist Import"),
            column![
                row![
                    column![
                        text(if app.settings.spotify.connected {
                            format!(
                                "{}: {}",
                                app.l("Bağlı Spotify Hesabı", "Connected Spotify Account"),
                                app.settings.spotify.username.as_deref().unwrap_or("Account")
                            )
                        } else {
                            app.l("Spotify Hesabı Bağla", "Connect Spotify Account").to_string()
                        })
                        .size(14)
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface)),
                        text(app.l("Tarayıcıdan gerçek Spotify hesabınla oturum açıp tüm çalma listelerini gör.", "Sign in with Spotify in your browser to browse and import your playlists."))
                            .size(12)
                            .font(font)
                            .color(to_iced(scheme.on_surface_variant)),
                    ]
                    .spacing(3)
                    .width(Fill),
                    if app.settings.spotify.connected {
                        motion_button(text(app.l("Bağlantıyı Kes", "Disconnect")).size(13).font(font), scheme, g)
                            .variant(ButtonVariant::Surface { selected: false })
                            .padding([10, 18])
                            .radius(999.0)
                            .on_press(Message::DisconnectSpotifyPremium)
                    } else {
                        motion_button(
                            text(if app.spotify_auth_busy {
                                app.l("Tarayıcı bekleniyor...", "Waiting for browser...")
                            } else {
                                app.l("Spotify ile Giriş Yap", "Sign in with Spotify")
                            })
                            .size(13)
                            .font(font_bold),
                            scheme,
                            g,
                        )
                        .variant(ButtonVariant::Primary)
                        .padding([10, 20])
                        .radius(999.0)
                        .on_press(Message::OpenSpotifyLogin)
                    }
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                if app.spotify_guide_open && !app.settings.spotify.connected {
                    Element::from(
                        column![
                            text(app.l("1. Tarayıcıda açılan Spotify Developer sayfasında 'Create app' tıkla.", "1. Click 'Create app' on the Spotify Developer page that opens."))
                                .size(12)
                                .font(font)
                                .color(to_iced(scheme.on_surface_variant)),
                            text(format!("{} {SPOTIFY_REDIRECT_URI}", app.l("2. Redirect URI kısmına şunu ekle:", "2. Add this Redirect URI:")))
                                .size(12)
                                .font(font)
                                .color(to_iced(scheme.primary)),
                            text(app.l("3. Uygulamanın Client ID'sini aşağıya yapıştır ve 'Girişi Başlat'a tıkla:", "3. Paste your app's Client ID below and click 'Start Sign-In':"))
                                .size(12)
                                .font(font)
                                .color(to_iced(scheme.on_surface_variant)),
                            row![
                                text_input(app.l("Client ID yapıştır...", "Paste Client ID..."), &app.spotify_client_id_input)
                                    .on_input(Message::SpotifyClientIdChanged)
                                    .on_submit(Message::StartSpotifyOAuth)
                                    .padding(10)
                                    .width(Fill)
                                    .style(move |_, s| input_style(scheme, g, s)),
                                motion_button(text(app.l("Girişi Başlat", "Start Sign-In")).size(12).font(font_bold), scheme, g)
                                    .variant(ButtonVariant::Primary)
                                    .padding([10, 18])
                                    .radius(999.0)
                                    .on_press(Message::StartSpotifyOAuth),
                            ]
                            .spacing(8),
                        ]
                        .spacing(6),
                    )
                } else {
                    Element::from(Space::new().height(Length::Fixed(0.0)))
                },
                if !app.spotify_user_playlists.is_empty() {
                    let mut pl_row = Row::new().spacing(8).padding([4, 2]);
                    for (pid, pname) in &app.spotify_user_playlists {
                        pl_row = pl_row.push(
                            motion_button(text(pname).size(12).font(font_bold), scheme, g)
                                .variant(ButtonVariant::Surface { selected: false })
                                .padding([7, 13])
                                .radius(999.0)
                                .on_press(Message::ImportSpotifyPlaylistById(pid.clone())),
                        );
                    }
                    Element::from(horizontal_wheel_row(pl_row))
                } else {
                    Element::from(Space::new().height(Length::Fixed(0.0)))
                },
                row![
                    text_input(
                        app.l("Herkese açık playlist linki: https://open.spotify.com/playlist/...", "Public playlist URL: https://open.spotify.com/playlist/..."),
                        &app.spotify_import_input,
                    )
                        .on_input(Message::SpotifyImportInputChanged)
                        .on_submit(Message::ImportSpotifyPlaylist)
                        .padding(10)
                        .width(Fill)
                        .style(move |_, s| input_style(scheme, g, s)),
                    motion_button(
                        text(if app.importing_spotify {
                            app.l("Aktarılıyor...", "Importing...")
                        } else {
                            app.l("Linkten Aktar", "Import URL")
                        })
                            .size(13)
                            .font(font_bold),
                        scheme,
                        g,
                    )
                    .variant(ButtonVariant::Primary)
                    .padding([10, 18])
                    .radius(999.0)
                    .on_press(Message::ImportSpotifyPlaylist),
                ]
                .spacing(10),
            ]
            .spacing(10),
        ),
    ]
    .spacing(14)
    .width(Fill)
    .into()
}

fn settings_lyrics(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    let mut lang_row = Row::new().spacing(6).padding([4, 4]);
    for &lang in Language::ALL {
        let sel = app.settings.lyrics_translate_lang == lang.code();
        lang_row = lang_row.push(
            motion_button(text(lang.native_name()).size(12).font(font), scheme, g)
                .variant(ButtonVariant::Surface { selected: sel })
                .padding([7, 12])
                .radius(999.0)
                .on_press(Message::SelectLyricsTranslateLang(lang)),
        );
    }

    column![
        section_card(
            app,
            app.l("Şarkı Sözleri Paneli & Çeviri", "Lyrics Panel & Translation"),
            column![
                toggler(app.settings.lyrics_panel_open)
                    .label(app.l("Sağ Şarkı Sözleri Yan Panelini Göster", "Show Right Lyrics Side Panel"))
                    .style(move |_, s| toggler_style(scheme, s))
                    .on_toggle(|_| Message::ToggleLyricsPanel),
                toggler(app.settings.lyrics_blur_inactive)
                    .label(app.l("Arkada Kalan Sözleri Hafifçe Bulanıklaştır", "Softly Blur Inactive Lyrics"))
                    .style(move |_, s| toggler_style(scheme, s))
                    .on_toggle(Message::ToggleLyricsBlur),
                toggler(app.settings.lyrics_translate_enabled)
                    .label(app.l("Şarkı Sözlerini Otomatik Çevir", "Auto-Translate Lyrics"))
                    .style(move |_, s| toggler_style(scheme, s))
                    .on_toggle(|_| Message::ToggleLyricsTranslate),
                text(app.l("Çeviri Hedef Dili (fare tekerleğiyle kaydır):", "Translation Target Language (scroll with mouse wheel):"))
                    .size(12)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
                horizontal_wheel_row(lang_row),
                slider_row(
                    app,
                    app.l("Senkron Ofseti (ms)", "Sync Offset (ms)"),
                    app.settings.lyrics_offset_ms as f32,
                    -2000.0..=2000.0,
                    |v| Message::SetLyricsOffset(v.round() as i32),
                ),
                text(app.l(
                    "Better Lyrics API Anahtarı (İsteğe Bağlı — önbellekteki şarkılar anahtarsız çalışır)",
                    "Better Lyrics API Key (Optional — cached songs work without a key)",
                ))
                .size(12)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
                text_input(
                    app.l("X-API-Key (boş bırakılabilir)", "X-API-Key (optional)"),
                    &app.settings.better_lyrics_api_key,
                )
                .on_input(Message::SetBetterLyricsApiKey)
                .padding([8, 12])
                .size(13)
                .font(font)
                .style(move |_, s| input_style(scheme, g, s)),
            ]
            .spacing(12),
        ),
    ]
    .spacing(14)
    .width(Fill)
    .into()
}

fn settings_performance(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    column![
        section_card(
            app,
            app.l("Animasyon & Fizik Motoru", "Animation & Physics Engine"),
            column![
                toggler(cfg.waterfall_transitions)
                    .label(app.l("Şelale Sekme Geçiş Animasyonu", "Waterfall Tab Transition"))
                    .style(move |_, s| toggler_style(scheme, s))
                    .on_toggle(Message::ToggleWaterfall),
                toggler(cfg.smooth_scrolling)
                    .label(app.l("Yumuşak Kaydırma & Fade Geçişleri", "Smooth Scrolling & Fade Transitions"))
                    .style(move |_, s| toggler_style(scheme, s))
                    .on_toggle(Message::ToggleSmoothScroll),
                toggler(cfg.sakura_petals)
                    .label(app.l("Dökülen Sakura Yaprakları Efekti", "Falling Sakura Petals Effect"))
                    .style(move |_, s| toggler_style(scheme, s))
                    .on_toggle(Message::ToggleSakuraPetals),
                slider_row(app, tr.animation_feel, cfg.animation_intensity, 0.4..=1.6, Message::SetAnimationIntensity),
            ]
            .spacing(12),
        ),
        section_card(
            app,
            tr.performance_section,
            column![
                row![
                    motion_button(text(tr.full_mode).size(13).font(font_bold), scheme, g)
                        .variant(ButtonVariant::Surface {
                            selected: app.settings.performance_mode == PerformanceMode::Full,
                        })
                        .padding([10, 18])
                        .radius(14.0)
                        .on_press(Message::SetPerformanceMode(PerformanceMode::Full)),
                    motion_button(text(tr.lite_mode).size(13).font(font_bold), scheme, g)
                        .variant(ButtonVariant::Surface {
                            selected: app.settings.performance_mode == PerformanceMode::UltraLite,
                        })
                        .padding([10, 18])
                        .radius(14.0)
                        .on_press(Message::SetPerformanceMode(PerformanceMode::UltraLite)),
                    if app.pending_restart_for_mode {
                        Element::from(
                            motion_button(text(tr.apply_restart).size(13).font(font_bold), scheme, g)
                                .variant(ButtonVariant::Primary)
                                .padding([10, 20])
                                .radius(999.0)
                                .on_press(Message::RelaunchForRenderer),
                        )
                    } else {
                        Element::from(Space::new().width(Length::Fixed(1.0)))
                    }
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                text(app.l(
                    "Tam Mod: GPU hızlandırma, Liquid Glass ve akıcı fizik. Ultra-Lite Mod: ~50 MB RAM, yalnızca hafif arayüz animasyonları.",
                    "Full Mode: GPU acceleration, Liquid Glass, and fluid physics. Ultra-Lite Mode: ~50–97 MB RAM, CPU-only minimal UI.",
                ))
                    .size(12)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(10),
        ),
    ]
    .spacing(14)
    .width(Fill)
    .into()
}

fn settings_integrations(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let mut lang_grid = Column::new().spacing(8).width(Fill);
    for chunk in Language::ALL.chunks(6) {
        let mut r = Row::new().spacing(8).width(Fill);
        for &lang in chunk {
            r = r.push(
                motion_button(text(lang.native_name()).size(12).font(font), scheme, g)
                    .variant(ButtonVariant::Surface {
                        selected: app.language == lang,
                    })
                    .padding([8, 10])
                    .width(Fill)
                    .radius(12.0)
                    .on_press(Message::SelectLanguage(lang)),
            );
        }
        lang_grid = lang_grid.push(r);
    }

    column![
        section_card(app, tr.language_section, lang_grid),
        section_card(
            app,
            tr.discord_section,
            column![
                row![
                    toggler(app.settings.discord.enabled)
                        .label(tr.discord_enable)
                        .style(move |_, s| toggler_style(scheme, s))
                        .on_toggle(Message::ToggleDiscordEnabled),
                    Space::new().width(Fill),
                    text(if app.discord.is_connected() {
                        app.l("Discord Bağlı ✓", "Discord Connected ✓")
                    } else if app.discord.has_valid_client_id() {
                        app.l("Şarkı çalınca bağlanır", "Connects on playback")
                    } else {
                        app.l("Discord App ID gerekli", "Discord App ID required")
                    })
                    .size(12)
                    .font(font_bold)
                    .color(to_iced(if app.discord.is_connected() {
                        scheme.primary
                    } else {
                        scheme.on_surface_variant
                    })),
                ]
                .align_y(Alignment::Center),
                toggler(app.settings.discord.show_live_lyrics)
                    .label(tr.discord_live_lyrics)
                    .style(move |_, s| toggler_style(scheme, s))
                    .on_toggle(Message::ToggleDiscordLyrics),
                text(app.l(
                    "Discord'da 'Lumify dinliyor' ve canlı şarkı sözlerinin görünmesi için kendi ücretsiz Discord App ID'ni gir (10 sn):",
                    "Optional: enter a custom Discord Application ID (leave blank to use Lumify's built-in Discord ID):",
                ))
                    .size(12)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
                row![
                    text_input(
                        app.l("Discord Application ID (18-19 haneli)", "Discord Application ID (optional)"),
                        &app.discord_client_id_input,
                    )
                        .on_input(Message::DiscordClientIdChanged)
                        .padding(9)
                        .width(Fill)
                        .style(move |_, s| input_style(scheme, g, s)),
                    motion_button(text(app.l("Discord Portalı Aç", "Open Discord Portal")).size(12).font(font_bold), scheme, g)
                        .variant(ButtonVariant::Surface { selected: false })
                        .padding([9, 14])
                        .radius(999.0)
                        .on_press(Message::OpenDiscordDevPortal),
                ]
                .spacing(8),
            ]
            .spacing(10),
        ),
        section_card(
            app,
            tr.updates_section,
            {
                let pct = app
                    .update_progress
                    .load(std::sync::atomic::Ordering::Relaxed);
                let has_newer = app.latest_release.as_ref().is_some_and(|r| r.is_newer);
                let newer_tag = app
                    .latest_release
                    .as_ref()
                    .filter(|r| r.is_newer)
                    .map(|r| r.tag_name.as_str())
                    .unwrap_or("");
                let mut col = Column::new().spacing(10).width(Fill);
                col = col.push(
                    row![
                        if app.updating_in_progress {
                            Element::from(
                                motion_button(
                                    text(format!(
                                        "{} {pct}%",
                                        app.l("Güncelleniyor...", "Updating...")
                                    ))
                                    .size(13)
                                    .font(font_bold),
                                    scheme,
                                    g,
                                )
                                .variant(ButtonVariant::Primary)
                                .padding([9, 18])
                                .radius(999.0),
                            )
                        } else if has_newer {
                            Element::from(
                                motion_button(
                                    text(format!(
                                        "{} ({newer_tag})",
                                        app.l("Şimdi Güncelle", "Update Now")
                                    ))
                                    .size(13)
                                    .font(font_bold),
                                    scheme,
                                    g,
                                )
                                .variant(ButtonVariant::Primary)
                                .padding([9, 18])
                                .radius(999.0)
                                .on_press(Message::StartInAppUpdate),
                            )
                        } else {
                            Element::from(
                                motion_button(
                                    text(if app.checking_updates {
                                        app.l("Kontrol ediliyor...", "Checking...")
                                    } else {
                                        tr.check_updates
                                    })
                                    .size(13)
                                    .font(font_bold),
                                    scheme,
                                    g,
                                )
                                .variant(ButtonVariant::Primary)
                                .padding([9, 18])
                                .radius(999.0)
                                .on_press(Message::CheckForUpdates),
                            )
                        },
                        motion_button(text(tr.replay_onboarding).size(13).font(font), scheme, g)
                            .variant(ButtonVariant::Surface { selected: false })
                            .padding([9, 16])
                            .radius(999.0)
                            .on_press(Message::ReopenOnboarding),
                        Space::new().width(Fill),
                        text(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .size(12)
                            .font(font)
                            .color(to_iced(scheme.on_surface_variant)),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                );
                if app.updating_in_progress || pct > 0 {
                    let frac = (pct as f32 / 100.0).clamp(0.02, 1.0);
                    let filled_part = (frac * 1000.0).round() as u16;
                    let empty_part = 1000u16.saturating_sub(filled_part);
                    col = col.push(
                        row![
                            container(
                                row![
                                    container(Space::new().width(Fill).height(Length::Fixed(8.0)))
                                        .width(Length::FillPortion(filled_part.max(1)))
                                        .style(move |_| container::Style {
                                            background: Some(Background::Color(to_iced(
                                                scheme.primary
                                            ))),
                                            border: Border {
                                                radius: 999.0.into(),
                                                ..Default::default()
                                            },
                                            ..Default::default()
                                        }),
                                    container(Space::new().width(Fill).height(Length::Fixed(8.0)))
                                        .width(Length::FillPortion(empty_part.max(1))),
                                ]
                                .width(Fill),
                            )
                            .width(Fill)
                            .height(Length::Fixed(8.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(to_iced(
                                    scheme.surface_container_highest
                                ))),
                                border: Border {
                                    radius: 999.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                            text(format!("{pct}%"))
                                .size(12)
                                .font(font_bold)
                                .color(to_iced(scheme.primary)),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    );
                }
                if let Some(status) = &app.update_status_text {
                    col = col.push(
                        text(status)
                            .size(12)
                            .font(font)
                            .color(to_iced(scheme.on_surface_variant)),
                    );
                }
                col
            },
        ),
    ]
    .spacing(14)
    .width(Fill)
    .into()
}

fn section_card<'a>(
    app: &'a LumifyApp,
    title: &'a str,
    inner: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font_bold = resolve_font_semibold(&cfg.font);

    container(
        column![
            text(title)
                .size(15)
                .font(font_bold)
                .color(to_iced(scheme.on_surface)),
            inner.into(),
        ]
        .spacing(12)
        .width(Fill),
    )
    .padding(18)
    .width(Fill)
    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()))
    .into()
}

fn slider_row<'a>(
    app: &'a LumifyApp,
    label: &'a str,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    row![
        text(label)
            .size(13)
            .font(font)
            .color(to_iced(scheme.on_surface))
            .width(Length::Fixed(210.0)),
        expanding_slider(range, value, on_change, scheme, g)
            .thicknesses(5.0, 12.0, 15.0)
            .intensity(cfg.animation_intensity)
            .width(Fill),
        text(format!("{value:.1}"))
            .size(12)
            .font(font)
            .color(to_iced(scheme.on_surface_variant))
            .width(Length::Fixed(48.0)),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Fill)
    .into()
}

fn hex_field<'a>(
    app: &'a LumifyApp,
    label: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    column![
        text(label)
            .size(11)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
        text_input("#F29BB2", value)
            .on_input(on_input)
            .padding(8)
            .style(move |_, s| input_style(scheme, g, s)),
    ]
    .spacing(4)
    .width(Fill)
    .into()
}
