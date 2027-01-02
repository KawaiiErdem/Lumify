//! Complete responsive pure-Rust UI for Lumify Android:
//! - TABLET (min_dim >= 600dp, both Portrait & Landscape): EXACT 1:1 Desktop Lumify 3-column layout
//!   (72px Left Icon Rail with spinning L + sliding pill, Centered Search Top Bar, Full-Bleed
//!   Blurred-Cover Right Lyrics Panel, 3-Zone Bottom Playback Dock, Square Home Cards, Icon-Strip
//!   Library + Hero + Full-Width Albums Grid, Visual Style/Palette Swatch Studio, Live 5-Band EQ!).
//! - PHONE (min_dim < 600dp): Portrait-locked 4-tab bottom nav + Spotify-style Mini-Player +
//!   Now Playing (blurred lower-edge cover + reactive glow + 1-2 line tappable lyrics) +
//!   Fullscreen Lyrics (Portrait vertical + PC-identical Landscape split-stage with blur rotation veil!).

use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Layout, Margin, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use lumify_core::{EqPreset, PlaybackStatus, RepeatMode, ShuffleMode, Track};
use lumify_i18n::Language;
use lumify_providers::DISCOVER_CATEGORIES;
use lumify_theme::{COLOR_PALETTES, ColorMode, Rgba, ThemeStyle};

use crate::icons::{VecIcon, draw_vec_icon};
use crate::state::{LibrarySection, LumifyMobileApp, MobileTab};
use crate::theme_ui::{
    draw_blur_morph_veil, draw_fullscreen_split_backdrop, draw_karaoke_lyrics_list,
    draw_melted_cover, draw_reactive_ambient_glow, draw_sakura_petals, expanding_seek_slider,
    frosted_modal_shell, ghost_vec_button, liquid_brand_button, liquid_circle_button,
    liquid_pill_button, liquid_vec_button, styled_text_input, to_c32, waterfall_row, with_alpha,
};

fn hex_to_c32(hex: &str) -> Color32 {
    let rgba = Rgba::from_hex(hex).unwrap_or(Rgba::new(0.95, 0.56, 0.72, 1.0));
    to_c32(rgba)
}

pub fn render_app(app: &mut LumifyMobileApp, root_ui: &mut Ui) {
    let ctx = root_ui.ctx().clone();
    let screen = ctx.content_rect();
    let is_tablet = screen.width().min(screen.height()) >= 520.0;
    let is_landscape = screen.width() > screen.height();
    let scheme = app.active_scheme;
    let glass = if app.theme_cfg.style == ThemeStyle::LiquidGlass {
        0.85
    } else {
        0.22
    };

    if app.fullscreen_lyrics {
        render_fullscreen_lyrics(app, root_ui, is_tablet, is_landscape, glass);
    } else if !is_tablet && app.now_playing_open {
        render_phone_now_playing(app, root_ui, glass);
    } else if is_tablet {
        render_tablet_desktop_clone(app, root_ui, glass);
    } else {
        render_phone_shell(app, root_ui, glass);
    }

    // Overlays: Sakura Petals + Modals + Blur-Morph Veils
    let fg = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("lumify_overlay"),
    ));
    if app.theme_cfg.sakura_petals || app.theme_cfg.style == ThemeStyle::SakuraBlossom {
        draw_sakura_petals(&fg, screen, app.time_secs, scheme.primary);
    }

    if app.profile_modal_open || app.profile_fade.value > 0.02 {
        render_profile_modal(app, &ctx, glass);
    }
    if app.jam_modal_open || app.jam_fade.value > 0.02 {
        render_jam_blend_modal(app, &ctx, glass);
    }
    if app.lumiya_modal_open || app.lumiya_fade.value > 0.02 {
        render_lumiya_modal(app, &ctx, glass);
    }
    if app.create_pl_open || app.create_pl_fade.value > 0.02 {
        render_create_playlist_modal(app, &ctx, glass);
    }

    let active_blur_tex = app
        .current_track()
        .and_then(|t| app.blur_textures.get(&t.id));
    if app.rotation_veil > 0.0 {
        draw_blur_morph_veil(&fg, screen, app.rotation_veil, active_blur_tex, scheme);
    }
    if app.sheet_veil > 0.0 {
        draw_blur_morph_veil(&fg, screen, app.sheet_veil, active_blur_tex, scheme);
    }
}

// ===========================================================================
// 1. TABLET SHELL — 1:1 DESKTOP LUMIFY CLONE (Both Portrait & Landscape!)
// ===========================================================================

fn render_tablet_desktop_clone(app: &mut LumifyMobileApp, root_ui: &mut Ui, glass: f32) {
    let scheme = app.active_scheme;
    let is_oled = app.theme_cfg.style == ThemeStyle::ExtraDark;
    let bg = if is_oled {
        Color32::BLACK
    } else {
        to_c32(scheme.background)
    };
    let card_bg = if is_oled {
        Color32::from_rgb(10, 10, 12)
    } else {
        with_alpha(to_c32(scheme.surface_container_low), 0.92 - glass * 0.28)
    };
    let rim = with_alpha(Color32::WHITE, if glass > 0.5 { 0.22 } else { 0.09 });
    let eff_ms = app.effective_lyric_ms();

    // 1A. Top Bar (Exact Desktop Lumify: centered Home + Search Pill; right Jam & Blend, EQ, Lyrics, Profile)
    egui::Panel::top("desktop_top_bar")
        .exact_size(60.0)
        .frame(Frame::new().fill(bg).inner_margin(Margin::symmetric(14, 8)))
        .show_separator_line(false)
        .show(root_ui, |ui| {
            let is_tr = app.is_tr();
            let top_w = ui.available_width();
            ui.horizontal(|ui| {
                // Left spacer aligns with 72px rail on wide/landscape tablets
                let left_sp = if top_w >= 860.0 { 74.0 } else { 8.0 };
                ui.add_space(left_sp);

                // Center: Home circle + wide rounded Search Pill
                let center_w = (top_w - left_sp - 280.0).clamp(170.0, 460.0);
                let pad_left = ((top_w - left_sp - 270.0 - center_w) * 0.5).max(0.0);
                ui.add_space(pad_left);

                if liquid_vec_button(
                    ui,
                    VecIcon::Home,
                    38.0,
                    18.0,
                    scheme,
                    false,
                    app.active_tab == MobileTab::Home && app.search_query.is_empty(),
                    glass,
                )
                .clicked()
                {
                    app.select_tab(MobileTab::Home);
                    app.search_query.clear();
                }
                ui.add_space(6.0);

                Frame::new()
                    .fill(with_alpha(to_c32(scheme.surface_container_high), 0.90 - glass * 0.2))
                    .corner_radius(CornerRadius::same(99))
                    .stroke(Stroke::new(1.0, rim))
                    .inner_margin(Margin::symmetric(14, 6))
                    .show(ui, |ui| {
                        ui.set_width((center_w - 50.0).max(160.0));
                        ui.horizontal(|ui| {
                            let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            draw_vec_icon(
                                ui.painter(),
                                ic_r.center(),
                                15.0,
                                VecIcon::Search,
                                to_c32(scheme.on_surface_variant),
                            );
                            let hint = if is_tr {
                                "Şarkı veya albüm ara (YouTube Music)"
                            } else {
                                "Search songs or albums (YouTube Music)"
                            };
                            let right_icons_w = if app.search_query.is_empty() { 32.0 } else { 58.0 };
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut app.search_query)
                                    .frame(Frame::NONE)
                                    .hint_text(hint)
                                    .desired_width((ui.available_width() - right_icons_w).max(80.0)),
                            );
                            if !app.search_query.is_empty()
                                && ghost_vec_button(ui, VecIcon::Close, 22.0, 12.0, scheme, false)
                                    .clicked()
                            {
                                app.search_query.clear();
                                app.search_results.clear();
                            }
                            if ghost_vec_button(
                                ui,
                                VecIcon::Discover,
                                26.0,
                                16.0,
                                scheme,
                                app.active_tab == MobileTab::Discover,
                            )
                            .clicked()
                            {
                                app.select_tab(MobileTab::Discover);
                            }
                            if resp.changed() || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                                app.select_tab(MobileTab::Home);
                                if app.search_query.trim().len() >= 2 {
                                    app.trigger_search();
                                }
                            }
                        });
                    });

                // Right Controls: Jam & Blend + EQ + Lyrics toggle + Circular Profile Avatar
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let av_char = app
                        .settings
                        .profile
                        .display_name
                        .chars()
                        .next()
                        .or_else(|| app.settings.profile.username.chars().next())
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_else(|| "L".into());
                    if liquid_circle_button(
                        ui,
                        &av_char,
                        36.0,
                        scheme,
                        app.settings.profile.signed_in,
                        app.profile_modal_open,
                        glass,
                    )
                    .clicked()
                    {
                        app.profile_modal_open = true;
                    }

                    if liquid_vec_button(
                        ui,
                        VecIcon::Lyrics,
                        36.0,
                        17.0,
                        scheme,
                        false,
                        app.lyrics_panel_open,
                        glass,
                    )
                    .clicked()
                    {
                        app.lyrics_panel_open = !app.lyrics_panel_open;
                    }

                    if ghost_vec_button(
                        ui,
                        VecIcon::Equalizer,
                        36.0,
                        17.0,
                        scheme,
                        app.active_tab == MobileTab::Settings && app.settings_subtab == 0,
                    )
                    .clicked()
                    {
                        app.settings_subtab = 0;
                        app.select_tab(MobileTab::Settings);
                    }

                    let jam_lbl = if let Some(j) = &app.active_jam {
                        format!("● Jam · {}", j.participant_count)
                    } else {
                        "Jam & Blend".to_string()
                    };
                    if liquid_pill_button(
                        ui,
                        &jam_lbl,
                        scheme,
                        false,
                        app.active_jam.is_some() || app.jam_modal_open,
                        glass,
                    )
                    .clicked()
                    {
                        app.jam_modal_open = true;
                    }
                });
            });
        });

    // 1B. Bottom 3-Zone Desktop Playback Bar (84px)
    egui::Panel::bottom("desktop_bottom_dock")
        .exact_size(86.0)
        .frame(Frame::new().fill(bg).inner_margin(Margin::symmetric(12, 8)))
        .show_separator_line(false)
        .show(root_ui, |ui| {
            Frame::new()
                .fill(card_bg)
                .corner_radius(CornerRadius::same(22))
                .stroke(Stroke::new(1.0, rim))
                .inner_margin(Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    let total_w = ui.available_width();
                    let left_w = (total_w * 0.27).clamp(150.0, 290.0);
                    let right_w = (total_w * 0.25).clamp(140.0, 260.0);
                    let mid_w = (total_w - left_w - right_w - 24.0).max(200.0);

                    ui.horizontal(|ui| {
                        // Left Zone: Cover + Title + Artist + Vector Heart
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 54.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                if let Some(tr) = app.current_track().cloned() {
                                    let (cov_r, cov_resp) =
                                        ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
                                    draw_rounded_cover(
                                        ui,
                                        cov_r,
                                        app.cover_textures.get(&tr.id),
                                        scheme,
                                        11.0,
                                    );
                                    if cov_resp.clicked() {
                                        app.fullscreen_lyrics = true;
                                        app.sheet_veil = 0.02;
                                    }
                                    ui.add_space(8.0);
                                    ui.vertical(|ui| {
                                        ui.set_max_width((left_w - 102.0).max(60.0));
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&tr.title)
                                                    .size(13.5)
                                                    .strong()
                                                    .color(to_c32(scheme.on_surface)),
                                            )
                                            .truncate(),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&tr.artist)
                                                    .size(11.5)
                                                    .color(to_c32(scheme.on_surface_variant)),
                                            )
                                            .truncate(),
                                        );
                                    });
                                    let liked = app.liked_ids.contains(&tr.id);
                                    if ghost_vec_button(ui, VecIcon::Heart(liked), 32.0, 16.0, scheme, liked)
                                        .clicked()
                                    {
                                        app.toggle_like(&tr);
                                    }
                                } else {
                                    ui.label(
                                        RichText::new("Lumify")
                                            .font(FontId::new(16.0, FontFamily::Name("Brand".into())))
                                            .color(to_c32(scheme.on_surface_variant)),
                                    );
                                }
                            },
                        );

                        ui.add_space(12.0);

                        // Center Zone: 5 Vector Transport Controls + Expanding Seek Bar
                        ui.allocate_ui_with_layout(
                            Vec2::new(mid_w, 56.0),
                            Layout::top_down(Align::Center),
                            |ui| {
                                ui.horizontal(|ui| {
                                    let ctrl_w = 212.0;
                                    ui.add_space(((mid_w - ctrl_w) * 0.5).max(0.0));
                                    if ghost_vec_button(
                                        ui,
                                        VecIcon::Shuffle(app.shuffle_mode),
                                        34.0,
                                        16.0,
                                        scheme,
                                        app.shuffle_mode != ShuffleMode::Off,
                                    )
                                    .clicked()
                                    {
                                        app.shuffle_mode = match app.shuffle_mode {
                                            ShuffleMode::Off => ShuffleMode::Normal,
                                            ShuffleMode::Normal => ShuffleMode::SmartAi,
                                            ShuffleMode::SmartAi => ShuffleMode::Off,
                                        };
                                    }
                                    if ghost_vec_button(ui, VecIcon::Prev, 36.0, 17.0, scheme, false)
                                        .clicked()
                                    {
                                        app.prev_track();
                                    }
                                    let play_ic = if app.playback_status == PlaybackStatus::Playing {
                                        VecIcon::Pause
                                    } else {
                                        VecIcon::Play
                                    };
                                    if liquid_vec_button(ui, play_ic, 42.0, 19.0, scheme, true, false, glass)
                                        .clicked()
                                    {
                                        app.toggle_play_pause();
                                    }
                                    if ghost_vec_button(ui, VecIcon::Next, 36.0, 17.0, scheme, false)
                                        .clicked()
                                    {
                                        app.next_track();
                                    }
                                    if ghost_vec_button(
                                        ui,
                                        VecIcon::Repeat(app.repeat_mode),
                                        34.0,
                                        16.0,
                                        scheme,
                                        app.repeat_mode != RepeatMode::Off,
                                    )
                                    .clicked()
                                    {
                                        app.repeat_mode = match app.repeat_mode {
                                            RepeatMode::Off => RepeatMode::All,
                                            RepeatMode::All => RepeatMode::One,
                                            RepeatMode::One => RepeatMode::Off,
                                        };
                                    }
                                });

                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(fmt_ms(app.position_ms))
                                            .size(10.5)
                                            .color(to_c32(scheme.on_surface_variant)),
                                    );
                                    let ratio = if app.duration_ms > 0 {
                                        (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
                                    } else {
                                        0.0
                                    };
                                    let bar_w = (mid_w - 86.0).max(80.0);
                                    let mut seek_req = None;
                                    ui.allocate_ui(Vec2::new(bar_w, 16.0), |ui| {
                                        seek_req = expanding_seek_slider(ui, ratio, scheme);
                                    });
                                    if let Some(nr) = seek_req {
                                        app.seek_to_ratio(nr);
                                    }
                                    ui.label(
                                        RichText::new(fmt_ms(app.duration_ms))
                                            .size(10.5)
                                            .color(to_c32(scheme.on_surface_variant)),
                                    );
                                });
                            },
                        );

                        ui.add_space(12.0);

                        // Right Zone: Fullscreen + Volume Icon + Volume Slider
                        ui.allocate_ui_with_layout(
                            Vec2::new(right_w, 54.0),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                let vol_w = (right_w - 92.0).clamp(52.0, 110.0);
                                let mut vol_req = None;
                                ui.allocate_ui(Vec2::new(vol_w, 22.0), |ui| {
                                    vol_req = expanding_seek_slider(ui, app.settings.volume, scheme);
                                });
                                if let Some(nv) = vol_req {
                                    app.settings.volume = nv;
                                    app.audio.set_volume(nv);
                                }
                                let muted = app.settings.volume <= 0.01;
                                if ghost_vec_button(ui, VecIcon::Volume(muted), 34.0, 17.0, scheme, false)
                                    .clicked()
                                {
                                    if muted {
                                        app.settings.volume = app.pre_mute_volume.max(0.5);
                                    } else {
                                        app.pre_mute_volume = app.settings.volume;
                                        app.settings.volume = 0.0;
                                    }
                                    app.audio.set_volume(app.settings.volume);
                                }
                                if ghost_vec_button(ui, VecIcon::Expand, 34.0, 16.0, scheme, false)
                                    .clicked()
                                {
                                    app.fullscreen_lyrics = true;
                                    app.sheet_veil = 0.02;
                                }
                            },
                        );
                    });
                });
        });

    // 1C. Left 72px Icon-Only Nav Rail (Spinning L Easter Egg + Spring Sliding Active Pill!)
    egui::Panel::left("desktop_nav_rail")
        .exact_size(76.0)
        .frame(Frame::new().fill(bg).inner_margin(Margin::symmetric(10, 4)))
        .show_separator_line(false)
        .show(root_ui, |ui| {
            Frame::new()
                .fill(card_bg)
                .corner_radius(CornerRadius::same(22))
                .stroke(Stroke::new(1.0, rim))
                .inner_margin(Margin::symmetric(6, 12))
                .show(ui, |ui| {
                    ui.set_height(ui.available_height());
                    ui.vertical_centered(|ui| {
                        // Spinning L Brand Logo (5 taps -> Lumiya modal, identical to Desktop!)
                        let (logo_r, logo_resp) =
                            ui.allocate_exact_size(Vec2::splat(42.0), Sense::click());
                        let p = ui.painter();
                        p.circle_filled(logo_r.center(), 20.0, to_c32(scheme.primary_container));
                        p.circle_stroke(
                            logo_r.center(),
                            20.0,
                            Stroke::new(1.2, with_alpha(to_c32(scheme.primary), 0.55)),
                        );
                        // Visual orbit dot showing smooth spring rotation
                        let ang = app.logo_angle.value;
                        let orb = Pos2::new(
                            logo_r.center().x + ang.cos() * 15.0,
                            logo_r.center().y + ang.sin() * 15.0,
                        );
                        p.circle_filled(orb, 2.6, to_c32(scheme.primary));
                        p.text(
                            logo_r.center(),
                            Align2::CENTER_CENTER,
                            "L",
                            FontId::new(20.0, FontFamily::Name("Brand".into())),
                            to_c32(scheme.on_primary_container),
                        );
                        if logo_resp.clicked() {
                            let next_a = app.logo_angle.target + std::f32::consts::TAU;
                            app.logo_angle.set_target(next_a);
                            app.logo_angle.impulse(8.0);
                            app.logo_clicks = app.logo_clicks.saturating_add(1);
                            if app.logo_clicks >= 5 {
                                app.logo_clicks = 0;
                                app.lumiya_modal_open = true;
                            }
                        }

                        ui.add_space(18.0);

                        // Sliding Active Pill + ALL 5 Exact Desktop Nav Icons (54px vertical pitch!)
                        let rail_top = ui.cursor().top();
                        let pill_y = rail_top + app.nav_pill_y.value;
                        let pill_rect = Rect::from_center_size(
                            Pos2::new(ui.max_rect().center().x, pill_y + 23.0),
                            Vec2::splat(44.0),
                        );
                        ui.painter().rect_filled(
                            pill_rect,
                            CornerRadius::same(15),
                            to_c32(scheme.primary_container),
                        );
                        ui.painter().rect_stroke(
                            pill_rect,
                            CornerRadius::same(15),
                            Stroke::new(1.1, with_alpha(to_c32(scheme.primary), 0.45)),
                            StrokeKind::Inside,
                        );

                        for (tab, ic) in [
                            (MobileTab::Home, VecIcon::Home),
                            (MobileTab::Discover, VecIcon::Discover),
                            (MobileTab::Library, VecIcon::Library),
                            (MobileTab::Appearance, VecIcon::Appearance),
                            (MobileTab::Settings, VecIcon::Settings),
                        ] {
                            let sel = app.active_tab == tab;
                            let (r, resp) = ui.allocate_exact_size(Vec2::new(44.0, 46.0), Sense::click());
                            let fg = if sel {
                                to_c32(scheme.primary)
                            } else {
                                to_c32(scheme.on_surface_variant)
                            };
                            draw_vec_icon(ui.painter(), r.center(), 20.0, ic, fg);
                            if resp.clicked() {
                                app.select_tab(tab);
                            }
                            ui.add_space(8.0);
                        }

                        // Exact Desktop Bottom Rail Quick Shortcuts (+ Create/Library & Liked Heart)
                        let rem_h = (ui.available_height() - 94.0).max(12.0);
                        ui.add_space(rem_h);
                        if ghost_vec_button(ui, VecIcon::Plus, 40.0, 18.0, scheme, false).clicked() {
                            app.library_section = LibrarySection::Playlists;
                            app.selected_playlist_id = None;
                            app.select_tab(MobileTab::Library);
                        }
                        ui.add_space(6.0);
                        let liked_active = app.active_tab == MobileTab::Library
                            && app.library_section == LibrarySection::Liked;
                        if ghost_vec_button(
                            ui,
                            VecIcon::Heart(!app.liked_ids.is_empty()),
                            40.0,
                            18.0,
                            scheme,
                            liked_active,
                        )
                        .clicked()
                        {
                            app.library_section = LibrarySection::Liked;
                            app.selected_playlist_id = None;
                            app.select_tab(MobileTab::Library);
                        }
                    });
                });
        });

    // 1D. Right Panel (318px on wide tablets, scales gracefully on Portrait tablets — Full-Bleed Blurred Cover + Karaoke!)
    if app.lyrics_panel_open {
        let screen_w = root_ui.ctx().content_rect().width();
        let right_panel_w = if screen_w >= 920.0 {
            318.0
        } else if screen_w >= 720.0 {
            262.0
        } else {
            224.0
        };
        egui::Panel::right("desktop_right_panel")
            .exact_size(right_panel_w)
            .frame(Frame::new().fill(bg).inner_margin(Margin::symmetric(10, 4)))
            .show_separator_line(false)
            .show(root_ui, |ui| {
                Frame::new()
                    .fill(card_bg)
                    .corner_radius(CornerRadius::same(22))
                    .stroke(Stroke::new(1.0, rim))
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        ui.set_height(ui.available_height());
                        if let Some(tr) = app.current_track().cloned() {
                            // Full-bleed cover spanning the ENTIRE top of the right panel, melting smoothly down!
                            let cov_w = ui.available_width();
                            let cov_h = (cov_w * 0.82).clamp(170.0, 250.0);
                            let (cov_r, cov_resp) =
                                ui.allocate_exact_size(Vec2::new(cov_w, cov_h), Sense::click());
                            draw_melted_cover(
                                ui,
                                cov_r,
                                app.cover_textures.get(&tr.id),
                                app.blur_textures.get(&tr.id),
                                scheme,
                                card_bg,
                                20.0,
                            );
                            if cov_resp.clicked() {
                                app.fullscreen_lyrics = true;
                                app.sheet_veil = 0.02;
                            }

                            Frame::new()
                                .inner_margin(Margin::symmetric(14, 6))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.set_max_width((cov_w - 110.0).max(100.0));
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&tr.title)
                                                        .size(16.0)
                                                        .strong()
                                                        .color(to_c32(scheme.on_surface)),
                                                )
                                                .truncate(),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&tr.artist)
                                                        .size(12.5)
                                                        .color(to_c32(scheme.on_surface_variant)),
                                                )
                                                .truncate(),
                                            );
                                        });
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if ghost_vec_button(
                                                ui,
                                                VecIcon::Expand,
                                                32.0,
                                                16.0,
                                                scheme,
                                                false,
                                            )
                                            .clicked()
                                            {
                                                app.fullscreen_lyrics = true;
                                                app.sheet_veil = 0.02;
                                            }
                                            let liked = app.liked_ids.contains(&tr.id);
                                            if ghost_vec_button(
                                                ui,
                                                VecIcon::Heart(liked),
                                                32.0,
                                                16.0,
                                                scheme,
                                                liked,
                                            )
                                            .clicked()
                                            {
                                                app.toggle_like(&tr);
                                            }
                                        });
                                    });

                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(app.l("Şarkı Sözleri", "Lyrics"))
                                            .size(11.5)
                                            .strong()
                                            .color(to_c32(scheme.primary)),
                                    );
                                    ui.add_space(4.0);

                                    if let Some(ms) = draw_karaoke_lyrics_list(
                                        ui,
                                        &app.lyrics,
                                        &app.translated_lyrics,
                                        app.settings.lyrics_translate_enabled,
                                        app.active_lyric_idx,
                                        eff_ms,
                                        scheme,
                                        false,
                                        16.5,
                                    ) && app.duration_ms > 0
                                    {
                                        app.seek_to_ratio(ms as f32 / app.duration_ms as f32);
                                    }
                                });
                        } else {
                            ui.centered_and_justified(|ui| {
                                ui.label(
                                    RichText::new(app.l(
                                        "Bir şarkı aç — kapak & senkron sözler burada parlayacak.",
                                        "Play a song — cover & synced lyrics appear here.",
                                    ))
                                    .size(13.0)
                                    .color(to_c32(scheme.on_surface_variant)),
                                );
                            });
                        }
                    });
            });
    }

    // 1E. Center Stage Card (Exact Desktop Frosted Rounded Stage!)
    egui::CentralPanel::default()
        .frame(Frame::new().fill(bg).inner_margin(Margin::symmetric(4, 4)))
        .show(root_ui, |ui| {
            Frame::new()
                .fill(card_bg)
                .corner_radius(CornerRadius::same(22))
                .stroke(Stroke::new(1.0, rim))
                .inner_margin(Margin::symmetric(18, 16))
                .show(ui, |ui| {
                    ui.set_height(ui.available_height());
                    render_shared_center_content(app, ui, glass, true);
                });
        });
}

// ===========================================================================
// 2. PHONE SHELL (Portrait-Locked, 4 Bottom Tabs + Spotify-Style Mini-Player)
// ===========================================================================

fn render_phone_shell(app: &mut LumifyMobileApp, root_ui: &mut Ui, glass: f32) {
    let scheme = app.active_scheme;
    let bg = if app.theme_cfg.style == ThemeStyle::ExtraDark {
        Color32::BLACK
    } else {
        to_c32(scheme.background)
    };

    // Bottom Navigation Bar (4 tabs: Ana Sayfa, Kitaplık, Görünüm, Ayarlar) + Mini-Player Dock above it
    egui::Panel::bottom("phone_bottom")
        .frame(Frame::new().fill(bg).inner_margin(Margin::symmetric(10, 6)))
        .show_separator_line(false)
        .show(root_ui, |ui| {
            // Spotify-style compact Mini-Player Dock directly above the 4 bottom tabs
            if let Some(cur) = app.current_track().cloned() {
                let ratio = if app.duration_ms > 0 {
                    (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let dock_bg = with_alpha(to_c32(scheme.surface_container_high), 0.96 - glass * 0.2);
                Frame::new()
                    .fill(dock_bg)
                    .corner_radius(CornerRadius::same(18))
                    .stroke(Stroke::new(
                        1.0,
                        with_alpha(Color32::WHITE, 0.14 + glass * 0.2),
                    ))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        let resp = ui.horizontal(|ui| {
                            let (cov_rect, cov_resp) =
                                ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
                            draw_rounded_cover(
                                ui,
                                cov_rect,
                                app.cover_textures.get(&cur.id),
                                scheme,
                                10.0,
                            );
                            if cov_resp.clicked() {
                                app.now_playing_open = true;
                                app.sheet_veil = 0.02;
                            }

                            ui.add_space(8.0);
                            let info_resp = ui
                                .vertical(|ui| {
                                    ui.set_max_width((ui.available_width() - 96.0).max(90.0));
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&cur.title)
                                                .size(13.5)
                                                .strong()
                                                .color(to_c32(scheme.on_surface)),
                                        )
                                        .truncate(),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&cur.artist)
                                                .size(11.5)
                                                .color(to_c32(scheme.on_surface_variant)),
                                        )
                                        .truncate(),
                                    );
                                })
                                .response
                                .interact(Sense::click());
                            if info_resp.clicked() {
                                app.now_playing_open = true;
                                app.sheet_veil = 0.02;
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ghost_vec_button(ui, VecIcon::Next, 34.0, 17.0, scheme, false)
                                    .clicked()
                                {
                                    app.next_track();
                                }
                                let ic = if app.playback_status == PlaybackStatus::Playing {
                                    VecIcon::Pause
                                } else {
                                    VecIcon::Play
                                };
                                if liquid_vec_button(ui, ic, 38.0, 17.0, scheme, true, false, glass)
                                    .clicked()
                                {
                                    app.toggle_play_pause();
                                }
                            });
                        });
                        let bar_rect = Rect::from_min_size(
                            Pos2::new(resp.response.rect.left(), resp.response.rect.bottom() + 4.0),
                            Vec2::new(resp.response.rect.width(), 2.5),
                        );
                        ui.painter().rect_filled(
                            bar_rect,
                            CornerRadius::same(2),
                            with_alpha(to_c32(scheme.on_surface), 0.14),
                        );
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                bar_rect.min,
                                Vec2::new(bar_rect.width() * ratio, 2.5),
                            ),
                            CornerRadius::same(2),
                            to_c32(scheme.primary),
                        );
                    });
                ui.add_space(6.0);
            }

            // 4 Bottom Navigation Tabs with crisp vector icons!
            let tabs = [
                (MobileTab::Home, VecIcon::Home, app.l("Ana Sayfa", "Home")),
                (MobileTab::Library, VecIcon::Library, app.l("Kitaplık", "Library")),
                (MobileTab::Appearance, VecIcon::Appearance, app.l("Görünüm", "Style")),
                (MobileTab::Settings, VecIcon::Settings, app.l("Ayarlar", "Settings")),
            ];
            ui.columns(4, |cols| {
                for (i, (tab, ic, label)) in tabs.iter().enumerate() {
                    cols[i].vertical_centered(|ui| {
                        let sel = app.active_tab == *tab;
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(68.0, 44.0), Sense::click());
                        let p = ui.painter();
                        if sel {
                            let pill = Rect::from_center_size(
                                Pos2::new(r.center().x, r.top() + 14.0),
                                Vec2::new(50.0, 26.0),
                            );
                            p.rect_filled(pill, CornerRadius::same(13), to_c32(scheme.primary_container));
                        }
                        let col = if sel {
                            to_c32(scheme.primary)
                        } else {
                            to_c32(scheme.on_surface_variant)
                        };
                        draw_vec_icon(p, Pos2::new(r.center().x, r.top() + 14.0), 18.0, *ic, col);
                        p.text(
                            Pos2::new(r.center().x, r.bottom() - 6.0),
                            Align2::CENTER_CENTER,
                            *label,
                            FontId::new(10.5, FontFamily::Name("Bold".into())),
                            col,
                        );
                        if resp.clicked() {
                            app.select_tab(*tab);
                        }
                    });
                }
            });
        });

    egui::CentralPanel::default()
        .frame(Frame::new().fill(bg).inner_margin(Margin::symmetric(14, 10)))
        .show(root_ui, |ui| {
            // Top bar: Lumify Brand + Jam & Blend + Profile Avatar
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Lumify")
                        .font(FontId::new(22.0, FontFamily::Name("Brand".into())))
                        .color(to_c32(scheme.primary)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let av_char = app
                        .settings
                        .profile
                        .display_name
                        .chars()
                        .next()
                        .or_else(|| app.settings.profile.username.chars().next())
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_else(|| "L".to_string());
                    if liquid_circle_button(
                        ui,
                        &av_char,
                        36.0,
                        scheme,
                        app.settings.profile.signed_in,
                        app.profile_modal_open,
                        glass,
                    )
                    .clicked()
                    {
                        app.profile_modal_open = true;
                    }
                    let jam_txt = if app.active_jam.is_some() {
                        "● Jam"
                    } else {
                        "Jam & Blend"
                    };
                    if liquid_pill_button(
                        ui,
                        jam_txt,
                        scheme,
                        false,
                        app.active_jam.is_some(),
                        glass,
                    )
                    .clicked()
                    {
                        app.jam_modal_open = true;
                    }
                });
            });
            ui.add_space(8.0);

            render_shared_center_content(app, ui, glass, false);
        });
}

// ===========================================================================
// 3. PHONE NOW PLAYING (Blurred Lower-Edge Cover + Glow + Tappable Lyrics!)
// ===========================================================================

fn render_phone_now_playing(app: &mut LumifyMobileApp, root_ui: &mut Ui, glass: f32) {
    let scheme = app.active_scheme;
    let bg = if app.theme_cfg.style == ThemeStyle::ExtraDark {
        Color32::BLACK
    } else {
        to_c32(scheme.background)
    };
    let Some(track) = app.current_track().cloned() else {
        app.now_playing_open = false;
        return;
    };

    egui::CentralPanel::default()
        .frame(Frame::new().fill(bg).inner_margin(Margin::symmetric(16, 12)))
        .show(root_ui, |ui| {
            let full_rect = ui.max_rect();
            draw_reactive_ambient_glow(
                ui.painter(),
                full_rect,
                scheme,
                app.bass_spring.value,
                app.mid_spring.value,
                app.treble_spring.value,
                app.settings.fullscreen_effect_strength,
                app.time_secs,
                u32::from(app.settings.fullscreen_visualizer_mode),
            );

            ui.horizontal(|ui| {
                if liquid_vec_button(ui, VecIcon::ChevronDown, 38.0, 18.0, scheme, false, false, glass)
                    .clicked()
                {
                    app.now_playing_open = false;
                    app.sheet_veil = 0.02;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if liquid_pill_button(ui, "Jam & Blend", scheme, false, app.active_jam.is_some(), glass)
                        .clicked()
                    {
                        app.jam_modal_open = true;
                    }
                });
            });
            ui.add_space(10.0);

            // Large Album Cover at top with PROGRESSIVE BLURRED LOWER EDGE melting into background!
            let cover_side = (ui.available_width() - 16.0).clamp(200.0, 340.0);
            ui.vertical_centered(|ui| {
                let (cov_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(cover_side), Sense::hover());
                draw_melted_cover(
                    ui,
                    cov_rect,
                    app.cover_textures.get(&track.id),
                    app.blur_textures.get(&track.id),
                    scheme,
                    bg,
                    26.0,
                );
            });
            ui.add_space(10.0);

            // Title + Artist + Vector Heart
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 56.0).max(120.0));
                    ui.add(
                        egui::Label::new(
                            RichText::new(&track.title)
                                .font(FontId::new(20.0, FontFamily::Name("Bold".into())))
                                .color(to_c32(scheme.on_surface)),
                        )
                        .truncate(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(&track.artist)
                                .size(14.0)
                                .color(to_c32(scheme.on_surface_variant)),
                        )
                        .truncate(),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let liked = app.liked_ids.contains(&track.id);
                    if liquid_vec_button(ui, VecIcon::Heart(liked), 40.0, 19.0, scheme, false, liked, glass)
                        .clicked()
                    {
                        app.toggle_like(&track);
                    }
                });
            });
            ui.add_space(10.0);

            // Compact 1–2 line synced lyrics card directly below cover (TAPPABLE + Vector Expand icon!)
            let cur_line = app
                .active_lyric_idx
                .and_then(|i| app.lyrics.get(i))
                .map(|l| l.text.as_str())
                .unwrap_or_else(|| app.lyrics.first().map(|l| l.text.as_str()).unwrap_or("● ● ●"));
            let next_line = app
                .active_lyric_idx
                .and_then(|i| app.lyrics.get(i + 1))
                .map(|l| l.text.as_str())
                .unwrap_or("");

            let lyr_frame = Frame::new()
                .fill(with_alpha(to_c32(scheme.surface_container_high), 0.72))
                .corner_radius(CornerRadius::same(18))
                .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.14)))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let tap_resp = ui
                            .vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 48.0).max(120.0));
                                ui.label(
                                    RichText::new(cur_line)
                                        .size(14.5)
                                        .strong()
                                        .color(to_c32(scheme.on_surface)),
                                );
                                if !next_line.is_empty() {
                                    ui.label(
                                        RichText::new(next_line)
                                            .size(12.5)
                                            .color(with_alpha(to_c32(scheme.on_surface), 0.55)),
                                    );
                                }
                            })
                            .response
                            .interact(Sense::click());
                        if tap_resp.clicked() {
                            app.fullscreen_lyrics = true;
                            app.sheet_veil = 0.02;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if liquid_vec_button(ui, VecIcon::Expand, 36.0, 17.0, scheme, false, false, glass)
                                .clicked()
                            {
                                app.fullscreen_lyrics = true;
                                app.sheet_veil = 0.02;
                            }
                        });
                    });
                });
            if lyr_frame.response.interact(Sense::click()).clicked() {
                app.fullscreen_lyrics = true;
                app.sheet_veil = 0.02;
            }
            ui.add_space(12.0);

            // Expanding Seek Slider + Timestamps
            let ratio = if app.duration_ms > 0 {
                (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if let Some(new_r) = expanding_seek_slider(ui, ratio, scheme) {
                app.seek_to_ratio(new_r);
            }
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(fmt_ms(app.position_ms))
                        .size(11.0)
                        .color(to_c32(scheme.on_surface_variant)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(fmt_ms(app.duration_ms))
                            .size(11.0)
                            .color(to_c32(scheme.on_surface_variant)),
                    );
                });
            });
            ui.add_space(10.0);

            // Full Spring-Animated Vector Transport Controls (Shuffle/AI Mix, Prev, Play/Pause, Next, Repeat)
            ui.horizontal(|ui| {
                let avail = ui.available_width();
                ui.add_space(((avail - 280.0) * 0.5).max(0.0));
                if liquid_vec_button(
                    ui,
                    VecIcon::Shuffle(app.shuffle_mode),
                    44.0,
                    19.0,
                    scheme,
                    false,
                    app.shuffle_mode != ShuffleMode::Off,
                    glass,
                )
                .clicked()
                {
                    app.shuffle_mode = match app.shuffle_mode {
                        ShuffleMode::Off => ShuffleMode::Normal,
                        ShuffleMode::Normal => ShuffleMode::SmartAi,
                        ShuffleMode::SmartAi => ShuffleMode::Off,
                    };
                }
                ui.add_space(8.0);
                if liquid_vec_button(ui, VecIcon::Prev, 48.0, 21.0, scheme, false, false, glass)
                    .clicked()
                {
                    app.prev_track();
                }
                ui.add_space(10.0);
                let play_ic = if app.playback_status == PlaybackStatus::Playing {
                    VecIcon::Pause
                } else {
                    VecIcon::Play
                };
                if liquid_vec_button(ui, play_ic, 62.0, 26.0, scheme, true, false, glass).clicked() {
                    app.toggle_play_pause();
                }
                ui.add_space(10.0);
                if liquid_vec_button(ui, VecIcon::Next, 48.0, 21.0, scheme, false, false, glass)
                    .clicked()
                {
                    app.next_track();
                }
                ui.add_space(8.0);
                if liquid_vec_button(
                    ui,
                    VecIcon::Repeat(app.repeat_mode),
                    44.0,
                    19.0,
                    scheme,
                    false,
                    app.repeat_mode != RepeatMode::Off,
                    glass,
                )
                .clicked()
                {
                    app.repeat_mode = match app.repeat_mode {
                        RepeatMode::Off => RepeatMode::All,
                        RepeatMode::All => RepeatMode::One,
                        RepeatMode::One => RepeatMode::Off,
                    };
                }
            });
        });
}

// ===========================================================================
// 4. FULLSCREEN LYRICS (Portrait Mobile + PC-Identical Landscape Split-Stage!)
// ===========================================================================

fn render_fullscreen_lyrics(
    app: &mut LumifyMobileApp,
    root_ui: &mut Ui,
    is_tablet: bool,
    is_landscape: bool,
    glass: f32,
) {
    let scheme = app.active_scheme;
    let bg = if app.theme_cfg.style == ThemeStyle::ExtraDark {
        Color32::BLACK
    } else {
        to_c32(scheme.background)
    };
    let track = app.current_track().cloned();
    let eff_ms = app.effective_lyric_ms();

    egui::CentralPanel::default()
        .frame(Frame::new().fill(bg).inner_margin(Margin::symmetric(14, 10)))
        .show(root_ui, |ui| {
            let full = ui.max_rect();
            if is_landscape || is_tablet {
                let btex = track.as_ref().and_then(|t| app.blur_textures.get(&t.id));
                draw_fullscreen_split_backdrop(
                    ui.painter(),
                    full,
                    btex,
                    bg,
                    app.bass_spring.value,
                    app.settings.fullscreen_effect_strength,
                );
            }
            draw_reactive_ambient_glow(
                ui.painter(),
                full,
                scheme,
                app.bass_spring.value,
                app.mid_spring.value,
                app.treble_spring.value,
                app.settings.fullscreen_effect_strength,
                app.time_secs,
                u32::from(app.settings.fullscreen_visualizer_mode),
            );

            // Top Bar: Tablet uses Desktop full pills ("Efekt: ...", "Güç: ...", "Çevir"); Phone uses compact icons!
            ui.horizontal(|ui| {
                if liquid_vec_button(ui, VecIcon::Back, 36.0, 17.0, scheme, false, false, glass)
                    .clicked()
                {
                    app.fullscreen_lyrics = false;
                    app.sheet_veil = 0.02;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if liquid_pill_button(ui, "Aa", scheme, false, false, glass).clicked() {
                        app.fs_font_size = if app.fs_font_size >= 27.0 {
                            20.0
                        } else {
                            app.fs_font_size + 3.5
                        };
                    }
                    let translate_clicked = if is_tablet {
                        liquid_pill_button(
                            ui,
                            app.l("Çevir", "Translate"),
                            scheme,
                            false,
                            app.settings.lyrics_translate_enabled,
                            glass,
                        )
                        .clicked()
                    } else {
                        liquid_vec_button(
                            ui,
                            VecIcon::Translate,
                            36.0,
                            17.0,
                            scheme,
                            false,
                            app.settings.lyrics_translate_enabled,
                            glass,
                        )
                        .clicked()
                    };
                    if translate_clicked {
                        app.settings.lyrics_translate_enabled = !app.settings.lyrics_translate_enabled;
                        app.persist_all();
                        if app.settings.lyrics_translate_enabled && !app.lyrics.is_empty() {
                            let lines = app.lyrics.clone();
                            let lang = app.settings.lyrics_translate_lang.clone();
                            let tx = app.tx.clone();
                            app.rt.spawn(async move {
                                if let Ok(tr) = lumify_lyrics::translate_lyrics(&lines, &lang).await
                                {
                                    let _ = tx.send(crate::state::AsyncEvent::LyricsTranslated(tr));
                                }
                            });
                        }
                    }
                    if liquid_pill_button(
                        ui,
                        app.l("Senkron", "Sync"),
                        scheme,
                        false,
                        app.fs_sync_open,
                        glass,
                    )
                    .clicked()
                    {
                        app.fs_sync_open = !app.fs_sync_open;
                    }
                    let guc_lbl = format!(
                        "{}: {:.1}x",
                        app.l("Güç", "Str"),
                        app.settings.fullscreen_effect_strength
                    );
                    if liquid_pill_button(ui, &guc_lbl, scheme, false, false, glass).clicked() {
                        app.settings.fullscreen_effect_strength =
                            if app.settings.fullscreen_effect_strength >= 2.4 {
                                0.8
                            } else {
                                app.settings.fullscreen_effect_strength + 0.4
                            };
                        app.persist_all();
                    }
                    let ef_short = match app.settings.fullscreen_visualizer_mode % 4 {
                        0 => app.l("Aurora Dalga", "Aurora Wave"),
                        1 => app.l("Spektrum", "Spectrum"),
                        2 => app.l("Halka", "Halo"),
                        _ => app.l("Sakin", "Calm"),
                    };
                    let ef_lbl = if is_tablet {
                        format!("{}: {ef_short}", app.l("Efekt", "Effect"))
                    } else {
                        ef_short.to_string()
                    };
                    if liquid_pill_button(ui, &ef_lbl, scheme, false, false, glass).clicked() {
                        app.settings.fullscreen_visualizer_mode =
                            (app.settings.fullscreen_visualizer_mode + 1) % 4;
                        app.persist_all();
                    }
                });
            });

            if app.fs_sync_open
                && let Some(ref tr) = track
            {
                ui.add_space(6.0);
                let cur_off = app
                    .settings
                    .lyrics_track_offsets_ms
                    .get(&tr.id)
                    .copied()
                    .unwrap_or(0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Senkron: {cur_off:+}ms"))
                            .size(12.0)
                            .strong()
                            .color(to_c32(scheme.primary)),
                    );
                    for delta in [-500, -100, 0, 100, 500] {
                        let lbl = if delta == 0 {
                            "0ms".to_string()
                        } else {
                            format!("{delta:+}ms")
                        };
                        if liquid_pill_button(ui, &lbl, scheme, false, delta == 0, glass).clicked()
                        {
                            let next_v = if delta == 0 {
                                0
                            } else {
                                (cur_off + delta).clamp(-8000, 8000)
                            };
                            app.settings
                                .lyrics_track_offsets_ms
                                .insert(tr.id.clone(), next_v);
                            app.persist_all();
                        }
                    }
                });
            }

            ui.add_space(8.0);

            if is_landscape || is_tablet {
                let mut seek_req = None;
                ui.columns(2, |cols| {
                    cols[0].vertical_centered(|ui| {
                        ui.add_space(16.0);
                        let cov_sz = (ui.available_height() * 0.48).clamp(150.0, 300.0);
                        let (cov_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(cov_sz), Sense::hover());
                        if let Some(ref tr) = track {
                            draw_rounded_cover(
                                ui,
                                cov_rect,
                                app.cover_textures.get(&tr.id),
                                scheme,
                                24.0,
                            );
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new(&tr.title)
                                    .font(FontId::new(19.0, FontFamily::Name("Bold".into())))
                                    .color(to_c32(scheme.on_surface)),
                            );
                            ui.label(
                                RichText::new(&tr.artist)
                                    .size(13.5)
                                    .color(to_c32(scheme.on_surface_variant)),
                            );
                        }
                        ui.add_space(10.0);
                        let ratio = if app.duration_ms > 0 {
                            (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        let seek_w = (cov_sz * 1.12).clamp(180.0, 340.0);
                        let mut fs_seek_req = None;
                        ui.horizontal(|ui| {
                            let pad = ((ui.available_width() - seek_w - 76.0) * 0.5).max(0.0);
                            ui.add_space(pad);
                            ui.label(
                                RichText::new(fmt_ms(app.position_ms))
                                    .size(11.0)
                                    .color(to_c32(scheme.on_surface_variant)),
                            );
                            ui.allocate_ui(Vec2::new(seek_w, 22.0), |ui| {
                                fs_seek_req = expanding_seek_slider(ui, ratio, scheme);
                            });
                            ui.label(
                                RichText::new(fmt_ms(app.duration_ms))
                                    .size(11.0)
                                    .color(to_c32(scheme.on_surface_variant)),
                            );
                        });
                        if let Some(nr) = fs_seek_req {
                            app.seek_to_ratio(nr);
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let w = ui.available_width();
                            ui.add_space(((w - 164.0) * 0.5).max(0.0));
                            if liquid_vec_button(ui, VecIcon::Prev, 44.0, 19.0, scheme, false, false, glass)
                                .clicked()
                            {
                                app.prev_track();
                            }
                            ui.add_space(8.0);
                            let ic = if app.playback_status == PlaybackStatus::Playing {
                                VecIcon::Pause
                            } else {
                                VecIcon::Play
                            };
                            if liquid_vec_button(ui, ic, 54.0, 23.0, scheme, true, false, glass)
                                .clicked()
                            {
                                app.toggle_play_pause();
                            }
                            ui.add_space(8.0);
                            if liquid_vec_button(ui, VecIcon::Next, 44.0, 19.0, scheme, false, false, glass)
                                .clicked()
                            {
                                app.next_track();
                            }
                        });
                    });

                    seek_req = draw_karaoke_lyrics_list(
                        &mut cols[1],
                        &app.lyrics,
                        &app.translated_lyrics,
                        app.settings.lyrics_translate_enabled,
                        app.active_lyric_idx,
                        eff_ms,
                        scheme,
                        false,
                        app.fs_font_size,
                    );
                });
                if let Some(ms) = seek_req
                    && app.duration_ms > 0
                {
                    app.seek_to_ratio(ms as f32 / app.duration_ms as f32);
                }
            } else {
                if let Some(ref tr) = track {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::hover());
                        draw_melted_cover(
                            ui,
                            r,
                            app.cover_textures.get(&tr.id),
                            app.blur_textures.get(&tr.id),
                            scheme,
                            bg,
                            12.0,
                        );
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&tr.title)
                                    .size(15.5)
                                    .strong()
                                    .color(to_c32(scheme.on_surface)),
                            );
                            ui.label(
                                RichText::new(&tr.artist)
                                    .size(12.5)
                                    .color(to_c32(scheme.on_surface_variant)),
                            );
                        });
                    });
                }
                ui.add_space(6.0);

                let lyr_h = (ui.available_height() - 96.0).max(160.0);
                let mut seek_req = None;
                ui.allocate_ui(Vec2::new(ui.available_width(), lyr_h), |ui| {
                    seek_req = draw_karaoke_lyrics_list(
                        ui,
                        &app.lyrics,
                        &app.translated_lyrics,
                        app.settings.lyrics_translate_enabled,
                        app.active_lyric_idx,
                        eff_ms,
                        scheme,
                        true,
                        app.fs_font_size,
                    );
                });
                if let Some(ms) = seek_req
                    && app.duration_ms > 0
                {
                    app.seek_to_ratio(ms as f32 / app.duration_ms as f32);
                }

                let ratio = if app.duration_ms > 0 {
                    (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if let Some(nr) = expanding_seek_slider(ui, ratio, scheme) {
                    app.seek_to_ratio(nr);
                }
                ui.horizontal(|ui| {
                    let w = ui.available_width();
                    ui.add_space(((w - 170.0) * 0.5).max(0.0));
                    if liquid_vec_button(ui, VecIcon::Prev, 44.0, 19.0, scheme, false, false, glass)
                        .clicked()
                    {
                        app.prev_track();
                    }
                    ui.add_space(10.0);
                    let ic = if app.playback_status == PlaybackStatus::Playing {
                        VecIcon::Pause
                    } else {
                        VecIcon::Play
                    };
                    if liquid_vec_button(ui, ic, 54.0, 23.0, scheme, true, false, glass).clicked() {
                        app.toggle_play_pause();
                    }
                    ui.add_space(10.0);
                    if liquid_vec_button(ui, VecIcon::Next, 44.0, 19.0, scheme, false, false, glass)
                        .clicked()
                    {
                        app.next_track();
                    }
                });
            }
        });
}

// ===========================================================================
// 5. SHARED DESKTOP-QUALITY CENTER STAGE (Home Grid, Library Strip, Studio, EQ)
// ===========================================================================

fn render_shared_center_content(
    app: &mut LumifyMobileApp,
    ui: &mut Ui,
    glass: f32,
    is_tablet: bool,
) {
    let scheme = app.active_scheme;
    let is_tr = app.is_tr();
    let stage_clip = ui.clip_rect().intersect(ui.max_rect());
    let veil_bg = if app.theme_cfg.style == ThemeStyle::ExtraDark {
        Color32::from_rgb(10, 10, 12)
    } else if is_tablet {
        to_c32(scheme.surface_container_low)
    } else {
        to_c32(scheme.background)
    };
    let shown_tab = app.display_tab();

    match shown_tab {
        MobileTab::Home => {
            // On Phone, show the Search Bar right at the top of Home (Tablet already has it in Desktop Top Bar!)
            if !is_tablet {
                ui.horizontal(|ui| {
                    let hint = if is_tr {
                        "Şarkı, sanatçı veya albüm ara..."
                    } else {
                        "Search songs, artists, albums..."
                    };
                    let w = (ui.available_width() - 48.0).max(120.0);
                    let r = styled_text_input(ui, &mut app.search_query, hint, scheme, glass, w);
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        app.trigger_search();
                    }
                    if liquid_vec_button(ui, VecIcon::Search, 36.0, 16.0, scheme, true, false, glass)
                        .clicked()
                    {
                        app.trigger_search();
                    }
                });
                ui.add_space(10.0);
            }

            egui::ScrollArea::vertical().show(ui, |ui| {
                let clip = stage_clip.intersect(ui.clip_rect());
                if !app.search_query.trim().is_empty()
                    && (!app.search_results.is_empty() || !app.search_albums.is_empty())
                {
                    let mut wf = 0usize;
                    if !app.search_albums.is_empty() {
                        let albs = app.search_albums.clone();
                        waterfall_row(ui, app.waterfall_motion(wf), veil_bg, clip, |ui| {
                            ui.label(
                                RichText::new(if is_tr { "Albümler" } else { "Albums" })
                                    .size(18.0)
                                    .strong(),
                            );
                        });
                        wf += 1;
                        ui.add_space(6.0);
                        let mut clicked_alb = None;
                        waterfall_row(ui, app.waterfall_motion(wf), veil_bg, clip, |ui| {
                            egui::ScrollArea::horizontal()
                                .id_salt("search_albums_shelf")
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        for alb in &albs {
                                            let resp = Frame::new()
                                                .fill(with_alpha(
                                                    to_c32(scheme.surface_container_high),
                                                    0.86 - glass * 0.16,
                                                ))
                                                .corner_radius(CornerRadius::same(16))
                                                .inner_margin(Margin::same(9))
                                                .show(ui, |ui| {
                                                    ui.set_width(132.0);
                                                    let (r, _) = ui.allocate_exact_size(
                                                        Vec2::splat(132.0),
                                                        Sense::hover(),
                                                    );
                                                    draw_rounded_cover(
                                                        ui,
                                                        r,
                                                        app.cover_textures
                                                            .get(&format!("alb_{}", alb.id)),
                                                        scheme,
                                                        12.0,
                                                    );
                                                    ui.add_space(6.0);
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&alb.name)
                                                                .size(12.5)
                                                                .strong()
                                                                .color(to_c32(scheme.on_surface)),
                                                        )
                                                        .truncate(),
                                                    );
                                                    let sub = if alb.total_tracks > 0 {
                                                        format!("{} · {}", alb.artist, alb.total_tracks)
                                                    } else {
                                                        alb.artist.clone()
                                                    };
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(sub)
                                                                .size(11.0)
                                                                .color(to_c32(
                                                                    scheme.on_surface_variant,
                                                                )),
                                                        )
                                                        .truncate(),
                                                    );
                                                })
                                                .response
                                                .interact(Sense::click());
                                            if resp.clicked() {
                                                clicked_alb = Some(alb.id.clone());
                                            }
                                            ui.add_space(8.0);
                                        }
                                    });
                                });
                        });
                        if let Some(aid) = clicked_alb {
                            app.open_online_album(aid);
                        }
                        wf += 1;
                        ui.add_space(12.0);
                    }

                    waterfall_row(ui, app.waterfall_motion(wf), veil_bg, clip, |ui| {
                        ui.label(
                            RichText::new(if is_tr { "Şarkılar" } else { "Songs" })
                                .size(18.0)
                                .strong(),
                        );
                    });
                    ui.add_space(8.0);
                    let res = app.search_results.clone();
                    render_track_rows_waterfall(app, ui, &res, glass, wf + 1, veil_bg, clip);
                    return;
                }

                // EXACT 1:1 Desktop Home Feed (`view_home`): starts straight with
                // "SON DİNLEMELERİNE GÖRE / Bugün senin için önerilenler" + Horizontal Album Shelf!
                let mut wf_idx = 0usize;
                waterfall_row(ui, app.waterfall_motion(wf_idx), veil_bg, clip, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(if is_tr {
                                    "SON DİNLEMELERİNE GÖRE"
                                } else {
                                    "BASED ON YOUR LISTENING"
                                })
                                .size(10.5)
                                .strong()
                                .color(to_c32(scheme.on_surface_variant)),
                            );
                            ui.label(
                                RichText::new(if is_tr {
                                    "Bugün senin için önerilenler"
                                } else {
                                    "Made for you today"
                                })
                                .size(21.0)
                                .strong()
                                .color(to_c32(scheme.on_surface)),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if liquid_pill_button(
                                ui,
                                if is_tr { "Yenile" } else { "Refresh" },
                                scheme,
                                false,
                                false,
                                glass,
                            )
                            .clicked()
                            {
                                app.refresh_recommendations();
                            }
                        });
                    });
                });
                wf_idx += 1;
                ui.add_space(10.0);

                let rec_list = if app.recommended.is_empty() {
                    app.tracks.clone()
                } else {
                    app.recommended.clone()
                };
                waterfall_row(ui, app.waterfall_motion(wf_idx), veil_bg, clip, |ui| {
                    if rec_list.is_empty() {
                        ui.label(
                            RichText::new(if is_tr {
                                "Senin için müzikler hazırlanıyor..."
                            } else {
                                "Preparing picks for you..."
                            })
                            .size(13.0)
                            .color(to_c32(scheme.on_surface_variant)),
                        );
                    } else {
                        render_horizontal_album_shelf(app, ui, &rec_list, glass, "home_rec_shelf");
                    }
                });
                wf_idx += 1;
                ui.add_space(18.0);

                // Section 2: "Beğenebileceğin yeni keşifler" horizontal shelf (exact Desktop Home!)
                if !app.discover_tracks.is_empty() {
                    let disc_list = app.discover_tracks.clone();
                    waterfall_row(ui, app.waterfall_motion(wf_idx), veil_bg, clip, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(if is_tr {
                                    "Beğenebileceğin yeni keşifler"
                                } else {
                                    "Fresh discoveries for you"
                                })
                                .size(20.0)
                                .strong()
                                .color(to_c32(scheme.on_surface)),
                            );
                            if is_tablet {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if liquid_pill_button(
                                        ui,
                                        if is_tr { "Tümünü Gör" } else { "See All" },
                                        scheme,
                                        false,
                                        false,
                                        glass,
                                    )
                                    .clicked()
                                    {
                                        app.select_tab(MobileTab::Discover);
                                    }
                                });
                            }
                        });
                    });
                    wf_idx += 1;
                    ui.add_space(10.0);

                    waterfall_row(ui, app.waterfall_motion(wf_idx), veil_bg, clip, |ui| {
                        render_horizontal_album_shelf(app, ui, &disc_list, glass, "home_disc_shelf");
                    });
                    wf_idx += 1;
                    ui.add_space(18.0);
                }

                // Section 3: "Hızlı Çalma Sırası" — EVERY row cascades individually in the Waterfall!
                let quick_tracks: Vec<Track> = if !app.tracks.is_empty() {
                    app.tracks.iter().take(20).cloned().collect()
                } else {
                    rec_list.iter().take(12).cloned().collect()
                };
                waterfall_row(ui, app.waterfall_motion(wf_idx), veil_bg, clip, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(if is_tr {
                                "Hızlı Çalma Sırası"
                            } else {
                                "Quick Pick Queue"
                            })
                            .size(18.0)
                            .strong()
                            .color(to_c32(scheme.on_surface)),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    quick_tracks.len(),
                                    if is_tr { "parça" } else { "tracks" }
                                ))
                                .size(12.0)
                                .color(to_c32(scheme.on_surface_variant)),
                            );
                        });
                    });
                });
                wf_idx += 1;
                ui.add_space(8.0);

                render_track_rows_waterfall(app, ui, &quick_tracks, glass, wf_idx, veil_bg, clip);
            });
        }

        MobileTab::Discover => {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let clip = stage_clip.intersect(ui.clip_rect());
                waterfall_row(ui, app.waterfall_motion(0), veil_bg, clip, |ui| {
                    ui.label(
                        RichText::new(if is_tr { "Keşfet" } else { "Discover" })
                            .size(26.0)
                            .strong()
                            .color(to_c32(scheme.on_surface)),
                    );
                    ui.label(
                        RichText::new(if is_tr {
                            "YouTube Music üzerinden ruh haline göre yeni resmi şarkılar keşfet."
                        } else {
                            "Discover official songs by mood powered by YouTube Music."
                        })
                        .size(13.0)
                        .color(to_c32(scheme.on_surface_variant)),
                    );
                });
                ui.add_space(12.0);

                // Horizontal scrollable category pills (exact Desktop Discover!)
                waterfall_row(ui, app.waterfall_motion(1), veil_bg, clip, |ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt("discover_pills_h")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for (i, cat) in DISCOVER_CATEGORIES.iter().enumerate() {
                                    let sel = app.discover_category_idx == i;
                                    if liquid_pill_button(ui, cat.label, scheme, false, sel, glass)
                                        .clicked()
                                    {
                                        app.load_discover_category(i);
                                    }
                                }
                            });
                        });
                });
                ui.add_space(12.0);

                // Responsive Genre Browse Cards Grid (exact Desktop Discover!)
                waterfall_row(ui, app.waterfall_motion(2), veil_bg, clip, |ui| {
                    let g_cols = if ui.available_width() >= 680.0 { 5 } else { 2 };
                    for chunk in DISCOVER_CATEGORIES.chunks(g_cols) {
                        ui.columns(g_cols, |cols| {
                            for (ci, cat) in chunk.iter().enumerate() {
                                let idx = DISCOVER_CATEGORIES
                                    .iter()
                                    .position(|c| c.id == cat.id)
                                    .unwrap_or(0);
                                let sel = app.discover_category_idx == idx;
                                let acc = hex_to_c32(cat.accent_hex);
                                let r = Frame::new()
                                    .fill(if sel {
                                        to_c32(scheme.primary_container)
                                    } else {
                                        with_alpha(
                                            to_c32(scheme.surface_container_high),
                                            0.88 - glass * 0.16,
                                        )
                                    })
                                    .corner_radius(CornerRadius::same(14))
                                    .stroke(Stroke::new(
                                        if sel { 1.6 } else { 1.0 },
                                        if sel {
                                            to_c32(scheme.primary)
                                        } else {
                                            with_alpha(Color32::WHITE, 0.10)
                                        },
                                    ))
                                    .inner_margin(Margin::same(11))
                                    .show(&mut cols[ci], |ui| {
                                        let (bar_r, _) =
                                            ui.allocate_exact_size(Vec2::new(26.0, 5.0), Sense::hover());
                                        ui.painter().rect_filled(bar_r, CornerRadius::same(3), acc);
                                        ui.add_space(5.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(cat.label)
                                                    .size(13.0)
                                                    .strong()
                                                    .color(to_c32(scheme.on_surface)),
                                            )
                                            .truncate(),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(cat.provider.display_name())
                                                    .size(11.0)
                                                    .color(to_c32(scheme.on_surface_variant)),
                                            )
                                            .truncate(),
                                        );
                                    })
                                    .response
                                    .interact(Sense::click());
                                if r.clicked() {
                                    app.load_discover_category(idx);
                                }
                            }
                        });
                        ui.add_space(8.0);
                    }
                });
                ui.add_space(10.0);

                if !app.discover_tracks.is_empty() {
                    let list = app.discover_tracks.clone();
                    waterfall_row(ui, app.waterfall_motion(3), veil_bg, clip, |ui| {
                        render_horizontal_album_shelf(app, ui, &list, glass, "discover_shelf");
                    });
                    ui.add_space(12.0);
                    render_track_rows_waterfall(app, ui, &list, glass, 4, veil_bg, clip);
                }
            });
        }

        MobileTab::Library => {
            // Exact Desktop Top Icon-Only Rounded Square Strip + right-aligned "+ Oluştur" button!
            waterfall_row(ui, app.waterfall_motion(0), veil_bg, stage_clip, |ui| {
                ui.horizontal(|ui| {
                    let tiles: [(LibrarySection, VecIcon, Color32); 4] = [
                        (LibrarySection::Playlists, VecIcon::Library, to_c32(scheme.primary_container)),
                        (LibrarySection::Liked, VecIcon::Heart(true), Color32::from_rgb(196, 62, 118)),
                        (LibrarySection::Downloads, VecIcon::Download, Color32::from_rgb(38, 138, 128)),
                        (LibrarySection::Albums, VecIcon::Album, Color32::from_rgb(102, 74, 186)),
                    ];
                    for (sec, ic, col) in tiles {
                        let sel = app.library_section == sec && app.selected_playlist_id.is_none();
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
                        ui.painter().rect_filled(r, CornerRadius::same(14), col);
                        if sel {
                            ui.painter().rect_stroke(
                                r,
                                CornerRadius::same(14),
                                Stroke::new(2.2, to_c32(scheme.primary)),
                                StrokeKind::Outside,
                            );
                        }
                        draw_vec_icon(ui.painter(), r.center(), 21.0, ic, Color32::WHITE);
                        if resp.clicked() {
                            app.library_section = sec;
                            app.selected_playlist_id = None;
                        }
                        ui.add_space(6.0);
                    }

                    // Custom & Blend playlist square tiles right beside them!
                    let pls = app.playlists.clone();
                    for pl in pls.iter().take(6) {
                        let sel = app.selected_playlist_id.as_deref() == Some(pl.id.as_str());
                        let (r, resp) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
                        let first_tex = pl
                            .track_ids
                            .first()
                            .and_then(|tid| app.cover_textures.get(tid));
                        draw_rounded_cover(ui, r, first_tex, scheme, 14.0);
                        if sel {
                            ui.painter().rect_stroke(
                                r,
                                CornerRadius::same(14),
                                Stroke::new(2.2, to_c32(scheme.primary)),
                                StrokeKind::Outside,
                            );
                        }
                        if resp.clicked() {
                            app.library_section = LibrarySection::Playlists;
                            app.selected_playlist_id = Some(pl.id.clone());
                        }
                        ui.add_space(6.0);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if liquid_pill_button(
                            ui,
                            if is_tr { "+ Oluştur" } else { "+ Create" },
                            scheme,
                            false,
                            false,
                            glass,
                        )
                        .clicked()
                        {
                            app.create_pl_open = true;
                        }
                    });
                });
            });
            ui.add_space(12.0);

            egui::ScrollArea::vertical().show(ui, |ui| {
                let clip = stage_clip.intersect(ui.clip_rect());
                match app.library_section {
                    LibrarySection::Playlists => {
                        if let Some(pid) = app.selected_playlist_id.clone()
                            && let Some(pl) = app.playlists.iter().find(|p| p.id == pid).cloned()
                        {
                            let trs: Vec<Track> = pl
                                .track_ids
                                .iter()
                                .filter_map(|id| app.tracks.iter().find(|t| &t.id == id).cloned())
                                .collect();
                            waterfall_row(ui, app.waterfall_motion(1), veil_bg, clip, |ui| {
                                render_playlist_hero(app, ui, &pl.name, &pl.description, &trs, glass);
                            });
                            ui.add_space(10.0);
                            render_track_rows_waterfall(app, ui, &trs, glass, 2, veil_bg, clip);
                        } else {
                            let trs = app.tracks.clone();
                            waterfall_row(ui, app.waterfall_motion(1), veil_bg, clip, |ui| {
                                render_playlist_hero(
                                    app,
                                    ui,
                                    if is_tr { "Tüm Kitaplık" } else { "All Library" },
                                    &format!("{} {}", trs.len(), if is_tr { "parça" } else { "tracks" }),
                                    &trs,
                                    glass,
                                );
                            });
                            ui.add_space(10.0);
                            render_track_rows_waterfall(app, ui, &trs, glass, 2, veil_bg, clip);
                        }
                    }
                    LibrarySection::Liked => {
                        let trs: Vec<Track> = app
                            .liked_ids
                            .iter()
                            .filter_map(|id| app.tracks.iter().find(|t| &t.id == id).cloned())
                            .collect();
                        waterfall_row(ui, app.waterfall_motion(1), veil_bg, clip, |ui| {
                            render_playlist_hero(
                                app,
                                ui,
                                if is_tr { "Beğenilen Şarkılar" } else { "Liked Songs" },
                                &format!("{} {}", trs.len(), if is_tr { "beğenilen parça" } else { "liked tracks" }),
                                &trs,
                                glass,
                            );
                        });
                        ui.add_space(10.0);
                        render_track_rows_waterfall(app, ui, &trs, glass, 2, veil_bg, clip);
                    }
                    LibrarySection::Downloads => {
                        let trs: Vec<Track> = app
                            .tracks
                            .iter()
                            .filter(|t| t.is_downloaded)
                            .cloned()
                            .collect();
                        waterfall_row(ui, app.waterfall_motion(1), veil_bg, clip, |ui| {
                            render_playlist_hero(
                                app,
                                ui,
                                if is_tr { "İndirilenler" } else { "Downloads" },
                                &format!("{} {}", trs.len(), if is_tr { "çevrimdışı parça" } else { "offline tracks" }),
                                &trs,
                                glass,
                            );
                        });
                        ui.add_space(10.0);
                        render_track_rows_waterfall(app, ui, &trs, glass, 2, veil_bg, clip);
                    }
                    LibrarySection::Albums => {
                        waterfall_row(ui, app.waterfall_motion(1), veil_bg, clip, |ui| {
                            ui.label(
                                RichText::new(if is_tr { "Albümler" } else { "Albums" })
                                    .size(19.0)
                                    .strong(),
                            );
                        });
                        ui.add_space(8.0);
                        // Full-Width Responsive Multi-Column Albums Grid (identical to Desktop v1.3.0!)
                        let mut albums: Vec<(String, String, String)> = Vec::new();
                        for t in &app.tracks {
                            if !t.album.is_empty() && !albums.iter().any(|(a, _, _)| a == &t.album) {
                                albums.push((t.album.clone(), t.artist.clone(), t.id.clone()));
                            }
                        }
                        let cols = ((ui.available_width() / 168.0).floor() as usize).clamp(2, 6);
                        for (row_i, chunk) in albums.chunks(cols).enumerate() {
                            waterfall_row(ui, app.waterfall_motion(2 + row_i), veil_bg, clip, |ui| {
                                ui.columns(cols, |c| {
                                    for (i, (alb, art, rep_id)) in chunk.iter().enumerate() {
                                        let card_resp = Frame::new()
                                            .fill(with_alpha(
                                                to_c32(scheme.surface_container_high),
                                                0.84 - glass * 0.16,
                                            ))
                                            .corner_radius(CornerRadius::same(16))
                                            .inner_margin(Margin::same(10))
                                            .show(&mut c[i], |ui| {
                                                let side = ui.available_width().clamp(90.0, 175.0);
                                                let (r, _) =
                                                    ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
                                                draw_rounded_cover(
                                                    ui,
                                                    r,
                                                    app.cover_textures.get(rep_id),
                                                    scheme,
                                                    12.0,
                                                );
                                                ui.add_space(6.0);
                                                ui.add(
                                                    egui::Label::new(RichText::new(alb).size(13.0).strong())
                                                        .truncate(),
                                                );
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(art)
                                                            .size(11.5)
                                                            .color(to_c32(scheme.on_surface_variant)),
                                                    )
                                                    .truncate(),
                                                );
                                            })
                                            .response
                                            .interact(Sense::click());
                                        if card_resp.clicked()
                                            && let Some(first) =
                                                app.tracks.iter().find(|t| &t.album == alb).cloned()
                                        {
                                            let q: Vec<Track> = app
                                                .tracks
                                                .iter()
                                                .filter(|t| &t.album == alb)
                                                .cloned()
                                                .collect();
                                            app.play_track(first, Some(q));
                                        }
                                    }
                                });
                            });
                            ui.add_space(8.0);
                        }
                    }
                }
            });
        }

        MobileTab::Appearance => {
            // Exact 4 Appearance Sub-Tabs as Desktop + Waterfall cascade!
            waterfall_row(ui, app.waterfall_motion(0), veil_bg, stage_clip, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (idx, lbl) in [
                        (0, if is_tr { "Stil & Yüzey" } else { "Style & Surface" }),
                        (1, if is_tr { "Renkler (20 + Özel)" } else { "Colors (20 + Custom)" }),
                        (2, if is_tr { "Arka Plan & Hareketli Blur" } else { "Background & Blur" }),
                        (3, if is_tr { "Yazı Tipi" } else { "Fonts" }),
                    ] {
                        if liquid_pill_button(ui, lbl, scheme, false, app.appearance_subtab == idx, glass)
                            .clicked()
                        {
                            app.appearance_subtab = idx;
                        }
                    }
                });
            });
            ui.add_space(12.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                let clip = stage_clip.intersect(ui.clip_rect());
                waterfall_row(ui, app.waterfall_motion(1), veil_bg, clip, |ui| match app.appearance_subtab {
                0 => {
                    // Visual Theme Preview Cards (Material, Liquid Glass, Extra Dark OLED, Sakura, Manga)
                    let styles = [
                        (ThemeStyle::Material3, "Material 3", "Sıcak tonlar & pürüzsüz derinlik", Color32::from_rgb(42, 34, 40)),
                        (ThemeStyle::LiquidGlass, "Liquid Glass", "Optik cam yansıması & kristal kenarlar", Color32::from_rgb(38, 44, 58)),
                        (ThemeStyle::ExtraDark, "Extra Dark (OLED)", "Saf #000000 OLED siyah yüzeyler", Color32::BLACK),
                        (ThemeStyle::SakuraBlossom, "Sakura", "Dökülen sakura yaprakları & yumuşak pembe", Color32::from_rgb(56, 30, 44)),
                        (ThemeStyle::MangaPaper, "Manga", "Kağıt dokusu & yüksek kontrast çizgiler", Color32::from_rgb(236, 232, 224)),
                    ];
                    let cols = if is_tablet { 3 } else { 2 };
                    for chunk in styles.chunks(cols) {
                        ui.columns(cols, |c| {
                            for (i, (st, name, desc, preview_bg)) in chunk.iter().enumerate() {
                                let sel = app.theme_cfg.style == *st;
                                let r = Frame::new()
                                    .fill(to_c32(scheme.surface_container_high))
                                    .corner_radius(CornerRadius::same(18))
                                    .stroke(Stroke::new(
                                        if sel { 2.0 } else { 1.0 },
                                        if sel { to_c32(scheme.primary) } else { with_alpha(Color32::WHITE, 0.12) },
                                    ))
                                    .inner_margin(Margin::same(12))
                                    .show(&mut c[i], |ui| {
                                        let (pr, _) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 44.0),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(pr, CornerRadius::same(10), *preview_bg);
                                        ui.painter().circle_filled(
                                            Pos2::new(pr.left() + 18.0, pr.center().y),
                                            8.0,
                                            to_c32(scheme.primary),
                                        );
                                        ui.add_space(6.0);
                                        ui.label(RichText::new(*name).size(14.0).strong());
                                        ui.label(
                                            RichText::new(*desc)
                                                .size(11.0)
                                                .color(to_c32(scheme.on_surface_variant)),
                                        );
                                    })
                                    .response
                                    .interact(Sense::click());
                                if r.clicked() {
                                    app.theme_cfg.style = *st;
                                    app.target_scheme = app.theme_cfg.scheme();
                                    app.persist_all();
                                }
                            }
                        });
                        ui.add_space(8.0);
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        for (m, lbl) in [
                            (ColorMode::Dark, if is_tr { "Koyu Mod" } else { "Dark Mode" }),
                            (ColorMode::Light, if is_tr { "Açık Mod" } else { "Light Mode" }),
                        ] {
                            if liquid_pill_button(
                                ui,
                                lbl,
                                scheme,
                                false,
                                app.theme_cfg.color_mode == m,
                                glass,
                            )
                            .clicked()
                            {
                                app.theme_cfg.color_mode = m;
                                app.target_scheme = app.theme_cfg.scheme();
                                app.persist_all();
                            }
                        }
                    });
                }
                1 => {
                    ui.label(
                        RichText::new(if is_tr {
                            "Lumi'nin ana rengi Sakura — 20 hazır renk paletinden istediğini seç:"
                        } else {
                            "Lumi's signature color is Sakura — choose from 20 curated palettes:"
                        })
                        .size(12.5)
                        .color(to_c32(scheme.on_surface_variant)),
                    );
                    ui.add_space(8.0);
                    // 20 Visual Swatch Cards with live primary/secondary/tertiary color dots!
                    let cols = if is_tablet { 4 } else { 2 };
                    for chunk in COLOR_PALETTES.chunks(cols) {
                        ui.columns(cols, |c| {
                            for (i, pal) in chunk.iter().enumerate() {
                                let idx = COLOR_PALETTES
                                    .iter()
                                    .position(|p| p.id == pal.id)
                                    .unwrap_or(0);
                                let sel = app.theme_cfg.palette_index == idx;
                                let r = Frame::new()
                                    .fill(to_c32(scheme.surface_container_high))
                                    .corner_radius(CornerRadius::same(14))
                                    .stroke(Stroke::new(
                                        if sel { 2.0 } else { 1.0 },
                                        if sel { to_c32(scheme.primary) } else { with_alpha(Color32::WHITE, 0.1) },
                                    ))
                                    .inner_margin(Margin::symmetric(10, 8))
                                    .show(&mut c[i], |ui| {
                                        ui.horizontal(|ui| {
                                            let (sr, _) = ui.allocate_exact_size(Vec2::new(40.0, 18.0), Sense::hover());
                                            let p = ui.painter();
                                            p.circle_filled(Pos2::new(sr.left() + 8.0, sr.center().y), 7.0, hex_to_c32(pal.primary_hex));
                                            p.circle_filled(Pos2::new(sr.left() + 20.0, sr.center().y), 6.0, hex_to_c32(pal.secondary_hex));
                                            p.circle_filled(Pos2::new(sr.left() + 31.0, sr.center().y), 5.0, hex_to_c32(pal.tertiary_hex));
                                            ui.add(egui::Label::new(RichText::new(pal.name).size(12.5).strong()).truncate());
                                        });
                                    })
                                    .response
                                    .interact(Sense::click());
                                if r.clicked() {
                                    app.theme_cfg.palette_index = idx;
                                    app.target_scheme = app.theme_cfg.scheme();
                                    app.persist_all();
                                }
                            }
                        });
                        ui.add_space(6.0);
                    }
                }
                2 => {
                    ui.add(
                        egui::Slider::new(&mut app.theme_cfg.blur_intensity, 0.0..=1.0).text(
                            if is_tr { "Blur Yoğunluğu" } else { "Blur Intensity" },
                        ),
                    );
                    ui.add(
                        egui::Slider::new(&mut app.settings.fullscreen_effect_strength, 0.6..=2.6)
                            .text(if is_tr { "Efekt Gücü" } else { "Effect Strength" }),
                    );
                    ui.checkbox(
                        &mut app.theme_cfg.sakura_petals,
                        if is_tr { "Sakura Yaprakları" } else { "Sakura Petals" },
                    );
                }
                _ => {
                    ui.add(
                        egui::Slider::new(&mut app.fs_font_size, 18.0..=30.0).text(if is_tr {
                            "Şarkı Sözü Boyutu"
                        } else {
                            "Lyrics Font Size"
                        }),
                    );
                }
                });
            });
        }

        MobileTab::Settings => {
            // Exact 5 Settings Sub-Tabs (NO AI Smart Mix in Settings!) + Waterfall cascade!
            waterfall_row(ui, app.waterfall_motion(0), veil_bg, stage_clip, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (idx, lbl) in [
                        (0, if is_tr { "Ekolayzır" } else { "Equalizer" }),
                        (1, if is_tr { "Platformlar" } else { "Platforms" }),
                        (2, if is_tr { "Sözler" } else { "Lyrics" }),
                        (3, if is_tr { "Performans" } else { "Performance" }),
                        (4, if is_tr { "Dil & Diğer" } else { "Language" }),
                    ] {
                        if liquid_pill_button(ui, lbl, scheme, false, app.settings_subtab == idx, glass)
                            .clicked()
                        {
                            app.settings_subtab = idx;
                        }
                    }
                });
            });
            ui.add_space(12.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                let clip = stage_clip.intersect(ui.clip_rect());
                waterfall_row(ui, app.waterfall_motion(1), veil_bg, clip, |ui| match app.settings_subtab {
                0 => {
                    // Live 5-Band Studio Mastering EQ Visualizer Bars (identical to Desktop v1.3.0!)
                    Frame::new()
                        .fill(to_c32(scheme.surface_container_high))
                        .corner_radius(CornerRadius::same(18))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            let labels = ["60 Hz", "230 Hz", "910 Hz", "3.6 kHz", "14 kHz"];
                            ui.columns(5, |cols| {
                                for i in 0..5 {
                                    cols[i].vertical_centered(|ui| {
                                        let db = app.settings.eq.bands_db[i];
                                        let norm = ((db + 12.0) / 24.0).clamp(0.06, 1.0);
                                        let (r, _) = ui.allocate_exact_size(Vec2::new(26.0, 74.0), Sense::hover());
                                        ui.painter().rect_filled(
                                            r,
                                            CornerRadius::same(8),
                                            with_alpha(to_c32(scheme.on_surface), 0.12),
                                        );
                                        let h = r.height() * norm;
                                        let fill_r = Rect::from_min_max(
                                            Pos2::new(r.left(), r.bottom() - h),
                                            r.max,
                                        );
                                        ui.painter().rect_filled(fill_r, CornerRadius::same(8), to_c32(scheme.primary));
                                        ui.label(RichText::new(format!("{db:+.1}")).size(10.5).strong());
                                        ui.label(
                                            RichText::new(labels[i])
                                                .size(10.0)
                                                .color(to_c32(scheme.on_surface_variant)),
                                        );
                                    });
                                }
                            });
                        });
                    ui.add_space(10.0);

                    ui.horizontal_wrapped(|ui| {
                        for preset in EqPreset::ALL {
                            if liquid_pill_button(
                                ui,
                                preset.label(),
                                scheme,
                                false,
                                app.settings.eq.preset == *preset,
                                glass,
                            )
                            .clicked()
                            {
                                app.settings.eq.apply_preset(*preset);
                                app.audio.set_eq(app.settings.eq.clone());
                                app.persist_all();
                            }
                        }
                        if liquid_pill_button(ui, if is_tr { "Sıfırla" } else { "Reset" }, scheme, false, false, glass)
                            .clicked()
                        {
                            app.settings.eq.apply_preset(EqPreset::Flat);
                            app.audio.set_eq(app.settings.eq.clone());
                            app.persist_all();
                        }
                    });
                    ui.add_space(8.0);
                    let labels = ["60 Hz", "230 Hz", "910 Hz", "3.6 kHz", "14 kHz"];
                    for (i, lbl) in labels.iter().enumerate() {
                        if ui
                            .add(
                                egui::Slider::new(&mut app.settings.eq.bands_db[i], -12.0..=12.0)
                                    .text(*lbl),
                            )
                            .changed()
                        {
                            app.settings.eq.preset = EqPreset::Custom;
                            app.settings.eq.enabled = true;
                            app.audio.set_eq(app.settings.eq.clone());
                        }
                    }
                }
                1 => {
                    for (name, desc) in [
                        ("YouTube Music", "Aktif · Saf Rust Innertube yüksek kaliteli ses akışı"),
                        ("SoundCloud", "Aktif · Bağımsız sanatçılar & remixler"),
                        ("Deezer", "Aktif · Katalog & yüksek çözünürlüklü albüm kapakları"),
                        ("Apple Music", "Aktif · iTunes albüm & parça arama kataloğu"),
                        ("Spotify", "Aktarım & PC ↔ Android bulut senkronizasyonu"),
                    ] {
                        Frame::new()
                            .fill(to_c32(scheme.surface_container_high))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::symmetric(14, 10))
                            .show(ui, |ui| {
                                ui.label(RichText::new(name).size(14.0).strong().color(to_c32(scheme.primary)));
                                ui.label(RichText::new(desc).size(12.0).color(to_c32(scheme.on_surface_variant)));
                            });
                        ui.add_space(6.0);
                    }
                }
                2 => {
                    ui.checkbox(
                        &mut app.settings.lyrics_translate_enabled,
                        if is_tr { "Şarkı Sözlerini Çevir" } else { "Translate Lyrics" },
                    );
                    ui.add(
                        egui::Slider::new(&mut app.settings.lyrics_offset_ms, -3000..=3000).text(
                            if is_tr { "Genel Senkron (ms)" } else { "Global Sync (ms)" },
                        ),
                    );
                }
                3 => {
                    ui.label(
                        RichText::new(if is_tr {
                            "Saf Rust motoru · Android OpenGL ES + AAudio/Oboe · 8.7 MB APK"
                        } else {
                            "Pure Rust engine · Android OpenGL ES + AAudio/Oboe · 8.7 MB APK"
                        })
                        .size(13.0),
                    );
                }
                _ => {
                    ui.horizontal_wrapped(|ui| {
                        for lang in Language::ALL {
                            if liquid_pill_button(
                                ui,
                                lang.native_name(),
                                scheme,
                                false,
                                app.language == *lang,
                                glass,
                            )
                            .clicked()
                            {
                                app.language = *lang;
                                app.settings.language = lang.code().to_string();
                                app.persist_all();
                            }
                        }
                    });
                }
                });
            });
        }
    }
}

fn draw_rounded_cover(
    ui: &Ui,
    rect: Rect,
    tex: Option<&egui::TextureHandle>,
    scheme: lumify_theme::MaterialScheme,
    radius: f32,
) {
    let cr = CornerRadius::same(radius as u8);
    if let Some(t) = tex {
        egui::Image::new(egui::load::SizedTexture::from_handle(t))
            .corner_radius(cr)
            .paint_at(ui, rect);
        ui.painter().rect_stroke(
            rect,
            cr,
            Stroke::new(1.0, with_alpha(Color32::WHITE, 0.14)),
            StrokeKind::Inside,
        );
    } else {
        let painter = ui.painter();
        painter.rect_filled(rect, cr, to_c32(scheme.primary_container));
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "L",
            FontId::new(rect.height() * 0.42, FontFamily::Name("Brand".into())),
            to_c32(scheme.on_primary_container),
        );
    }
}

fn render_playlist_hero(
    app: &mut LumifyMobileApp,
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    tracks: &[Track],
    glass: f32,
) {
    let scheme = app.active_scheme;
    Frame::new()
        .fill(with_alpha(to_c32(scheme.surface_container_high), 0.88 - glass * 0.15))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let first_tex = tracks.first().and_then(|t| app.cover_textures.get(&t.id));
                let (r, _) = ui.allocate_exact_size(Vec2::splat(88.0), Sense::hover());
                draw_rounded_cover(ui, r, first_tex, scheme, 16.0);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(20.0).strong());
                    ui.label(
                        RichText::new(subtitle)
                            .size(12.5)
                            .color(to_c32(scheme.on_surface_variant)),
                    );
                    ui.add_space(6.0);
                    if !tracks.is_empty()
                        && liquid_vec_button(ui, VecIcon::Play, 40.0, 18.0, scheme, true, false, glass)
                            .clicked()
                    {
                        app.play_track(tracks[0].clone(), Some(tracks.to_vec()));
                    }
                });
            });
        });
}

/// Exact Desktop Horizontal Album Shelf (`148x148` rounded cover + title + artist, touch-draggable!).
fn render_horizontal_album_shelf(
    app: &mut LumifyMobileApp,
    ui: &mut Ui,
    list: &[Track],
    glass: f32,
    id_salt: &str,
) {
    let scheme = app.active_scheme;
    egui::ScrollArea::horizontal()
        .id_salt(id_salt)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for tr in list.iter().take(12) {
                    let playing = app.current_track().is_some_and(|x| x.id == tr.id);
                    let resp = Frame::new()
                        .fill(if playing {
                            to_c32(scheme.primary_container)
                        } else {
                            with_alpha(to_c32(scheme.surface_container_high), 0.86 - glass * 0.16)
                        })
                        .corner_radius(CornerRadius::same(16))
                        .stroke(Stroke::new(
                            if playing { 1.4 } else { 1.0 },
                            if playing {
                                to_c32(scheme.primary)
                            } else {
                                with_alpha(Color32::WHITE, 0.08 + glass * 0.10)
                            },
                        ))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.set_width(148.0);
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(148.0), Sense::hover());
                            draw_rounded_cover(ui, r, app.cover_textures.get(&tr.id), scheme, 12.0);
                            ui.add_space(7.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&tr.title)
                                        .size(13.0)
                                        .strong()
                                        .color(if playing {
                                            to_c32(scheme.primary)
                                        } else {
                                            to_c32(scheme.on_surface)
                                        }),
                                )
                                .truncate(),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&tr.artist)
                                        .size(11.5)
                                        .color(to_c32(scheme.on_surface_variant)),
                                )
                                .truncate(),
                            );
                        })
                        .response
                        .interact(Sense::click());
                    if resp.clicked() {
                        app.play_track(tr.clone(), Some(list.to_vec()));
                    }
                    ui.add_space(10.0);
                }
            });
        });
}

fn render_track_rows_waterfall(
    app: &mut LumifyMobileApp,
    ui: &mut Ui,
    list: &[Track],
    glass: f32,
    start_wf_idx: usize,
    veil_bg: Color32,
    clip: Rect,
) {
    let scheme = app.active_scheme;
    for (idx, tr) in list.iter().enumerate() {
        let motion = app.waterfall_motion(start_wf_idx + idx);
        waterfall_row(ui, motion, veil_bg, clip, |ui| {
            let is_playing = app.current_track().is_some_and(|c| c.id == tr.id);
            let row_bg = if is_playing {
                to_c32(scheme.primary_container)
            } else {
                with_alpha(to_c32(scheme.surface_container), 0.88 - glass * 0.15)
            };
            let resp = Frame::new()
                .fill(row_bg)
                .corner_radius(CornerRadius::same(15))
                .inner_margin(Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            Vec2::new(22.0, 44.0),
                            egui::Label::new(
                                RichText::new(format!("{}", idx + 1))
                                    .size(12.0)
                                    .strong()
                                    .color(if is_playing {
                                        to_c32(scheme.primary)
                                    } else {
                                        to_c32(scheme.on_surface_variant)
                                    }),
                            ),
                        );
                        let (cov_r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                        draw_rounded_cover(ui, cov_r, app.cover_textures.get(&tr.id), scheme, 10.0);
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 108.0).max(90.0));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&tr.title)
                                        .size(13.5)
                                        .strong()
                                        .color(if is_playing {
                                            to_c32(scheme.primary)
                                        } else {
                                            to_c32(scheme.on_surface)
                                        }),
                                )
                                .truncate(),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&tr.artist)
                                        .size(11.5)
                                        .color(to_c32(scheme.on_surface_variant)),
                                )
                                .truncate(),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let liked = app.liked_ids.contains(&tr.id);
                            if ghost_vec_button(ui, VecIcon::Heart(liked), 30.0, 15.0, scheme, liked)
                                .clicked()
                            {
                                app.toggle_like(tr);
                            }
                            ui.label(
                                RichText::new(fmt_ms(tr.duration_ms))
                                    .size(11.0)
                                    .color(to_c32(scheme.on_surface_variant)),
                            );
                        });
                    });
                })
                .response
                .interact(Sense::click());
            if resp.clicked() {
                app.play_track(tr.clone(), Some(list.to_vec()));
            }
        });
        ui.add_space(5.0);
    }
}

// ===========================================================================
// 6. FROSTED BLURRED MODALS — EXACT 1:1 DESKTOP CLONE (Zero ugly egui::Window!)
// ===========================================================================

fn render_profile_modal(app: &mut LumifyMobileApp, ctx: &egui::Context, glass: f32) {
    let scheme = app.active_scheme;
    let fade = app.profile_fade.value.clamp(0.0, 1.0);
    let btex = app
        .current_track()
        .and_then(|t| app.blur_textures.get(&t.id))
        .cloned();
    let is_tr = app.is_tr();
    let is_dark =
        app.theme_cfg.color_mode == ColorMode::Dark || app.theme_cfg.style == ThemeStyle::ExtraDark;

    let closed_bg = frosted_modal_shell(
        ctx,
        "lumify_profile_modal",
        fade,
        btex.as_ref(),
        scheme,
        500.0,
        |ui| {
            // Exact Desktop Header: Eyebrow + Big Display Name + top-right circular Close button
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(if is_tr {
                            "LUMIFY PROFİL & SENKRON"
                        } else {
                            "LUMIFY PROFILE & SYNC"
                        })
                        .size(10.5)
                        .strong()
                        .color(to_c32(scheme.primary)),
                    );
                    let heading = if !app.settings.profile.display_name.is_empty() {
                        app.settings.profile.display_name.as_str()
                    } else if is_tr {
                        "Lumify Hesabın"
                    } else {
                        "Your Lumify Profile"
                    };
                    ui.label(
                        RichText::new(heading)
                            .size(22.0)
                            .strong()
                            .color(to_c32(scheme.on_surface)),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                    if liquid_vec_button(ui, VecIcon::Close, 32.0, 14.0, scheme, false, false, glass)
                        .clicked()
                    {
                        app.profile_modal_open = false;
                    }
                });
            });
            ui.add_space(12.0);

            // Large 78px Circular Avatar + Subtitle (exact Desktop Profile layout!)
            ui.horizontal(|ui| {
                let (av_r, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
                let initial = app
                    .settings
                    .profile
                    .display_name
                    .chars()
                    .next()
                    .or_else(|| app.settings.profile.username.chars().next())
                    .map(|c| c.to_uppercase().to_string())
                    .unwrap_or_else(|| "L".into());
                ui.painter()
                    .circle_filled(av_r.center(), 36.0, to_c32(scheme.primary_container));
                ui.painter().text(
                    av_r.center(),
                    Align2::CENTER_CENTER,
                    initial,
                    FontId::new(30.0, FontFamily::Name("Brand".into())),
                    to_c32(scheme.on_primary_container),
                );
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(if is_tr {
                            "PC ↔ Android senkron, Jam & Blend için."
                        } else {
                            "Used for PC ↔ Android sync, Jam & Blend."
                        })
                        .size(12.0)
                        .color(to_c32(scheme.on_surface_variant)),
                    );
                    if app.settings.profile.signed_in {
                        let prov = match app.settings.profile.auth_provider.as_deref() {
                            Some("discord") => "Discord",
                            Some("google") => "Google",
                            _ => "Lumify Cloud",
                        };
                        ui.label(
                            RichText::new(format!(
                                "● @{} · {prov} {}",
                                app.settings.profile.username,
                                if is_tr { "bağlı" } else { "connected" }
                            ))
                            .size(11.5)
                            .strong()
                            .color(to_c32(scheme.secondary)),
                        );
                    }
                });
            });
            ui.add_space(12.0);

            let input_w = ui.available_width();
            ui.label(
                RichText::new(if is_tr { "Görünen İsim" } else { "Display Name" })
                    .size(12.0)
                    .strong()
                    .color(to_c32(scheme.on_surface_variant)),
            );
            ui.add_space(3.0);
            styled_text_input(
                ui,
                &mut app.profile_display_input,
                if is_tr { "Örn: Kawaii" } else { "e.g. Kawaii" },
                scheme,
                glass,
                input_w,
            );
            ui.add_space(8.0);

            ui.label(
                RichText::new(if is_tr {
                    "Kullanıcı Adı (@kullaniciadi — 3–24 karakter)"
                } else {
                    "Username (@handle — 3–24 chars)"
                })
                .size(12.0)
                .strong()
                .color(to_c32(scheme.on_surface_variant)),
            );
            ui.add_space(3.0);
            let u_resp = styled_text_input(
                ui,
                &mut app.profile_username_input,
                "kawaii_erdem",
                scheme,
                glass,
                input_w,
            );
            if u_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                app.save_profile();
            }
            ui.add_space(12.0);

            // Exact Desktop Action Row: Primary "Profili Kaydet" on left, Monochrome Google & Discord on right!
            ui.horizontal_wrapped(|ui| {
                if liquid_pill_button(
                    ui,
                    if is_tr { "Profili Kaydet" } else { "Save Profile" },
                    scheme,
                    true,
                    false,
                    glass,
                )
                .clicked()
                {
                    app.save_profile();
                }
                ui.add_space(6.0);
                if app.settings.profile.signed_in {
                    if liquid_pill_button(
                        ui,
                        if app.cloud_sync_busy {
                            if is_tr { "Eşitleniyor..." } else { "Syncing..." }
                        } else if is_tr {
                            "Şimdi Eşitle"
                        } else {
                            "Sync Now"
                        },
                        scheme,
                        false,
                        false,
                        glass,
                    )
                    .clicked()
                    {
                        app.trigger_cloud_sync();
                    }
                    if liquid_pill_button(
                        ui,
                        if is_tr { "Çıkış Yap" } else { "Sign Out" },
                        scheme,
                        false,
                        false,
                        glass,
                    )
                    .clicked()
                    {
                        app.sign_out();
                    }
                } else {
                    let g_tex = app.google_icon_tex.clone();
                    let d_tex = app.discord_icon_tex.clone();
                    if liquid_brand_button(
                        ui,
                        g_tex.as_ref(),
                        if is_tr {
                            "Google ile Giriş"
                        } else {
                            "Sign in with Google"
                        },
                        scheme,
                        is_dark,
                        glass,
                    )
                    .clicked()
                    {
                        app.start_mobile_oauth("google");
                    }
                    if liquid_brand_button(ui, d_tex.as_ref(), "Discord", scheme, is_dark, glass)
                        .clicked()
                    {
                        app.start_mobile_oauth("discord");
                    }
                }
            });

            if let Some(msg) = &app.profile_status {
                ui.add_space(10.0);
                ui.label(RichText::new(msg).size(12.0).color(to_c32(scheme.primary)));
            }
        },
    );
    if closed_bg {
        app.profile_modal_open = false;
    }
}

fn render_jam_blend_modal(app: &mut LumifyMobileApp, ctx: &egui::Context, glass: f32) {
    let scheme = app.active_scheme;
    let fade = app.jam_fade.value.clamp(0.0, 1.0);
    let btex = app
        .current_track()
        .and_then(|t| app.blur_textures.get(&t.id))
        .cloned();
    let is_tr = app.is_tr();

    let closed_bg = frosted_modal_shell(
        ctx,
        "lumify_jam_blend_modal",
        fade,
        btex.as_ref(),
        scheme,
        520.0,
        |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("LUMIFY SOCIAL · LUMIFY:// LINK")
                            .size(10.5)
                            .strong()
                            .color(to_c32(scheme.primary)),
                    );
                    let heading = if app.jam_modal_tab == 0 {
                        if is_tr { "Canlı Jam Odası" } else { "Live Jam Session" }
                    } else {
                        "Lumify Blend"
                    };
                    ui.label(
                        RichText::new(heading)
                            .size(22.0)
                            .strong()
                            .color(to_c32(scheme.on_surface)),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                    if liquid_vec_button(ui, VecIcon::Close, 32.0, 14.0, scheme, false, false, glass)
                        .clicked()
                    {
                        app.jam_modal_open = false;
                    }
                });
            });
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                if liquid_pill_button(
                    ui,
                    if is_tr {
                        "Jam · Birlikte Dinle"
                    } else {
                        "Jam · Listen Together"
                    },
                    scheme,
                    false,
                    app.jam_modal_tab == 0,
                    glass,
                )
                .clicked()
                {
                    app.jam_modal_tab = 0;
                }
                if liquid_pill_button(
                    ui,
                    if is_tr {
                        "Blend · Ortak Zevk"
                    } else {
                        "Blend · Shared Taste"
                    },
                    scheme,
                    false,
                    app.jam_modal_tab == 1,
                    glass,
                )
                .clicked()
                {
                    app.jam_modal_tab = 1;
                }
            });
            ui.add_space(10.0);

            let input_w = (ui.available_width() - 96.0).max(160.0);
            if app.jam_modal_tab == 0 {
                ui.label(
                    RichText::new(if is_tr {
                        "Arkadaşlarınla aynı saniyede aynı şarkıyı dinle! Linke (lumify://jam/...) tıklayan herkes doğrudan bu odaya katılır."
                    } else {
                        "Listen to the exact same song together in real time! Anyone clicking your lumify://jam/... link joins instantly."
                    })
                    .size(12.0)
                    .color(to_c32(scheme.on_surface_variant)),
                );
                ui.add_space(10.0);

                if let Some(jam) = app.active_jam.clone() {
                    let link = jam.share_link();
                    Frame::new()
                        .fill(to_c32(scheme.surface_container))
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::same(14))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("● {} kişi", jam.participant_count))
                                    .size(12.0)
                                    .strong()
                                    .color(to_c32(scheme.primary)),
                            );
                            ui.label(
                                RichText::new(&link)
                                    .size(13.0)
                                    .strong()
                                    .color(to_c32(scheme.secondary)),
                            );
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if liquid_pill_button(
                                    ui,
                                    if is_tr { "Linki Kopyala" } else { "Copy Link" },
                                    scheme,
                                    true,
                                    false,
                                    glass,
                                )
                                .clicked()
                                {
                                    ctx.copy_text(link);
                                }
                                if liquid_pill_button(
                                    ui,
                                    if app.is_jam_host {
                                        if is_tr { "Jam'i Bitir" } else { "End Jam" }
                                    } else if is_tr {
                                        "Odadan Ayrıl"
                                    } else {
                                        "Leave Jam"
                                    },
                                    scheme,
                                    false,
                                    false,
                                    glass,
                                )
                                .clicked()
                                {
                                    app.leave_jam();
                                }
                            });
                        });
                } else {
                    if liquid_pill_button(
                        ui,
                        if app.jam_busy {
                            if is_tr { "Açılıyor..." } else { "Starting..." }
                        } else if is_tr {
                            "Jam Başlat & Link Oluştur"
                        } else {
                            "Start Jam & Create Link"
                        },
                        scheme,
                        true,
                        false,
                        glass,
                    )
                    .clicked()
                    {
                        app.start_jam();
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let r = styled_text_input(
                            ui,
                            &mut app.jam_input,
                            if is_tr {
                                "lumify://jam/XXXX veya oda kodu..."
                            } else {
                                "Paste lumify://jam/XXXX or code..."
                            },
                            scheme,
                            glass,
                            input_w,
                        );
                        if (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                            || liquid_pill_button(
                                ui,
                                if is_tr { "Katıl" } else { "Join" },
                                scheme,
                                false,
                                false,
                                glass,
                            )
                            .clicked()
                        {
                            app.join_jam();
                        }
                    });
                }
            } else {
                ui.label(
                    RichText::new(if is_tr {
                        "Arkadaşınla müzik zevkini harmanla! Oluşan lumify://blend/... linkine basan kişiyle ortak çalma listeniz ve % müzik uyumunuz anında hazırlanır."
                    } else {
                        "Blend your music taste with a friend! Anyone opening your lumify://blend/... link gets an instant shared playlist & taste match %."
                    })
                    .size(12.0)
                    .color(to_c32(scheme.on_surface_variant)),
                );
                ui.add_space(10.0);

                if liquid_pill_button(
                    ui,
                    if app.jam_busy {
                        if is_tr { "Hazırlanıyor..." } else { "Creating..." }
                    } else if is_tr {
                        "Blend Linki Oluştur"
                    } else {
                        "Create Blend Link"
                    },
                    scheme,
                    true,
                    false,
                    glass,
                )
                .clicked()
                {
                    app.create_blend();
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let r = styled_text_input(
                        ui,
                        &mut app.blend_input,
                        if is_tr {
                            "lumify://blend/XXXX veya davet kodu..."
                        } else {
                            "Paste lumify://blend/XXXX or code..."
                        },
                        scheme,
                        glass,
                        input_w,
                    );
                    if (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                        || liquid_pill_button(
                            ui,
                            if is_tr { "Birleştir" } else { "Blend" },
                            scheme,
                            false,
                            false,
                            glass,
                        )
                        .clicked()
                    {
                        app.join_blend();
                    }
                });
                if let Some(bl) = app.active_blend.clone() {
                    ui.add_space(10.0);
                    Frame::new()
                        .fill(to_c32(scheme.surface_container))
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{} · %{}", bl.share_link(), bl.taste_match_pct))
                                    .size(13.0)
                                    .strong()
                                    .color(to_c32(scheme.secondary)),
                            );
                        });
                }
            }

            if let Some(msg) = &app.jam_status {
                ui.add_space(10.0);
                ui.label(RichText::new(msg).size(12.0).color(to_c32(scheme.primary)));
            }
        },
    );
    if closed_bg {
        app.jam_modal_open = false;
    }
}

fn render_lumiya_modal(app: &mut LumifyMobileApp, ctx: &egui::Context, _glass: f32) {
    let scheme = app.active_scheme;
    let fade = app.lumiya_fade.value.clamp(0.0, 1.0);
    let btex = app
        .current_track()
        .and_then(|t| app.blur_textures.get(&t.id))
        .cloned();
    let is_tr = app.is_tr();

    let closed_bg = frosted_modal_shell(
        ctx,
        "lumify_lumiya_modal",
        fade,
        btex.as_ref(),
        scheme,
        440.0,
        |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("Lumiya")
                        .font(FontId::new(52.0, FontFamily::Name("Brand".into())))
                        .color(to_c32(scheme.primary)),
                );
                ui.label(
                    RichText::new("by Lumi Studio")
                        .size(16.0)
                        .color(to_c32(scheme.on_surface)),
                );
                ui.label(
                    RichText::new("v1.4.2 · Pure Rust")
                        .size(12.0)
                        .strong()
                        .color(to_c32(scheme.on_surface_variant)),
                );
                ui.add_space(12.0);
                Frame::new()
                    .fill(with_alpha(to_c32(scheme.surface_container), 0.78))
                    .corner_radius(CornerRadius::same(16))
                    .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.14)))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(if is_tr { "Sürüm Notları (v1.4.2)" } else { "Release Notes (v1.4.2)" })
                                .size(12.5)
                                .strong()
                                .color(to_c32(scheme.primary)),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(if is_tr {
                                "• Tablet için birebir masaüstü Lumify arayüzü & Şelale geçişleri\n• Telefon için 4 sekmeli dokunmatik arayüz & dikey/yatay Tam Ekran Sözler\n• Canlı Jam & Blend (tıklanabilir lumify:// linkleri)\n• Google & Discord bulut senkronizasyonu (PC ↔ Android)"
                            } else {
                                "• 1:1 Desktop Lumify layout & Waterfall transitions on Tablet\n• 4-tab Phone UI & Portrait/Landscape Fullscreen Lyrics\n• Live Jam & Blend with clickable lumify:// links\n• Google & Discord cloud sync (PC ↔ Android)"
                            })
                            .size(12.0)
                            .color(to_c32(scheme.on_surface)),
                        );
                    });
            });
        },
    );
    if closed_bg {
        app.lumiya_modal_open = false;
    }
}

fn render_create_playlist_modal(app: &mut LumifyMobileApp, ctx: &egui::Context, glass: f32) {
    let scheme = app.active_scheme;
    let fade = app.create_pl_fade.value.clamp(0.0, 1.0);
    let btex = app
        .current_track()
        .and_then(|t| app.blur_textures.get(&t.id))
        .cloned();
    let is_tr = app.is_tr();

    let closed_bg = frosted_modal_shell(
        ctx,
        "lumify_create_pl_modal",
        fade,
        btex.as_ref(),
        scheme,
        400.0,
        |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if is_tr {
                        "Yeni Çalma Listesi Oluştur"
                    } else {
                        "Create New Playlist"
                    })
                    .size(18.0)
                    .strong()
                    .color(to_c32(scheme.on_surface)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if liquid_vec_button(ui, VecIcon::Close, 30.0, 13.0, scheme, false, false, glass)
                        .clicked()
                    {
                        app.create_pl_open = false;
                    }
                });
            });
            ui.add_space(10.0);
            let w = ui.available_width();
            let r = styled_text_input(
                ui,
                &mut app.create_pl_input,
                if is_tr {
                    "Çalma listesi adı..."
                } else {
                    "Playlist name..."
                },
                scheme,
                glass,
                w,
            );
            ui.add_space(12.0);
            if (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                || liquid_pill_button(
                    ui,
                    if is_tr { "Oluştur" } else { "Create" },
                    scheme,
                    true,
                    false,
                    glass,
                )
                .clicked()
            {
                app.create_playlist();
            }
        },
    );
    if closed_bg {
        app.create_pl_open = false;
    }
}

fn fmt_ms(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}
