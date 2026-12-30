use iced::widget::{
    Column, Row, Space, column, container, image, mouse_area, pin, row, scrollable, shader, stack,
    text, text_input, toggler,
};
use iced::{Alignment, ContentFit, Element, Fill, Length};
use lumify_core::{
    PerformanceMode, PlaybackStatus, ProviderKind, RepeatMode, format_duration_ms,
};
use lumify_i18n::Language;
use lumify_theme::{
    BackgroundSource, BlurLayout, COLOR_PALETTES, ColorMode, CoverPlacement, DockLayout,
    FontChoice, NavLayout, Rgba, ThemeStyle,
};

use crate::shaders::LiquidGlassProgram;
use crate::state::{LumifyApp, Message, NavTab, StudioTab};
use crate::style::{
    input_style, lumi_studio_font, lumify_brand_font, resolve_font, resolve_font_semibold,
    sidebar_style, surface_card_style, to_iced,
};
use crate::visualizer::visualizer_widget;
use crate::widgets::{ButtonVariant, IconKind, expanding_slider, icon_canvas, motion_button};

pub fn view_shell(app: &LumifyApp) -> Element<'_, Message> {
    let nav_layout = app.theme_cfg.layout.nav_layout;

    let body: Element<'_, Message> = match nav_layout {
        NavLayout::CompactRail => row![view_nav_rail(app, true), view_main_stage(app)]
            .spacing(14)
            .height(Fill)
            .into(),
        NavLayout::ExpandedSidebar => row![view_nav_rail(app, false), view_main_stage(app)]
            .spacing(16)
            .height(Fill)
            .into(),
        NavLayout::TopBar => column![view_top_nav_bar(app), view_main_stage(app)]
            .spacing(12)
            .height(Fill)
            .into(),
    };

    let mut shell_col = Column::new().spacing(12).height(Fill);

    if app.edit_layout_mode {
        shell_col = shell_col.push(view_layout_editor_bar(app));
    }

    if let Some(notice) = &app.notice {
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
                motion_button(text(tr.close).size(12).font(font), scheme, g)
                    .variant(ButtonVariant::Ghost { selected: false })
                    .padding([5, 12])
                    .on_press(Message::ClearNotice),
            ]
            .align_y(Alignment::Center)
            .spacing(10),
        )
        .padding([8, 14])
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));
        shell_col = shell_col.push(toast);
    }

    shell_col = shell_col.push(body);
    shell_col = shell_col.push(view_player_dock(app));

    let base_shell: Element<'_, Message> = container(shell_col)
        .padding(16)
        .width(Fill)
        .height(Fill)
        .into();

    // FreeFloat cover card floats freely anywhere over the window via spring-damped coordinates!
    if matches!(
        app.theme_cfg.layout.cover_placement,
        CoverPlacement::FreeFloat { .. }
    ) && matches!(app.active_tab, NavTab::Home | NavTab::NowPlaying)
    {
        let sz = app.springs.cover_size.value.clamp(110.0, 380.0);
        let px = (app.springs.cover_x.value * app.window_size.0 - sz * 0.5)
            .clamp(12.0, (app.window_size.0 - sz - 12.0).max(12.0));
        let py = (app.springs.cover_y.value * app.window_size.1 - sz * 0.5)
            .clamp(12.0, (app.window_size.1 - sz - 110.0).max(12.0));

        let floating = pin(view_persistent_cover(app, sz))
            .x(px)
            .y(py)
            .width(Fill)
            .height(Fill);

        stack![base_shell, floating].width(Fill).height(Fill).into()
    } else {
        base_shell
    }
}

fn effective_glass(app: &LumifyApp) -> f32 {
    if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    }
}

// ---------------------------------------------------------------------------
// Super-Simple Animated Layout Editor Toolbar
// ---------------------------------------------------------------------------

fn view_layout_editor_bar(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);
    let lay = cfg.layout;

    let placements = [
        ("Sol Üst", CoverPlacement::TopLeft),
        ("Sağ Üst", CoverPlacement::TopRight),
        ("Sol Sahne", CoverPlacement::LeftStage),
        ("Sağ Sahne", CoverPlacement::RightStage),
        ("Orta", CoverPlacement::CenterHero),
        (
            "Serbest Sürükle",
            CoverPlacement::FreeFloat {
                x: app.springs.cover_x.target,
                y: app.springs.cover_y.target,
            },
        ),
    ];

    let mut place_row = Row::new().spacing(5).align_y(Alignment::Center);
    place_row = place_row.push(
        text("Kapak:")
            .size(12)
            .font(font_bold)
            .color(to_iced(scheme.primary)),
    );
    for (label, p) in placements {
        let sel = std::mem::discriminant(&lay.cover_placement) == std::mem::discriminant(&p);
        place_row = place_row.push(
            motion_button(text(label).size(11).font(font), scheme, g)
                .variant(ButtonVariant::Surface { selected: sel })
                .padding([5, 10])
                .radius(999.0)
                .morph_to(10.0)
                .on_press(Message::SetCoverPlacement(p)),
        );
    }

    let sizes = [("S", 136.0_f32), ("M", 184.0), ("L", 248.0), ("XL", 316.0)];
    let mut size_row = Row::new().spacing(4).align_y(Alignment::Center);
    for (lbl, s) in sizes {
        let sel = (lay.cover_size - s).abs() < 16.0;
        size_row = size_row.push(
            motion_button(text(lbl).size(11).font(font_bold), scheme, g)
                .variant(ButtonVariant::Surface { selected: sel })
                .padding([5, 9])
                .radius(999.0)
                .on_press(Message::SetCoverSize(s)),
        );
    }

    let navs = [
        ("İkon", NavLayout::CompactRail),
        ("Menü", NavLayout::ExpandedSidebar),
        ("Üst", NavLayout::TopBar),
    ];
    let mut nav_row = Row::new().spacing(4).align_y(Alignment::Center);
    nav_row = nav_row.push(
        text("Menü:")
            .size(12)
            .font(font_bold)
            .color(to_iced(scheme.on_surface_variant)),
    );
    for (lbl, nl) in navs {
        nav_row = nav_row.push(
            motion_button(text(lbl).size(11).font(font), scheme, g)
                .variant(ButtonVariant::Surface {
                    selected: lay.nav_layout == nl,
                })
                .padding([5, 9])
                .radius(999.0)
                .on_press(Message::SetNavLayout(nl)),
        );
    }

    let docks = [
        ("Ada", DockLayout::FloatingIsland),
        ("Tam", DockLayout::FullWidth),
        ("Mini", DockLayout::CompactMini),
    ];
    let mut dock_row = Row::new().spacing(4).align_y(Alignment::Center);
    dock_row = dock_row.push(
        text("Alt Bar:")
            .size(12)
            .font(font_bold)
            .color(to_iced(scheme.on_surface_variant)),
    );
    for (lbl, dl) in docks {
        dock_row = dock_row.push(
            motion_button(text(lbl).size(11).font(font), scheme, g)
                .variant(ButtonVariant::Surface {
                    selected: lay.dock_layout == dl,
                })
                .padding([5, 9])
                .radius(999.0)
                .on_press(Message::SetDockLayout(dl)),
        );
    }
    for (lbl, sc) in [("-", 0.88_f32), ("+", 1.14_f32)] {
        dock_row = dock_row.push(
            motion_button(text(lbl).size(11).font(font_bold), scheme, g)
                .variant(ButtonVariant::Ghost {
                    selected: (lay.dock_scale - sc).abs() < 0.05,
                })
                .padding([5, 8])
                .radius(999.0)
                .on_press(Message::SetDockScale(sc)),
        );
    }

    container(
        row![
            place_row,
            size_row,
            Space::new().width(Fill),
            nav_row,
            dock_row,
            motion_button(text("Sıfırla").size(11).font(font), scheme, g)
                .variant(ButtonVariant::Ghost { selected: false })
                .padding([6, 10])
                .on_press(Message::ResetLayout),
            motion_button(text("Bitti").size(12).font(font_bold), scheme, g)
                .variant(ButtonVariant::Primary)
                .padding([6, 16])
                .on_press(Message::ToggleEditLayout),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([8, 14])
    .width(Fill)
    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()))
    .into()
}

// ---------------------------------------------------------------------------
// Minimalist Navigation (Compact Icon Rail / Sidebar / Top Bar)
// ---------------------------------------------------------------------------

fn view_nav_rail(app: &LumifyApp, compact: bool) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);

    let items = [
        (IconKind::Home, tr.nav_home, NavTab::Home),
        (IconKind::Library, tr.nav_library, NavTab::Library),
        (IconKind::Lyrics, tr.nav_lyrics, NavTab::NowPlaying),
        (IconKind::Appearance, tr.nav_appearance, NavTab::Appearance),
        (IconKind::Settings, tr.nav_settings, NavTab::Settings),
    ];

    let mut nav_col = Column::new().spacing(8).align_x(Alignment::Center);
    for (icon, label, tab) in items {
        let selected = app.active_tab == tab;
        let icon_col = if selected {
            scheme.primary
        } else {
            scheme.on_surface_variant
        };
        let btn_inner: Element<'_, Message> = if compact {
            container(icon_canvas(icon, 21.0, icon_col))
                .center_x(Fill)
                .center_y(Length::Fixed(24.0))
                .into()
        } else {
            let font = if selected {
                resolve_font_semibold(&cfg.font)
            } else {
                resolve_font(&cfg.font)
            };
            row![
                icon_canvas(icon, 19.0, icon_col),
                text(label).size(14).font(font),
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .into()
        };

        nav_col = nav_col.push(
            motion_button(btn_inner, scheme, g)
                .variant(ButtonVariant::Ghost { selected })
                .padding(if compact { [11, 11] } else { [11, 14] })
                .width(Fill)
                .radius(16.0)
                .morph_to(22.0)
                .prism(cfg.prism_border)
                .intensity(cfg.animation_intensity)
                .on_press(Message::SelectTab(tab)),
        );
    }

    let brand: Element<'_, Message> = if compact {
        text("L")
            .size(30)
            .font(lumify_brand_font())
            .color(to_iced(scheme.primary))
            .into()
    } else {
        column![
            text("Lumify")
                .size(30)
                .font(lumify_brand_font())
                .color(to_iced(scheme.primary)),
            text("Lumi Studio")
                .size(11)
                .font(lumi_studio_font())
                .color(to_iced(scheme.on_surface_variant)),
        ]
        .spacing(1)
        .into()
    };

    let edit_col = if app.edit_layout_mode {
        scheme.primary
    } else {
        scheme.on_surface_variant
    };
    let edit_btn = motion_button(
        if compact {
            Element::from(
                container(icon_canvas(IconKind::EditLayout, 19.0, edit_col)).center_x(Fill),
            )
        } else {
            Element::from(
                row![
                    icon_canvas(IconKind::EditLayout, 18.0, edit_col),
                    text("Düzen").size(13).font(resolve_font(&cfg.font)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
        },
        scheme,
        g,
    )
    .variant(ButtonVariant::Ghost {
        selected: app.edit_layout_mode,
    })
    .padding([10, 12])
    .width(Fill)
    .radius(16.0)
    .prism(cfg.prism_border)
    .on_press(Message::ToggleEditLayout);

    let rail_w = if compact { 68.0 } else { 196.0 };

    container(
        column![
            container(brand).padding([4, 4]).center_x(if compact {
                Fill
            } else {
                Length::Shrink
            }),
            Space::new().height(Length::Fixed(8.0)),
            nav_col,
            Space::new().height(Fill),
            edit_btn,
        ]
        .spacing(8)
        .height(Fill),
    )
    .padding(if compact { [14, 10] } else { [16, 14] })
    .width(Length::Fixed(rail_w))
    .height(Fill)
    .style(move |_| sidebar_style(scheme, cfg, g, app.is_lite_effective()))
    .into()
}

fn view_top_nav_bar(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    let tabs = [
        (IconKind::Home, tr.nav_home, NavTab::Home),
        (IconKind::Library, tr.nav_library, NavTab::Library),
        (IconKind::Lyrics, tr.nav_lyrics, NavTab::NowPlaying),
        (IconKind::Appearance, tr.nav_appearance, NavTab::Appearance),
        (IconKind::Settings, tr.nav_settings, NavTab::Settings),
    ];

    let mut r = Row::new().spacing(6).align_y(Alignment::Center);
    for (ic, lbl, tab) in tabs {
        let sel = app.active_tab == tab;
        let col = if sel {
            scheme.primary
        } else {
            scheme.on_surface_variant
        };
        r = r.push(
            motion_button(
                row![icon_canvas(ic, 16.0, col), text(lbl).size(13).font(font)]
                    .spacing(7)
                    .align_y(Alignment::Center),
                scheme,
                g,
            )
            .variant(ButtonVariant::Ghost { selected: sel })
            .padding([8, 14])
            .radius(999.0)
            .prism(cfg.prism_border)
            .on_press(Message::SelectTab(tab)),
        );
    }

    container(
        row![
            text("Lumify")
                .size(26)
                .font(lumify_brand_font())
                .color(to_iced(scheme.primary)),
            Space::new().width(Fill),
            r,
            Space::new().width(Fill),
            motion_button(
                icon_canvas(
                    IconKind::EditLayout,
                    18.0,
                    if app.edit_layout_mode {
                        scheme.primary
                    } else {
                        scheme.on_surface_variant
                    },
                ),
                scheme,
                g,
            )
            .variant(ButtonVariant::Ghost {
                selected: app.edit_layout_mode,
            })
            .padding([8, 10])
            .radius(999.0)
            .on_press(Message::ToggleEditLayout),
        ]
        .align_y(Alignment::Center),
    )
    .padding([8, 18])
    .width(Fill)
    .style(move |_| sidebar_style(scheme, cfg, g, app.is_lite_effective()))
    .into()
}

// ---------------------------------------------------------------------------
// Persistent Draggable & Resizable Album Cover Stage
// ---------------------------------------------------------------------------

fn view_persistent_cover(app: &LumifyApp, size: f32) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let (title, artist, cover_path) = match app.current_track() {
        Some(t) => (
            t.title.clone(),
            t.artist.clone(),
            t.cover_path.clone(),
        ),
        None => (
            "Lumify".to_string(),
            "Lumi Studio".to_string(),
            None,
        ),
    };

    let art_inner: Element<'_, Message> = if let Some(path) = cover_path {
        image(path)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .content_fit(ContentFit::Cover)
            .into()
    } else {
        // Minimalist editorial cover card (changes color with active Sakura / 20 palettes)
        container(
            column![
                Space::new().height(Fill),
                text("Lumify")
                    .size((size * 0.21).clamp(22.0, 56.0))
                    .font(lumify_brand_font())
                    .color(to_iced(scheme.primary)),
                Space::new().height(Fill),
                column![
                    text(title)
                        .size((size * 0.082).clamp(13.0, 20.0))
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface)),
                    text(artist)
                        .size((size * 0.068).clamp(11.0, 15.0))
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(2),
            ]
            .padding((size * 0.09).clamp(12.0, 24.0))
            .width(Fill)
            .height(Fill),
        )
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_| {
            let mut st = surface_card_style(scheme, cfg, g, true, app.is_lite_effective());
            st.background = Some(iced::Background::Color(to_iced(
                scheme
                    .primary_container
                    .lerp(scheme.surface_container_high, 0.38)
                    .with_alpha(0.82 - g * 0.38),
            )));
            if app.edit_layout_mode {
                st.border.color = to_iced(scheme.primary);
                st.border.width = 2.0;
            }
            st
        })
        .into()
    };

    if app.edit_layout_mode {
        let hint = container(
            text("Sürükle")
                .size(11)
                .font(font_bold)
                .color(to_iced(scheme.on_primary)),
        )
        .padding([4, 10])
        .style(move |_| iced::widget::container::Style {
            background: Some(iced::Background::Color(to_iced(scheme.primary))),
            border: iced::Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });

        mouse_area(stack![
            art_inner,
            container(hint).padding(10),
        ])
        .on_press(Message::BeginCoverDrag)
        .interaction(iced::mouse::Interaction::Grab)
        .into()
    } else {
        motion_button(art_inner, scheme, g)
            .variant(ButtonVariant::Ghost { selected: false })
            .padding(0)
            .radius(cfg.corner_radius)
            .morph_to((cfg.corner_radius + 8.0).min(36.0))
            .prism(cfg.prism_border)
            .intensity(cfg.animation_intensity)
            .on_press(Message::TogglePlayPause)
            .into()
    }
}

// ---------------------------------------------------------------------------
// Main Stage Router + Clean Spotify-Inspired Home with Dynamic Reflow
// ---------------------------------------------------------------------------

fn view_main_stage(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);

    let inner = match app.active_tab {
        NavTab::Home => page_home(app),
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

fn page_home(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);

    let cover_sz = app.springs.cover_size.value.clamp(110.0, 360.0);
    let placement = cfg.layout.cover_placement;

    // Minimalist Spotify-like header bar
    let top_header = row![
        text_input(tr.search_placeholder, &app.search_query)
            .on_input(Message::SearchChanged)
            .padding([10, 16])
            .width(Length::Fixed(320.0))
            .style(move |_, st| input_style(scheme, g, st)),
        Space::new().width(Fill),
        motion_button(
            row![
                icon_canvas(IconKind::FolderPlus, 16.0, scheme.on_surface),
                text(tr.add_folder).size(13).font(font),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            scheme,
            g,
        )
        .variant(ButtonVariant::Surface { selected: false })
        .padding([9, 16])
        .radius(999.0)
        .morph_to(14.0)
        .prism(cfg.prism_border)
        .on_press(Message::PickMusicFolder),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    // Compact 2-column Spotify-style Quick Picks cards
    let quick_picks = build_quick_picks_grid(app);

    // Clean uncluttered track list
    let track_feed = build_clean_track_list(app);

    // Dynamic Reflow around CoverPlacement!
    match placement {
        CoverPlacement::TopLeft => {
            // Default: Cover sits at upper-left (just right of sidebar), Quick Picks adapt cleanly to its right!
            let hero_row = row![
                view_persistent_cover(app, cover_sz),
                column![top_header, quick_picks].spacing(14).width(Fill),
            ]
            .spacing(20)
            .align_y(Alignment::Start);

            scrollable(column![hero_row, track_feed].spacing(22))
                .height(Fill)
                .into()
        }
        CoverPlacement::TopRight => {
            // Cover moved to top-right -> header & Quick Picks dynamically flow on the left!
            let hero_row = row![
                column![top_header, quick_picks].spacing(14).width(Fill),
                view_persistent_cover(app, cover_sz),
            ]
            .spacing(20)
            .align_y(Alignment::Start);

            scrollable(column![hero_row, track_feed].spacing(22))
                .height(Fill)
                .into()
        }
        CoverPlacement::LeftStage => {
            // Full left column stage + lyrics/visualizer preview; tracks flow on the right!
            row![
                column![
                    view_persistent_cover(app, cover_sz),
                    mini_lyric_whisper(app),
                ]
                .spacing(14)
                .align_x(Alignment::Center),
                scrollable(column![top_header, quick_picks, track_feed].spacing(18))
                    .width(Fill)
                    .height(Fill),
            ]
            .spacing(22)
            .height(Fill)
            .into()
        }
        CoverPlacement::RightStage => {
            // Tracks & Quick Picks flow on the left; Cover stage sits on the right!
            row![
                scrollable(column![top_header, quick_picks, track_feed].spacing(18))
                    .width(Fill)
                    .height(Fill),
                column![
                    view_persistent_cover(app, cover_sz),
                    mini_lyric_whisper(app),
                ]
                .spacing(14)
                .align_x(Alignment::Center),
            ]
            .spacing(22)
            .height(Fill)
            .into()
        }
        CoverPlacement::CenterHero => {
            scrollable(
                column![
                    top_header,
                    container(view_persistent_cover(app, cover_sz)).center_x(Fill),
                    quick_picks,
                    track_feed,
                ]
                .spacing(20),
            )
            .height(Fill)
            .into()
        }
        CoverPlacement::FreeFloat { .. } => {
            // Cover floats freely at user-dragged coordinates; Home content spans full width cleanly!
            scrollable(column![top_header, quick_picks, track_feed].spacing(20))
                .height(Fill)
                .into()
        }
    }
}

fn mini_lyric_whisper(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let font = resolve_font(&app.theme_cfg.font);
    if let Some(line) = app.active_lyric_text() {
        container(
            text(line)
                .size(13)
                .font(font)
                .color(to_iced(scheme.primary)),
        )
        .max_width(app.springs.cover_size.value.max(160.0))
        .into()
    } else if !app.is_lite_effective() {
        container(visualizer_widget(
            app.shader_time,
            app.springs.audio_energy.value,
            app.playback_status == PlaybackStatus::Playing,
            scheme,
            effective_glass(app),
        ))
        .width(Length::Fixed(app.springs.cover_size.value.max(150.0)))
        .into()
    } else {
        Space::new().height(Length::Fixed(0.0)).into()
    }
}

fn build_quick_picks_grid(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let picks: Vec<(usize, &lumify_core::Track)> =
        app.filtered_tracks().into_iter().take(4).collect();

    let mut rows = Column::new().spacing(10);
    for pair in picks.chunks(2) {
        let mut r = Row::new().spacing(10);
        for &(idx, track) in pair {
            let active = app.current_track_index == Some(idx);
            let card = motion_button(
                row![
                    container(icon_canvas(
                        if active && app.playback_status == PlaybackStatus::Playing {
                            IconKind::PlayPause(1.0)
                        } else {
                            IconKind::PlayPause(0.0)
                        },
                        16.0,
                        if active {
                            scheme.on_primary
                        } else {
                            scheme.primary
                        },
                    ))
                    .center_x(Length::Fixed(38.0))
                    .center_y(Length::Fixed(38.0))
                    .style(move |_| iced::widget::container::Style {
                        background: Some(iced::Background::Color(to_iced(if active {
                            scheme.primary
                        } else {
                            scheme.primary_container.with_alpha(0.65)
                        }))),
                        border: iced::Border {
                            radius: 11.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                    column![
                        text(&track.title)
                            .size(13)
                            .font(font_bold)
                            .color(to_iced(scheme.on_surface)),
                        text(&track.artist)
                            .size(11)
                            .font(font)
                            .color(to_iced(scheme.on_surface_variant)),
                    ]
                    .spacing(1)
                    .width(Fill),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
                scheme,
                g,
            )
            .variant(ButtonVariant::Surface { selected: active })
            .padding([8, 12])
            .width(Fill)
            .radius(16.0)
            .morph_to(20.0)
            .prism(cfg.prism_border)
            .intensity(cfg.animation_intensity)
            .on_press(Message::PlayTrackByIndex(idx));

            r = r.push(card);
        }
        rows = rows.push(r);
    }
    rows.into()
}

fn build_clean_track_list(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let filtered = app.filtered_tracks();
    let mut list = Column::new().spacing(4);

    for (pos, (idx, track)) in filtered.into_iter().enumerate() {
        let is_current = app.current_track_index == Some(idx);

        let leading: Element<'_, Message> =
            if is_current && app.playback_status == PlaybackStatus::Playing {
                icon_canvas(IconKind::PlayPause(1.0), 14.0, scheme.primary)
            } else {
                text(format!("{:>2}", pos + 1))
                    .size(12)
                    .font(font)
                    .color(to_iced(if is_current {
                        scheme.primary
                    } else {
                        scheme.on_surface_variant.with_alpha(0.75)
                    }))
                    .into()
            };

        let row_item = motion_button(
            row![
                container(leading)
                    .center_x(Length::Fixed(28.0))
                    .center_y(Length::Fixed(28.0)),
                column![
                    text(&track.title)
                        .size(14)
                        .font(if is_current { font_bold } else { font })
                        .color(to_iced(if is_current {
                            scheme.primary
                        } else {
                            scheme.on_surface
                        })),
                    text(&track.artist)
                        .size(12)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(1)
                .width(Fill),
                text(track.formatted_duration())
                    .size(12)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost {
            selected: is_current,
        })
        .padding([9, 14])
        .width(Fill)
        .radius(14.0)
        .morph_to(18.0)
        .prism(cfg.prism_border)
        .intensity(cfg.animation_intensity)
        .on_press(Message::PlayTrackByIndex(idx));

        list = list.push(row_item);
    }

    list.into()
}

fn page_library(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let filters = row![
        filter_chip(tr.all_sources, None, app),
        filter_chip(tr.local_source, Some(ProviderKind::Local), app),
        filter_chip("YouTube Music", Some(ProviderKind::YouTubeMusic), app),
        filter_chip("SoundCloud", Some(ProviderKind::SoundCloud), app),
        filter_chip("Spotify", Some(ProviderKind::SpotifyPremium), app),
    ]
    .spacing(8);

    column![
        row![
            text(tr.nav_library)
                .size(26)
                .font(font_bold)
                .color(to_iced(scheme.on_surface))
                .width(Fill),
            motion_button(text(tr.add_folder).size(13).font(font_bold), scheme, g)
                .variant(ButtonVariant::Primary)
                .padding([9, 18])
                .radius(999.0)
                .morph_to(14.0)
                .prism(cfg.prism_border)
                .on_press(Message::PickMusicFolder),
            motion_button(text(tr.rescan).size(13).font(font), scheme, g)
                .variant(ButtonVariant::Surface { selected: false })
                .padding([9, 16])
                .radius(999.0)
                .morph_to(14.0)
                .prism(cfg.prism_border)
                .on_press(Message::RescanLibrary),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text_input(tr.search_placeholder, &app.search_query)
            .on_input(Message::SearchChanged)
            .padding(12)
            .style(move |_, st| input_style(scheme, g, st)),
        filters,
        scrollable(build_clean_track_list(app)).height(Fill),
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
    motion_button(text(label).size(12).font(font), scheme, g)
        .variant(ButtonVariant::Surface { selected })
        .padding([7, 14])
        .radius(999.0)
        .morph_to(13.0)
        .prism(app.theme_cfg.prism_border)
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

    let mut lyrics_col = Column::new().spacing(16);
    if app.lyrics.is_empty() {
        lyrics_col = lyrics_col.push(
            text(tr.no_lyrics_yet)
                .size(16)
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
                scheme.on_surface_variant.with_alpha(0.45)
            } else {
                scheme.on_surface.with_alpha(0.82)
            };
            lyrics_col = lyrics_col.push(
                text(&line.text)
                    .size(if is_active { 26 } else { 18 })
                    .font(if is_active { font_bold } else { font })
                    .color(to_iced(col)),
            );
        }
    }

    let cover_col = if matches!(
        cfg.layout.cover_placement,
        CoverPlacement::FreeFloat { .. }
    ) {
        Element::from(Space::new().width(Length::Fixed(0.0)))
    } else {
        let sz = app.springs.cover_size.value.clamp(150.0, 320.0);
        Element::from(
            column![
                view_persistent_cover(app, sz),
                if !app.is_lite_effective() {
                    Element::from(
                        container(visualizer_widget(
                            app.shader_time,
                            app.springs.audio_energy.value,
                            app.playback_status == PlaybackStatus::Playing,
                            scheme,
                            g,
                        ))
                        .width(Length::Fixed(sz)),
                    )
                } else {
                    Element::from(Space::new().height(Length::Fixed(0.0)))
                }
            ]
            .spacing(16)
            .align_x(Alignment::Center),
        )
    };

    row![
        cover_col,
        scrollable(container(lyrics_col).padding([12, 8]).width(Fill))
            .width(Fill)
            .height(Fill),
    ]
    .spacing(28)
    .height(Fill)
    .into()
}

// ---------------------------------------------------------------------------
// Appearance Studio (6 Surface Styles, 20 Palettes + Custom, 8 Blur Layouts, Fonts)
// ---------------------------------------------------------------------------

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
            motion_button(text(tr.export_theme).size(13).font(font), scheme, g)
                .variant(ButtonVariant::Surface { selected: false })
                .padding([9, 16])
                .radius(999.0)
                .morph_to(14.0)
                .prism(app.theme_cfg.prism_border)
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
    motion_button(text(label).size(13).font(font), scheme, g)
        .variant(ButtonVariant::Surface { selected })
        .padding([9, 16])
        .radius(999.0)
        .morph_to(14.0)
        .prism(app.theme_cfg.prism_border)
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
            let btn_g = if st == ThemeStyle::LiquidGlass {
                g.max(0.85)
            } else {
                g
            };
            r = r.push(
                motion_button(text(st.label()).size(14).font(font), scheme, btn_g)
                    .variant(ButtonVariant::Surface { selected })
                    .padding([14, 18])
                    .width(Fill)
                    .radius(18.0)
                    .morph_to(24.0)
                    .prism(cfg.prism_border)
                    .on_press(Message::SetThemeStyle(st)),
            );
        }
        style_grid = style_grid.push(r);
    }

    column![
        style_grid,
        container(
            column![
                studio_slider(tr.glass_refraction, format!("{:.0}%", cfg.glass_refraction * 100.0), 0.0..=1.0, cfg.glass_refraction, Message::SetGlassRefraction, app),
                studio_slider(tr.glass_rim_glow, format!("{:.0}%", cfg.glass_rim_glow * 100.0), 0.0..=1.0, cfg.glass_rim_glow, Message::SetGlassRimGlow, app),
                studio_slider(tr.surface_opacity, format!("{:.0}%", cfg.glass_opacity * 100.0), 0.10..=0.96, cfg.glass_opacity, Message::SetGlassOpacity, app),
                studio_slider(tr.border_thickness, format!("{:.1} px", cfg.border_width), 0.0..=2.5, cfg.border_width, Message::SetBorderWidth, app),
                studio_slider(tr.corner_roundness, format!("{:.0} px", cfg.corner_radius), 8.0..=30.0, cfg.corner_radius, Message::SetCornerRadius, app),
                studio_slider(tr.animation_feel, format!("{:.2}x", cfg.animation_intensity), 0.4..=1.6, cfg.animation_intensity, Message::SetAnimationIntensity, app),
                toggler(cfg.prism_border)
                    .label("Renkli Prizma Kenarlık (İsteğe Bağlı)")
                    .on_toggle(Message::TogglePrismBorder),
                if cfg.prism_border {
                    studio_slider(tr.glass_dispersion, format!("{:.0}%", cfg.glass_dispersion * 100.0), 0.0..=1.0, cfg.glass_dispersion, Message::SetGlassDispersion, app)
                } else {
                    Element::from(Space::new().height(Length::Fixed(0.0)))
                },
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

    let mut palette_grid = Column::new().spacing(10);
    for (row_idx, chunk) in COLOR_PALETTES.chunks(5).enumerate() {
        let mut r = Row::new().spacing(10);
        for (col_idx, preset) in chunk.iter().enumerate() {
            let idx = row_idx * 5 + col_idx;
            let fill = Rgba::from_hex(preset.primary_hex).unwrap_or(scheme.primary);
            let selected = !cfg.use_custom_palette && cfg.palette_index == idx;
            r = r.push(
                motion_button(
                    column![
                        text(preset.name).size(12).font(font_bold),
                        text(preset.primary_hex).size(10).font(font),
                    ]
                    .spacing(2),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Swatch { fill, selected })
                .padding([10, 12])
                .width(Fill)
                .radius(15.0)
                .morph_to(22.0)
                .on_press(Message::SelectPalette(idx)),
            );
        }
        palette_grid = palette_grid.push(r);
    }

    let custom_editor: Element<'_, Message> = if cfg.use_custom_palette {
        container(
            column![
                custom_hex_row("Ana Renk", &cfg.custom_palette.primary_hex, Message::CustomPrimaryChanged, app),
                custom_hex_row("İkincil Renk", &cfg.custom_palette.secondary_hex, Message::CustomSecondaryChanged, app),
                custom_hex_row("Üçüncül / Hale", &cfg.custom_palette.tertiary_hex, Message::CustomTertiaryChanged, app),
                custom_hex_row("Arka Plan", &cfg.custom_palette.background_hex, Message::CustomBackgroundChanged, app),
                custom_hex_row("Kart Yüzeyi", &cfg.custom_palette.surface_hex, Message::CustomSurfaceChanged, app),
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
                motion_button(
                    text(match cfg.color_mode {
                        ColorMode::Dark => tr.dark_mode,
                        ColorMode::Light => tr.light_mode,
                    })
                    .size(13)
                    .font(font_bold),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Surface { selected: false })
                .padding([9, 18])
                .radius(999.0)
                .morph_to(14.0)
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
            .width(Length::Fixed(180.0)),
        text_input("#F29BB2", value)
            .on_input(on_input)
            .padding(9)
            .width(Length::Fixed(150.0))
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
        BackgroundSource::DynamicCover => "Dinamik kapak ortamı",
        BackgroundSource::CustomImage(p) => p.as_str(),
        BackgroundSource::CustomVideo(p) => p.as_str(),
    };

    let mut layout_grid = Column::new().spacing(8);
    for chunk in BlurLayout::ALL.chunks(4) {
        let mut r = Row::new().spacing(8);
        for &lay in chunk {
            let selected = cfg.blur_layout == lay;
            r = r.push(
                motion_button(text(lay.label()).size(12).font(font), scheme, g)
                    .variant(ButtonVariant::Surface { selected })
                    .padding([10, 12])
                    .width(Fill)
                    .radius(14.0)
                    .morph_to(20.0)
                    .prism(cfg.prism_border)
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
                motion_button(text(tr.upload_image).size(13).font(font_bold), scheme, g)
                    .variant(ButtonVariant::Primary)
                    .padding([9, 18])
                    .radius(999.0)
                    .morph_to(14.0)
                    .on_press(Message::PickBackgroundImage),
                motion_button(text(tr.clear_btn).size(13).font(font), scheme, g)
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([9, 16])
                    .radius(999.0)
                    .morph_to(14.0)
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
                studio_slider(tr.blur_strength, format!("{:.0}%", cfg.blur_intensity * 100.0), 0.0..=1.0, cfg.blur_intensity, Message::SetBlur, app),
                studio_slider(tr.darkness_level, format!("{:.0}%", cfg.darkness * 100.0), 0.0..=0.92, cfg.darkness, Message::SetDarkness, app),
                studio_slider(tr.blur_spread, format!("{:.0}%", cfg.blur_spread * 100.0), 0.15..=1.0, cfg.blur_spread, Message::SetBlurSpread, app),
                studio_slider(tr.blur_motion_speed, format!("{:.0}%", cfg.blur_motion_speed * 100.0), 0.0..=2.0, cfg.blur_motion_speed, Message::SetBlurMotionSpeed, app),
                studio_slider(tr.music_reactivity, format!("{:.0}%", cfg.music_reactivity * 100.0), 0.0..=1.5, cfg.music_reactivity, Message::SetMusicReactivity, app),
                studio_slider("Özel Konum X", format!("{:.0}%", cfg.blur_anchor_x * 100.0), 0.0..=1.0, cfg.blur_anchor_x, Message::SetBlurAnchorX, app),
                studio_slider("Özel Konum Y", format!("{:.0}%", cfg.blur_anchor_y * 100.0), 0.0..=1.0, cfg.blur_anchor_y, Message::SetBlurAnchorY, app),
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
            motion_button(text(tr.custom_font_btn).size(13).font(font_bold), scheme, g)
                .variant(ButtonVariant::Primary)
                .padding([10, 20])
                .radius(999.0)
                .morph_to(14.0)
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
    on_change: impl Fn(f32) -> Message + 'a,
    app: &'a LumifyApp,
) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let g = effective_glass(app);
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
        expanding_slider(range, val, on_change, scheme, g)
            .intensity(app.theme_cfg.animation_intensity),
    ]
    .spacing(3)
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
    motion_button(text(label).size(12).font(font), scheme, g)
        .variant(ButtonVariant::Surface { selected })
        .padding([9, 14])
        .radius(14.0)
        .morph_to(999.0)
        .on_press(Message::SelectFont(choice))
        .into()
}

// ---------------------------------------------------------------------------
// Clean Settings (Zero RAM / Renderer Jargon!)
// ---------------------------------------------------------------------------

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
                motion_button(text(lang.native_name()).size(12).font(font), scheme, g)
                    .variant(ButtonVariant::Surface { selected })
                    .padding([7, 12])
                    .radius(999.0)
                    .morph_to(12.0)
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
            format!("v{}", env!("CARGO_PKG_VERSION"))
        }
    } else {
        format!("v{}", env!("CARGO_PKG_VERSION"))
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
                row![
                    motion_button(text(tr.full_mode).size(13).font(font), scheme, g)
                        .variant(ButtonVariant::Surface {
                            selected: app.settings.performance_mode == PerformanceMode::Full,
                        })
                        .padding([10, 18])
                        .radius(14.0)
                        .morph_to(999.0)
                        .on_press(Message::SetPerformanceMode(PerformanceMode::Full)),
                    motion_button(text(tr.lite_mode).size(13).font(font), scheme, g)
                        .variant(ButtonVariant::Surface {
                            selected: app.settings.performance_mode == PerformanceMode::UltraLite,
                        })
                        .padding([10, 18])
                        .radius(14.0)
                        .morph_to(999.0)
                        .on_press(Message::SetPerformanceMode(PerformanceMode::UltraLite)),
                    if app.pending_restart_for_mode {
                        Element::from(
                            motion_button(text(tr.apply_restart).size(13).font(font_bold), scheme, g)
                                .variant(ButtonVariant::Primary)
                                .padding([10, 18])
                                .radius(999.0)
                                .on_press(Message::RelaunchForRenderer),
                        )
                    } else {
                        Element::from(Space::new().width(Length::Fixed(1.0)))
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
                        motion_button(text(tr.spotify_disconnect).size(13).font(font), scheme, g)
                            .variant(ButtonVariant::Surface { selected: false })
                            .padding([10, 18])
                            .radius(999.0)
                            .on_press(Message::DisconnectSpotifyPremium)
                    } else {
                        motion_button(text(tr.spotify_connect).size(13).font(font_bold), scheme, g)
                            .variant(ButtonVariant::Primary)
                            .padding([10, 18])
                            .radius(999.0)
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
                motion_button(text(tr.check_updates).size(13).font(font_bold), scheme, g)
                    .variant(ButtonVariant::Primary)
                    .padding([10, 18])
                    .radius(999.0)
                    .on_press(Message::CheckForUpdates),
                motion_button(text(tr.replay_onboarding).size(13).font(font), scheme, g)
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([10, 18])
                    .radius(999.0)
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

// ---------------------------------------------------------------------------
// Ultra-Clean Vector-Arrow Player Dock + One UI Expanding Sliders
// ---------------------------------------------------------------------------

fn view_player_dock(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let tr = app.tr();
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);
    let dock_layout = cfg.layout.dock_layout;

    let (title, sub) = match app.current_track() {
        Some(t) => {
            let line = app
                .active_lyric_text()
                .map(str::to_string)
                .unwrap_or_else(|| t.artist.clone());
            (t.title.clone(), line)
        }
        None => (tr.ready_to_play.to_string(), "Lumify".to_string()),
    };

    let morph = app.springs.play_morph.value.clamp(0.0, 1.0);
    let play_radius = 24.0 - morph * 9.0;

    let progress_ratio = if app.duration_ms > 0 {
        (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // Pure geometric vector transport controls (NO "Önceki" / "Sonraki" text clutter!)
    let shuffle_col = if app.shuffle {
        scheme.primary
    } else {
        scheme.on_surface_variant
    };
    let repeat_col = if app.repeat != RepeatMode::Off {
        scheme.primary
    } else {
        scheme.on_surface_variant
    };
    let play_icon_col = if g > 0.55 {
        scheme.on_surface
    } else {
        scheme.on_primary
    };

    let transport_buttons = row![
        motion_button(icon_canvas(IconKind::Shuffle, 17.0, shuffle_col), scheme, g)
            .variant(ButtonVariant::Ghost {
                selected: app.shuffle,
            })
            .padding([8, 10])
            .radius(999.0)
            .on_press(Message::ToggleShuffle),
        motion_button(
            icon_canvas(IconKind::Previous, 19.0, scheme.on_surface),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding([9, 12])
        .radius(999.0)
        .morph_to(13.0)
        .prism(cfg.prism_border)
        .on_press(Message::PrevTrack),
        motion_button(
            icon_canvas(IconKind::PlayPause(morph), 20.0, play_icon_col),
            scheme,
            g,
        )
        .variant(ButtonVariant::Primary)
        .padding([11, 20])
        .radius(play_radius)
        .morph_to(14.0)
        .prism(cfg.prism_border)
        .intensity(cfg.animation_intensity)
        .on_press(Message::TogglePlayPause),
        motion_button(
            icon_canvas(IconKind::Next, 19.0, scheme.on_surface),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding([9, 12])
        .radius(999.0)
        .morph_to(13.0)
        .prism(cfg.prism_border)
        .on_press(Message::NextTrack),
        motion_button(
            icon_canvas(IconKind::Repeat(app.repeat), 17.0, repeat_col),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost {
            selected: app.repeat != RepeatMode::Off,
        })
        .padding([8, 10])
        .radius(999.0)
        .on_press(Message::CycleRepeat),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let seek_bar = row![
        text(format_duration_ms(app.position_ms))
            .size(11)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
        expanding_slider(0.0..=1.0, progress_ratio, Message::SeekToRatio, scheme, g)
            .thicknesses(4.5, 12.0, 16.0)
            .intensity(cfg.animation_intensity),
        text(format_duration_ms(app.duration_ms))
            .size(11)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let volume_bar = row![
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
        .padding([7, 8])
        .radius(999.0)
        .on_press(Message::ToggleMute),
        expanding_slider(0.0..=1.0, app.settings.volume, Message::SetVolume, scheme, g)
            .width(Length::Fixed(96.0))
            .thicknesses(4.0, 11.0, 14.5)
            .intensity(cfg.animation_intensity),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let dock_h = match dock_layout {
        DockLayout::CompactMini => 68.0,
        DockLayout::FloatingIsland | DockLayout::FullWidth => 84.0,
    } * app.springs.dock_scale.value.clamp(0.85, 1.25);

    let dock_w = match dock_layout {
        DockLayout::FullWidth => Fill,
        DockLayout::FloatingIsland => Length::Fixed((app.window_size.0 - 160.0).clamp(620.0, 1040.0)),
        DockLayout::CompactMini => Length::Fixed(640.0),
    };

    let inner_row: Element<'_, Message> = if dock_layout == DockLayout::CompactMini {
        row![
            column![
                text(title).size(13).font(font_bold).color(to_iced(scheme.on_surface)),
                text(sub).size(11).font(font).color(to_iced(scheme.primary)),
            ]
            .width(Length::Fixed(180.0)),
            transport_buttons,
            expanding_slider(0.0..=1.0, progress_ratio, Message::SeekToRatio, scheme, g)
                .thicknesses(4.0, 11.0, 15.0)
                .width(Fill),
        ]
        .spacing(14)
        .align_y(Alignment::Center)
        .into()
    } else {
        row![
            column![
                text(title).size(14).font(font_bold).color(to_iced(scheme.on_surface)),
                text(sub).size(12).font(font).color(to_iced(scheme.primary)),
            ]
            .spacing(2)
            .width(Length::Fixed(220.0)),
            column![transport_buttons, seek_bar]
                .spacing(2)
                .align_x(Alignment::Center)
                .width(Fill),
            volume_bar,
        ]
        .spacing(18)
        .align_y(Alignment::Center)
        .into()
    };

    let dock_box = container(inner_row)
        .padding([10, 22])
        .width(dock_w)
        .height(Length::Fixed(dock_h))
        .center_y(Length::Fixed(dock_h))
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));

    let layered: Element<'_, Message> = if !app.is_lite_effective() && g > 0.12 {
        let glass = shader(LiquidGlassProgram {
            corner_radius: cfg.corner_radius + 4.0,
            glass_mix: g,
            refraction: cfg.glass_refraction,
            dispersion: if cfg.prism_border { cfg.glass_dispersion } else { 0.0 },
            rim_glow: cfg.glass_rim_glow,
            opacity: cfg.glass_opacity,
            border_width: cfg.border_width,
            press_spring: app.springs.press_pulse.value.clamp(0.0, 1.0),
            time: app.shader_time,
            surface_color: scheme.surface_container_high,
            primary_color: scheme.primary,
            rim_color: match cfg.color_mode {
                ColorMode::Dark => Rgba::rgb(1.0, 1.0, 1.0),
                ColorMode::Light => Rgba::rgb(0.96, 0.98, 1.0),
            },
        })
        .width(dock_w)
        .height(Length::Fixed(dock_h));

        stack![glass, dock_box].into()
    } else {
        dock_box.into()
    };

    container(layered).center_x(Fill).into()
}
