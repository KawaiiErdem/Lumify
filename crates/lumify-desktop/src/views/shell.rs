use iced::widget::{
    Column, Row, Space, column, container, image, mouse_area, row, scrollable, shader, stack, text,
    text_input,
};
use iced::{Alignment, Background, Border, ContentFit, Element, Fill, Length};
use lumify_core::{RepeatMode, format_duration_ms};
use lumify_theme::{ColorMode, Rgba, ThemeStyle};

use crate::shaders::LiquidGlassProgram;
use crate::state::{LumifyApp, Message, NavTab, SettingsTab};
use crate::style::{
    input_style, is_lite_renderer, lumi_studio_font, lumify_brand_font, resolve_font,
    resolve_font_semibold, sidebar_style, surface_card_style, thin_scrollable_style, to_iced,
};
use crate::views::home::{view_discover, view_home, view_library};
use crate::views::studio::{view_appearance, view_settings};
use crate::widgets::{
    ButtonVariant, IconKind, expanding_slider, icon_canvas, manga_paper_overlay, motion_button,
    sakura_petals_overlay, scroll_edge_fade, sliding_nav_pill, spinning_logo,
};

fn effective_glass(app: &LumifyApp) -> f32 {
    if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    }
}

pub fn view_shell(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);

    let mut root_col = Column::new().spacing(10).height(Fill).width(Fill);

    // 1. Spotify-style Top Bar (Home + Search + Discover + Quick Toggles)
    root_col = root_col.push(view_top_bar(app));

    // Optional clean toast notification
    if let Some(notice) = &app.notice {
        let tr = app.tr();
        let font = resolve_font(&cfg.font);
        let toast = container(
            row![
                text(notice)
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.on_surface))
                    .width(Fill),
                motion_button(text(tr.close).size(12).font(font), scheme, g)
                    .variant(ButtonVariant::Ghost { selected: false })
                    .padding([5, 12])
                    .on_press(Message::ClearNotice),
            ]
            .align_y(Alignment::Center)
            .spacing(10),
        )
        .padding([7, 14])
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));
        root_col = root_col.push(toast);
    }

    // 2. Three-Column Spotify-Style Workspace: Left Nav Rail + Center Stage + Right Lyrics/Now-Playing Panel
    let mut middle = Row::new().spacing(12).height(Fill).width(Fill);
    middle = middle.push(view_left_rail(app));
    middle = middle.push(view_center_stage(app));
    if app.settings.lyrics_panel_open {
        middle = middle.push(view_right_lyrics_panel(app));
    }
    root_col = root_col.push(middle);

    // 3. Bottom Player Bar
    root_col = root_col.push(view_player_bar(app));

    let base_shell: Element<'_, Message> = container(root_col)
        .padding([12, 14])
        .width(Fill)
        .height(Fill)
        .into();

    // Ambient theme overlays (Sakura falling petals / Manga paper grain) + Lumiya Easter Egg modal
    let mut layers: Vec<Element<'_, Message>> = vec![base_shell];

    if !is_lite_renderer() && !app.is_lite_effective() {
        if cfg.style == ThemeStyle::MangaPaper {
            layers.push(manga_paper_overlay(scheme.on_surface));
        }
        if cfg.sakura_petals || cfg.style == ThemeStyle::SakuraBlossom {
            layers.push(sakura_petals_overlay(app.shader_time, scheme.primary));
        }
    }

    if app.easter_egg_open || app.springs.easter_fade.value > 0.02 {
        layers.push(view_easter_egg_modal(app));
    }

    if layers.len() == 1 {
        layers.pop().unwrap()
    } else {
        iced::widget::Stack::with_children(layers)
            .width(Fill)
            .height(Fill)
            .into()
    }
}

// ---------------------------------------------------------------------------
// Top Bar (Spotify-Inspired: Home + Centered Search + Discover + Quick Controls)
// ---------------------------------------------------------------------------

fn view_top_bar(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    let home_sel = app.active_tab == NavTab::Home && app.search_query.trim().is_empty();
    let home_btn = motion_button(
        icon_canvas(
            IconKind::Home,
            19.0,
            if home_sel {
                scheme.primary
            } else {
                scheme.on_surface_variant
            },
        ),
        scheme,
        g,
    )
    .variant(ButtonVariant::Surface { selected: home_sel })
    .padding(10)
    .radius(999.0)
    .morph_to(14.0)
    .prism(cfg.prism_border)
    .on_press(Message::SelectTab(NavTab::Home));

    let search_bar = container(
        row![
            icon_canvas(IconKind::Search, 17.0, scheme.on_surface_variant),
            text_input("Ne çalmak istiyorsun? (YouTube Music & SoundCloud)", &app.search_query)
                .on_input(Message::SearchChanged)
                .on_submit(Message::SubmitOnlineSearch)
                .padding([8, 6])
                .size(14)
                .font(font)
                .width(Fill)
                .style(move |_, s| {
                    let mut st = input_style(scheme, g, s);
                    st.background = Background::Color(iced::Color::TRANSPARENT);
                    st.border.width = 0.0;
                    st
                }),
            if !app.search_query.is_empty() {
                Element::from(
                    motion_button(icon_canvas(IconKind::Close, 14.0, scheme.on_surface_variant), scheme, g)
                        .variant(ButtonVariant::Ghost { selected: false })
                        .padding(6)
                        .radius(999.0)
                        .on_press(Message::SearchChanged(String::new())),
                )
            } else {
                Element::from(Space::new().width(Length::Fixed(1.0)))
            },
            motion_button(
                icon_canvas(
                    IconKind::Discover,
                    18.0,
                    if app.active_tab == NavTab::Discover {
                        scheme.primary
                    } else {
                        scheme.on_surface_variant
                    },
                ),
                scheme,
                g,
            )
            .variant(ButtonVariant::Ghost {
                selected: app.active_tab == NavTab::Discover,
            })
            .padding(7)
            .radius(999.0)
            .on_press(Message::SelectTab(NavTab::Discover)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([3, 14])
    .width(Length::Fixed(480.0))
    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));

    let eq_btn = motion_button(
        icon_canvas(
            IconKind::Equalizer,
            18.0,
            if app.settings.eq.enabled {
                scheme.primary
            } else {
                scheme.on_surface_variant
            },
        ),
        scheme,
        g,
    )
    .variant(ButtonVariant::Ghost {
        selected: app.settings.eq.enabled,
    })
    .padding(9)
    .radius(999.0)
    .on_press(Message::SelectSettingsTab(SettingsTab::AudioEq));

    let lyrics_toggle = motion_button(
        icon_canvas(
            IconKind::Lyrics,
            18.0,
            if app.settings.lyrics_panel_open {
                scheme.primary
            } else {
                scheme.on_surface_variant
            },
        ),
        scheme,
        g,
    )
    .variant(ButtonVariant::Surface {
        selected: app.settings.lyrics_panel_open,
    })
    .padding(9)
    .radius(999.0)
    .on_press(Message::ToggleLyricsPanel);

    row![
        Space::new().width(Length::Fixed(72.0)),
        Space::new().width(Fill),
        home_btn,
        search_bar,
        Space::new().width(Fill),
        eq_btn,
        lyrics_toggle,
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Fill)
    .into()
}

// ---------------------------------------------------------------------------
// Left Nav Rail (Spinning L Easter Egg + Smooth Vertically Sliding Active Pill)
// ---------------------------------------------------------------------------

fn view_left_rail(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);

    let logo_btn = mouse_area(
        container(spinning_logo(app.springs.logo_angle.value, scheme.primary))
            .center_x(Fill)
            .padding([6, 0]),
    )
    .on_press(Message::LogoClicked);

    let nav_items = [
        (IconKind::Home, NavTab::Home),
        (IconKind::Discover, NavTab::Discover),
        (IconKind::Library, NavTab::Library),
        (IconKind::Appearance, NavTab::Appearance),
        (IconKind::Settings, NavTab::Settings),
    ];

    let slot_h = 46.0_f32;
    let slot_gap = 8.0_f32;
    let total_nav_h = nav_items.len() as f32 * slot_h + (nav_items.len() - 1) as f32 * slot_gap;

    let mut icons_col = Column::new().spacing(slot_gap).width(Fill);
    for (icon, tab) in nav_items {
        let selected = app.active_tab == tab;
        let icon_col = if selected {
            scheme.primary
        } else {
            scheme.on_surface_variant
        };
        icons_col = icons_col.push(
            motion_button(
                container(icon_canvas(icon, 21.0, icon_col))
                    .center_x(Fill)
                    .center_y(Fill),
                scheme,
                g,
            )
            .variant(ButtonVariant::Nav { selected })
            .padding(0)
            .width(Fill)
            .height(Length::Fixed(slot_h))
            .radius(16.0)
            .on_press(Message::SelectTab(tab)),
        );
    }

    let sliding_nav = container(
        stack![
            sliding_nav_pill(app.springs.nav_pill_y.value, slot_h, scheme, g),
            icons_col,
        ]
        .width(Fill)
        .height(Length::Fixed(total_nav_h)),
    )
    .width(Fill)
    .height(Length::Fixed(total_nav_h));

    // Quick playlist icons at bottom of rail
    let mut pl_col = Column::new().spacing(6).align_x(Alignment::Center);
    pl_col = pl_col.push(
        motion_button(
            icon_canvas(
                IconKind::Heart(!app.liked_ids.is_empty()),
                18.0,
                if app.selected_playlist_id.as_deref() == Some("__liked__") {
                    scheme.primary
                } else {
                    scheme.on_surface_variant
                },
            ),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost {
            selected: app.selected_playlist_id.as_deref() == Some("__liked__")
                && app.active_tab == NavTab::Library,
        })
        .padding(10)
        .radius(14.0)
        .on_press(Message::SelectPlaylist(Some("__liked__".into()))),
    );
    for pl in app.playlists.iter().take(4) {
        let sel = app.selected_playlist_id.as_deref() == Some(pl.id.as_str())
            && app.active_tab == NavTab::Library;
        pl_col = pl_col.push(
            motion_button(
                icon_canvas(
                    IconKind::Playlist,
                    18.0,
                    if sel {
                        scheme.primary
                    } else {
                        scheme.on_surface_variant
                    },
                ),
                scheme,
                g,
            )
            .variant(ButtonVariant::Ghost { selected: sel })
            .padding(10)
            .radius(14.0)
            .on_press(Message::SelectPlaylist(Some(pl.id.clone()))),
        );
    }

    container(
        column![
            logo_btn,
            Space::new().height(Length::Fixed(10.0)),
            sliding_nav,
            Space::new().height(Fill),
            pl_col,
        ]
        .spacing(6)
        .height(Fill)
        .align_x(Alignment::Center),
    )
    .padding([12, 10])
    .width(Length::Fixed(68.0))
    .height(Fill)
    .style(move |_| sidebar_style(scheme, cfg, g, app.is_lite_effective()))
    .into()
}

// ---------------------------------------------------------------------------
// Center Main Stage (Progressive Top & Bottom Edge Blur/Fade + Waterfall Tabs)
// ---------------------------------------------------------------------------

fn view_center_stage(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);

    let page: Element<'_, Message> = match app.display_tab() {
        NavTab::Home => view_home(app),
        NavTab::Discover => view_discover(app),
        NavTab::Library => view_library(app),
        NavTab::Appearance => view_appearance(app),
        NavTab::Settings => view_settings(app),
    };

    let scroll_area = scrollable(
        container(page)
            .padding([22, 20])
            .width(Fill),
    )
    .style(move |_, s| thin_scrollable_style(scheme, s))
    .width(Fill)
    .height(Fill);

    // Progressive top-to-bottom decreasing & bottom-to-top increasing edge fade/blur!
    // In Liquid Glass mode, tint gently to match translucent frosted glass (ZERO dark banding!).
    let (fade_color, fade_strength, top_h, bot_h) = if g > 0.25 {
        (
            scheme.surface_container.lerp(scheme.primary_container, 0.22),
            0.38,
            24.0,
            26.0,
        )
    } else {
        (scheme.surface_container, 0.90, 28.0, 32.0)
    };
    let edge_fade = scroll_edge_fade(fade_color, top_h, bot_h, fade_strength);

    let inner_stage = container(stack![scroll_area, edge_fade].width(Fill).height(Fill))
        .width(Fill)
        .height(Fill)
        .clip(true)
        .style(move |_| surface_card_style(scheme, cfg, g, false, app.is_lite_effective()));

    if !is_lite_renderer() && !app.is_lite_effective() {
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
        .width(Fill)
        .height(Fill);

        stack![glass_bg, inner_stage].width(Fill).height(Fill).into()
    } else {
        inner_stage.into()
    }
}

// ---------------------------------------------------------------------------
// Right Collapsible Now-Playing + Synced Lyrics Side Panel
// ---------------------------------------------------------------------------

fn view_right_lyrics_panel(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);
    let lyrics_font = resolve_font(&cfg.lyrics_font);
    let lyrics_font_bold = resolve_font_semibold(&cfg.lyrics_font);

    let panel_w = 320.0_f32;
    let current = app.current_track();

    // Non-scaling symmetrical album cover art (fills inner panel width cleanly with equal margins!)
    let cover_h = 248.0_f32;
    let cover_art: Element<'_, Message> = if let Some(track) = current
        && let Some(path) = &track.cover_path
    {
        container(
            image(image::Handle::from_path(path))
                .width(Fill)
                .height(Length::Fixed(cover_h))
                .content_fit(ContentFit::Cover),
        )
        .width(Fill)
        .height(Length::Fixed(cover_h))
        .clip(true)
        .style(|_| container::Style {
            border: Border {
                radius: 16.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    } else {
        container(
            column![
                text("Lumify")
                    .size(40)
                    .font(lumify_brand_font())
                    .color(to_iced(scheme.primary)),
                text("Lumi Studio")
                    .size(12)
                    .font(lumi_studio_font())
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(4)
            .align_x(Alignment::Center),
        )
        .width(Fill)
        .height(Length::Fixed(188.0))
        .center_x(Fill)
        .center_y(Length::Fixed(188.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(to_iced(
                scheme.primary_container.with_alpha(0.65),
            ))),
            border: Border {
                radius: 16.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    };

    let (title_txt, artist_txt, track_id_opt) = match current {
        Some(t) => (t.title.as_str(), t.artist.as_str(), Some(t.id.clone())),
        None => ("Şarkı seç", "Lumify", None),
    };
    let liked = track_id_opt
        .as_deref()
        .is_some_and(|id| app.is_liked(id));

    let track_meta = row![
        column![
            text(title_txt)
                .size(16)
                .font(font_bold)
                .color(to_iced(scheme.on_surface)),
            text(artist_txt)
                .size(13)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
        ]
        .spacing(2)
        .width(Fill),
        if let Some(tid) = track_id_opt {
            Element::from(
                motion_button(
                    icon_canvas(
                        IconKind::Heart(liked),
                        18.0,
                        if liked {
                            scheme.primary
                        } else {
                            scheme.on_surface_variant
                        },
                    ),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Ghost { selected: false })
                .padding(8)
                .radius(999.0)
                .on_press(Message::ToggleLike(tid)),
            )
        } else {
            Element::from(Space::new().width(Length::Fixed(1.0)))
        }
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    // Lyrics controls bar: Translate + Independent Font cycler
    let lyrics_toolbar = row![
        text("Şarkı Sözleri")
            .size(13)
            .font(font_bold)
            .color(to_iced(scheme.on_surface_variant))
            .width(Fill),
        motion_button(
            row![
                icon_canvas(
                    IconKind::Translate,
                    14.0,
                    if app.settings.lyrics_translate_enabled {
                        scheme.on_primary
                    } else {
                        scheme.on_surface_variant
                    }
                ),
                text(if app.translating_lyrics {
                    "..."
                } else if app.settings.lyrics_translate_enabled {
                    "Çeviri Açık"
                } else {
                    "Çevir"
                })
                .size(11)
                .font(font_bold),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
            scheme,
            g,
        )
        .variant(if app.settings.lyrics_translate_enabled {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Surface { selected: false }
        })
        .padding([5, 10])
        .radius(999.0)
        .on_press(Message::ToggleLyricsTranslate),
        motion_button(text("Aa").size(12).font(lyrics_font_bold), scheme, g)
            .variant(ButtonVariant::Surface { selected: false })
            .padding([5, 10])
            .radius(999.0)
            .on_press(Message::CycleLyricsFont),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    // Synced Lyrics viewport: silky active focus + softly dimmed/blurred inactive background lines!
    let active_idx = app.active_lyric_index.unwrap_or(0);
    let mut lyrics_col = Column::new().spacing(10).width(Fill).padding([18, 6]);

    if app.lyrics.is_empty() {
        lyrics_col = lyrics_col.push(
            text(app.tr().no_lyrics_yet)
                .size(13)
                .font(lyrics_font)
                .color(to_iced(scheme.on_surface_variant)),
        );
    } else {
        // Window around active line so it glides effortlessly like Apple Music / Spotify lyrics!
        let start = active_idx.saturating_sub(3);
        let end = (active_idx + 8).min(app.lyrics.len());
        for i in start..end {
            let line = &app.lyrics[i];
            let dist = (i as isize - active_idx as isize).unsigned_abs();
            let is_active = app.active_lyric_index == Some(i);

            let alpha = if is_active {
                1.0
            } else if app.settings.lyrics_blur_inactive {
                match dist {
                    1 => 0.56,
                    2 => 0.36,
                    _ => 0.22,
                }
            } else {
                0.65
            };

            let sz = if is_active {
                19
            } else if dist == 1 {
                15
            } else {
                14
            };

            let line_color = if is_active {
                scheme.primary.lerp(scheme.on_surface, 0.35)
            } else {
                scheme.on_surface.with_alpha(alpha)
            };

            let mut item_col = Column::new().spacing(3);
            item_col = item_col.push(
                text(&line.text)
                    .size(sz)
                    .font(if is_active {
                        lyrics_font_bold
                    } else {
                        lyrics_font
                    })
                    .color(to_iced(line_color)),
            );

            if app.settings.lyrics_translate_enabled
                && let Some(tr_line) = app.translated_lyrics.get(i)
                && !tr_line.is_empty()
                && tr_line != &line.text
            {
                item_col = item_col.push(
                    text(tr_line)
                        .size(if is_active { 13 } else { 12 })
                        .font(lyrics_font)
                        .color(to_iced(
                            scheme
                                .secondary
                                .with_alpha(if is_active { 0.92 } else { alpha * 0.85 }),
                        )),
                );
            }

            let target_ratio = if app.duration_ms > 0 {
                (line.timestamp_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };

            lyrics_col = lyrics_col.push(
                mouse_area(container(item_col).padding([3, 4]).width(Fill))
                    .on_press(Message::SeekToRatio(target_ratio)),
            );
        }
    }

    let lyrics_fade_col = if g > 0.25 {
        scheme.surface_container_low.lerp(scheme.primary_container, 0.18)
    } else {
        scheme.surface_container_low
    };
    let lyrics_box = container(
        stack![
            scrollable(lyrics_col)
                .style(move |_, s| thin_scrollable_style(scheme, s))
                .height(Fill)
                .width(Fill),
            scroll_edge_fade(lyrics_fade_col, 20.0, 24.0, if g > 0.25 { 0.40 } else { 0.88 }),
        ]
        .width(Fill)
        .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .clip(true)
    .style(move |_| container::Style {
        background: Some(Background::Color(to_iced(
            scheme.surface_container_low.with_alpha(0.68 - g * 0.25),
        ))),
        border: Border {
            radius: 14.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    container(
        column![
            cover_art,
            track_meta,
            lyrics_toolbar,
            lyrics_box,
        ]
        .spacing(12)
        .height(Fill)
        .width(Fill),
    )
    .padding(16)
    .width(Length::Fixed(panel_w))
    .height(Fill)
    .style(move |_| sidebar_style(scheme, cfg, g, app.is_lite_effective()))
    .into()
}

// ---------------------------------------------------------------------------
// Bottom Player Bar (Pure Geometric Vector Icons + One UI Expanding Sliders)
// ---------------------------------------------------------------------------

fn view_player_bar(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let (title, artist, cover_path, tid_opt) = match app.current_track() {
        Some(t) => (
            t.title.as_str(),
            t.artist.as_str(),
            t.cover_path.as_deref(),
            Some(t.id.clone()),
        ),
        None => ("Lumify", "Dinlemeye hazır", None, None),
    };

    let mini_thumb: Element<'_, Message> = if let Some(path) = cover_path {
        container(
            image(image::Handle::from_path(path))
                .width(Length::Fixed(48.0))
                .height(Length::Fixed(48.0))
                .content_fit(ContentFit::Cover),
        )
        .width(Length::Fixed(48.0))
        .height(Length::Fixed(48.0))
        .clip(true)
        .style(|_| container::Style {
            border: Border {
                radius: 10.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    } else {
        container(
            text("L")
                .size(22)
                .font(lumify_brand_font())
                .color(to_iced(scheme.primary)),
        )
        .width(Length::Fixed(48.0))
        .height(Length::Fixed(48.0))
        .center_x(Length::Fixed(48.0))
        .center_y(Length::Fixed(48.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(to_iced(scheme.primary_container))),
            border: Border {
                radius: 10.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    };

    let liked = tid_opt.as_deref().is_some_and(|id| app.is_liked(id));

    let left_now = row![
        mini_thumb,
        column![
            text(title)
                .size(14)
                .font(font_bold)
                .color(to_iced(scheme.on_surface)),
            text(artist)
                .size(12)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
        ]
        .spacing(2)
        .width(Length::Fixed(190.0)),
        if let Some(tid) = tid_opt {
            Element::from(
                motion_button(
                    icon_canvas(
                        IconKind::Heart(liked),
                        16.0,
                        if liked {
                            scheme.primary
                        } else {
                            scheme.on_surface_variant
                        },
                    ),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Ghost { selected: false })
                .padding(8)
                .radius(999.0)
                .on_press(Message::ToggleLike(tid)),
            )
        } else {
            Element::from(Space::new().width(Length::Fixed(1.0)))
        }
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fixed(290.0));

    // Center transport controls (pure icons, NO text labels!)
    let transport = row![
        motion_button(
            icon_canvas(
                IconKind::Sparkles,
                16.0,
                if app.settings.ai_smart_mix {
                    scheme.primary
                } else {
                    scheme.on_surface_variant
                },
            ),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost {
            selected: app.settings.ai_smart_mix,
        })
        .padding(8)
        .radius(999.0)
        .on_press(Message::ToggleAiSmartMix(!app.settings.ai_smart_mix)),
        motion_button(
            icon_canvas(
                IconKind::Shuffle,
                16.0,
                if app.shuffle {
                    scheme.primary
                } else {
                    scheme.on_surface_variant
                },
            ),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost {
            selected: app.shuffle,
        })
        .padding(8)
        .radius(999.0)
        .on_press(Message::ToggleShuffle),
        motion_button(
            icon_canvas(IconKind::Previous, 18.0, scheme.on_surface),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding(9)
        .radius(999.0)
        .on_press(Message::PrevTrack),
        motion_button(
            icon_canvas(
                IconKind::PlayPause(app.springs.play_morph.value),
                20.0,
                if g > 0.55 {
                    scheme.on_surface
                } else {
                    scheme.on_primary
                },
            ),
            scheme,
            g,
        )
        .variant(ButtonVariant::Primary)
        .padding(11)
        .radius(999.0)
        .morph_to(14.0)
        .prism(cfg.prism_border)
        .intensity(cfg.animation_intensity)
        .on_press(Message::TogglePlayPause),
        motion_button(
            icon_canvas(IconKind::Next, 18.0, scheme.on_surface),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding(9)
        .radius(999.0)
        .on_press(Message::NextTrack),
        motion_button(
            icon_canvas(
                IconKind::Repeat(app.repeat),
                16.0,
                if app.repeat != RepeatMode::Off {
                    scheme.primary
                } else {
                    scheme.on_surface_variant
                },
            ),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost {
            selected: app.repeat != RepeatMode::Off,
        })
        .padding(8)
        .radius(999.0)
        .on_press(Message::CycleRepeat),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let progress_ratio = if app.duration_ms > 0 {
        (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let seek_row = row![
        text(format_duration_ms(app.position_ms))
            .size(11)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
        expanding_slider(0.0..=1.0, progress_ratio, Message::SeekToRatio, scheme, g)
            .thicknesses(4.5, 11.5, 15.0)
            .intensity(cfg.animation_intensity)
            .width(Fill),
        text(format_duration_ms(app.duration_ms))
            .size(11)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Fill);

    let center_col = column![transport, seek_row]
        .spacing(2)
        .align_x(Alignment::Center)
        .width(Fill);

    let right_controls = row![
        motion_button(
            icon_canvas(
                IconKind::Volume(app.settings.volume),
                18.0,
                scheme.on_surface_variant,
            ),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding(8)
        .radius(999.0)
        .on_press(Message::ToggleMute),
        expanding_slider(
            0.0..=1.0,
            app.settings.volume,
            Message::SetVolume,
            scheme,
            g,
        )
        .thicknesses(4.5, 11.0, 14.0)
        .intensity(cfg.animation_intensity)
        .width(Length::Fixed(110.0)),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fixed(165.0));

    let dock_inner = container(
        row![left_now, center_col, right_controls]
            .spacing(16)
            .align_y(Alignment::Center)
            .width(Fill),
    )
    .padding([8, 16])
    .width(Fill)
    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));

    dock_inner.into()
}

// ---------------------------------------------------------------------------
// L Logo Easter Egg Modal ("Lumiya" / "by Lumi Studio" / "v0.1.0")
// ---------------------------------------------------------------------------

fn view_easter_egg_modal(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let fade = app.springs.easter_fade.value.clamp(0.0, 1.0);
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    let card = container(
        column![
            text("Lumiya")
                .size(64)
                .font(lumify_brand_font())
                .color(to_iced(scheme.primary.with_alpha(fade))),
            text("by Lumi Studio")
                .size(18)
                .font(lumi_studio_font())
                .color(to_iced(scheme.on_surface.with_alpha(fade * 0.92))),
            Space::new().height(Length::Fixed(10.0)),
            text(format!("v{}", env!("CARGO_PKG_VERSION")))
                .size(11)
                .font(font)
                .color(to_iced(scheme.on_surface_variant.with_alpha(fade * 0.72))),
        ]
        .spacing(4)
        .align_x(Alignment::Center),
    )
    .padding([34, 62])
    .style(move |_| {
        let mut st = surface_card_style(scheme, cfg, g.max(0.55), true, app.is_lite_effective());
        if let Some(Background::Color(mut bg)) = st.background {
            bg.a *= fade;
            st.background = Some(Background::Color(bg));
        }
        st.border.color.a *= fade;
        st
    });

    // Positioned slightly above vertical center!
    let positioned = column![
        Space::new().height(Length::FillPortion(3)),
        container(card).center_x(Fill),
        Space::new().height(Length::FillPortion(5)),
    ]
    .width(Fill)
    .height(Fill);

    mouse_area(
        container(positioned)
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(iced::Color::from_rgba(
                    0.0,
                    0.0,
                    0.0,
                    0.56 * fade,
                ))),
                ..Default::default()
            }),
    )
    .on_press(Message::CloseEasterEgg)
    .into()
}
