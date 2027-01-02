use iced::widget::{
    Column, Row, Space, column, container, image, mouse_area, rich_text, row, shader, span, stack,
    text, text_input,
};
use iced::{Alignment, Background, Border, ContentFit, Element, Fill, Length};
use lumify_core::{PlaybackStatus, RepeatMode, ShuffleMode, format_duration_ms};
use lumify_theme::{ColorMode, Rgba, ThemeStyle};

use crate::shaders::{CoverBleedProgram, LiquidGlassProgram, ModalBlurProgram};
use crate::state::{LumifyApp, Message, NavTab, SettingsTab};
use crate::style::{
    input_style, is_lite_renderer, lumi_studio_font, lumify_brand_font, resolve_font,
    resolve_font_semibold, sidebar_style, surface_card_style, to_iced,
};
use crate::views::home::{view_discover, view_home, view_library};
use crate::views::studio::{view_appearance, view_settings};
use crate::widgets::{
    ButtonVariant, IconKind, blurred_lyric_scaled, expanding_slider, icon_canvas,
    karaoke_lyric_line, liquid_play_button, manga_paper_overlay, motion_button,
    sakura_petals_overlay, scroll_edge_fade, sliding_nav_pill, smooth_lyrics_viewport,
    smooth_vertical_scroll, spinning_logo, transform_box,
};

/// Smooth 3-dot wave indicator (used both while lyrics are loading AND during instrumental intros).
fn wave_dots_loader<'a>(time: f32, color: Rgba, dot_sz: f32) -> Element<'a, Message> {
    let mut dots = Row::new()
        .spacing(dot_sz * 0.75)
        .align_y(Alignment::Center);
    for idx in 0..3 {
        let phase = time * 4.6 - idx as f32 * 0.75;
        let wave = phase.sin();
        let lift = (wave * 0.5 + 0.5) * (dot_sz * 0.85);
        let alpha = (0.42 + (wave * 0.5 + 0.5) * 0.58).clamp(0.35, 1.0);
        let dot_col = color.with_alpha(alpha);
        let dot = container(Space::new().width(Length::Fixed(dot_sz)).height(Length::Fixed(dot_sz)))
            .width(Length::Fixed(dot_sz))
            .height(Length::Fixed(dot_sz))
            .style(move |_| container::Style {
                background: Some(Background::Color(to_iced(dot_col))),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
        dots = dots.push(
            container(dot)
                .padding(iced::Padding {
                    top: (dot_sz * 0.85 - lift).max(0.0),
                    right: 0.0,
                    bottom: lift.max(0.0),
                    left: 0.0,
                })
                .height(Length::Fixed(dot_sz * 2.1)),
        );
    }
    dots.into()
}

/// Renders an inactive lyric line with consistent parenthesized `(ad-lib)` styling (smaller & softer)
/// so ad-libs NEVER pop back to full size before or after a line is sung!
fn styled_inactive_lyric<'a>(
    raw: &str,
    font_size: f32,
    font: iced::Font,
    color: Rgba,
) -> Element<'a, Message> {
    let tokens = lumify_lyrics::tokenize_lyric_line(raw);
    if tokens.is_empty() || !tokens.iter().any(|t| t.is_adlib) {
        return text(raw.to_string()).size(font_size).font(font).into();
    }
    let mut spans: Vec<iced::widget::text::Span<'_, Message>> = Vec::with_capacity(tokens.len());
    for (i, tok) in tokens.into_iter().enumerate() {
        let mut s_txt = String::new();
        if i > 0 && tok.has_gap {
            s_txt.push(' ');
        }
        s_txt.push_str(&tok.text);
        if tok.is_adlib {
            spans.push(
                span(s_txt)
                    .size((font_size * 0.78).max(11.0))
                    .font(font)
                    .color(to_iced(color.with_alpha((color.a * 0.74).clamp(0.08, 0.9)))),
            );
        } else {
            spans.push(span(s_txt).size(font_size).font(font));
        }
    }
    rich_text(spans).into()
}

fn effective_glass(app: &LumifyApp) -> f32 {
    if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    }
}

pub fn view_shell(app: &LumifyApp) -> Element<'_, Message> {
    if app.mini_player_mode {
        return view_mini_player(app);
    }

    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let fs_p = app.springs.fullscreen_fade.value.clamp(0.0, 1.0);

    // Once Fullscreen Lyrics transition finishes (fs_p >= 0.985), render pure Fullscreen stage with zero extra layers!
    if app.fullscreen_lyrics && fs_p >= 0.985 {
        return view_fullscreen_lyrics(app, 1.0);
    }

    let mut root_col = Column::new().spacing(10).height(Fill).width(Fill);

    // 1. Spotify-style Top Bar (Home + Search + Discover + Quick Toggles) — ZERO top notification banner!
    root_col = root_col.push(view_top_bar(app));

    // 2. Three-Column Spotify-Style Workspace: Left Nav Rail + Center Stage + Right Lyrics/Queue Panel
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

    if app.update_modal_open || app.springs.update_modal_fade.value > 0.02 {
        layers.push(view_update_modal(app));
    }

    if app.profile_modal_open || app.springs.profile_modal_fade.value > 0.02 {
        layers.push(view_profile_modal(app));
    }

    if app.jam_modal_open || app.springs.jam_modal_fade.value > 0.02 {
        layers.push(view_jam_blend_modal(app));
    }

    if app.wrapped_modal_open || app.springs.wrapped_modal_fade.value > 0.02 {
        layers.push(view_wrapped_modal(app));
    }

    if app.playlist_picker_track.is_some() {
        layers.push(view_playlist_picker_modal(app));
    }

    // Cinematic 4-phase GPU blur-morph transition (0ms hitch!):
    //   Phase 1 (0.00 -> 0.45): Smooth full-screen blur swells over the current screen
    //   Phase 2 (0.35 -> 0.65): Blur color & texture smoothly morphs into the song's fullscreen blur
    //   Phase 3 (0.50 -> 1.00): Underlying stage swaps cleanly at peak blur, then blur smoothly clears!
    if fs_p > 0.006 {
        let base_stack: Element<'_, Message> = if layers.len() == 1 {
            layers.pop().unwrap()
        } else {
            iced::widget::Stack::with_children(layers)
                .width(Fill)
                .height(Fill)
                .into()
        };

        // Bell curve peaks smoothly at p = 0.50 (`1.0`), vanishes cleanly at p = 0.0 & p = 1.0 (`0.0`)
        let blur_bell = (fs_p * std::f32::consts::PI).sin().clamp(0.0, 1.0).powf(0.78);
        // Smooth color morph from normal app surface -> song's fullscreen palette across the peak
        let color_t = ((fs_p - 0.22) / 0.56).clamp(0.0, 1.0);
        let color_morph = color_t * color_t * (3.0 - 2.0 * color_t);

        let stage: Element<'_, Message> = if fs_p < 0.50 {
            let subtle_zoom = 1.0 - 0.025 * (fs_p / 0.50);
            transform_box(base_stack, 0.0, 0.0, subtle_zoom)
        } else {
            let reveal = ((fs_p - 0.50) / 0.50).clamp(0.0, 1.0);
            let reveal_ease = 1.0 - (1.0 - reveal).powi(3);
            transform_box(
                view_fullscreen_lyrics(app, fs_p),
                0.0,
                0.0,
                0.975 + 0.025 * reveal_ease,
            )
        };

        if blur_bell > 0.01 {
            let morph_surface = scheme
                .surface_container
                .lerp(scheme.background, color_morph);
            let morph_primary = scheme.secondary.lerp(scheme.primary, color_morph);
            let morph_secondary = scheme.surface_container_high.lerp(scheme.tertiary, color_morph);
            let blur_overlay: Element<'_, Message> = if is_lite_renderer() || app.is_lite_effective() {
                container(Space::new().width(Fill).height(Fill))
                    .width(Fill)
                    .height(Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(to_iced(
                            morph_surface.with_alpha((blur_bell * 0.94).clamp(0.0, 0.96)),
                        ))),
                        ..Default::default()
                    })
                    .into()
            } else {
                shader(ModalBlurProgram {
                    fade: blur_bell,
                    surface_color: morph_surface,
                    primary_color: morph_primary,
                    secondary_color: morph_secondary,
                    // Keep frosted layout veil without splashing full-width cover art over the right lyrics side:
                    // the real split fullscreen layout (left cover blur + right lyrics surface) emerges cleanly underneath!
                    snapshot: None,
                })
                .width(Fill)
                .height(Fill)
                .into()
            };
            return iced::widget::Stack::with_children(vec![stage, blur_overlay])
                .width(Fill)
                .height(Fill)
                .into();
        }
        return stage;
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
            text_input(
                if app
                    .spotify_access_token
                    .as_deref()
                    .is_some_and(|t| !t.trim().is_empty())
                {
                    app.l(
                        "Şarkı veya albüm ara (Spotify)",
                        "Search songs or albums (Spotify)",
                    )
                } else {
                    app.l(
                        "Şarkı veya albüm ara (YouTube Music)",
                        "Search songs or albums (YouTube Music)",
                    )
                },
                &app.search_query,
            )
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

    let mini_btn = motion_button(
        text(app.l("Mini", "Mini")).size(11).font(resolve_font_semibold(&cfg.font)),
        scheme,
        g,
    )
    .variant(ButtonVariant::Ghost { selected: false })
    .padding([7, 11])
    .radius(999.0)
    .on_press(Message::ToggleMiniPlayer);

    let profile_avatar_visual: Element<'_, Message> =
        if let Some(av_path) = &app.settings.profile.avatar_path
            && std::path::Path::new(av_path).is_file()
        {
            image(image::Handle::from_path(av_path))
                .width(Length::Fixed(32.0))
                .height(Length::Fixed(32.0))
                .border_radius(999.0)
                .content_fit(ContentFit::Cover)
                .into()
        } else {
            let initial = app
                .settings
                .profile
                .display_name
                .chars()
                .next()
                .or_else(|| app.settings.profile.username.chars().next())
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "L".to_string());
            container(
                text(initial)
                    .size(14)
                    .font(resolve_font_semibold(&cfg.font))
                    .color(to_iced(scheme.on_primary_container)),
            )
            .width(Length::Fixed(32.0))
            .height(Length::Fixed(32.0))
            .center_x(Length::Fixed(32.0))
            .center_y(Length::Fixed(32.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(to_iced(scheme.primary_container))),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        };

    let profile_btn = motion_button(profile_avatar_visual, scheme, g)
        .variant(ButtonVariant::Surface {
            selected: app.profile_modal_open,
        })
        .padding(3)
        .radius(999.0)
        .intensity(cfg.animation_intensity)
        .on_press(Message::OpenProfileModal);

    let jam_label = if let Some(j) = &app.active_jam {
        format!("● Jam · {}", j.participant_count)
    } else {
        app.l("Jam & Blend", "Jam & Blend").to_string()
    };
    let jam_btn = motion_button(
        text(jam_label)
            .size(12)
            .font(resolve_font_semibold(&cfg.font)),
        scheme,
        g,
    )
    .variant(ButtonVariant::Surface {
        selected: app.active_jam.is_some() || app.jam_modal_open,
    })
    .padding([7, 13])
    .radius(999.0)
    .intensity(cfg.animation_intensity)
    .on_press(Message::OpenJamBlendModal(0));

    let mut top_row = row![
        Space::new().width(Length::Fixed(72.0)),
        Space::new().width(Fill),
        home_btn,
        search_bar,
        Space::new().width(Fill),
        jam_btn,
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Fill);

    if app.wrapped_stats.is_november_unlocked {
        top_row = top_row.push(
            motion_button(
                text(format!("✦ Wrapped {}", app.wrapped_stats.year))
                    .size(12)
                    .font(resolve_font_semibold(&cfg.font)),
                scheme,
                g,
            )
            .variant(ButtonVariant::Primary)
            .padding([7, 13])
            .radius(999.0)
            .intensity(cfg.animation_intensity)
            .on_press(Message::OpenWrappedModal),
        );
    }

    top_row
        .push(mini_btn)
        .push(eq_btn)
        .push(lyrics_toggle)
        .push(profile_btn)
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

    // Update available badge + live % progress in the left rail!
    let mut pl_col = Column::new().spacing(6).align_x(Alignment::Center);
    if app.updating_in_progress {
        let pct = app
            .update_progress
            .load(std::sync::atomic::Ordering::Relaxed);
        pl_col = pl_col.push(
            motion_button(
                container(
                    text(format!("{pct}%"))
                        .size(11)
                        .font(resolve_font_semibold(&cfg.font))
                        .color(to_iced(scheme.on_primary)),
                )
                .width(Length::Fixed(40.0))
                .height(Length::Fixed(40.0))
                .center_x(Length::Fixed(40.0))
                .center_y(Length::Fixed(40.0)),
                scheme,
                g,
            )
            .variant(ButtonVariant::Primary)
            .padding(0)
            .radius(14.0)
            .on_press(Message::OpenUpdateModal),
        );
    } else if app.latest_release.as_ref().is_some_and(|r| r.is_newer) {
        pl_col = pl_col.push(
            motion_button(
                icon_canvas(IconKind::Download(false), 18.0, scheme.on_primary),
                scheme,
                g,
            )
            .variant(ButtonVariant::Primary)
            .padding(10)
            .radius(14.0)
            .morph_to(10.0)
            .intensity(cfg.animation_intensity)
            .on_press(Message::OpenUpdateModal),
        );
    }
    pl_col = pl_col.push(
        motion_button(
            icon_canvas(IconKind::Plus, 18.0, scheme.on_surface_variant),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding(10)
        .radius(14.0)
        .on_press(Message::SelectTab(NavTab::Library)),
    );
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
        let cov_opt = pl.cover_path.clone().or_else(|| {
            pl.track_ids
                .iter()
                .find_map(|tid| app.tracks.iter().find(|t| &t.id == tid)?.cover_path.clone())
        });
        let has_cov = cov_opt.is_some();
        let item_visual: Element<'_, Message> = if let Some(cpath) = cov_opt {
            image(image::Handle::from_path(cpath))
                .width(Length::Fixed(34.0))
                .height(Length::Fixed(34.0))
                .border_radius(9.0)
                .content_fit(ContentFit::Cover)
                .into()
        } else {
            icon_canvas(
                IconKind::Playlist,
                18.0,
                if sel {
                    scheme.primary
                } else {
                    scheme.on_surface_variant
                },
            )
        };
        pl_col = pl_col.push(
            motion_button(item_visual, scheme, g)
                .variant(ButtonVariant::Ghost { selected: sel })
                .padding(if has_cov { 4 } else { 8 })
                .radius(12.0)
                .intensity(cfg.animation_intensity)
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
    .clip(true)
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

    let scroll_area = smooth_vertical_scroll(
        container(page)
            .padding(iced::Padding {
                top: 38.0,
                right: 20.0,
                bottom: 58.0,
                left: 20.0,
            })
            .width(Fill),
        cfg.smooth_scrolling,
    );

    // Tall, lush progressive top & bottom frosted edge blur/fade matching container's rounded corners!
    let is_manga = cfg.style == ThemeStyle::MangaPaper;
    let corner_r = if is_manga { 6.0 } else { cfg.corner_radius };
    let (fade_color, fade_strength, top_h, bot_h) = if g > 0.25 {
        (
            scheme.surface_container.lerp(scheme.primary_container, 0.22),
            0.78,
            62.0,
            70.0,
        )
    } else {
        (scheme.surface_container, 0.98, 64.0, 72.0)
    };
    let edge_fade = scroll_edge_fade(fade_color, top_h, bot_h, fade_strength, corner_r);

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
// Right Collapsible Now-Playing Panel (Synced Lyrics + Queue View Switcher!)
// ---------------------------------------------------------------------------

fn view_right_lyrics_panel(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);
    let lyrics_font = resolve_font(&cfg.lyrics_font);
    let lyrics_font_bold = resolve_font_semibold(&cfg.lyrics_font);

    let panel_w = 324.0_f32;
    let current = app.current_track();

    // Clean floating close button at top-right of the full-bleed cover (Queue panel removed!)
    let mode_tabs = row![
        Space::new().width(Fill),
        motion_button(
            icon_canvas(IconKind::Close, 13.0, scheme.on_surface),
            scheme,
            g,
        )
        .variant(ButtonVariant::Surface { selected: false })
        .padding(7)
        .radius(999.0)
        .morph_to(10.0)
        .intensity(cfg.animation_intensity)
        .on_press(Message::ToggleLyricsPanel),
    ]
    .align_y(Alignment::Center);

    // FULL-BLEED TOP ALBUM COVER HERO (exact 1:1 width match = 324x324, ZERO overhang in GPU or Lite!)
    let hero_h = panel_w;
    let is_manga = cfg.style == ThemeStyle::MangaPaper;
    let panel_corner_r = if is_manga { 6.0 } else { cfg.corner_radius + 2.0 };
    let panel_bg_alpha = if is_manga {
        0.97
    } else {
        0.92 + (cfg.glass_opacity.clamp(0.12, 0.58) - 0.92) * g
    };

    let (title_txt, artist_txt, track_id_opt) = match current {
        Some(t) => (t.title.as_str(), t.artist.as_str(), Some(t.id.clone())),
        None => (app.l("Şarkı seç", "Select a track"), "Lumify", None),
    };
    let liked = track_id_opt
        .as_deref()
        .is_some_and(|id| app.is_liked(id));

    let hero_bg: Element<'_, Message> = if !is_lite_renderer() && !app.is_lite_effective() {
        // Real 16-tap GPU Gaussian bottom blur + seamless color bleed into panel surface!
        shader(CoverBleedProgram {
            corner_radius: panel_corner_r,
            surface_color: scheme.surface_container_low.with_alpha(panel_bg_alpha),
            primary_color: scheme.primary,
            secondary_color: scheme.secondary,
            cover: app.active_cover_texture.clone(),
        })
        .width(Fill)
        .height(Length::Fixed(hero_h))
        .into()
    } else if let Some(track) = current
        && let Some(path) = &track.cover_path
    {
        // Ultra-Lite mode: full-bleed top cover + smooth multi-stop bottom color bleed gradient
        let bleed_grad = container(Space::new().width(Fill).height(Length::Fixed(hero_h)))
            .width(Fill)
            .height(Length::Fixed(hero_h))
            .style(move |_| container::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
                        .add_stop(0.0, to_iced(scheme.surface_container_low.with_alpha(0.24)))
                        .add_stop(0.42, iced::Color::TRANSPARENT)
                        .add_stop(0.70, to_iced(scheme.surface_container_low.with_alpha(0.78)))
                        .add_stop(0.88, to_iced(scheme.surface_container_low))
                        .add_stop(1.0, to_iced(scheme.surface_container_low)),
                ))),
                ..Default::default()
            });
        stack![
            container(
                image(image::Handle::from_path(path))
                    .width(Fill)
                    .height(Length::Fixed(hero_h))
                    .content_fit(ContentFit::Cover),
            )
            .width(Fill)
            .height(Length::Fixed(hero_h))
            .clip(true),
            bleed_grad,
        ]
        .width(Fill)
        .height(Length::Fixed(hero_h))
        .into()
    } else {
        container(
            column![
                text("Lumify")
                    .size(44)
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
        .height(Length::Fixed(hero_h))
        .center_x(Fill)
        .center_y(Length::Fixed(hero_h))
        .style(move |_| container::Style {
            background: Some(Background::Gradient(iced::Gradient::Linear(
                iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
                    .add_stop(0.0, to_iced(scheme.primary_container.with_alpha(0.65)))
                    .add_stop(1.0, to_iced(scheme.surface_container_low)),
            ))),
            ..Default::default()
        })
        .into()
    };

    let hero_bg_clickable: Element<'_, Message> = mouse_area(hero_bg)
        .on_press(Message::ToggleFullscreenLyrics)
        .interaction(iced::mouse::Interaction::Pointer)
        .into();

    let track_meta_inner = column![
        text(title_txt)
            .size(17)
            .font(font_bold)
            .color(to_iced(scheme.on_surface)),
        text(artist_txt)
            .size(13)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
    ]
    .spacing(2)
    .width(Fill);
    let can_open_album_or_playlist = app.active_playlist_id.is_some()
        || current.is_some_and(|t| !t.album.trim().is_empty());
    let track_meta_clickable: Element<'_, Message> = if can_open_album_or_playlist {
        mouse_area(track_meta_inner)
            .on_press(Message::OpenActivePlaylist)
            .interaction(iced::mouse::Interaction::Pointer)
            .into()
    } else if current.is_some() {
        mouse_area(track_meta_inner)
            .on_press(Message::ToggleFullscreenLyrics)
            .interaction(iced::mouse::Interaction::Pointer)
            .into()
    } else {
        track_meta_inner.into()
    };

    let track_meta = row![
        track_meta_clickable,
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
                .intensity(cfg.animation_intensity)
                .on_press(Message::ToggleLike(tid)),
            )
        } else {
            Element::from(Space::new().width(Length::Fixed(1.0)))
        }
    ]
    .align_y(Alignment::Center)
    .spacing(8);

    // Overlay floating tabs at top + title/artist melting smoothly over the lower blurred color bleed!
    let hero_overlay = container(
        column![
            mode_tabs,
            Space::new().height(Fill),
            track_meta,
        ]
        .width(Fill)
        .height(Fill),
    )
    .padding(iced::Padding {
        top: 12.0,
        right: 14.0,
        bottom: 10.0,
        left: 14.0,
    })
    .width(Fill)
    .height(Length::Fixed(hero_h));

    let full_bleed_hero = stack![hero_bg_clickable, hero_overlay]
        .width(Fill)
        .height(Length::Fixed(hero_h));

    // Lyrics controls bar: Translate + Independent Font cycler + Fullscreen expand
    let lyrics_toolbar = row![
        text(app.l("Şarkı Sözleri", "Lyrics"))
            .size(12)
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
                    app.l("Çeviri Açık", "Translated")
                } else {
                    app.l("Çevir", "Translate")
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
        .morph_to(12.0)
        .intensity(cfg.animation_intensity)
        .on_press(Message::ToggleLyricsTranslate),
        motion_button(text("Aa").size(12).font(lyrics_font_bold), scheme, g)
            .variant(ButtonVariant::Surface { selected: false })
            .padding([5, 10])
            .radius(999.0)
            .morph_to(12.0)
            .intensity(cfg.animation_intensity)
            .on_press(Message::CycleLyricsFont),
        motion_button(
            icon_canvas(IconKind::Expand, 14.0, scheme.on_surface_variant),
            scheme,
            g,
        )
        .variant(ButtonVariant::Surface { selected: false })
        .padding([6, 8])
        .radius(999.0)
        .morph_to(12.0)
        .intensity(cfg.animation_intensity)
        .on_press(Message::ToggleFullscreenLyrics),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    // Single-line auto-fit karaoke lines + continuous 0.45s anticipatory cursor glide + intro wait!
    let lyric_t = app.effective_lyric_time_sec();
    let lyric_rate = app.lyrics_rate;
    let cursor_v = app.lyrics_cursor_value().unwrap_or(-1.0);
    let reveal = app.springs.lyrics_reveal.value.clamp(0.0, 1.0);
    let total_dur_sec = (app.duration_ms as f32 / 1000.0).max(lyric_t + 4.0);
    let mut lyrics_col = Column::new().spacing(12).width(Fill).padding([76, 10]);

    if app.lyrics.is_empty() {
        if app.lyrics_loading {
            lyrics_col = lyrics_col.push(
                container(wave_dots_loader(app.shader_time, scheme.primary, 8.0))
                    .padding([16, 4]),
            );
        } else {
            lyrics_col = lyrics_col.push(
                text(app.tr().no_lyrics_yet)
                    .size(13)
                    .font(lyrics_font)
                    .color(to_iced(scheme.on_surface_variant)),
            );
        }
    } else {
        if app.active_lyric_index.is_none() && cursor_v < -0.05 {
            lyrics_col = lyrics_col.push(
                container(wave_dots_loader(app.shader_time, scheme.primary.with_alpha(0.85), 7.0))
                    .padding([2, 2]),
            );
        }
        for (i, line) in app.lyrics.iter().enumerate() {
            let focus = app.lyric_focus_at(i).clamp(0.0, 1.0);
            let cursor_dist = i as f32 - cursor_v;
            let smooth_dist = cursor_dist.abs();

            // Continuous smooth curve for alpha & blur + soft blur-in reveal on newly loaded lyrics!
            let base_alpha = ((0.98 - smooth_dist * 0.24).clamp(0.24, 0.98) * reveal).clamp(0.04, 1.0);
            let base_blur = if !app.settings.lyrics_blur_inactive {
                (1.0 - reveal) * 2.0
            } else {
                ((smooth_dist - 1.0).max(0.0) * 0.72).clamp(0.0, 1.50) + (1.0 - reveal) * 2.2
            };
            let blur_r = base_blur * (1.0 - focus);
            let target_ratio = if app.duration_ms > 0 {
                (line.timestamp_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };

            // CONSTANT headroom (18.0px) + CONSTANT font size (15.5px) on BOTH active & inactive lines:
            // Keep KaraokeLyricLine for nearby lines (`smooth_dist < 1.85`) -> ZERO horizontal shrink/snap!
            let vocals_started = app.active_lyric_index.is_some() || cursor_v > -0.55;
            let is_wave_approaching = vocals_started && cursor_dist > -0.02 && cursor_dist < 0.92;
            let rendered_line: Element<'_, Message> = if focus > 0.005 || is_wave_approaching || (vocals_started && smooth_dist < 1.85) {
                let start_sec = line.timestamp_ms as f32 / 1000.0;
                let next_sec = app
                    .lyrics
                    .get(i + 1)
                    .map(|n| n.timestamp_ms as f32 / 1000.0)
                    .unwrap_or_else(|| total_dur_sec.max(start_sec + 4.0));
                let active_dim = 0.46 + (1.0 - focus) * 0.24;
                let dim_alpha = base_alpha + (active_dim - base_alpha) * focus;
                let dim_col = scheme.on_surface.with_alpha(dim_alpha.clamp(0.10, 0.98));
                let lit_col = scheme.primary.lerp(scheme.on_surface, 0.14).with_alpha(reveal);

                let mut item_col = Column::new().spacing(4).width(Fill);
                item_col = item_col.push(karaoke_lyric_line(
                    line,
                    next_sec,
                    lyric_rate,
                    lyric_t,
                    focus,
                    cursor_dist,
                    15.5,
                    lyrics_font_bold,
                    18.0,
                    dim_col,
                    lit_col,
                    scheme.primary,
                    scheme.tertiary,
                    scheme.background,
                ));
                if app.settings.lyrics_translate_enabled
                    && let Some(tr_line) = app.translated_lyrics.get(i)
                    && !tr_line.is_empty()
                    && tr_line != &line.text
                {
                    item_col = item_col.push(
                        text(tr_line)
                            .size(12)
                            .font(lyrics_font)
                            .color(to_iced(scheme.on_surface_variant.with_alpha(0.85 * reveal))),
                    );
                }
                container(item_col).padding([0, 4]).width(Fill).into()
            } else {
                let line_color = scheme.on_surface.with_alpha(base_alpha);
                let mut item_col = Column::new().spacing(2);
                item_col = item_col.push(styled_inactive_lyric(&line.text, 15.5, lyrics_font_bold, line_color));
                if app.settings.lyrics_translate_enabled
                    && let Some(tr_line) = app.translated_lyrics.get(i)
                    && !tr_line.is_empty()
                    && tr_line != &line.text
                {
                    item_col = item_col.push(text(tr_line).size(12).font(lyrics_font));
                }
                blurred_lyric_scaled(
                    container(item_col)
                        .padding(iced::Padding {
                            top: 18.0,
                            right: 4.0,
                            bottom: 6.0,
                            left: 4.0,
                        })
                        .width(Fill),
                    line_color,
                    blur_r,
                    1.0,
                )
            };

            lyrics_col = lyrics_col.push(
                mouse_area(rendered_line).on_press(Message::SeekToRatio(target_ratio)),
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
            smooth_lyrics_viewport(lyrics_col, app.lyrics_cursor_value()),
            scroll_edge_fade(
                lyrics_fade_col,
                46.0,
                52.0,
                if g > 0.25 { 0.68 } else { 0.96 },
                14.0,
            ),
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
            full_bleed_hero,
            container(
                column![lyrics_toolbar, lyrics_box]
                    .spacing(10)
                    .height(Fill)
                    .width(Fill),
            )
            .padding(iced::Padding {
                top: 4.0,
                right: 14.0,
                bottom: 14.0,
                left: 14.0,
            })
            .width(Fill)
            .height(Fill),
        ]
        .spacing(0)
        .height(Fill)
        .width(Fill),
    )
    .padding(0)
    .width(Length::Fixed(panel_w))
    .height(Fill)
    .clip(true)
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
        None => ("Lumify", app.l("Dinlemeye hazır", "Ready to play"), None, None),
    };

    let mini_thumb: Element<'_, Message> = if let Some(path) = cover_path {
        image(image::Handle::from_path(path))
            .width(Length::Fixed(48.0))
            .height(Length::Fixed(48.0))
            .border_radius(10.0)
            .content_fit(ContentFit::Cover)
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

    let now_playing_info = row![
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
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let can_open_from_bar = app.active_playlist_id.is_some()
        || app
            .current_track()
            .is_some_and(|t| !t.album.trim().is_empty());
    let now_playing_clickable: Element<'_, Message> = if can_open_from_bar {
        mouse_area(now_playing_info)
            .on_press(Message::OpenActivePlaylist)
            .interaction(iced::mouse::Interaction::Pointer)
            .into()
    } else {
        now_playing_info.into()
    };

    let left_now = row![
        now_playing_clickable,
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

    // Center transport controls: Exact Spotify silhouette (S-curved Shuffle + dot, Prev, Circular Play/Pause, Next, Rounded-Loop Repeat + dot!)
    let transport = row![
        motion_button(
            icon_canvas(
                IconKind::Shuffle(app.shuffle_mode),
                20.0,
                if app.shuffle_mode != ShuffleMode::Off {
                    scheme.primary
                } else {
                    scheme.on_surface_variant
                },
            ),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding(7)
        .radius(999.0)
        .intensity(cfg.animation_intensity)
        .on_press(Message::ToggleShuffle),
        motion_button(
            icon_canvas(IconKind::Previous, 20.0, scheme.on_surface),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding(8)
        .radius(999.0)
        .intensity(cfg.animation_intensity)
        .on_press(Message::PrevTrack),
        liquid_play_button(
            app.springs.play_morph.value,
            app.playback_status == PlaybackStatus::Buffering || app.resolving_track_id.is_some(),
            app.shader_time,
            46.0,
            scheme.primary,
            scheme.tertiary,
            scheme.on_primary,
            Message::TogglePlayPause,
        ),
        motion_button(
            icon_canvas(IconKind::Next, 20.0, scheme.on_surface),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding(8)
        .radius(999.0)
        .intensity(cfg.animation_intensity)
        .on_press(Message::NextTrack),
        motion_button(
            icon_canvas(
                IconKind::Repeat(app.repeat),
                20.0,
                if app.repeat != RepeatMode::Off {
                    scheme.primary
                } else {
                    scheme.on_surface_variant
                },
            ),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding(7)
        .radius(999.0)
        .intensity(cfg.animation_intensity)
        .on_press(Message::CycleRepeat),
    ]
    .spacing(12)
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
        Space::new().width(Fill),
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
        .intensity(cfg.animation_intensity)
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
        .width(Length::Fixed(116.0)),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Length::Fixed(186.0));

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
// Fullscreen Synced Lyrics Mode (Living Split Cover Blur + Inline Cover Size Editor)
// ---------------------------------------------------------------------------

fn view_fullscreen_lyrics(app: &LumifyApp, fs_progress: f32) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let fade = fs_progress.clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - fade).powi(3);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);
    let lyrics_font = resolve_font(&cfg.lyrics_font);
    let lyrics_font_bold = resolve_font_semibold(&cfg.lyrics_font);

    let current = app.current_track();
    // Clamp cover size cleanly so left column NEVER squishes on narrower windows!
    let max_cover = (app.window_size.0 * 0.34).clamp(220.0, 440.0);
    let cover_sz = app.fullscreen_cover_size.clamp(200.0, max_cover);

    // Guaranteed mode-locked crisp contrast on the left stage:
    // Because `backdrop.wgsl` strictly keeps Dark Mode moody dark and Light Mode airy frosted pastel,
    // white ink in Dark Mode and deep ink in Light Mode ALWAYS have >=7:1 legibility on ANY cover art!
    let left_fg = match cfg.color_mode {
        ColorMode::Dark => Rgba::rgb(0.97, 0.97, 0.99),
        ColorMode::Light => Rgba::rgb(0.09, 0.08, 0.11),
    };
    let left_fg_muted = left_fg.with_alpha(0.76);

    let fs_viz_label = match app.fs_viz_mode % 4 {
        0 => app.l("Efekt: 3-Bant Perde", "Effect: 3-Band Curtain"),
        1 => app.l("Efekt: Spektrum", "Effect: Spectrum"),
        2 => app.l("Efekt: Aurora Dalga", "Effect: Aurora Wave"),
        _ => app.l("Efekt: Sakin", "Effect: Calm"),
    };

    // Floating top bar — EVERY button animated with spring scale, morph & crisp Light/Dark hover!
    let top_bar = row![
        motion_button(
            row![
                icon_canvas(IconKind::Back, 16.0, scheme.on_surface),
                text(app.l("Geri", "Back")).size(13).font(font_bold),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            scheme,
            g.max(0.45),
        )
        .variant(ButtonVariant::Surface { selected: false })
        .padding([8, 16])
        .radius(999.0)
        .morph_to(14.0)
        .prism(cfg.prism_border)
        .intensity(cfg.animation_intensity)
        .on_press(Message::ToggleFullscreenLyrics),
        Space::new().width(Fill),
        motion_button(text(fs_viz_label).size(12).font(font_bold), scheme, g.max(0.45))
            .variant(ButtonVariant::Surface { selected: false })
            .padding([8, 14])
            .radius(999.0)
            .morph_to(14.0)
            .prism(cfg.prism_border)
            .intensity(cfg.animation_intensity)
            .on_press(Message::CycleFsVizMode),
        motion_button(
            text(format!(
                "{}: {:.1}x",
                app.l("Güç", "Strength"),
                app.settings.fullscreen_effect_strength
            ))
            .size(12)
            .font(font_bold),
            scheme,
            g.max(0.45),
        )
        .variant(ButtonVariant::Surface { selected: false })
        .padding([8, 14])
        .radius(999.0)
        .morph_to(14.0)
        .prism(cfg.prism_border)
        .intensity(cfg.animation_intensity)
        .on_press(Message::CycleFsEffectStrength),
        motion_button(
            text(format!(
                "{}{}",
                app.l("Senkron", "Sync"),
                if app.current_track_offset_ms() != 0 {
                    format!(" ({:+}ms)", app.current_track_offset_ms())
                } else {
                    String::new()
                }
            ))
            .size(12)
            .font(font_bold),
            scheme,
            g.max(0.45),
        )
        .variant(ButtonVariant::Surface {
            selected: app.fullscreen_sync_open || app.current_track_offset_ms() != 0,
        })
        .padding([8, 14])
        .radius(999.0)
        .morph_to(14.0)
        .prism(cfg.prism_border)
        .intensity(cfg.animation_intensity)
        .on_press(Message::ToggleFullscreenSyncPanel),
        motion_button(
            text(if app.fullscreen_editor_open {
                app.l("Kapak Boyutu: Açık", "Cover Size: On")
            } else {
                app.l("Kapak Boyutu", "Cover Size")
            })
            .size(12)
            .font(font_bold),
            scheme,
            g.max(0.45),
        )
        .variant(ButtonVariant::Surface {
            selected: app.fullscreen_editor_open,
        })
        .padding([8, 14])
        .radius(999.0)
        .morph_to(14.0)
        .prism(cfg.prism_border)
        .intensity(cfg.animation_intensity)
        .on_press(Message::ToggleFullscreenEditor),
        motion_button(
            row![
                icon_canvas(
                    IconKind::Translate,
                    15.0,
                    if app.settings.lyrics_translate_enabled {
                        scheme.on_primary
                    } else {
                        scheme.on_surface
                    }
                ),
                text(if app.translating_lyrics {
                    app.l("Çevriliyor...", "Translating...")
                } else if app.settings.lyrics_translate_enabled {
                    app.l("Çeviri Açık", "Translated")
                } else {
                    app.l("Çevir", "Translate")
                })
                .size(12)
                .font(font_bold),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            scheme,
            g.max(0.45),
        )
        .variant(if app.settings.lyrics_translate_enabled {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Surface { selected: false }
        })
        .padding([8, 14])
        .radius(999.0)
        .morph_to(14.0)
        .prism(cfg.prism_border)
        .intensity(cfg.animation_intensity)
        .on_press(Message::ToggleLyricsTranslate),
        motion_button(
            text("Aa").size(13).font(lyrics_font_bold),
            scheme,
            g.max(0.45),
        )
        .variant(ButtonVariant::Surface { selected: false })
        .padding([8, 14])
        .radius(999.0)
        .morph_to(14.0)
        .prism(cfg.prism_border)
        .intensity(cfg.animation_intensity)
        .on_press(Message::CycleLyricsFont),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Fill);

    // Left column: TRUE rounded-square cover art (native GPU border_radius = 24px!)
    let cover_widget: Element<'_, Message> = if let Some(track) = current
        && let Some(path) = &track.cover_path
    {
        let cov_rad = (cover_sz * 0.14).clamp(22.0, 44.0);
        container(
            image(image::Handle::from_path(path))
                .width(Length::Fixed(cover_sz))
                .height(Length::Fixed(cover_sz))
                .border_radius(cov_rad)
                .content_fit(ContentFit::Cover),
        )
        .width(Length::Fixed(cover_sz))
        .height(Length::Fixed(cover_sz))
        .style(move |_| container::Style {
            border: Border {
                radius: cov_rad.into(),
                color: iced::Color::TRANSPARENT,
                width: 0.0,
            },
            shadow: if is_lite_renderer() {
                iced::Shadow::default()
            } else {
                iced::Shadow {
                    color: iced::Color::from_rgba(0.0, 0.0, 0.0, 0.34),
                    offset: iced::Vector::new(0.0, 14.0),
                    blur_radius: 34.0,
                }
            },
            ..Default::default()
        })
        .into()
    } else {
        container(
            column![
                text("Lumify")
                    .size(56)
                    .font(lumify_brand_font())
                    .color(to_iced(scheme.primary)),
                text("Lumi Studio")
                    .size(14)
                    .font(lumi_studio_font())
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )
        .width(Length::Fixed(cover_sz))
        .height(Length::Fixed(cover_sz))
        .center_x(Length::Fixed(cover_sz))
        .center_y(Length::Fixed(cover_sz))
        .style(move |_| surface_card_style(scheme, cfg, g.max(0.4), true, app.is_lite_effective()))
        .into()
    };

    let (title_txt, artist_txt) = match current {
        Some(t) => (t.title.as_str(), t.artist.as_str()),
        None => ("Lumify", app.l("Dinlemeye hazır", "Ready to play")),
    };

    let progress_ratio = if app.duration_ms > 0 {
        (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // Subtle focus-settle on the album cover as the full-screen blur clears
    let cover_scale = 0.96 + 0.04 * ease;
    let animated_cover = transform_box(cover_widget, 0.0, 0.0, cover_scale);

    let mut left_stack = column![
        animated_cover,
        Space::new().height(Length::Fixed(14.0)),
        container(
            text(title_txt)
                .size(22)
                .font(font_bold)
                .align_x(Alignment::Center)
                .color(to_iced(left_fg)),
        )
        .max_width(cover_sz + 32.0)
        .center_x(Length::Shrink),
        container(
            text(artist_txt)
                .size(14)
                .font(font)
                .align_x(Alignment::Center)
                .color(to_iced(left_fg_muted)),
        )
        .max_width(cover_sz + 32.0)
        .center_x(Length::Shrink),
        Space::new().height(Length::Fixed(8.0)),
        row![
            text(format_duration_ms(app.position_ms))
                .size(11)
                .font(font)
                .color(to_iced(left_fg_muted)),
            expanding_slider(0.0..=1.0, progress_ratio, Message::SeekToRatio, scheme, g)
                .thicknesses(5.0, 12.0, 15.0)
                .intensity(cfg.animation_intensity)
                .width(Length::Fixed(cover_sz.max(240.0) - 74.0)),
            text(format_duration_ms(app.duration_ms))
                .size(11)
                .font(font)
                .color(to_iced(left_fg_muted)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        row![
            motion_button(
                icon_canvas(IconKind::Previous, 22.0, left_fg),
                scheme,
                g.max(0.4),
            )
            .variant(ButtonVariant::Ghost { selected: false })
            .padding(10)
            .radius(999.0)
            .intensity(cfg.animation_intensity)
            .on_press(Message::PrevTrack),
            liquid_play_button(
                app.springs.play_morph.value,
                app.playback_status == PlaybackStatus::Buffering
                    || app.resolving_track_id.is_some(),
                app.shader_time,
                54.0,
                scheme.primary,
                scheme.tertiary,
                scheme.on_primary,
                Message::TogglePlayPause,
            ),
            motion_button(
                icon_canvas(IconKind::Next, 22.0, left_fg),
                scheme,
                g.max(0.4),
            )
            .variant(ButtonVariant::Ghost { selected: false })
            .padding(10)
            .radius(999.0)
            .intensity(cfg.animation_intensity)
            .on_press(Message::NextTrack),
        ]
        .spacing(16)
        .align_y(Alignment::Center),
    ]
    .spacing(6)
    .align_x(Alignment::Center);

    if app.fullscreen_editor_open {
        left_stack = left_stack.push(
            container(
                row![
                    text(format!("Kapak: {:.0}px", cover_sz))
                        .size(12)
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface)),
                    expanding_slider(
                        200.0..=440.0,
                        cover_sz,
                        Message::SetFullscreenCoverSize,
                        scheme,
                        g,
                    )
                    .thicknesses(5.0, 12.0, 15.0)
                    .intensity(cfg.animation_intensity)
                    .width(Length::Fixed(180.0)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding([8, 16])
            .style(move |_| surface_card_style(scheme, cfg, g.max(0.5), true, app.is_lite_effective())),
        );
    }

    // Align left pane width cleanly with `backdrop.wgsl`'s 0.44 split boundary so right lyrics
    // ALWAYS sit 100% over pure Light/Dark surface color (NEVER overlapping a dark album cover)!
    let left_col_w = (app.window_size.0 * 0.42).max(cover_sz + 64.0).min(app.window_size.0 * 0.48);
    let left_pane = container(left_stack)
        .padding([16, 24])
        .width(Length::Fixed(left_col_w))
        .height(Fill)
        .center_x(Length::Fixed(left_col_w))
        .center_y(Fill);

    // Right column: single-line auto-fit karaoke lines + intro wait + 3-dot wave loader + fine sync!
    let lyric_t = app.effective_lyric_time_sec();
    let lyric_rate = app.lyrics_rate;
    let cursor_v = app.lyrics_cursor_value().unwrap_or(-1.0);
    let reveal = app.springs.lyrics_reveal.value.clamp(0.0, 1.0);
    let total_dur_sec = (app.duration_ms as f32 / 1000.0).max(lyric_t + 4.0);
    let mut fs_lyrics_col = Column::new()
        .spacing(8)
        .width(Fill)
        .padding([120, 36])
        .align_x(Alignment::Start);

    // Pinned Fine Sync bar (sits fixed directly under top_bar, NEVER scrolls off-screen!)
    let pinned_sync_row: Option<Element<'_, Message>> = if app.fullscreen_sync_open {
        let cur_off = app.current_track_offset_ms();
        let sync_bar = container(
            row![
                text(app.l("Hassas Senkron:", "Fine Sync:"))
                    .size(12)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface_variant)),
                motion_button(text("-500ms").size(12).font(font_bold), scheme, g)
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([5, 10])
                    .radius(999.0)
                    .on_press(Message::NudgeTrackLyricsOffset(-500)),
                motion_button(text("-100ms").size(12).font(font_bold), scheme, g)
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([5, 10])
                    .radius(999.0)
                    .on_press(Message::NudgeTrackLyricsOffset(-100)),
                motion_button(
                    text(format!("{cur_off:+}ms")).size(12).font(font_bold),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Primary)
                .padding([5, 12])
                .radius(999.0)
                .on_press(Message::ResetTrackLyricsOffset),
                motion_button(text("+100ms").size(12).font(font_bold), scheme, g)
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([5, 10])
                    .radius(999.0)
                    .on_press(Message::NudgeTrackLyricsOffset(100)),
                motion_button(text("+500ms").size(12).font(font_bold), scheme, g)
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([5, 10])
                    .radius(999.0)
                    .on_press(Message::NudgeTrackLyricsOffset(500)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([7, 14])
        .style(move |_| surface_card_style(scheme, cfg, g.max(0.45), true, app.is_lite_effective()));
        Some(row![Space::new().width(Fill), sync_bar].width(Fill).into())
    } else {
        None
    };

    if app.lyrics.is_empty() {
        if app.lyrics_loading {
            fs_lyrics_col = fs_lyrics_col.push(
                container(wave_dots_loader(app.shader_time, scheme.primary, 11.0))
                    .padding([24, 6]),
            );
        } else {
            fs_lyrics_col = fs_lyrics_col.push(
                text(app.tr().no_lyrics_yet)
                    .size(20)
                    .font(lyrics_font)
                    .color(to_iced(scheme.on_surface_variant)),
            );
        }
    } else {
        if app.active_lyric_index.is_none() && cursor_v < -0.05 {
            fs_lyrics_col = fs_lyrics_col.push(
                container(wave_dots_loader(app.shader_time, scheme.primary.with_alpha(0.88), 10.0))
                    .padding([4, 4]),
            );
        }
        for (i, line) in app.lyrics.iter().enumerate() {
            let focus = app.lyric_focus_at(i).clamp(0.0, 1.0);
            let cursor_dist = i as f32 - cursor_v;
            let smooth_dist = cursor_dist.abs();

            // Continuous smooth distance alpha & blur + soft blur-in reveal on newly loaded lyrics!
            let base_alpha = ((1.0 - smooth_dist * 0.25).clamp(0.11, 1.0) * reveal).clamp(0.03, 1.0);
            let base_blur = if !app.settings.lyrics_blur_inactive {
                (1.0 - reveal) * 2.4
            } else {
                ((smooth_dist - 1.0).max(0.0) * 0.78).clamp(0.0, 2.0) + (1.0 - reveal) * 2.6
            };
            let blur_r = base_blur * (1.0 - focus);
            let target_ratio = if app.duration_ms > 0 {
                (line.timestamp_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };

            let vocals_started = app.active_lyric_index.is_some() || cursor_v > -0.55;
            let is_wave_approaching = vocals_started && cursor_dist > -0.02 && cursor_dist < 0.92;
            // Keep KaraokeLyricLine for nearby lines (`smooth_dist < 1.85`) so exiting lines NEVER shrink/snap!
            let rendered: Element<'_, Message> = if focus > 0.005 || is_wave_approaching || (vocals_started && smooth_dist < 1.85) {
                let start_sec = line.timestamp_ms as f32 / 1000.0;
                let next_sec = app
                    .lyrics
                    .get(i + 1)
                    .map(|n| n.timestamp_ms as f32 / 1000.0)
                    .unwrap_or_else(|| total_dur_sec.max(start_sec + 4.0));
                let active_dim = 0.42 + (1.0 - focus) * 0.28;
                let dim_alpha = base_alpha + (active_dim - base_alpha) * focus;
                let dim_col = scheme.on_surface.with_alpha(dim_alpha.clamp(0.08, 1.0));
                let lit_col = scheme.primary.lerp(scheme.on_surface, 0.16).with_alpha(reveal);

                let mut block = Column::new().spacing(6).width(Fill);
                block = block.push(karaoke_lyric_line(
                    line,
                    next_sec,
                    lyric_rate,
                    lyric_t,
                    focus,
                    cursor_dist,
                    23.0,
                    lyrics_font_bold,
                    18.0,
                    dim_col,
                    lit_col,
                    scheme.primary,
                    scheme.tertiary,
                    scheme.background,
                ));
                if app.settings.lyrics_translate_enabled
                    && let Some(tr_line) = app.translated_lyrics.get(i)
                    && !tr_line.is_empty()
                    && tr_line != &line.text
                {
                    block = block.push(
                        text(tr_line)
                            .size(15)
                            .font(lyrics_font)
                            .color(to_iced(scheme.on_surface_variant.with_alpha(0.88 * reveal))),
                    );
                }
                block.into()
            } else {
                let line_col = scheme.on_surface.with_alpha(base_alpha);
                let mut block = Column::new().spacing(4);
                block = block.push(styled_inactive_lyric(&line.text, 23.0, lyrics_font_bold, line_col));
                if app.settings.lyrics_translate_enabled
                    && let Some(tr_line) = app.translated_lyrics.get(i)
                    && !tr_line.is_empty()
                    && tr_line != &line.text
                {
                    block = block.push(text(tr_line).size(15).font(lyrics_font));
                }
                blurred_lyric_scaled(
                    container(block)
                        .padding(iced::Padding {
                            top: 18.0,
                            right: 0.0,
                            bottom: 2.0,
                            left: 0.0,
                        })
                        .width(Fill),
                    line_col,
                    blur_r,
                    1.0,
                )
            };

            fs_lyrics_col = fs_lyrics_col.push(
                mouse_area(rendered).on_press(Message::SeekToRatio(target_ratio)),
            );
        }
    }

    // NO ScrollEdgeFade painted black/white bars in Fullscreen Lyrics! Per-line alpha melts cleanly over any backdrop!
    let right_pane = transform_box(
        container(smooth_lyrics_viewport(fs_lyrics_col, app.lyrics_cursor_value()))
            .width(Fill)
            .height(Fill)
            .center_y(Fill),
        (1.0 - ease) * 44.0,
        0.0,
        0.97 + 0.03 * ease,
    );

    let mut fs_root = Column::new().spacing(10).width(Fill).height(Fill);
    fs_root = fs_root.push(top_bar);
    if let Some(sync_row) = pinned_sync_row {
        fs_root = fs_root.push(sync_row);
    }
    fs_root = fs_root.push(
        row![left_pane, right_pane]
            .spacing(16)
            .width(Fill)
            .height(Fill)
            .align_y(Alignment::Center),
    );

    container(fs_root)
        .padding([20, 28])
        .width(Fill)
        .height(Fill)
        .into()
}

// ---------------------------------------------------------------------------
// Playlist Picker & Play-Next ("Sıraya Ekle") Modal
// ---------------------------------------------------------------------------

fn view_playlist_picker_modal(app: &LumifyApp) -> Element<'_, Message> {
    let Some(track) = &app.playlist_picker_track else {
        return Space::new().into();
    };
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let mut body = Column::new().spacing(10).width(Length::Fixed(360.0));
    body = body.push(
        row![
            column![
                text(app.l("Çalma Listesine veya Sıraya Ekle", "Add to Playlist or Up Next"))
                    .size(16)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
                text(format!("{} — {}", track.title, track.artist))
                    .size(12)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(2)
            .width(Fill),
            motion_button(
                icon_canvas(IconKind::Close, 14.0, scheme.on_surface_variant),
                scheme,
                g,
            )
            .variant(ButtonVariant::Ghost { selected: false })
            .padding(6)
            .radius(999.0)
            .on_press(Message::ClosePlaylistPicker),
        ]
        .align_y(Alignment::Center),
    );

    // "Sıraya Ekle (Sonraki Çalsın)" button
    body = body.push(
        motion_button(
            row![
                icon_canvas(IconKind::PlayPause(0.0), 14.0, scheme.on_primary),
                text(app.l("Sıraya Ekle (Sonraki Çalsın)", "Play Next (Up Next)")).size(13).font(font_bold),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            scheme,
            g,
        )
        .variant(ButtonVariant::Primary)
        .padding([10, 14])
        .width(Fill)
        .radius(12.0)
        .on_press(Message::EnqueueTrackNext(track.clone())),
    );

    body = body.push(
        text(app.l("Çalma Listelerin", "Your Playlists"))
            .size(12)
            .font(font_bold)
            .color(to_iced(scheme.on_surface_variant)),
    );

    if app.playlists.is_empty() {
        body = body.push(
            text(app.l(
                "Henüz çalma listen yok. Kitaplık'tan yeni liste oluşturabilirsin.",
                "No playlists yet. Create one from your Library.",
            ))
                .size(12)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
        );
    } else {
        for pl in &app.playlists {
            let already_in = pl.track_ids.iter().any(|id| id == &track.id);
            let label = if already_in {
                format!("✓  {} ({})", pl.name, pl.track_ids.len())
            } else {
                format!("+  {} ({})", pl.name, pl.track_ids.len())
            };
            body = body.push(
                motion_button(text(label).size(13).font(font_bold), scheme, g)
                    .variant(ButtonVariant::Surface {
                        selected: already_in,
                    })
                    .padding([9, 14])
                    .width(Fill)
                    .radius(12.0)
                    .on_press(Message::AddTrackToSpecificPlaylist {
                        playlist_id: pl.id.clone(),
                        track: track.clone(),
                    }),
            );
        }
    }

    let card = container(body)
        .padding(20)
        .style(move |_| container::Style {
            background: Some(Background::Color(to_iced(scheme.surface_container_high))),
            border: Border {
                color: to_iced(scheme.outline_variant.with_alpha(0.42)),
                width: 1.2,
                radius: 20.0.into(),
            },
            shadow: iced::Shadow {
                color: iced::Color::from_rgba(0.0, 0.0, 0.0, 0.45),
                offset: iced::Vector::new(0.0, 12.0),
                blur_radius: 30.0,
            },
            ..Default::default()
        });

    mouse_area(
        container(card)
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.48))),
                ..Default::default()
            }),
    )
    .on_press(Message::ClosePlaylistPicker)
    .into()
}

// ---------------------------------------------------------------------------
// L Logo Easter Egg Modal ("Lumiya" / "by Lumi Studio" / "v0.1.0") — Frosted & Crisp!
// ---------------------------------------------------------------------------

fn format_release_notes_lines(raw: &str) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("---") || trimmed.starts_with("<!--") {
            continue;
        }
        // Skip raw download links section in modal so release notes stay crisp & focused
        let low = trimmed.to_lowercase();
        if low.starts_with("### downloads") || low.starts_with("## downloads") {
            break;
        }
        if let Some(h) = trimmed.strip_prefix("### ").or_else(|| trimmed.strip_prefix("## ")) {
            let clean = h.replace("**", "").trim().to_string();
            if !clean.is_empty() {
                out.push((true, clean));
            }
        } else {
            let clean = trimmed
                .trim_start_matches("- ")
                .trim_start_matches("* ")
                .replace("**", "")
                .replace('`', "")
                .trim()
                .to_string();
            if !clean.is_empty() {
                out.push((false, format!("• {clean}")));
            }
        }
    }
    out
}

fn current_version_notes(is_tr: bool) -> &'static str {
    if is_tr {
        "### v1.4.0 Yenilikler\n\
         - Lumify Android APK (Saf Rust — Telefon + Tablet): 4 sekmeli alt bar, Mini Oynatıcı, alt kenarı blurlu kapak & nabızlı ışık, dikey + yatay Tam Ekran Şarkı Sözü\n\
         - Canlı Jam & Blend + tıklanabilir lumify://jam/... ve lumify://blend/... derin bağlantıları (Linux, Windows & Android)\n\
         - Lumify Wrapped (Ocak–Kasım): Dinleme süreleri, en çok dinlenen sanatçı/şarkılar ve otomatik dil algılama — Kasım'da sürpriz hikaye sunumu!\n\
         - Canlı Google & Discord Girişi (OAuth PKCE), 2 MB bulut avatar ve PC ↔ Android akıllı birleştirme senkronizasyonu"
    } else {
        "### v1.4.0 Highlights\n\
         - Lumify Android APK (100% Pure Rust — Phone & Tablet): 4-tab bottom nav, Mini-Player dock, blurred lower-edge cover + reactive glow, portrait & landscape Fullscreen Lyrics\n\
         - Live Jam & Blend with clickable lumify://jam/... & lumify://blend/... deep links across Linux, Windows, and Android\n\
         - Lumify Wrapped (Jan–Nov): Collects minutes, top artists/tracks, and detected languages across PC & Android for the November reveal\n\
         - Live Google & Discord OAuth PKCE, 2 MB cloud avatars, and non-destructive PC ↔ Android smart-merge sync"
    }
}

fn view_easter_egg_modal(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let fade = app.springs.easter_fade.value.clamp(0.0, 1.0);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);
    let is_tr = app.settings.language.starts_with("tr");

    let raw_notes = app
        .latest_release
        .as_ref()
        .filter(|r| !r.is_newer && !r.body.trim().is_empty())
        .map(|r| r.body.as_str())
        .unwrap_or_else(|| current_version_notes(is_tr));
    let parsed_notes = format_release_notes_lines(raw_notes);

    let mut notes_col = Column::new().spacing(5).width(Fill);
    for (is_heading, line_txt) in parsed_notes.into_iter().take(18) {
        notes_col = notes_col.push(
            text(line_txt)
                .size(if is_heading { 13 } else { 12 })
                .font(if is_heading { font_bold } else { font })
                .color(to_iced(if is_heading {
                    scheme.primary.with_alpha(fade)
                } else {
                    scheme.on_surface.with_alpha(fade * 0.88)
                })),
        );
    }

    let notes_box = container(
        smooth_vertical_scroll(notes_col.padding([8, 12]), app.theme_cfg.smooth_scrolling),
    )
    .width(Length::Fixed(420.0))
    .height(Length::Fixed(160.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(to_iced(
            scheme.surface_container.with_alpha(0.72 * fade),
        ))),
        border: Border {
            color: iced::Color::from_rgba(1.0, 1.0, 1.0, 0.14 * fade),
            width: 1.0,
            radius: 16.0.into(),
        },
        ..Default::default()
    });

    let card = container(
        column![
            text("Lumiya")
                .size(62)
                .font(lumify_brand_font())
                .color(to_iced(scheme.primary.with_alpha(fade))),
            text("by Lumi Studio")
                .size(17)
                .font(lumi_studio_font())
                .color(to_iced(scheme.on_surface.with_alpha(fade * 0.94))),
            text(format!("v{}", env!("CARGO_PKG_VERSION")))
                .size(12)
                .font(font_bold)
                .color(to_iced(scheme.on_surface_variant.with_alpha(fade * 0.82))),
            Space::new().height(Length::Fixed(10.0)),
            text(app.l("Sürüm Notları", "Release Notes"))
                .size(12)
                .font(font_bold)
                .color(to_iced(scheme.on_surface_variant.with_alpha(fade * 0.85))),
            notes_box,
        ]
        .spacing(5)
        .align_x(Alignment::Center),
    )
    .padding([30, 44])
    .style(move |_| container::Style {
        text_color: Some(to_iced(scheme.on_surface)),
        background: Some(Background::Color(to_iced(
            scheme.surface_container_high.with_alpha(0.95 * fade),
        ))),
        border: Border {
            color: iced::Color::from_rgba(1.0, 1.0, 1.0, 0.36 * fade),
            width: 1.3,
            radius: 26.0.into(),
        },
        shadow: if is_lite_renderer() {
            iced::Shadow::default()
        } else {
            iced::Shadow {
                color: iced::Color::from_rgba(0.0, 0.0, 0.0, 0.42 * fade),
                offset: iced::Vector::new(0.0, 14.0),
                blur_radius: 36.0,
            }
        },
        snap: false,
    });

    let positioned = column![
        Space::new().height(Length::FillPortion(2)),
        container(card).center_x(Fill),
        Space::new().height(Length::FillPortion(3)),
    ]
    .width(Fill)
    .height(Fill);

    if !is_lite_renderer() && !app.is_lite_effective() {
        let blur_layer = shader(ModalBlurProgram {
            fade,
            surface_color: scheme.background,
            primary_color: scheme.primary,
            secondary_color: scheme.secondary,
            snapshot: app
                .easter_blur_texture
                .clone()
                .or_else(|| app.active_cover_texture.clone()),
        })
        .width(Fill)
        .height(Fill);

        mouse_area(stack![blur_layer, positioned].width(Fill).height(Fill))
            .on_press(Message::CloseEasterEgg)
            .into()
    } else {
        mouse_area(
            container(positioned)
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(to_iced(
                        scheme.background.with_alpha(0.88 * fade),
                    ))),
                    ..Default::default()
                }),
        )
        .on_press(Message::CloseEasterEgg)
        .into()
    }
}

// ---------------------------------------------------------------------------
// Frosted GPU-Blurred In-App Update Modal (Release Notes + Download & Install)
// ---------------------------------------------------------------------------

fn view_update_modal(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let fade = app.springs.update_modal_fade.value.clamp(0.0, 1.0);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let (tag_label, body_raw) = match app.latest_release.as_ref() {
        Some(rel) => (rel.tag_name.clone(), rel.body.as_str()),
        None => (format!("v{}", env!("CARGO_PKG_VERSION")), ""),
    };

    let parsed = format_release_notes_lines(body_raw);
    let mut notes_col = Column::new().spacing(6).width(Fill);
    if parsed.is_empty() {
        notes_col = notes_col.push(
            text(app.l(
                "Bu sürümde yeni özellikler, hata düzeltmeleri ve performans iyileştirmeleri yer alıyor.",
                "This release includes new features, bug fixes, and performance improvements.",
            ))
            .size(13)
            .font(font)
            .color(to_iced(scheme.on_surface.with_alpha(fade * 0.90))),
        );
    } else {
        for (is_heading, line_txt) in parsed {
            notes_col = notes_col.push(
                text(line_txt)
                    .size(if is_heading { 14 } else { 13 })
                    .font(if is_heading { font_bold } else { font })
                    .color(to_iced(if is_heading {
                        scheme.primary.with_alpha(fade)
                    } else {
                        scheme.on_surface.with_alpha(fade * 0.92)
                    })),
            );
        }
    }

    let notes_panel = container(
        smooth_vertical_scroll(notes_col.padding([12, 14]), app.theme_cfg.smooth_scrolling),
    )
    .width(Fill)
    .height(Length::Fixed(240.0))
    .style(move |_| container::Style {
        background: Some(Background::Color(to_iced(
            scheme.surface_container.with_alpha(0.76 * fade),
        ))),
        border: Border {
            color: iced::Color::from_rgba(1.0, 1.0, 1.0, 0.14 * fade),
            width: 1.0,
            radius: 18.0.into(),
        },
        ..Default::default()
    });

    let footer: Element<'_, Message> = if app.updating_in_progress {
        let pct = app
            .update_progress
            .load(std::sync::atomic::Ordering::Relaxed)
            .min(100);
        let fill_w = (pct as f32 / 100.0).clamp(0.03, 1.0);
        let bar = container(
            row![
                container(Space::new().width(Fill).height(Length::Fixed(8.0)))
                    .width(Length::FillPortion((fill_w * 1000.0) as u16))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(to_iced(scheme.primary))),
                        border: Border {
                            radius: 999.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                Space::new().width(Length::FillPortion(((1.0 - fill_w) * 1000.0).max(1.0) as u16)),
            ]
            .width(Fill)
            .height(Length::Fixed(8.0)),
        )
        .width(Fill)
        .height(Length::Fixed(8.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(to_iced(scheme.surface_container_highest))),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
        column![
            row![
                text(
                    app.update_status_text
                        .as_deref()
                        .unwrap_or_else(|| app.l("Güncelleme indiriliyor...", "Downloading update..."))
                )
                .size(13)
                .font(font_bold)
                .color(to_iced(scheme.on_surface))
                .width(Fill),
                text(format!("{pct}%"))
                    .size(13)
                    .font(font_bold)
                    .color(to_iced(scheme.primary)),
            ]
            .align_y(Alignment::Center),
            bar,
        ]
        .spacing(8)
        .width(Fill)
        .into()
    } else {
        let mut foot = Column::new().spacing(8).width(Fill);
        if let Some(status_txt) = &app.update_status_text
            && !status_txt.is_empty()
        {
            foot = foot.push(
                text(status_txt)
                    .size(12)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            );
        }
        foot = foot.push(
            row![
                motion_button(
                    text(app.l("Daha Sonra", "Later"))
                        .size(13)
                        .font(font_bold),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Ghost { selected: false })
                .padding([10, 18])
                .radius(999.0)
                .on_press(Message::CloseUpdateModal),
                Space::new().width(Fill),
                motion_button(
                    row![
                        icon_canvas(IconKind::Download(false), 16.0, scheme.on_primary),
                        text(app.l("Şimdi İndir ve Kur", "Download & Install Now"))
                            .size(13)
                            .font(font_bold),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Primary)
                .padding([10, 22])
                .radius(999.0)
                .intensity(cfg.animation_intensity)
                .on_press(Message::StartInAppUpdate),
            ]
            .align_y(Alignment::Center)
            .width(Fill),
        );
        foot.into()
    };

    let card = container(
        column![
            row![
                column![
                    text(app.l("YENİ GÜNCELLEME HAZIR", "UPDATE AVAILABLE"))
                        .size(10)
                        .font(font_bold)
                        .color(to_iced(scheme.primary.with_alpha(fade))),
                    text(format!("Lumify {tag_label}"))
                        .size(26)
                        .font(lumify_brand_font())
                        .color(to_iced(scheme.on_surface.with_alpha(fade))),
                    text(format!(
                        "{}: v{} → {tag_label}",
                        app.l("Mevcut sürüm", "Current version"),
                        env!("CARGO_PKG_VERSION")
                    ))
                    .size(11)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant.with_alpha(fade * 0.85))),
                ]
                .spacing(2)
                .width(Fill),
                motion_button(
                    icon_canvas(IconKind::Close, 14.0, scheme.on_surface),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Surface { selected: false })
                .padding(8)
                .radius(999.0)
                .on_press(Message::CloseUpdateModal),
            ]
            .align_y(Alignment::Start),
            Space::new().height(Length::Fixed(6.0)),
            text(app.l("Sürüm Notları", "Release Notes"))
                .size(12)
                .font(font_bold)
                .color(to_iced(scheme.on_surface_variant.with_alpha(fade * 0.90))),
            notes_panel,
            Space::new().height(Length::Fixed(6.0)),
            footer,
        ]
        .spacing(8)
        .width(Length::Fixed(520.0)),
    )
    .padding([24, 28])
    .style(move |_| container::Style {
        text_color: Some(to_iced(scheme.on_surface)),
        background: Some(Background::Color(to_iced(
            scheme.surface_container_high.with_alpha(0.95 * fade),
        ))),
        border: Border {
            color: iced::Color::from_rgba(1.0, 1.0, 1.0, 0.34 * fade),
            width: 1.3,
            radius: 26.0.into(),
        },
        shadow: if is_lite_renderer() {
            iced::Shadow::default()
        } else {
            iced::Shadow {
                color: iced::Color::from_rgba(0.0, 0.0, 0.0, 0.45 * fade),
                offset: iced::Vector::new(0.0, 16.0),
                blur_radius: 40.0,
            }
        },
        snap: false,
    });

    // Swallow clicks inside the card so clicking inside doesn't close the modal!
    let card_shield = mouse_area(card).on_press(Message::NoOp);
    let positioned = column![
        Space::new().height(Length::FillPortion(2)),
        container(card_shield).center_x(Fill),
        Space::new().height(Length::FillPortion(3)),
    ]
    .width(Fill)
    .height(Fill);

    if !is_lite_renderer() && !app.is_lite_effective() {
        let blur_layer = shader(ModalBlurProgram {
            fade,
            surface_color: scheme.background,
            primary_color: scheme.primary,
            secondary_color: scheme.secondary,
            snapshot: app
                .easter_blur_texture
                .clone()
                .or_else(|| app.active_cover_texture.clone()),
        })
        .width(Fill)
        .height(Fill);

        mouse_area(stack![blur_layer, positioned].width(Fill).height(Fill))
            .on_press(Message::CloseUpdateModal)
            .into()
    } else {
        mouse_area(
            container(positioned)
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(to_iced(
                        scheme.background.with_alpha(0.88 * fade),
                    ))),
                    ..Default::default()
                }),
        )
        .on_press(Message::CloseUpdateModal)
        .into()
    }
}

// ---------------------------------------------------------------------------
// Desktop Mini Player (Compact Always-on-Top Floating Mode)
// ---------------------------------------------------------------------------

fn view_mini_player(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);
    let current = app.current_track();
    let is_loading = app.playback_status == PlaybackStatus::Buffering || app.resolving_track_id.is_some();

    let (title, artist, cover_path) = match current {
        Some(t) => (t.title.as_str(), t.artist.as_str(), t.cover_path.as_deref()),
        None => ("Lumify", app.l("Dinlemeye hazır", "Ready to play"), None),
    };

    let cover: Element<'_, Message> = if let Some(p) = cover_path {
        image(image::Handle::from_path(p))
            .width(Length::Fixed(58.0))
            .height(Length::Fixed(58.0))
            .border_radius(12.0)
            .content_fit(ContentFit::Cover)
            .into()
    } else {
        container(
            text("L")
                .size(26)
                .font(lumify_brand_font())
                .color(to_iced(scheme.primary)),
        )
        .width(Length::Fixed(58.0))
        .height(Length::Fixed(58.0))
        .center_x(Length::Fixed(58.0))
        .center_y(Length::Fixed(58.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(to_iced(scheme.primary_container))),
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    };

    let progress_ratio = if app.duration_ms > 0 {
        (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let controls = row![
        motion_button(
            icon_canvas(IconKind::Previous, 16.0, scheme.on_surface),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding(7)
        .radius(999.0)
        .on_press(Message::PrevTrack),
        liquid_play_button(
            app.springs.play_morph.value,
            is_loading,
            app.shader_time,
            38.0,
            scheme.primary,
            scheme.tertiary,
            scheme.on_primary,
            Message::TogglePlayPause,
        ),
        motion_button(
            icon_canvas(IconKind::Next, 16.0, scheme.on_surface),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding(7)
        .radius(999.0)
        .on_press(Message::NextTrack),
        motion_button(
            icon_canvas(IconKind::Expand, 14.0, scheme.on_surface_variant),
            scheme,
            g,
        )
        .variant(ButtonVariant::Surface { selected: false })
        .padding(7)
        .radius(999.0)
        .on_press(Message::ToggleMiniPlayer),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let card = container(
        column![
            row![
                cover,
                column![
                    text(title)
                        .size(14)
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface)),
                    text(artist)
                        .size(11)
                        .font(font)
                        .color(to_iced(scheme.on_surface_variant)),
                ]
                .spacing(2)
                .width(Fill),
                controls,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            expanding_slider(
                0.0..=1.0,
                progress_ratio,
                Message::SeekToRatio,
                scheme,
                g,
            ),
        ]
        .spacing(8)
        .width(Fill),
    )
    .padding([12, 14])
    .width(Fill)
    .height(Fill)
    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));

    container(card)
        .padding(6)
        .width(Fill)
        .height(Fill)
        .into()
}

// ---------------------------------------------------------------------------
// Frosted GPU-Blurred Profile & Cloud Sync Modal (Supabase Ready + 2 MB Avatar)
// ---------------------------------------------------------------------------

pub fn view_profile_modal(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let fade = app.springs.profile_modal_fade.value.clamp(0.0, 1.0);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let avatar_big: Element<'_, Message> = if let Some(av_path) = &app.settings.profile.avatar_path
        && std::path::Path::new(av_path).is_file()
    {
        image(image::Handle::from_path(av_path))
            .width(Length::Fixed(78.0))
            .height(Length::Fixed(78.0))
            .border_radius(999.0)
            .content_fit(ContentFit::Cover)
            .into()
    } else {
        let initial = app
            .settings
            .profile
            .display_name
            .chars()
            .next()
            .or_else(|| app.settings.profile.username.chars().next())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "L".to_string());
        container(
            text(initial)
                .size(32)
                .font(lumify_brand_font())
                .color(to_iced(scheme.on_primary_container)),
        )
        .width(Length::Fixed(78.0))
        .height(Length::Fixed(78.0))
        .center_x(Length::Fixed(78.0))
        .center_y(Length::Fixed(78.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(to_iced(scheme.primary_container))),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    };

    let mut content = column![
        row![
            column![
                text(app.l("LUMIFY PROFİL & SENKRON", "LUMIFY PROFILE & SYNC"))
                    .size(10)
                    .font(font_bold)
                    .color(to_iced(scheme.primary.with_alpha(fade))),
                text(if !app.settings.profile.display_name.is_empty() {
                    app.settings.profile.display_name.as_str()
                } else {
                    app.l("Lumify Hesabın", "Your Lumify Profile")
                })
                .size(22)
                .font(font_bold)
                .color(to_iced(scheme.on_surface.with_alpha(fade))),
            ]
            .spacing(2)
            .width(Fill),
            motion_button(
                icon_canvas(IconKind::Close, 14.0, scheme.on_surface),
                scheme,
                g,
            )
            .variant(ButtonVariant::Surface { selected: false })
            .padding(8)
            .radius(999.0)
            .on_press(Message::CloseProfileModal),
        ]
        .align_y(Alignment::Start),
        row![
            avatar_big,
            column![
                motion_button(
                    text(app.l("Fotoğraf Değiştir (Maks. 2 MB)", "Change Photo (Max 2 MB)"))
                        .size(12)
                        .font(font_bold),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Surface { selected: false })
                .padding([8, 14])
                .radius(999.0)
                .on_press(Message::PickProfileAvatar),
                text(app.l(
                    "PNG, JPG veya WebP · PC ↔ Android senkron, Jam & Blend için.",
                    "PNG, JPG, or WebP · Used for PC ↔ Android sync, Jam & Blend.",
                ))
                .size(11)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(6)
            .width(Fill),
        ]
        .spacing(14)
        .align_y(Alignment::Center),
        text(app.l("Görünen İsim", "Display Name"))
            .size(12)
            .font(font_bold)
            .color(to_iced(scheme.on_surface_variant)),
        text_input(
            app.l("Örn: Kawaii", "e.g. Kawaii"),
            &app.profile_display_input,
        )
        .on_input(Message::ProfileDisplayNameChanged)
        .padding([8, 12])
        .size(13)
        .font(font)
        .style(move |_, s| input_style(scheme, g, s)),
        text(app.l("Kullanıcı Adı (@kullaniciadi — 3–24 karakter)", "Username (@handle — 3–24 chars)"))
            .size(12)
            .font(font_bold)
            .color(to_iced(scheme.on_surface_variant)),
        text_input(
            app.l("kawaii_erdem", "kawaii_erdem"),
            &app.profile_username_input,
        )
        .on_input(Message::ProfileUsernameChanged)
        .on_submit(Message::SaveProfileDetails)
        .padding([8, 12])
        .size(13)
        .font(font)
        .style(move |_, s| input_style(scheme, g, s)),
        row![
            motion_button(
                text(app.l("Profili Kaydet", "Save Profile"))
                    .size(13)
                    .font(font_bold),
                scheme,
                g,
            )
            .variant(ButtonVariant::Primary)
            .padding([9, 18])
            .radius(999.0)
            .on_press(Message::SaveProfileDetails),
            Space::new().width(Fill),
            if app.settings.profile.signed_in {
                row![
                    motion_button(
                        text(if app.cloud_sync_busy {
                            app.l("Eşitleniyor...", "Syncing...")
                        } else {
                            app.l("Şimdi Eşitle", "Sync Now")
                        })
                        .size(12)
                        .font(font_bold),
                        scheme,
                        g,
                    )
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([9, 14])
                    .radius(999.0)
                    .on_press(Message::SyncCloudNow),
                    motion_button(
                        text(app.l("Çıkış Yap", "Sign Out"))
                            .size(12)
                            .font(font_bold),
                        scheme,
                        g,
                    )
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([9, 14])
                    .radius(999.0)
                    .on_press(Message::SignOutProfile),
                ]
                .spacing(8)
            } else {
                row![
                    motion_button(
                        text(if app.supabase_auth_busy {
                            app.l("Bekleniyor...", "Waiting...")
                        } else {
                            app.l("Google ile Giriş", "Sign in with Google")
                        })
                        .size(12)
                        .font(font_bold),
                        scheme,
                        g,
                    )
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([9, 14])
                    .radius(999.0)
                    .on_press(Message::SignInSupabase("google".into())),
                    motion_button(
                        text(if app.supabase_auth_busy {
                            "..."
                        } else {
                            app.l("Discord", "Discord")
                        })
                        .size(12)
                        .font(font_bold),
                        scheme,
                        g,
                    )
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([9, 14])
                    .radius(999.0)
                    .on_press(Message::SignInSupabase("discord".into())),
                ]
                .spacing(8)
            }
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(9)
    .width(Length::Fixed(500.0));

    if app.settings.profile.signed_in {
        let prov_label = match app.settings.profile.auth_provider.as_deref() {
            Some("discord") => "Discord",
            Some("google") => "Google",
            _ => "Lumify Cloud",
        };
        let sync_suffix = app
            .settings
            .profile
            .last_synced_at
            .as_deref()
            .map(|s| format!(" · Son senkron: {s}"))
            .unwrap_or_default();
        content = content.push(
            text(format!(
                "● @{} · {prov_label} bağlı{sync_suffix}",
                app.settings.profile.username
            ))
            .size(11)
            .font(font_bold)
            .color(to_iced(scheme.secondary)),
        );
    }

    if let Some(msg) = &app.profile_status_msg {
        content = content.push(
            text(msg)
                .size(12)
                .font(font)
                .color(to_iced(scheme.primary)),
        );
    }

    let wrapped_teaser = if app.wrapped_stats.is_november_unlocked {
        format!(
            "✦ Lumify Wrapped {} Hazır — Aç!",
            app.wrapped_stats.year
        )
    } else {
        format!(
            "✦ Wrapped {} · {} dk toplandı (Kasım sürprizi — Önizle)",
            app.wrapped_stats.year,
            app.wrapped_stats.total_minutes()
        )
    };
    content = content.push(
        row![
            motion_button(
                text(wrapped_teaser).size(11).font(font_bold),
                scheme,
                g,
            )
            .variant(ButtonVariant::Surface { selected: false })
            .padding([7, 13])
            .radius(999.0)
            .on_press(Message::OpenWrappedModal),
            motion_button(
                text(app.l("Jam & Blend", "Jam & Blend"))
                    .size(11)
                    .font(font_bold),
                scheme,
                g,
            )
            .variant(ButtonVariant::Surface { selected: false })
            .padding([7, 13])
            .radius(999.0)
            .on_press(Message::OpenJamBlendModal(0)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    );

    let card = container(content)
        .padding([24, 28])
        .style(move |_| container::Style {
            text_color: Some(to_iced(scheme.on_surface)),
            background: Some(Background::Color(to_iced(
                scheme.surface_container_high.with_alpha(0.95 * fade),
            ))),
            border: Border {
                color: iced::Color::from_rgba(1.0, 1.0, 1.0, 0.34 * fade),
                width: 1.3,
                radius: 26.0.into(),
            },
            shadow: if is_lite_renderer() {
                iced::Shadow::default()
            } else {
                iced::Shadow {
                    color: iced::Color::from_rgba(0.0, 0.0, 0.0, 0.45 * fade),
                    offset: iced::Vector::new(0.0, 16.0),
                    blur_radius: 40.0,
                }
            },
            snap: false,
        });

    let card_shield = mouse_area(card).on_press(Message::NoOp);
    let positioned = column![
        Space::new().height(Length::FillPortion(2)),
        container(card_shield).center_x(Fill),
        Space::new().height(Length::FillPortion(3)),
    ]
    .width(Fill)
    .height(Fill);

    if !is_lite_renderer() && !app.is_lite_effective() {
        let blur_layer = shader(ModalBlurProgram {
            fade,
            surface_color: scheme.background,
            primary_color: scheme.primary,
            secondary_color: scheme.secondary,
            snapshot: app
                .easter_blur_texture
                .clone()
                .or_else(|| app.active_cover_texture.clone()),
        })
        .width(Fill)
        .height(Fill);

        mouse_area(stack![blur_layer, positioned].width(Fill).height(Fill))
            .on_press(Message::CloseProfileModal)
            .into()
    } else {
        mouse_area(
            container(positioned)
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(to_iced(
                        scheme.background.with_alpha(0.88 * fade),
                    ))),
                    ..Default::default()
                }),
        )
        .on_press(Message::CloseProfileModal)
        .into()
    }
}

// ---------------------------------------------------------------------------
// Frosted GPU-Blurred Jam & Blend Modal (`lumify://jam/...`, `lumify://blend/...`)
// ---------------------------------------------------------------------------

pub fn view_jam_blend_modal(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let fade = app.springs.jam_modal_fade.value.clamp(0.0, 1.0);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let tabs = row![
        motion_button(
            text(app.l("Jam · Birlikte Dinle", "Jam · Listen Together"))
                .size(12)
                .font(font_bold),
            scheme,
            g,
        )
        .variant(ButtonVariant::Surface {
            selected: app.jam_modal_tab == 0,
        })
        .padding([8, 16])
        .radius(999.0)
        .on_press(Message::SelectJamBlendTab(0)),
        motion_button(
            text(app.l("Blend · Ortak Zevk", "Blend · Shared Taste"))
                .size(12)
                .font(font_bold),
            scheme,
            g,
        )
        .variant(ButtonVariant::Surface {
            selected: app.jam_modal_tab == 1,
        })
        .padding([8, 16])
        .radius(999.0)
        .on_press(Message::SelectJamBlendTab(1)),
    ]
    .spacing(8);

    let mut body = column![
        row![
            column![
                text("LUMIFY SOCIAL · LUMIFY:// LINK")
                    .size(10)
                    .font(font_bold)
                    .color(to_iced(scheme.primary.with_alpha(fade))),
                text(if app.jam_modal_tab == 0 {
                    app.l("Canlı Jam Odası", "Live Jam Session")
                } else {
                    app.l("Lumify Blend", "Lumify Blend")
                })
                .size(22)
                .font(font_bold)
                .color(to_iced(scheme.on_surface.with_alpha(fade))),
            ]
            .spacing(2)
            .width(Fill),
            motion_button(
                icon_canvas(IconKind::Close, 14.0, scheme.on_surface),
                scheme,
                g,
            )
            .variant(ButtonVariant::Surface { selected: false })
            .padding(8)
            .radius(999.0)
            .on_press(Message::CloseJamBlendModal),
        ]
        .align_y(Alignment::Start),
        tabs,
    ]
    .spacing(12)
    .width(Length::Fixed(520.0));

    if app.jam_modal_tab == 0 {
        body = body.push(
            text(app.l(
                "Arkadaşlarınla aynı saniyede aynı şarkıyı dinle! Linke (lumify://jam/...) tıklayan herkes doğrudan bu odaya katılır.",
                "Listen to the exact same song together in real time! Anyone clicking your lumify://jam/... link joins instantly.",
            ))
            .size(12)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
        );

        if let Some(jam) = &app.active_jam {
            let link = jam.share_link();
            let role_txt = if app.is_jam_host {
                app.l("Ev Sahibisin", "You are Hosting")
            } else {
                app.l("Canlı Dinliyorsun", "Listening Live")
            };
            let track_info = jam
                .current_track
                .as_ref()
                .map(|t| format!("{} — {}", t.title, t.artist))
                .unwrap_or_else(|| app.l("Henüz şarkı çalmıyor", "No track playing yet").to_string());
            body = body.push(
                container(
                    column![
                        text(format!("● {role_txt} · {} kişi", jam.participant_count))
                            .size(12)
                            .font(font_bold)
                            .color(to_iced(scheme.primary)),
                        text(track_info)
                            .size(13)
                            .font(font_bold)
                            .color(to_iced(scheme.on_surface)),
                        text(link.clone())
                            .size(13)
                            .font(font_bold)
                            .color(to_iced(scheme.secondary)),
                        row![
                            motion_button(
                                text(app.l("Linki Kopyala", "Copy Link"))
                                    .size(12)
                                    .font(font_bold),
                                scheme,
                                g,
                            )
                            .variant(ButtonVariant::Primary)
                            .padding([8, 16])
                            .radius(999.0)
                            .on_press(Message::CopyShareLink(link)),
                            motion_button(
                                text(if app.is_jam_host {
                                    app.l("Jam'i Bitir", "End Jam")
                                } else {
                                    app.l("Odadan Ayrıl", "Leave Jam")
                                })
                                .size(12)
                                .font(font_bold),
                                scheme,
                                g,
                            )
                            .variant(ButtonVariant::Surface { selected: false })
                            .padding([8, 16])
                            .radius(999.0)
                            .on_press(Message::LeaveOrEndJam),
                        ]
                        .spacing(8),
                    ]
                    .spacing(8),
                )
                .padding(14)
                .width(Fill)
                .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
            );
        } else {
            body = body.push(
                row![
                    motion_button(
                        text(if app.jam_busy {
                            app.l("Açılıyor...", "Starting...")
                        } else {
                            app.l("Jam Başlat & Link Oluştur", "Start Jam & Create Link")
                        })
                        .size(13)
                        .font(font_bold),
                        scheme,
                        g,
                    )
                    .variant(ButtonVariant::Primary)
                    .padding([10, 18])
                    .radius(999.0)
                    .on_press(Message::StartJamSession),
                ]
                .spacing(8),
            );
            body = body.push(
                row![
                    text_input(
                        app.l("lumify://jam/XXXX veya oda kodu yapıştır...", "Paste lumify://jam/XXXX or code..."),
                        &app.jam_join_input,
                    )
                    .on_input(Message::JamJoinInputChanged)
                    .on_submit(Message::JoinJamByInput)
                    .padding([9, 12])
                    .size(13)
                    .font(font)
                    .width(Fill)
                    .style(move |_, s| input_style(scheme, g, s)),
                    motion_button(
                        text(app.l("Katıl", "Join")).size(13).font(font_bold),
                        scheme,
                        g,
                    )
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding([9, 18])
                    .radius(999.0)
                    .on_press(Message::JoinJamByInput),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
    } else {
        body = body.push(
            text(app.l(
                "Arkadaşınla müzik zevkini harmanla! Oluşan lumify://blend/... linkine basan kişiyle ortak çalma listeniz ve % müzik uyumunuz anında hazırlanır.",
                "Blend your music taste with a friend! Anyone opening your lumify://blend/... link gets an instant shared playlist & taste match %.",
            ))
            .size(12)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
        );

        body = body.push(
            row![
                motion_button(
                    text(if app.jam_busy {
                        app.l("Hazırlanıyor...", "Creating...")
                    } else {
                        app.l("Blend Linki Oluştur", "Create Blend Link")
                    })
                    .size(13)
                    .font(font_bold),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Primary)
                .padding([10, 18])
                .radius(999.0)
                .on_press(Message::CreateBlendSession),
            ]
            .spacing(8),
        );

        body = body.push(
            row![
                text_input(
                    app.l("lumify://blend/XXXX veya davet kodu yapıştır...", "Paste lumify://blend/XXXX or code..."),
                    &app.blend_join_input,
                )
                .on_input(Message::BlendJoinInputChanged)
                .on_submit(Message::JoinBlendByInput)
                .padding([9, 12])
                .size(13)
                .font(font)
                .width(Fill)
                .style(move |_, s| input_style(scheme, g, s)),
                motion_button(
                    text(app.l("Birleştir", "Blend")).size(13).font(font_bold),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Surface { selected: false })
                .padding([9, 18])
                .radius(999.0)
                .on_press(Message::JoinBlendByInput),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );

        if let Some(bl) = &app.active_blend {
            let link = bl.share_link();
            let match_str = if bl.taste_match_pct > 0 {
                format!(
                    "%{} {} · {} × {} ({} parça)",
                    bl.taste_match_pct,
                    app.l("Müzik Uyumu", "Taste Match"),
                    bl.host_name,
                    bl.guest_name,
                    bl.blended_tracks.len()
                )
            } else {
                app.l(
                    "Davet linkini arkadaşına gönder — katıldığında ortak listen oluşacak!",
                    "Send the link to a friend — your shared playlist forms when they join!",
                )
                .to_string()
            };
            body = body.push(
                container(
                    column![
                        text(match_str)
                            .size(13)
                            .font(font_bold)
                            .color(to_iced(scheme.primary)),
                        text(link.clone())
                            .size(13)
                            .font(font_bold)
                            .color(to_iced(scheme.secondary)),
                        motion_button(
                            text(app.l("Blend Linkini Kopyala", "Copy Blend Link"))
                                .size(12)
                                .font(font_bold),
                            scheme,
                            g,
                        )
                        .variant(ButtonVariant::Surface { selected: false })
                        .padding([8, 14])
                        .radius(999.0)
                        .on_press(Message::CopyShareLink(link)),
                    ]
                    .spacing(7),
                )
                .padding(14)
                .width(Fill)
                .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
            );
        }
    }

    if let Some(msg) = &app.jam_status_msg {
        body = body.push(
            text(msg)
                .size(12)
                .font(font)
                .color(to_iced(scheme.primary)),
        );
    }

    let card = container(body)
        .padding([24, 28])
        .style(move |_| container::Style {
            text_color: Some(to_iced(scheme.on_surface)),
            background: Some(Background::Color(to_iced(
                scheme.surface_container_high.with_alpha(0.95 * fade),
            ))),
            border: Border {
                color: iced::Color::from_rgba(1.0, 1.0, 1.0, 0.34 * fade),
                width: 1.3,
                radius: 26.0.into(),
            },
            shadow: if is_lite_renderer() {
                iced::Shadow::default()
            } else {
                iced::Shadow {
                    color: iced::Color::from_rgba(0.0, 0.0, 0.0, 0.45 * fade),
                    offset: iced::Vector::new(0.0, 16.0),
                    blur_radius: 40.0,
                }
            },
            snap: false,
        });

    let card_shield = mouse_area(card).on_press(Message::NoOp);
    let positioned = column![
        Space::new().height(Length::FillPortion(2)),
        container(card_shield).center_x(Fill),
        Space::new().height(Length::FillPortion(3)),
    ]
    .width(Fill)
    .height(Fill);

    if !is_lite_renderer() && !app.is_lite_effective() {
        let blur_layer = shader(ModalBlurProgram {
            fade,
            surface_color: scheme.background,
            primary_color: scheme.primary,
            secondary_color: scheme.secondary,
            snapshot: app
                .easter_blur_texture
                .clone()
                .or_else(|| app.active_cover_texture.clone()),
        })
        .width(Fill)
        .height(Fill);

        mouse_area(stack![blur_layer, positioned].width(Fill).height(Fill))
            .on_press(Message::CloseJamBlendModal)
            .into()
    } else {
        mouse_area(
            container(positioned)
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(to_iced(
                        scheme.background.with_alpha(0.88 * fade),
                    ))),
                    ..Default::default()
                }),
        )
        .on_press(Message::CloseJamBlendModal)
        .into()
    }
}

// ---------------------------------------------------------------------------
// Frosted GPU-Blurred Yearly Lumify Wrapped Story Modal (Jan–Nov -> Nov Surprise)
// ---------------------------------------------------------------------------

pub fn view_wrapped_modal(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let fade = app.springs.wrapped_modal_fade.value.clamp(0.0, 1.0);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);
    let is_tr = app.settings.language.starts_with("tr");
    let stats = &app.wrapped_stats;
    let slide = app.wrapped_slide.min(4);

    let header_tag = if stats.is_november_unlocked {
        format!("LUMIFY WRAPPED {} · KASIM SÜRPRİZİ", stats.year)
    } else {
        format!(
            "LUMIFY WRAPPED {} · OCAK–KASIM CANLI TOPLAMA",
            stats.year
        )
    };

    let mut slide_body = column![].spacing(12).width(Fill);

    match slide {
        0 => {
            let mins = stats.total_minutes();
            let peak_m = lumify_core::month_name(stats.peak_month, is_tr);
            slide_body = slide_body.push(
                text(format!("{mins} dk"))
                    .size(44)
                    .font(lumify_brand_font())
                    .color(to_iced(scheme.primary)),
            );
            slide_body = slide_body.push(
                text(if is_tr {
                    format!(
                        "{} Ocak–Kasım arası toplam {} dinleme · Zirve ayın: {peak_m}",
                        stats.year, stats.total_plays
                    )
                } else {
                    format!(
                        "{} Jan–Nov total {} plays · Peak month: {peak_m}",
                        stats.year, stats.total_plays
                    )
                })
                .size(13)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
            );
            // 11-month (Jan–Nov) visual bar graph!
            let max_m = stats.monthly_minutes[..11]
                .iter()
                .copied()
                .max()
                .unwrap_or(1)
                .max(1);
            let mut bars = row![].spacing(6).align_y(Alignment::End).width(Fill);
            for idx in 0..11 {
                let val = stats.monthly_minutes[idx];
                let h = 14.0 + (val as f32 / max_m as f32) * 86.0;
                let is_peak = (idx as u8 + 1) == stats.peak_month && val > 0;
                let bar_col = if is_peak {
                    scheme.primary
                } else {
                    scheme.secondary.with_alpha(0.65)
                };
                let short_m = &lumify_core::month_name(idx as u8 + 1, is_tr)[..3.min(lumify_core::month_name(idx as u8 + 1, is_tr).len())];
                bars = bars.push(
                    column![
                        container(Space::new())
                            .width(Length::Fixed(22.0))
                            .height(Length::Fixed(h))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(to_iced(bar_col))),
                                border: Border {
                                    radius: 8.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                        text(short_m)
                            .size(10)
                            .font(font_bold)
                            .color(to_iced(scheme.on_surface_variant)),
                    ]
                    .spacing(4)
                    .align_x(Alignment::Center)
                    .width(Fill),
                );
            }
            slide_body = slide_body.push(
                container(bars)
                    .padding([14, 12])
                    .width(Fill)
                    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
            );
        }
        1 => {
            slide_body = slide_body.push(
                text(app.l("En Çok Dinlediğin Sanatçılar", "Your Top Artists"))
                    .size(20)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
            );
            if stats.top_artists.is_empty() {
                slide_body = slide_body.push(
                    text(app.l(
                        "Şarkı dinledikçe en sevdiğin sanatçılar burada sıralanacak!",
                        "As you listen, your top artists will appear here!",
                    ))
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
                );
            } else {
                for (i, a) in stats.top_artists.iter().take(5).enumerate() {
                    let mins = (a.total_ms / 60_000).max(1);
                    slide_body = slide_body.push(
                        container(
                            row![
                                text(format!("#{}", i + 1))
                                    .size(16)
                                    .font(font_bold)
                                    .color(to_iced(scheme.primary)),
                                text(&a.artist)
                                    .size(14)
                                    .font(font_bold)
                                    .color(to_iced(scheme.on_surface))
                                    .width(Fill),
                                text(format!("{mins} dk · {}×", a.plays))
                                    .size(12)
                                    .font(font)
                                    .color(to_iced(scheme.on_surface_variant)),
                            ]
                            .spacing(12)
                            .align_y(Alignment::Center),
                        )
                        .padding([10, 14])
                        .width(Fill)
                        .style(move |_| {
                            surface_card_style(scheme, cfg, g, i == 0, app.is_lite_effective())
                        }),
                    );
                }
            }
        }
        2 => {
            slide_body = slide_body.push(
                text(app.l("Yılın En Çok Dinlenen Parçaları", "Your Top Tracks"))
                    .size(20)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
            );
            if stats.top_tracks.is_empty() {
                slide_body = slide_body.push(
                    text(app.l(
                        "Henüz yeterli dinleme verisi yok — müzik aç, Kasım'da sürpriz hazır olacak!",
                        "Keep listening — your top tracks are being collected for November!",
                    ))
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
                );
            } else {
                for (i, t) in stats.top_tracks.iter().take(5).enumerate() {
                    let mins = (t.total_ms / 60_000).max(1);
                    slide_body = slide_body.push(
                        container(
                            row![
                                text(format!("#{}", i + 1))
                                    .size(15)
                                    .font(font_bold)
                                    .color(to_iced(scheme.primary)),
                                column![
                                    text(&t.title)
                                        .size(13)
                                        .font(font_bold)
                                        .color(to_iced(scheme.on_surface)),
                                    text(&t.artist)
                                        .size(11)
                                        .font(font)
                                        .color(to_iced(scheme.on_surface_variant)),
                                ]
                                .spacing(2)
                                .width(Fill),
                                text(format!("{mins} dk"))
                                    .size(12)
                                    .font(font_bold)
                                    .color(to_iced(scheme.secondary)),
                            ]
                            .spacing(12)
                            .align_y(Alignment::Center),
                        )
                        .padding([9, 14])
                        .width(Fill)
                        .style(move |_| {
                            surface_card_style(scheme, cfg, g, i == 0, app.is_lite_effective())
                        }),
                    );
                }
            }
        }
        3 => {
            slide_body = slide_body.push(
                text(app.l("Yaşadığın Müzik Dilleri", "Languages You Lived In"))
                    .size(20)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
            );
            if stats.languages.is_empty() {
                slide_body = slide_body.push(
                    text(app.l(
                        "Türkçe, İngilizce, Japonca, Korece ve daha fazlası şarkı sözlerinden otomatik algılanır.",
                        "Turkish, English, Japanese, Korean & more are automatically detected from your music.",
                    ))
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
                );
            } else {
                for l in stats.languages.iter().take(5) {
                    let lbl = if is_tr { &l.label_tr } else { &l.label_en };
                    let fill_w = (l.percent * 3.8).clamp(24.0, 380.0);
                    slide_body = slide_body.push(
                        column![
                            row![
                                text(lbl)
                                    .size(13)
                                    .font(font_bold)
                                    .color(to_iced(scheme.on_surface))
                                    .width(Fill),
                                text(format!("%{:.0}", l.percent))
                                    .size(13)
                                    .font(font_bold)
                                    .color(to_iced(scheme.primary)),
                            ],
                            container(
                                container(Space::new())
                                    .width(Length::Fixed(fill_w))
                                    .height(Length::Fixed(10.0))
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(to_iced(scheme.primary))),
                                        border: Border {
                                            radius: 999.0.into(),
                                            ..Default::default()
                                        },
                                        ..Default::default()
                                    })
                            )
                            .width(Fill)
                            .height(Length::Fixed(10.0))
                            .style(move |_| container::Style {
                                background: Some(Background::Color(to_iced(
                                    scheme.surface_container_highest,
                                ))),
                                border: Border {
                                    radius: 999.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                        ]
                        .spacing(5),
                    );
                }
            }
        }
        _ => {
            let persona = if is_tr {
                &stats.persona_tr
            } else {
                &stats.persona_en
            };
            let desc = if is_tr {
                &stats.persona_desc_tr
            } else {
                &stats.persona_desc_en
            };
            slide_body = slide_body.push(
                container(
                    column![
                        text(app.l("MÜZİK AURAN", "YOUR MUSIC AURA"))
                            .size(11)
                            .font(font_bold)
                            .color(to_iced(scheme.secondary)),
                        text(persona)
                            .size(28)
                            .font(lumify_brand_font())
                            .color(to_iced(scheme.primary)),
                        text(desc)
                            .size(13)
                            .font(font)
                            .color(to_iced(scheme.on_surface)),
                        text(if is_tr {
                            format!(
                                "{} farklı sanatçı · {} farklı şarkı · {} dakika",
                                stats.unique_artists,
                                stats.unique_tracks,
                                stats.total_minutes()
                            )
                        } else {
                            format!(
                                "{} unique artists · {} unique tracks · {} minutes",
                                stats.unique_artists,
                                stats.unique_tracks,
                                stats.total_minutes()
                            )
                        })
                        .size(12)
                        .font(font_bold)
                        .color(to_iced(scheme.on_surface_variant)),
                    ]
                    .spacing(10),
                )
                .padding(20)
                .width(Fill)
                .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective())),
            );
        }
    }

    let mut dots = row![].spacing(6).align_y(Alignment::Center);
    for i in 0..5 {
        dots = dots.push(
            motion_button(
                text(format!("{}", i + 1)).size(11).font(font_bold),
                scheme,
                g,
            )
            .variant(ButtonVariant::Surface {
                selected: slide == i,
            })
            .padding([5, 10])
            .radius(999.0)
            .on_press(Message::WrappedSlideSelect(i)),
        );
    }

    let card_content = column![
        row![
            column![
                text(header_tag)
                    .size(10)
                    .font(font_bold)
                    .color(to_iced(scheme.primary.with_alpha(fade))),
                text(format!("Lumify Wrapped {}", stats.year))
                    .size(22)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface.with_alpha(fade))),
            ]
            .spacing(2)
            .width(Fill),
            motion_button(
                icon_canvas(IconKind::Close, 14.0, scheme.on_surface),
                scheme,
                g,
            )
            .variant(ButtonVariant::Surface { selected: false })
            .padding(8)
            .radius(999.0)
            .on_press(Message::CloseWrappedModal),
        ]
        .align_y(Alignment::Start),
        slide_body,
        row![
            motion_button(
                text(app.l("← Geri", "← Prev")).size(12).font(font_bold),
                scheme,
                g,
            )
            .variant(ButtonVariant::Surface { selected: false })
            .padding([8, 14])
            .radius(999.0)
            .on_press(Message::WrappedSlidePrev),
            Space::new().width(Fill),
            dots,
            Space::new().width(Fill),
            motion_button(
                text(app.l("İleri →", "Next →")).size(12).font(font_bold),
                scheme,
                g,
            )
            .variant(ButtonVariant::Primary)
            .padding([8, 14])
            .radius(999.0)
            .on_press(Message::WrappedSlideNext),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(16)
    .width(Length::Fixed(540.0));

    let card = container(card_content)
        .padding([24, 28])
        .style(move |_| container::Style {
            text_color: Some(to_iced(scheme.on_surface)),
            background: Some(Background::Color(to_iced(
                scheme.surface_container_high.with_alpha(0.95 * fade),
            ))),
            border: Border {
                color: iced::Color::from_rgba(1.0, 1.0, 1.0, 0.34 * fade),
                width: 1.3,
                radius: 26.0.into(),
            },
            shadow: if is_lite_renderer() {
                iced::Shadow::default()
            } else {
                iced::Shadow {
                    color: iced::Color::from_rgba(0.0, 0.0, 0.0, 0.45 * fade),
                    offset: iced::Vector::new(0.0, 16.0),
                    blur_radius: 40.0,
                }
            },
            snap: false,
        });

    let card_shield = mouse_area(card).on_press(Message::NoOp);
    let positioned = column![
        Space::new().height(Length::FillPortion(2)),
        container(card_shield).center_x(Fill),
        Space::new().height(Length::FillPortion(3)),
    ]
    .width(Fill)
    .height(Fill);

    if !is_lite_renderer() && !app.is_lite_effective() {
        let blur_layer = shader(ModalBlurProgram {
            fade,
            surface_color: scheme.background,
            primary_color: scheme.primary,
            secondary_color: scheme.secondary,
            snapshot: app
                .easter_blur_texture
                .clone()
                .or_else(|| app.active_cover_texture.clone()),
        })
        .width(Fill)
        .height(Fill);

        mouse_area(stack![blur_layer, positioned].width(Fill).height(Fill))
            .on_press(Message::CloseWrappedModal)
            .into()
    } else {
        mouse_area(
            container(positioned)
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(to_iced(
                        scheme.background.with_alpha(0.88 * fade),
                    ))),
                    ..Default::default()
                }),
        )
        .on_press(Message::CloseWrappedModal)
        .into()
    }
}
