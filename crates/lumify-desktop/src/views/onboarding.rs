use iced::widget::{
    Column, Row, Space, column, container, progress_bar, row, shader, stack, text, text_input,
};
use iced::{Alignment, Element, Fill, Length};
use lumify_core::PlaybackStatus;
use lumify_i18n::Language;
use lumify_providers::SPOTIFY_REDIRECT_URI;
use lumify_theme::{COLOR_PALETTES, ColorMode, Rgba, ThemeStyle};

use crate::shaders::LiquidGlassProgram;
use crate::state::{LumifyApp, Message, OnboardingStep};
use crate::style::{
    input_style, lumi_studio_font, lumify_brand_font, progress_bar_style, resolve_font,
    resolve_font_semibold, surface_card_style, to_iced,
};
use crate::widgets::{
    ButtonVariant, discord_brand_icon, fade_veil, google_brand_icon, horizontal_wheel_row,
    motion_button, smooth_vertical_scroll,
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
    let fade = app.springs.onboarding_fade.value.clamp(0.15, 1.0);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let progress = ((app.springs.step_progress.value + 1.0) / 4.0).clamp(0.25, 1.0);

    // Minimalist centered progress bar — themed with active Sakura/primary accent, NO "Skip" button!
    let top_bar = container(
        progress_bar(0.0..=1.0, progress)
            .girth(5)
            .length(Length::Fixed(180.0))
            .style(move |_| progress_bar_style(scheme)),
    )
    .center_x(Fill);

    let body: Element<'_, Message> = match app.onboarding_step {
        OnboardingStep::Welcome => step_welcome(app, fade),
        OnboardingStep::Appearance => step_appearance(app, fade),
        OnboardingStep::Sources => step_sources(app, fade),
        OnboardingStep::Ready => step_ready(app, fade),
    };

    let footer = row![
        if app.onboarding_step.prev().is_some() {
            Element::from(
                motion_button(text(tr.back).size(14).font(font), scheme, g)
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([12, 24])
                    .radius(999.0)
                    .morph_to(16.0)
                    .prism(cfg.prism_border)
                    .intensity(cfg.animation_intensity)
                    .on_press(Message::OnboardingPrev),
            )
        } else {
            Element::from(Space::new().width(Length::Fixed(1.0)))
        },
        Space::new().width(Fill),
        if app.onboarding_step.next().is_some() {
            motion_button(text(tr.continue_btn).size(15).font(font_bold), scheme, g)
                .variant(ButtonVariant::Primary)
                .padding([13, 34])
                .radius(999.0)
                .morph_to(16.0)
                .prism(cfg.prism_border)
                .intensity(cfg.animation_intensity)
                .on_press(Message::OnboardingNext)
        } else {
            motion_button(text(tr.open_lumify).size(15).font(font_bold), scheme, g)
                .variant(ButtonVariant::Primary)
                .padding([13, 38])
                .radius(999.0)
                .morph_to(16.0)
                .prism(cfg.prism_border)
                .intensity(cfg.animation_intensity)
                .on_press(Message::CompleteOnboarding)
        },
    ]
    .align_y(Alignment::Center);

    let card_w = 840.0_f32;
    let card_h = 600.0_f32;

    let card_content = container(
        column![
            top_bar,
            smooth_vertical_scroll(
                fade_veil(
                    container(body)
                        .center_x(Fill)
                        .padding([8, 8])
                        .width(Fill),
                    fade,
                    scheme.surface_container,
                    cfg.corner_radius,
                ),
                cfg.smooth_scrolling,
            ),
            footer,
        ]
        .spacing(16)
        .height(Fill),
    )
    .padding(32)
    .width(Length::Fixed(card_w))
    .height(Length::Fixed(card_h))
    .style(move |_| surface_card_style(scheme, cfg, g, false, app.is_lite_effective()));

    let card_layer: Element<'_, Message> = if !app.is_lite_effective() {
        let glass_bg = shader(LiquidGlassProgram {
            corner_radius: cfg.corner_radius,
            glass_mix: g,
            refraction: cfg.glass_refraction,
            dispersion: if cfg.prism_border { cfg.glass_dispersion } else { 0.0 },
            rim_glow: cfg.glass_rim_glow,
            opacity: cfg.glass_opacity,
            border_width: cfg.border_width,
            press_spring: app.springs.press_pulse.value.clamp(0.0, 1.0),
            time: app.shader_time,
            surface_color: scheme.surface_container,
            primary_color: scheme.primary,
            rim_color: match cfg.color_mode {
                ColorMode::Dark => Rgba::rgb(1.0, 1.0, 1.0),
                ColorMode::Light => Rgba::rgb(0.96, 0.98, 1.0),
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

fn step_welcome(app: &LumifyApp, fade: f32) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let ui_font = resolve_font(&cfg.font);

    let mut lang_rows = Column::new().spacing(8).align_x(Alignment::Center);
    for chunk in Language::ALL.chunks(6) {
        let mut r = Row::new().spacing(8);
        for &lang in chunk {
            let selected = app.language == lang;
            r = r.push(
                motion_button(text(lang.native_name()).size(13).font(ui_font), scheme, g)
                    .variant(ButtonVariant::Surface { selected })
                    .padding([8, 14])
                    .radius(999.0)
                    .morph_to(14.0)
                    .prism(cfg.prism_border)
                    .intensity(cfg.animation_intensity)
                    .on_press(Message::SelectLanguage(lang)),
            );
        }
        lang_rows = lang_rows.push(r);
    }

    column![
        Space::new().height(Length::Fixed(6.0)),
        text("Lumify")
            .size(76)
            .font(lumify_brand_font())
            .color(to_iced(scheme.primary.with_alpha(fade))),
        text("Lumi Studio")
            .size(18)
            .font(lumi_studio_font())
            .color(to_iced(scheme.on_surface_variant.with_alpha(fade))),
        Space::new().height(Length::Fixed(6.0)),
        text(tr.welcome_tagline)
            .size(16)
            .font(ui_font)
            .color(to_iced(scheme.on_surface.with_alpha(fade))),
        Space::new().height(Length::Fixed(16.0)),
        text(tr.choose_language)
            .size(13)
            .font(ui_font)
            .color(to_iced(scheme.on_surface_variant.with_alpha(fade))),
        lang_rows,
    ]
    .spacing(8)
    .align_x(Alignment::Center)
    .width(Fill)
    .into()
}

fn step_appearance(app: &LumifyApp, fade: f32) -> Element<'_, Message> {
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

    // Wrap 7 theme styles cleanly into 2 centered rows (4 + 3) so NOTHING ever clips horizontally!
    let style_list = [
        ThemeStyle::Material3,
        ThemeStyle::LiquidGlass,
        ThemeStyle::ExtraDark,
        ThemeStyle::Frosted,
        ThemeStyle::MangaPaper,
        ThemeStyle::SakuraBlossom,
        ThemeStyle::Velvet,
    ];
    let mut style_rows = Column::new().spacing(8).align_x(Alignment::Center);
    for chunk in style_list.chunks(4) {
        let mut r = Row::new().spacing(8);
        for &st in chunk {
            let selected = cfg.style == st;
            let preview_g = if st == ThemeStyle::LiquidGlass {
                g.max(0.85)
            } else {
                g
            };
            r = r.push(
                motion_button(text(st.label()).size(13).font(font), scheme, preview_g)
                    .variant(ButtonVariant::Surface { selected })
                    .padding([9, 16])
                    .radius(999.0)
                    .morph_to(14.0)
                    .prism(cfg.prism_border)
                    .intensity(cfg.animation_intensity)
                    .on_press(Message::SetThemeStyle(st)),
            );
        }
        style_rows = style_rows.push(r);
    }

    // All 20 color palettes in a uniform 2-row mouse-wheel horizontal carousel (10 per row, equal pill widths!)
    let mut color_row_top = Row::new().spacing(8).padding([3, 4]);
    let mut color_row_bot = Row::new().spacing(8).padding([3, 4]);
    for (idx, preset) in COLOR_PALETTES.iter().enumerate() {
        let fill = Rgba::from_hex(preset.primary_hex).unwrap_or(scheme.primary);
        let selected = !cfg.use_custom_palette && !cfg.dynamic_color_mode && cfg.palette_index == idx;
        let btn = motion_button(
            container(text(preset.name).size(12).font(font_bold))
                .center_x(Fill)
                .center_y(Fill),
            scheme,
            g,
        )
        .variant(ButtonVariant::Swatch { fill, selected })
        .padding([8, 10])
        .width(Length::Fixed(118.0))
        .height(Length::Fixed(36.0))
        .radius(14.0)
        .morph_to(999.0)
        .intensity(cfg.animation_intensity)
        .on_press(Message::SelectPalette(idx));
        if idx < 10 {
            color_row_top = color_row_top.push(btn);
        } else {
            color_row_bot = color_row_bot.push(btn);
        }
    }
    let color_carousel = horizontal_wheel_row(
        column![color_row_top, color_row_bot].spacing(8),
    )
    .allow_wheel(true);

    column![
        Space::new().height(Length::Fixed(6.0)),
        text(tr.step_appearance_q)
            .size(30)
            .font(font_bold)
            .color(to_iced(scheme.on_surface.with_alpha(fade))),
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
        .padding([12, 22])
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        Space::new().height(Length::Fixed(4.0)),
        style_rows,
        row![
            motion_button(text(tr.dark_mode).size(13).font(font), scheme, g)
                .variant(ButtonVariant::Surface {
                    selected: cfg.color_mode == ColorMode::Dark,
                })
                .padding([9, 20])
                .radius(999.0)
                .morph_to(14.0)
                .prism(cfg.prism_border)
                .on_press(if cfg.color_mode == ColorMode::Dark {
                    Message::ClearNotice
                } else {
                    Message::ToggleColorMode
                }),
            motion_button(text(tr.light_mode).size(13).font(font), scheme, g)
                .variant(ButtonVariant::Surface {
                    selected: cfg.color_mode == ColorMode::Light,
                })
                .padding([9, 20])
                .radius(999.0)
                .morph_to(14.0)
                .prism(cfg.prism_border)
                .on_press(if cfg.color_mode == ColorMode::Light {
                    Message::ClearNotice
                } else {
                    Message::ToggleColorMode
                }),
            motion_button(
                text("Dinamik Kapak Rengi").size(13).font(font),
                scheme,
                g,
            )
            .variant(ButtonVariant::Surface {
                selected: cfg.dynamic_color_mode,
            })
            .padding([9, 18])
            .radius(999.0)
            .morph_to(14.0)
            .prism(cfg.prism_border)
            .on_press(Message::ToggleDynamicColor(!cfg.dynamic_color_mode)),
        ]
        .spacing(10),
        Space::new().height(Length::Fixed(2.0)),
        text(app.l("20 Hazır Renk Paleti (sürükle veya kaydır)", "20 Curated Color Palettes (drag or scroll)"))
            .size(12)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
        container(color_carousel).width(Fill),
    ]
    .spacing(12)
    .align_x(Alignment::Center)
    .width(Fill)
    .into()
}

fn step_sources(app: &LumifyApp, fade: f32) -> Element<'_, Message> {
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

    column![
        Space::new().height(Length::Fixed(6.0)),
        text(tr.step_sources_q)
            .size(30)
            .font(font_bold)
            .color(to_iced(scheme.on_surface.with_alpha(fade))),
        text(tr.spotify_free_note)
            .size(14)
            .font(font)
            .color(to_iced(scheme.on_surface_variant.with_alpha(fade))),
        Space::new().height(Length::Fixed(6.0)),
        // Streaming source ready out-of-the-box (YouTube Music only!)
        container(
            row![
                column![
                    text("YouTube Music")
                        .size(16)
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface)),
                    text(app.l(
                        "Ücretsiz resmi şarkı arama, hızlı akış, çevrimdışı indirme ve Akıllı Karıştırma hazır.",
                        "Free official song search, fast streaming, offline downloads, and AI Smart Mix ready.",
                    ))
                        .size(13)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(4)
                .width(Fill),
                container(
                    text("Aktif")
                        .size(12)
                        .font(font_bold)
                        .color(to_iced(scheme.on_primary))
                )
                .padding([6, 14])
                .style(move |_| container::Style {
                    background: Some(iced::Background::Color(to_iced(scheme.primary))),
                    border: iced::Border {
                        radius: 999.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            ]
            .align_y(Alignment::Center)
            .spacing(12)
        )
        .padding(18)
        .width(Length::Fixed(660.0))
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        // Spotify Playlist Importer!
        container(
            column![
                text(app.l("Spotify Çalma Listesini Aktar", "Import Spotify Playlist"))
                    .size(15)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
                text(app.l(
                    "Herkese açık bir Spotify çalma listesi bağlantısı yapıştır; Lumify şarkıları otomatik eşleştirsin.",
                    "Paste a public Spotify playlist URL and Lumify will match tracks automatically.",
                ))
                    .size(12)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
                row![
                    text_input(
                        "https://open.spotify.com/playlist/...",
                        &app.spotify_import_input
                    )
                    .on_input(Message::SpotifyImportInputChanged)
                    .on_submit(Message::ImportSpotifyPlaylist)
                    .padding(10)
                    .width(Fill)
                    .style(move |_, status| input_style(scheme, g, status)),
                    motion_button(
                        text(if app.importing_spotify {
                            "Aktarılıyor..."
                        } else {
                            "Aktar"
                        })
                        .size(13)
                        .font(font_bold),
                        scheme,
                        g,
                    )
                    .variant(ButtonVariant::Primary)
                    .padding([10, 20])
                    .radius(999.0)
                    .morph_to(14.0)
                    .on_press(Message::ImportSpotifyPlaylist),
                ]
                .spacing(10),
            ]
            .spacing(8)
        )
        .padding(18)
        .width(Length::Fixed(660.0))
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        // Lumify Account & Cloud Sync card (explains PC <-> Android sync + Jam & Blend!)
        container(
            row![
                column![
                    text(app.l("Lumify Hesabı & Cihazlar Arası Senkron", "Lumify Account & Cross-Device Sync"))
                        .size(15)
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface)),
                    text(app.l(
                        "Bilgisayar ve telefon arasında çalma listelerin, beğenilenlerin ve temaların senkron kalsın; yakında gelecek Jam (birlikte dinleme) ve Blend için profil fotoğrafı ve kullanıcı adını oluştur. İstersen hesapsız da devam edebilirsin.",
                        "Keep your playlists, likes, and themes synced between PC and Android, and set up your avatar & username for upcoming Jam and Blend. Totally optional — you can continue without an account.",
                    ))
                    .size(12)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(4)
                .width(Fill),
                if app.settings.profile.signed_in {
                    row![
                        text(format!("● @{}", app.settings.profile.username))
                            .size(12)
                            .font(font_bold)
                            .color(to_iced(scheme.primary)),
                        motion_button(
                            text(app.l("Profil", "Profile"))
                                .size(12)
                                .font(font_bold),
                            scheme,
                            g,
                        )
                        .variant(ButtonVariant::Surface { selected: false })
                        .padding([9, 14])
                        .radius(999.0)
                        .on_press(Message::OpenProfileModal),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                } else {
                    let is_dark_theme =
                        cfg.color_mode == ColorMode::Dark || cfg.style == ThemeStyle::ExtraDark;
                    row![
                        motion_button(
                            row![
                                google_brand_icon(14.0, is_dark_theme),
                                text(if app.supabase_auth_busy {
                                    app.l("Bekleniyor...", "Waiting...")
                                } else {
                                    "Google"
                                })
                                .size(12)
                                .font(font_bold),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                            scheme,
                            g,
                        )
                        .variant(ButtonVariant::Surface { selected: false })
                        .padding([9, 13])
                        .radius(999.0)
                        .on_press(Message::SignInSupabase("google".into())),
                        motion_button(
                            row![
                                discord_brand_icon(15.0, is_dark_theme),
                                text("Discord").size(12).font(font_bold),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                            scheme,
                            g,
                        )
                        .variant(ButtonVariant::Surface { selected: false })
                        .padding([9, 13])
                        .radius(999.0)
                        .on_press(Message::SignInSupabase("discord".into())),
                        motion_button(
                            text(app.l("Profil", "Profile"))
                                .size(12)
                                .font(font_bold),
                            scheme,
                            g,
                        )
                        .variant(ButtonVariant::Surface { selected: false })
                        .padding([9, 13])
                        .radius(999.0)
                        .on_press(Message::OpenProfileModal),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                }
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .padding(18)
        .width(Length::Fixed(660.0))
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        // Clean Spotify Login: button ONLY at rest; clicking opens browser + shows instructions underneath!
        container(
            column![
                row![
                    column![
                        text(if app.settings.spotify.connected {
                            format!(
                                "Spotify Bağlı: {}",
                                app.settings.spotify.username.as_deref().unwrap_or("Hesap")
                            )
                        } else {
                            app.l("Spotify Hesabı Bağla", "Connect Spotify Account").to_string()
                        })
                        .size(15)
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface)),
                        text("Kendi Spotify çalma listelerini tek tıkla aktarmak için tarayıcıdan giriş yap.")
                            .size(12)
                            .font(font)
                            .color(to_iced(scheme.on_surface_variant)),
                    ]
                    .spacing(3)
                    .width(Fill),
                    if app.settings.spotify.connected {
                        motion_button(text(tr.spotify_disconnect).size(13).font(font), scheme, g)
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
                            text(format!("{} {SPOTIFY_REDIRECT_URI}", app.l("2. Redirect URI kısmına şunu yapıştır:", "2. Paste this Redirect URI:")))
                                .size(12)
                                .font(font)
                                .color(to_iced(scheme.primary)),
                            text(app.l("3. Oluşturulan Client ID'yi aşağıya yapıştırıp 'Girişi Başlat'a bas:", "3. Paste your Client ID below and click 'Start Sign-In':"))
                                .size(12)
                                .font(font)
                                .color(to_iced(scheme.on_surface_variant)),
                            row![
                                text_input(app.l("Client ID yapıştır...", "Paste Client ID..."), &app.spotify_client_id_input)
                                    .on_input(Message::SpotifyClientIdChanged)
                                    .on_submit(Message::StartSpotifyOAuth)
                                    .padding(9)
                                    .width(Fill)
                                    .style(move |_, status| input_style(scheme, g, status)),
                                motion_button(text(app.l("Girişi Başlat", "Start Sign-In")).size(12).font(font_bold), scheme, g)
                                    .variant(ButtonVariant::Primary)
                                    .padding([9, 16])
                                    .radius(999.0)
                                    .on_press(Message::StartSpotifyOAuth),
                            ]
                            .spacing(8),
                        ]
                        .spacing(6),
                    )
                } else {
                    Element::from(Space::new().height(Length::Fixed(0.0)))
                }
            ]
            .spacing(10)
        )
        .padding(18)
        .width(Length::Fixed(660.0))
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
    ]
    .spacing(12)
    .align_x(Alignment::Center)
    .width(Fill)
    .into()
}

fn step_ready(app: &LumifyApp, fade: f32) -> Element<'_, Message> {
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
        Space::new().height(Length::Fixed(18.0)),
        text("Lumify")
            .size(66)
            .font(lumify_brand_font())
            .color(to_iced(scheme.primary.with_alpha(fade))),
        text("Lumi Studio")
            .size(16)
            .font(lumi_studio_font())
            .color(to_iced(scheme.on_surface_variant.with_alpha(fade))),
        Space::new().height(Length::Fixed(8.0)),
        text(tr.step_ready_title)
            .size(28)
            .font(font_bold)
            .color(to_iced(scheme.on_surface.with_alpha(fade))),
        container(
            text(tr.step_ready_desc)
                .size(15)
                .font(font)
                .color(to_iced(scheme.on_surface_variant.with_alpha(fade)))
        )
        .max_width(540.0),
        Space::new().height(Length::Fixed(12.0)),
        motion_button(text(sound_btn).size(14).font(font), scheme, g)
            .variant(ButtonVariant::Surface {
                selected: app.playback_status == PlaybackStatus::Playing,
            })
            .padding([11, 24])
            .radius(999.0)
            .morph_to(14.0)
            .prism(cfg.prism_border)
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
