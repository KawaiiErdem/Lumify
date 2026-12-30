use iced::widget::{
    Column, Row, Space, button, column, container, progress_bar, row, scrollable, shader, slider,
    stack, text, text_input,
};
use iced::{Alignment, Element, Fill, Length};
use lumify_core::{PerformanceMode, PlaybackStatus};
use lumify_theme::{
    BackgroundSource, ColorMode, FontChoice, SEED_PRESETS, ThemeStyle,
};

use crate::shaders::LiquidGlassProgram;
use crate::state::{LumifyApp, Message, OnboardingStep};
use crate::style::{
    chip_style, input_style, primary_button, resolve_font, slider_style, surface_card_style,
    to_iced, tonal_button,
};

pub fn view_onboarding(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let font = resolve_font(&cfg.font);

    let step_idx = app.onboarding_step.index();
    let progress = ((app.springs.step_progress.value + 1.0) / 4.0).clamp(0.25, 1.0);

    let step_tabs = row![
        step_pill("1. Hos Geldin", OnboardingStep::Welcome, app),
        step_pill("2. Kaynaklar & Spotify", OnboardingStep::Sources, app),
        step_pill("3. Tema & Gorunum", OnboardingStep::ThemeLab, app),
        step_pill("4. Hizli Tur", OnboardingStep::Tour, app),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let header = column![
        row![
            column![
                text("LUMIFY")
                    .size(12)
                    .font(font)
                    .color(to_iced(scheme.primary)),
                text(match app.onboarding_step {
                    OnboardingStep::Welcome => "Saf Rust ile yeniden dusunulen muzik deneyimi",
                    OnboardingStep::Sources => "Muzik kaynaklarini ve Spotify hesabini bagla",
                    OnboardingStep::ThemeLab => "Kendi atmosferini canli olarak tasarla",
                    OnboardingStep::Tour => "Her sey yerli yerinde - hizli tur",
                })
                .size(26)
                .font(font)
                .color(to_iced(scheme.on_surface)),
            ]
            .spacing(4)
            .width(Fill),
            button(
                text("Tanitimi Atla")
                    .size(13)
                    .font(font)
            )
            .padding([8, 14])
            .style(move |_, status| tonal_button(scheme, g, false, 999.0, status))
            .on_press(Message::CompleteOnboarding),
        ]
        .align_y(Alignment::Center),
        step_tabs,
        progress_bar(0.0..=1.0, progress).girth(4),
    ]
    .spacing(14);

    let body: Element<'_, Message> = match app.onboarding_step {
        OnboardingStep::Welcome => step_welcome(app),
        OnboardingStep::Sources => step_sources(app),
        OnboardingStep::ThemeLab => step_theme_lab(app),
        OnboardingStep::Tour => step_tour(app),
    };

    let footer = row![
        if app.onboarding_step.prev().is_some() {
            Element::from(
                button(text("Geri").size(14).font(font))
                    .padding([12, 22])
                    .style(move |_, status| tonal_button(scheme, g, false, 16.0, status))
                    .on_press(Message::OnboardingPrev),
            )
        } else {
            Element::from(Space::new().width(Length::Fixed(1.0)))
        },
        Space::new().width(Fill),
        text(format!("Adim {} / 4", step_idx + 1))
            .size(13)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
        Space::new().width(Fill),
        if app.onboarding_step.next().is_some() {
            button(text("Devam Et").size(14).font(font))
                .padding([12, 26])
                .style(move |_, status| primary_button(scheme, g, 16.0, status))
                .on_press(Message::OnboardingNext)
        } else {
            button(text("Lumify'i Baslat").size(15).font(font))
                .padding([12, 28])
                .style(move |_, status| primary_button(scheme, g, 18.0, status))
                .on_press(Message::CompleteOnboarding)
        },
    ]
    .align_y(Alignment::Center);

    let card_content = container(
        column![
            header,
            scrollable(container(body).padding([6, 4]).width(Fill)).height(Fill),
            footer,
        ]
        .spacing(18)
        .height(Fill),
    )
    .padding(28)
    .width(Length::Fixed(940.0))
    .height(Length::Fixed(640.0))
    .style(move |_| surface_card_style(scheme, cfg, g, false, app.is_lite_effective()));

    let card_layer: Element<'_, Message> = if !app.is_lite_effective() && g > 0.08 {
        let glass_bg = shader(LiquidGlassProgram {
            corner_radius: cfg.corner_radius,
            glass_mix: g,
            refraction: cfg.glass_refraction,
            opacity: cfg.glass_opacity,
            press_spring: app.springs.press_pulse.value.clamp(0.0, 1.0),
            time: app.shader_time,
            surface_color: scheme.surface_container,
            primary_color: scheme.primary,
            rim_color: match cfg.color_mode {
                ColorMode::Dark => lumify_theme::Rgba::rgb(1.0, 1.0, 1.0),
                ColorMode::Light => lumify_theme::Rgba::rgb(0.95, 0.98, 1.0),
            },
        })
        .width(Length::Fixed(940.0))
        .height(Length::Fixed(640.0));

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

fn step_pill<'a>(
    label: &'a str,
    step: OnboardingStep,
    app: &'a LumifyApp,
) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let active = app.onboarding_step == step;
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let font = resolve_font(&app.theme_cfg.font);

    button(text(label).size(12).font(font))
        .padding([6, 12])
        .style(move |_, status| tonal_button(scheme, g, active, 999.0, status))
        .on_press(Message::OnboardingJump(step))
        .into()
}

fn step_welcome(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let font = resolve_font(&cfg.font);

    let full_selected = app.settings.performance_mode == PerformanceMode::Full;
    let lite_selected = app.settings.performance_mode == PerformanceMode::UltraLite;

    let soundcheck_label = if app.playback_status == PlaybackStatus::Playing {
        "Soundcheck Caliyor - Duraklat"
    } else {
        "Hemen Dinle: Ambient Soundcheck Cal"
    };

    column![
        text("Material 3 ile baslayan, tek tikla Liquid Glass'a donusen; tamamen saf Rust ile yazilmis acik kaynakli muzik calarin.")
            .size(15)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
        row![
            button(
                column![
                    text("Full Mod (<= 250 MB RAM)")
                        .size(16)
                        .font(font)
                        .color(to_iced(scheme.on_surface)),
                    text("WGSL GPU shader motoru, Liquid Glass kirilmasi, Dual-Kawase blur, ozel arka plan gorselleri ve extreme yay animasyonlari.")
                        .size(13)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(6)
            )
            .padding(18)
            .width(Fill)
            .style(move |_, status| tonal_button(scheme, g, full_selected, 18.0, status))
            .on_press(Message::SetPerformanceMode(PerformanceMode::Full)),
            button(
                column![
                    text("Ultra-Lite Mod (~50 MB RAM)")
                        .size(16)
                        .font(font)
                        .color(to_iced(scheme.on_surface)),
                    text("Video, blur ve cam shader'larini kapatir; tiny-skia yazilim motoru ile 0 MB VRAM kullanarak yalnizca hafif animasyonlari ve sesi tutar.")
                        .size(13)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(6)
            )
            .padding(18)
            .width(Fill)
            .style(move |_, status| tonal_button(scheme, g, lite_selected, 18.0, status))
            .on_press(Message::SetPerformanceMode(PerformanceMode::UltraLite)),
        ]
        .spacing(14),
        container(
            row![
                column![
                    text("Ilk Ses Testi (Soundcheck)")
                        .size(15)
                        .font(font)
                        .color(to_iced(scheme.on_surface)),
                    text(
                        app.active_lyric_text()
                            .unwrap_or("Klasor eklemeden once saf Rust ses motorunu ve canli sarki sozu akisini dene.")
                    )
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.primary)),
                ]
                .spacing(4)
                .width(Fill),
                button(text(soundcheck_label).size(13).font(font))
                    .padding([10, 18])
                    .style(move |_, status| primary_button(scheme, g, 14.0, status))
                    .on_press(if app.playback_status == PlaybackStatus::Playing {
                        Message::TogglePlayPause
                    } else {
                        Message::PlayDemoSoundcheck
                    }),
            ]
            .spacing(14)
            .align_y(Alignment::Center)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        row![
            info_badge("Aktif Bellek", format!("{:.1} MB RSS", app.memory.rss_mb()), app),
            info_badge(
                "Cizici Motor",
                if app.is_lite_runtime {
                    "tiny-skia (CPU)".into()
                } else {
                    "wgpu (GPU Shader)".into()
                },
                app
            ),
            info_badge("Varsayilan Tema", "Material 3".into(), app),
        ]
        .spacing(10),
    ]
    .spacing(18)
    .into()
}

fn step_sources(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let font = resolve_font(&cfg.font);

    let folder_summary = if app.settings.music_folders.is_empty() {
        "Henuz klasor secilmedi".to_string()
    } else {
        app.settings.music_folders.join(", ")
    };

    let spotify_section: Element<'_, Message> = if app.settings.spotify.connected {
        row![
            column![
                text("Spotify Premium Bagli")
                    .size(15)
                    .font(font)
                    .color(to_iced(scheme.primary)),
                text(format!(
                    "Hesap: {}",
                    app.settings
                        .spotify
                        .username
                        .as_deref()
                        .unwrap_or("Premium Kullanici")
                ))
                .size(13)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(3)
            .width(Fill),
            button(text("Baglantiyi Kes").size(13).font(font))
                .padding([8, 16])
                .style(move |_, status| tonal_button(scheme, g, false, 12.0, status))
                .on_press(Message::DisconnectSpotifyPremium),
        ]
        .align_y(Alignment::Center)
        .into()
    } else {
        column![
            text("Spotify Premium (Opsiyonel)")
                .size(15)
                .font(font)
                .color(to_iced(scheme.on_surface)),
            text("Lumify ucretsiz olarak YouTube Music, SoundCloud ve yerel dosyalarla hemen calisir. Spotify Premium kullaniyorsan hesabini buradan eslestirebilirsin.")
                .size(13)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
            row![
                text_input("Spotify kullanici adi veya e-posta", &app.spotify_username_input)
                    .on_input(Message::SpotifyUsernameChanged)
                    .padding(10)
                    .style(move |_, status| input_style(scheme, g, status))
                    .width(Fill),
                button(text("Spotify Bagla").size(13).font(font))
                    .padding([10, 18])
                    .style(move |_, status| primary_button(scheme, g, 12.0, status))
                    .on_press(Message::ConnectSpotifyPremium),
            ]
            .spacing(10),
        ]
        .spacing(8)
        .into()
    };

    column![
        container(
            row![
                column![
                    text("Yerel Muzik Klasorleri (FLAC, MP3, OGG, WAV, M4A)")
                        .size(15)
                        .font(font)
                        .color(to_iced(scheme.on_surface)),
                    text(folder_summary)
                        .size(12)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                    text(format!("Kutuphanede {} parca hazir", app.tracks.len()))
                        .size(12)
                        .font(font)
                        .color(to_iced(scheme.primary)),
                ]
                .spacing(4)
                .width(Fill),
                button(text("Klasor Sec").size(13).font(font))
                    .padding([10, 16])
                    .style(move |_, status| primary_button(scheme, g, 12.0, status))
                    .on_press(Message::PickMusicFolder),
            ]
            .align_y(Alignment::Center)
            .spacing(12)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        container(spotify_section)
            .padding(16)
            .width(Fill)
            .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        row![
            source_pill("YouTube Music", "Ucretsiz akis + MV + cevrimdisi indirme", app),
            source_pill("SoundCloud", "Ucretsiz akis + cevrimdisi indirme", app),
            source_pill("Discord Canli Soz", "O anki sarki sozu profilde gorunur", app),
        ]
        .spacing(10),
    ]
    .spacing(14)
    .into()
}

fn step_theme_lab(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let font = resolve_font(&cfg.font);

    let mut swatches = Row::new().spacing(8);
    for preset in SEED_PRESETS {
        let selected = cfg.seed_hex.eq_ignore_ascii_case(preset.hex);
        let hex = preset.hex.to_string();
        swatches = swatches.push(
            button(text(preset.name).size(12).font(font))
                .padding([8, 12])
                .style(move |_, status| tonal_button(scheme, g, selected, 999.0, status))
                .on_press(Message::SetSeedHex(hex)),
        );
    }

    let bg_label = match &cfg.background {
        BackgroundSource::None => "Saf Tonal Yuzey",
        BackgroundSource::DynamicCover => "Dinamik Ortam Isigi",
        BackgroundSource::CustomImage(_) => "Ozel Arka Plan Gorseli Yuklu",
        BackgroundSource::CustomVideo(_) => "Hareketli Video Arka Plani",
    };

    column![
        text("Degisiklikleri simdi canli izle: Material 3'ten Liquid Glass'a gec, kendi arka plan gorselini yukle, blur ve karanlik seviyesini ayarla.")
            .size(14)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
        row![
            button(text("Material 3 (Baslangic)").size(14).font(font))
                .padding([12, 18])
                .width(Fill)
                .style(move |_, status| tonal_button(
                    scheme,
                    g,
                    cfg.style == ThemeStyle::Material3,
                    14.0,
                    status
                ))
                .on_press(Message::SetThemeStyle(ThemeStyle::Material3)),
            button(text("Liquid Glass (WGSL Cam)").size(14).font(font))
                .padding([12, 18])
                .width(Fill)
                .style(move |_, status| tonal_button(
                    scheme,
                    g,
                    cfg.style == ThemeStyle::LiquidGlass,
                    14.0,
                    status
                ))
                .on_press(Message::SetThemeStyle(ThemeStyle::LiquidGlass)),
            button(text(format!("Mod: {}", cfg.color_mode.label())).size(14).font(font))
                .padding([12, 18])
                .style(move |_, status| tonal_button(scheme, g, false, 14.0, status))
                .on_press(Message::ToggleColorMode),
        ]
        .spacing(10),
        column![
            text("Renk Paleti").size(13).font(font).color(to_iced(scheme.on_surface_variant)),
            swatches,
        ]
        .spacing(8),
        container(
            column![
                row![
                    column![
                        text("Arka Plan Gorseli").size(14).font(font).color(to_iced(scheme.on_surface)),
                        text(bg_label).size(12).font(font).color(to_iced(scheme.on_surface_variant)),
                    ]
                    .spacing(2)
                    .width(Fill),
                    button(text("Gorsel Yukle").size(13).font(font))
                        .padding([8, 14])
                        .style(move |_, status| primary_button(scheme, g, 12.0, status))
                        .on_press(Message::PickBackgroundImage),
                    button(text("Temizle").size(13).font(font))
                        .padding([8, 14])
                        .style(move |_, status| tonal_button(scheme, g, false, 12.0, status))
                        .on_press(Message::ClearBackgroundImage),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                slider_row(
                    "Blur Siddeti",
                    format!("{:.0}%", cfg.blur_intensity * 100.0),
                    slider(0.0..=1.0, cfg.blur_intensity, Message::SetBlur)
                        .step(0.01_f32)
                        .style(move |_, st| slider_style(scheme, st))
                        .into(),
                    app
                ),
                slider_row(
                    "Karanlik / Karartma",
                    format!("{:.0}%", cfg.darkness * 100.0),
                    slider(0.0..=0.92, cfg.darkness, Message::SetDarkness)
                        .step(0.01_f32)
                        .style(move |_, st| slider_style(scheme, st))
                        .into(),
                    app
                ),
                slider_row(
                    "Cam Kirilmasi (Liquid Glass)",
                    format!("{:.0}%", cfg.glass_refraction * 100.0),
                    slider(0.0..=1.0, cfg.glass_refraction, Message::SetGlassRefraction)
                        .step(0.01_f32)
                        .style(move |_, st| slider_style(scheme, st))
                        .into(),
                    app
                ),
            ]
            .spacing(12)
        )
        .padding(16)
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
        row![
            font_btn("Fira Sans", FontChoice::FiraSans, app),
            font_btn("Editorial Serif", FontChoice::SerifEditorial, app),
            font_btn("Teknik Mono", FontChoice::MonoTechnical, app),
            button(text("Ozel Font (.ttf/.otf)").size(12).font(font))
                .padding([8, 12])
                .style(move |_, status| tonal_button(scheme, g, false, 12.0, status))
                .on_press(Message::PickCustomFont),
        ]
        .spacing(8),
    ]
    .spacing(14)
    .into()
}

fn step_tour(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let font = resolve_font(&cfg.font);

    let cards = Column::new()
        .spacing(12)
        .push(row![
            tour_card(
                "01 / Kutuphane & Sarki Baslatma",
                "Sol menudeki Kutuphane sekmesinden tum yerel klasorlerini ve servislerini tek arama cubugunda filtrele, tek tikla calmaya basla.",
                app
            ),
            tour_card(
                "02 / Senkronize Sarki Sozleri & Discord",
                "Sarki Sozleri sekmesi zaman damgali LRC sozlerini canli akis olarak gosterir ve Discord profilinde o anki satiri paylasir.",
                app
            ),
        ].spacing(12))
        .push(row![
            tour_card(
                "03 / Tema & Arka Plan Atolyesi",
                "Material 3 ve Liquid Glass arasinda istedigin zaman gecis yap, kendi arka plan gorselini yukle, blur/karanlik ayarla ve .toml olarak paylas.",
                app
            ),
            tour_card(
                "04 / Ultra-Lite 50 MB Modu & Guncelleme",
                "Ayarlar'dan tek tikla 50 MB Ultra-Lite (tiny-skia) moduna gecebilecek ve GitHub Releases uzerinden uygulama ici guncelleme alacaksin.",
                app
            ),
        ].spacing(12));

    column![
        text("Lumify kullanim rehberi hazir. Bu tanitimi istedigin zaman Ayarlar ekranindan tekrar acabilirsin.")
            .size(14)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
        cards,
        container(
            text("Ipucu: Alt oynatici cubugundan tek tikla Material 3 <-> Liquid Glass gecisi yapabilirsin.")
                .size(13)
                .font(font)
                .color(to_iced(scheme.primary))
        )
        .padding([10, 14])
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
    ]
    .spacing(14)
    .into()
}

fn info_badge<'a>(title: &'a str, value: String, app: &'a LumifyApp) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let font = resolve_font(&app.theme_cfg.font);
    container(
        column![
            text(title).size(11).font(font).color(to_iced(scheme.on_surface_variant)),
            text(value).size(13).font(font).color(to_iced(scheme.on_surface)),
        ]
        .spacing(2),
    )
    .padding([8, 14])
    .style(move |_| chip_style(scheme, false))
    .into()
}

fn source_pill<'a>(title: &'a str, desc: &'a str, app: &'a LumifyApp) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let font = resolve_font(&cfg.font);
    container(
        column![
            text(title).size(13).font(font).color(to_iced(scheme.primary)),
            text(desc).size(12).font(font).color(to_iced(scheme.on_surface_variant)),
        ]
        .spacing(4),
    )
    .padding(14)
    .width(Fill)
    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()))
    .into()
}

fn tour_card<'a>(title: &'a str, desc: &'a str, app: &'a LumifyApp) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let font = resolve_font(&cfg.font);
    container(
        column![
            text(title).size(15).font(font).color(to_iced(scheme.primary)),
            text(desc).size(13).font(font).color(to_iced(scheme.on_surface_variant)),
        ]
        .spacing(6),
    )
    .padding(16)
    .width(Fill)
    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()))
    .into()
}

fn font_btn<'a>(label: &'a str, choice: FontChoice, app: &'a LumifyApp) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let g = if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    };
    let selected = app.theme_cfg.font == choice;
    let font = resolve_font(&app.theme_cfg.font);
    button(text(label).size(12).font(font))
        .padding([8, 12])
        .style(move |_, status| tonal_button(scheme, g, selected, 12.0, status))
        .on_press(Message::SelectFont(choice))
        .into()
}

fn slider_row<'a>(
    label: &'a str,
    value_text: String,
    control: Element<'a, Message>,
    app: &'a LumifyApp,
) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let font = resolve_font(&app.theme_cfg.font);
    column![
        row![
            text(label).size(13).font(font).color(to_iced(scheme.on_surface)),
            Space::new().width(Fill),
            text(value_text).size(12).font(font).color(to_iced(scheme.primary)),
        ],
        control,
    ]
    .spacing(4)
    .into()
}
