//! Complete responsive pure-Rust UI for Lumify Android:
//! - Phone Portrait (4 bottom tabs: Ana Sayfa, Kitaplık, Görünüm, Ayarlar + Spotify-style Mini Player)
//! - Phone Now Playing (audio-reactive pulsing glow + blurred lower-edge cover + 1-2 line tappable lyrics)
//! - Phone Fullscreen Lyrics (BOTH Portrait vertical layout AND Landscape PC-equivalent split-stage layout,
//!   icon-only Translate & Font, short-label Efekt/Güç/Senkron, NO Cover Size on phone, blur-morph rotation veil!)
//! - Tablet (min_dim >= 600dp): full desktop 3-column layout in BOTH portrait & landscape!
//! - Shared Frosted Modals: Profile & Sync, Jam & Blend (`lumify://`), and 5-slide Lumify Wrapped!

use egui::{
    Align, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Layout, Margin, Pos2, Rect,
    RichText, Sense, Stroke, Ui, Vec2,
};
use lumify_core::{EqPreset, PlaybackStatus, RepeatMode, ShuffleMode, Track, month_name};
use lumify_i18n::Language;
use lumify_theme::{COLOR_PALETTES, ColorMode, ThemeStyle};

use crate::state::{LibrarySection, LumifyMobileApp, MobileTab};
use crate::theme_ui::{
    draw_blur_morph_veil, draw_karaoke_lyrics_list, draw_melted_cover, draw_reactive_ambient_glow,
    draw_sakura_petals, expanding_seek_slider, liquid_circle_button, liquid_pill_button, to_c32,
    with_alpha,
};

pub fn render_app(app: &mut LumifyMobileApp, root_ui: &mut Ui) {
    let ctx = root_ui.ctx().clone();
    let screen = ctx.content_rect();
    let is_tablet = screen.width().min(screen.height()) >= 600.0;
    let is_landscape = screen.width() > screen.height();
    let scheme = app.active_scheme;
    let glass = if app.theme_cfg.style == ThemeStyle::LiquidGlass {
        0.85
    } else {
        0.2
    };

    if app.fullscreen_lyrics {
        render_fullscreen_lyrics(app, root_ui, is_tablet, is_landscape, glass);
    } else if !is_tablet && app.now_playing_open {
        render_phone_now_playing(app, root_ui, glass);
    } else if is_tablet {
        render_tablet_shell(app, root_ui, glass);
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

    if app.profile_modal_open {
        render_profile_modal(app, &ctx, glass);
    }
    if app.jam_modal_open {
        render_jam_blend_modal(app, &ctx, glass);
    }
    if app.wrapped_modal_open {
        render_wrapped_modal(app, &ctx, glass);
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

// ---------------------------------------------------------------------------
// 1. PHONE SHELL (Portrait-Locked, 4 Bottom Tabs + Spotify-Style Mini-Player)
// ---------------------------------------------------------------------------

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
                    .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.14 + glass * 0.2)))
                    .inner_margin(Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        let resp = ui.horizontal(|ui| {
                            // Cover thumb
                            let (cov_rect, cov_resp) =
                                ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
                            if let Some(tex) = app.cover_textures.get(&cur.id) {
                                ui.painter().image(
                                    tex.id(),
                                    cov_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                ui.painter().rect_filled(
                                    cov_rect,
                                    CornerRadius::same(10),
                                    to_c32(scheme.primary_container),
                                );
                            }
                            if cov_resp.clicked() {
                                app.now_playing_open = true;
                                app.sheet_veil = 0.02;
                            }

                            ui.add_space(6.0);
                            let info_resp = ui
                                .vertical(|ui| {
                                    ui.label(
                                        RichText::new(&cur.title)
                                            .size(13.5)
                                            .strong()
                                            .color(to_c32(scheme.on_surface)),
                                    );
                                    ui.label(
                                        RichText::new(&cur.artist)
                                            .size(11.5)
                                            .color(to_c32(scheme.on_surface_variant)),
                                    );
                                })
                                .response
                                .interact(Sense::click());
                            if info_resp.clicked() {
                                app.now_playing_open = true;
                                app.sheet_veil = 0.02;
                            }

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if liquid_circle_button(ui, "⏭", 36.0, scheme, false, false, glass)
                                    .clicked()
                                {
                                    app.next_track();
                                }
                                let sym = if app.playback_status == PlaybackStatus::Playing {
                                    "⏸"
                                } else {
                                    "▶"
                                };
                                if liquid_circle_button(ui, sym, 38.0, scheme, true, false, glass)
                                    .clicked()
                                {
                                    app.toggle_play_pause();
                                }
                            });
                        });
                        // Thin hairline progress bar at bottom of mini-player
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

            // 4 Bottom Navigation Tabs
            let tabs = [
                (MobileTab::Home, app.l("Ana Sayfa", "Home")),
                (MobileTab::Library, app.l("Kitaplık", "Library")),
                (MobileTab::Appearance, app.l("Görünüm", "Style")),
                (MobileTab::Settings, app.l("Ayarlar", "Settings")),
            ];
            ui.columns(4, |cols| {
                for (i, (tab, label)) in tabs.iter().enumerate() {
                    cols[i].vertical_centered(|ui| {
                        let sel = app.active_tab == *tab;
                        if liquid_pill_button(ui, label, scheme, false, sel, glass).clicked() {
                            app.active_tab = *tab;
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
                    if app.wrapped_stats.is_november_unlocked
                        && liquid_pill_button(ui, "✦ Wrapped", scheme, true, false, glass).clicked()
                    {
                        app.refresh_wrapped();
                        app.wrapped_modal_open = true;
                    }
                });
            });
            ui.add_space(8.0);

            render_active_tab_content(app, ui, glass);
        });
}

// ---------------------------------------------------------------------------
// 2. PHONE NOW PLAYING SHEET (Blurred Lower-Edge Cover + Glow + 1–2 Line Lyrics)
// ---------------------------------------------------------------------------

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

            // Top bar: Collapse + Track Context + Jam
            ui.horizontal(|ui| {
                if liquid_pill_button(ui, "⌄", scheme, false, false, glass).clicked() {
                    app.now_playing_open = false;
                    app.sheet_veil = 0.02;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if liquid_pill_button(ui, "Jam", scheme, false, app.active_jam.is_some(), glass)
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
                let cov_tex = app.cover_textures.get(&track.id);
                let blur_tex = app.blur_textures.get(&track.id);
                draw_melted_cover(ui, cov_rect, cov_tex, blur_tex, scheme, bg, 26.0);
            });

            ui.add_space(10.0);

            // Title + Artist + Like heart
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&track.title)
                            .font(FontId::new(20.0, FontFamily::Name("Bold".into())))
                            .color(to_c32(scheme.on_surface)),
                    );
                    ui.label(
                        RichText::new(&track.artist)
                            .size(14.0)
                            .color(to_c32(scheme.on_surface_variant)),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let liked = app.liked_ids.contains(&track.id);
                    if liquid_circle_button(
                        ui,
                        if liked { "♥" } else { "♡" },
                        40.0,
                        scheme,
                        false,
                        liked,
                        glass,
                    )
                    .clicked()
                    {
                        app.toggle_like(&track);
                    }
                });
            });

            ui.add_space(10.0);

            // Compact 1–2 line synced lyrics card directly below the cover (TAPPABLE + Fullscreen Expand Icon!)
            let cur_line = app
                .active_lyric_idx
                .and_then(|i| app.lyrics.get(i))
                .map(|l| l.text.as_str())
                .unwrap_or_else(|| {
                    app.lyrics
                        .first()
                        .map(|l| l.text.as_str())
                        .unwrap_or("● ● ●")
                });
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
                            if liquid_circle_button(ui, "⛶", 36.0, scheme, false, false, glass)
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

            // Full Spring-Animated Playback Controls (Shuffle/AI Mix, Prev, Play/Pause, Next, Repeat)
            ui.horizontal(|ui| {
                let avail = ui.available_width();
                ui.add_space(((avail - 280.0) * 0.5).max(0.0));
                let shuf_sym = match app.shuffle_mode {
                    ShuffleMode::Off => "🔀",
                    ShuffleMode::Normal => "🔀",
                    ShuffleMode::SmartAi => "✦",
                };
                if liquid_circle_button(
                    ui,
                    shuf_sym,
                    44.0,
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
                if liquid_circle_button(ui, "⏮", 48.0, scheme, false, false, glass).clicked() {
                    app.prev_track();
                }
                ui.add_space(10.0);
                let play_sym = if app.playback_status == PlaybackStatus::Playing {
                    "⏸"
                } else {
                    "▶"
                };
                if liquid_circle_button(ui, play_sym, 62.0, scheme, true, false, glass).clicked() {
                    app.toggle_play_pause();
                }
                ui.add_space(10.0);
                if liquid_circle_button(ui, "⏭", 48.0, scheme, false, false, glass).clicked() {
                    app.next_track();
                }
                ui.add_space(8.0);
                let rep_sym = match app.repeat_mode {
                    RepeatMode::Off => "🔁",
                    RepeatMode::All => "🔁",
                    RepeatMode::One => "🔂",
                };
                if liquid_circle_button(
                    ui,
                    rep_sym,
                    44.0,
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

// ---------------------------------------------------------------------------
// 3. FULLSCREEN LYRICS (Mobile Portrait + PC-Equivalent Landscape Split-Stage!)
// ---------------------------------------------------------------------------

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

            // Top Controls Bar:
            // On Phones: Translate & Font (Aa) are ICON-ONLY, remaining controls use short labels,
            // and Cover Size is omitted cleanly as specified!
            ui.horizontal(|ui| {
                if liquid_pill_button(ui, app.l("← Geri", "← Back"), scheme, false, false, glass)
                    .clicked()
                {
                    app.fullscreen_lyrics = false;
                    app.sheet_veil = 0.02;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // Font size toggle (ICON-ONLY `Aa`)
                    if liquid_pill_button(ui, "Aa", scheme, false, false, glass).clicked() {
                        app.fs_font_size = if app.fs_font_size >= 27.0 {
                            20.0
                        } else {
                            app.fs_font_size + 3.5
                        };
                    }
                    // Translate toggle (ICON-ONLY `文`)
                    if liquid_pill_button(
                        ui,
                        "文",
                        scheme,
                        false,
                        app.settings.lyrics_translate_enabled,
                        glass,
                    )
                    .clicked()
                    {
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
                    // Short-label Sync button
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
                    // Short-label Strength button
                    let guc_lbl = format!(
                        "{} {:.1}x",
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
                    // Short-label Effect button
                    let ef_name = match app.settings.fullscreen_visualizer_mode % 4 {
                        0 => app.l("Aurora", "Aurora"),
                        1 => app.l("Spektrum", "Spectrum"),
                        2 => app.l("Halka", "Halo"),
                        _ => app.l("Sakin", "Calm"),
                    };
                    if liquid_pill_button(ui, ef_name, scheme, false, false, glass).clicked() {
                        app.settings.fullscreen_visualizer_mode =
                            (app.settings.fullscreen_visualizer_mode + 1) % 4;
                        app.persist_all();
                    }
                });
            });

            // Pinned Fine Sync Bar directly below the fixed top bar (never scrolls away!)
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
                            let next_v = if delta == 0 { 0 } else { (cur_off + delta).clamp(-8000, 8000) };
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
                // LANDSCAPE (Identical PC Split-Stage: Left Blurred Cover + Controls, Right Karaoke Lyrics!)
                let mut seek_req = None;
                ui.columns(2, |cols| {
                    // Left Stage
                    cols[0].vertical_centered(|ui| {
                        ui.add_space(16.0);
                        let cov_sz = (ui.available_height() * 0.48).clamp(150.0, 290.0);
                        let (cov_rect, _) = ui.allocate_exact_size(Vec2::splat(cov_sz), Sense::hover());
                        if let Some(ref tr) = track {
                            draw_melted_cover(
                                ui,
                                cov_rect,
                                app.cover_textures.get(&tr.id),
                                app.blur_textures.get(&tr.id),
                                scheme,
                                bg,
                                22.0,
                            );
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(&tr.title)
                                    .font(FontId::new(18.0, FontFamily::Name("Bold".into())))
                                    .color(to_c32(scheme.on_surface)),
                            );
                            ui.label(
                                RichText::new(&tr.artist)
                                    .size(13.0)
                                    .color(to_c32(scheme.on_surface_variant)),
                            );
                        }
                        ui.add_space(10.0);
                        let ratio = if app.duration_ms > 0 {
                            (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        if let Some(nr) = expanding_seek_slider(ui, ratio, scheme) {
                            app.seek_to_ratio(nr);
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let w = ui.available_width();
                            ui.add_space(((w - 164.0) * 0.5).max(0.0));
                            if liquid_circle_button(ui, "⏮", 44.0, scheme, false, false, glass)
                                .clicked()
                            {
                                app.prev_track();
                            }
                            ui.add_space(8.0);
                            let sym = if app.playback_status == PlaybackStatus::Playing {
                                "⏸"
                            } else {
                                "▶"
                            };
                            if liquid_circle_button(ui, sym, 54.0, scheme, true, false, glass)
                                .clicked()
                            {
                                app.toggle_play_pause();
                            }
                            ui.add_space(8.0);
                            if liquid_circle_button(ui, "⏭", 44.0, scheme, false, false, glass)
                                .clicked()
                            {
                                app.next_track();
                            }
                        });
                    });

                    // Right Stage: Smooth Karaoke Lyrics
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
                // PHONE PORTRAIT FULLSCREEN LYRICS:
                // Compact blurred cover header -> Full-height centered Karaoke Lyrics -> Floating Controls!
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

                // Reserve bottom 96px for compact floating playback controls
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

                // Compact floating controls at bottom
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
                    if liquid_circle_button(ui, "⏮", 44.0, scheme, false, false, glass).clicked() {
                        app.prev_track();
                    }
                    ui.add_space(10.0);
                    let sym = if app.playback_status == PlaybackStatus::Playing {
                        "⏸"
                    } else {
                        "▶"
                    };
                    if liquid_circle_button(ui, sym, 54.0, scheme, true, false, glass).clicked() {
                        app.toggle_play_pause();
                    }
                    ui.add_space(10.0);
                    if liquid_circle_button(ui, "⏭", 44.0, scheme, false, false, glass).clicked() {
                        app.next_track();
                    }
                });
            }
        });
}

// ---------------------------------------------------------------------------
// 4. TABLET 3-COLUMN DESKTOP-EQUIVALENT SHELL (Both Portrait & Landscape!)
// ---------------------------------------------------------------------------

fn render_tablet_shell(app: &mut LumifyMobileApp, root_ui: &mut Ui, glass: f32) {
    let scheme = app.active_scheme;
    let bg = if app.theme_cfg.style == ThemeStyle::ExtraDark {
        Color32::BLACK
    } else {
        to_c32(scheme.background)
    };
    let eff_ms = app.effective_lyric_ms();

    // Left Navigation Rail
    egui::Panel::left("tablet_rail")
        .exact_size(108.0)
        .frame(
            Frame::new()
                .fill(to_c32(scheme.surface_container_low))
                .inner_margin(Margin::symmetric(10, 14)),
        )
        .show(root_ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("Lumify")
                        .font(FontId::new(20.0, FontFamily::Name("Brand".into())))
                        .color(to_c32(scheme.primary)),
                );
                ui.add_space(18.0);
                for (tab, label) in [
                    (MobileTab::Home, app.l("Ana Sayfa", "Home")),
                    (MobileTab::Library, app.l("Kitaplık", "Library")),
                    (MobileTab::Appearance, app.l("Görünüm", "Style")),
                    (MobileTab::Settings, app.l("Ayarlar", "Settings")),
                ] {
                    if liquid_pill_button(ui, label, scheme, false, app.active_tab == tab, glass)
                        .clicked()
                    {
                        app.active_tab = tab;
                    }
                    ui.add_space(8.0);
                }
            });
        });

    // Right Synced Lyrics & Now Playing Panel (Desktop equivalent!)
    egui::Panel::right("tablet_lyrics")
        .default_size(300.0)
        .frame(
            Frame::new()
                .fill(to_c32(scheme.surface_container_low))
                .inner_margin(Margin::symmetric(12, 12)),
        )
        .show(root_ui, |ui| {
            if let Some(tr) = app.current_track().cloned() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(app.l("Şarkı Sözleri", "Lyrics"))
                            .size(14.0)
                            .strong()
                            .color(to_c32(scheme.primary)),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if liquid_pill_button(ui, "⛶", scheme, false, false, glass).clicked() {
                            app.fullscreen_lyrics = true;
                            app.sheet_veil = 0.02;
                        }
                    });
                });
                ui.add_space(8.0);
                let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 170.0), Sense::hover());
                draw_melted_cover(
                    ui,
                    r,
                    app.cover_textures.get(&tr.id),
                    app.blur_textures.get(&tr.id),
                    scheme,
                    to_c32(scheme.surface_container_low),
                    18.0,
                );
                ui.add_space(6.0);
                ui.label(RichText::new(&tr.title).size(15.0).strong());
                ui.label(
                    RichText::new(&tr.artist)
                        .size(12.5)
                        .color(to_c32(scheme.on_surface_variant)),
                );
                ui.add_space(8.0);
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
            }
        });

    // Bottom Playback Dock
    egui::Panel::bottom("tablet_dock")
        .frame(
            Frame::new()
                .fill(to_c32(scheme.surface_container))
                .inner_margin(Margin::symmetric(16, 10)),
        )
        .show(root_ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(tr) = app.current_track().cloned() {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&tr.title).size(13.5).strong());
                        ui.label(
                            RichText::new(&tr.artist)
                                .size(11.5)
                                .color(to_c32(scheme.on_surface_variant)),
                        );
                    });
                }
                ui.add_space(16.0);
                if liquid_circle_button(ui, "⏮", 36.0, scheme, false, false, glass).clicked() {
                    app.prev_track();
                }
                let sym = if app.playback_status == PlaybackStatus::Playing {
                    "⏸"
                } else {
                    "▶"
                };
                if liquid_circle_button(ui, sym, 42.0, scheme, true, false, glass).clicked() {
                    app.toggle_play_pause();
                }
                if liquid_circle_button(ui, "⏭", 36.0, scheme, false, false, glass).clicked() {
                    app.next_track();
                }
                ui.add_space(12.0);
                let ratio = if app.duration_ms > 0 {
                    (app.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if let Some(nr) = expanding_seek_slider(ui, ratio, scheme) {
                    app.seek_to_ratio(nr);
                }
            });
        });

    // Center Stage
    egui::CentralPanel::default()
        .frame(Frame::new().fill(bg).inner_margin(Margin::symmetric(18, 12)))
        .show(root_ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let av = app
                        .settings
                        .profile
                        .display_name
                        .chars()
                        .next()
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_else(|| "L".into());
                    if liquid_circle_button(
                        ui,
                        &av,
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
                    if liquid_pill_button(ui, "Jam & Blend", scheme, false, app.active_jam.is_some(), glass)
                        .clicked()
                    {
                        app.jam_modal_open = true;
                    }
                    if liquid_pill_button(ui, "✦ Wrapped", scheme, app.wrapped_stats.is_november_unlocked, false, glass)
                        .clicked()
                    {
                        app.refresh_wrapped();
                        app.wrapped_modal_open = true;
                    }
                });
            });
            ui.add_space(8.0);
            render_active_tab_content(app, ui, glass);
        });
}

// ---------------------------------------------------------------------------
// 5. SHARED 4-TAB CONTENT (Home, Library, Appearance 4 Sub-Tabs, Settings 5 Sub-Tabs)
// ---------------------------------------------------------------------------

fn render_active_tab_content(app: &mut LumifyMobileApp, ui: &mut Ui, glass: f32) {
    let scheme = app.active_scheme;
    let is_tr = app.is_tr();
    match app.active_tab {
        MobileTab::Home => {
            // Top Search Bar right on Home (NO Discover tab!)
            ui.horizontal(|ui| {
                let hint = if is_tr {
                    "Şarkı, sanatçı veya albüm ara..."
                } else {
                    "Search songs, artists, albums..."
                };
                let te = egui::TextEdit::singleline(&mut app.search_query)
                    .hint_text(hint)
                    .desired_width((ui.available_width() - 86.0).max(120.0));
                let r = ui.add(te);
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    app.trigger_search();
                }
                if liquid_pill_button(ui, app.l("Ara", "Go"), scheme, true, false, glass).clicked()
                {
                    app.trigger_search();
                }
            });
            ui.add_space(10.0);

            egui::ScrollArea::vertical().show(ui, |ui| {
                let list = if !app.search_query.trim().is_empty() && !app.search_results.is_empty()
                {
                    ui.label(
                        RichText::new(app.l("Arama Sonuçları", "Search Results"))
                            .size(16.0)
                            .strong(),
                    );
                    app.search_results.clone()
                } else {
                    ui.label(
                        RichText::new(app.l("Senin İçin Önerilenler", "Recommended For You"))
                            .size(17.0)
                            .strong(),
                    );
                    if app.recommended.is_empty() {
                        app.tracks.clone()
                    } else {
                        app.recommended.clone()
                    }
                };
                ui.add_space(6.0);
                render_track_list(app, ui, &list, glass);
            });
        }
        MobileTab::Library => {
            ui.horizontal_wrapped(|ui| {
                for (sec, lbl) in [
                    (LibrarySection::Playlists, app.l("Çalma Listeleri", "Playlists")),
                    (LibrarySection::Liked, app.l("Beğenilenler", "Liked")),
                    (LibrarySection::Downloads, app.l("İndirilenler", "Downloads")),
                    (LibrarySection::Albums, app.l("Albümler", "Albums")),
                ] {
                    if liquid_pill_button(ui, lbl, scheme, false, app.library_section == sec, glass)
                        .clicked()
                    {
                        app.library_section = sec;
                        app.selected_playlist_id = None;
                    }
                }
            });
            ui.add_space(10.0);
            egui::ScrollArea::vertical().show(ui, |ui| match app.library_section {
                LibrarySection::Playlists => {
                    if let Some(pid) = app.selected_playlist_id.clone() {
                        if liquid_pill_button(ui, app.l("← Listeler", "← Playlists"), scheme, false, false, glass)
                            .clicked()
                        {
                            app.selected_playlist_id = None;
                        }
                        if let Some(pl) = app.playlists.iter().find(|p| p.id == pid).cloned() {
                            ui.add_space(6.0);
                            ui.label(RichText::new(&pl.name).size(18.0).strong());
                            let trs: Vec<Track> = pl
                                .track_ids
                                .iter()
                                .filter_map(|id| app.tracks.iter().find(|t| &t.id == id).cloned())
                                .collect();
                            render_track_list(app, ui, &trs, glass);
                        }
                    } else {
                        let pls = app.playlists.clone();
                        for pl in pls {
                            let r = Frame::new()
                                .fill(to_c32(scheme.surface_container))
                                .corner_radius(CornerRadius::same(16))
                                .inner_margin(Margin::same(12))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(&pl.name).size(15.0).strong());
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} {} · {}",
                                                    pl.track_ids.len(),
                                                    app.l("parça", "tracks"),
                                                    pl.description
                                                ))
                                                .size(12.0)
                                                .color(to_c32(scheme.on_surface_variant)),
                                            );
                                        });
                                    });
                                })
                                .response
                                .interact(Sense::click());
                            if r.clicked() {
                                app.selected_playlist_id = Some(pl.id);
                            }
                            ui.add_space(6.0);
                        }
                    }
                }
                LibrarySection::Liked => {
                    let trs: Vec<Track> = app
                        .liked_ids
                        .iter()
                        .filter_map(|id| app.tracks.iter().find(|t| &t.id == id).cloned())
                        .collect();
                    render_track_list(app, ui, &trs, glass);
                }
                LibrarySection::Downloads => {
                    let trs: Vec<Track> = app
                        .tracks
                        .iter()
                        .filter(|t| t.is_downloaded)
                        .cloned()
                        .collect();
                    render_track_list(app, ui, &trs, glass);
                }
                LibrarySection::Albums => {
                    let mut albums: Vec<(String, String)> = Vec::new();
                    for t in &app.tracks {
                        if !t.album.is_empty() && !albums.iter().any(|(a, _)| a == &t.album) {
                            albums.push((t.album.clone(), t.artist.clone()));
                        }
                    }
                    for (alb, art) in albums {
                        Frame::new()
                            .fill(to_c32(scheme.surface_container))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.label(RichText::new(&alb).size(14.5).strong());
                                ui.label(
                                    RichText::new(&art)
                                        .size(12.0)
                                        .color(to_c32(scheme.on_surface_variant)),
                                );
                            });
                        ui.add_space(6.0);
                    }
                }
            });
        }
        MobileTab::Appearance => {
            // Exact same 4 Appearance sub-tabs as Desktop!
            ui.horizontal_wrapped(|ui| {
                for (idx, lbl) in [
                    (0, app.l("Stil & Yüzey", "Style")),
                    (1, app.l("Renkler (20+Özel)", "Colors (20+)")),
                    (2, app.l("Arka Plan & Blur", "Blur & Glow")),
                    (3, app.l("Yazı Tipi", "Fonts")),
                ] {
                    if liquid_pill_button(ui, lbl, scheme, false, app.appearance_subtab == idx, glass)
                        .clicked()
                    {
                        app.appearance_subtab = idx;
                    }
                }
            });
            ui.add_space(10.0);
            egui::ScrollArea::vertical().show(ui, |ui| match app.appearance_subtab {
                0 => {
                    ui.horizontal_wrapped(|ui| {
                        for st in [
                            ThemeStyle::Material3,
                            ThemeStyle::LiquidGlass,
                            ThemeStyle::ExtraDark,
                            ThemeStyle::SakuraBlossom,
                            ThemeStyle::MangaPaper,
                        ] {
                            let lbl = match st {
                                ThemeStyle::Material3 => "Material",
                                ThemeStyle::LiquidGlass => "Liquid Glass",
                                ThemeStyle::ExtraDark => "Extra Dark (OLED)",
                                ThemeStyle::SakuraBlossom => "Sakura",
                                ThemeStyle::MangaPaper => "Manga",
                                ThemeStyle::Frosted => "Frosted",
                                ThemeStyle::Velvet => "Velvet",
                                ThemeStyle::Custom => "Custom",
                            };
                            if liquid_pill_button(ui, lbl, scheme, false, app.theme_cfg.style == st, glass)
                                .clicked()
                            {
                                app.theme_cfg.style = st;
                                app.target_scheme = app.theme_cfg.scheme();
                                app.persist_all();
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        for (m, lbl) in [
                            (ColorMode::Dark, app.l("Koyu Mod", "Dark")),
                            (ColorMode::Light, app.l("Açık Mod", "Light")),
                        ] {
                            if liquid_pill_button(ui, lbl, scheme, false, app.theme_cfg.color_mode == m, glass)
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
                        RichText::new(app.l(
                            "Lumi'nin ana rengi Sakura — istediğin paleti seç:",
                            "Lumi's signature color is Sakura — pick any palette:",
                        ))
                        .size(12.5)
                        .color(to_c32(scheme.on_surface_variant)),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        for (idx, pal) in COLOR_PALETTES.iter().enumerate() {
                            let sel = app.theme_cfg.palette_index == idx;
                            if liquid_pill_button(ui, pal.name, scheme, false, sel, glass).clicked()
                            {
                                app.theme_cfg.palette_index = idx;
                                app.target_scheme = app.theme_cfg.scheme();
                                app.persist_all();
                            }
                        }
                    });
                }
                2 => {
                    ui.add(
                        egui::Slider::new(&mut app.theme_cfg.blur_intensity, 0.0..=1.0).text(
                            if is_tr {
                                "Blur Yoğunluğu"
                            } else {
                                "Blur Intensity"
                            },
                        ),
                    );
                    ui.add(
                        egui::Slider::new(&mut app.settings.fullscreen_effect_strength, 0.6..=2.6)
                            .text(if is_tr {
                                "Efekt Gücü"
                            } else {
                                "Effect Strength"
                            }),
                    );
                    ui.checkbox(
                        &mut app.theme_cfg.sakura_petals,
                        if is_tr {
                            "Sakura Yaprakları"
                        } else {
                            "Sakura Petals"
                        },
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
        }
        MobileTab::Settings => {
            // Exact same Settings sub-tabs as PC (NO AI Smart Mix in Settings — stays on Shuffle button!)
            ui.horizontal_wrapped(|ui| {
                for (idx, lbl) in [
                    (0, app.l("Ekolayzır", "Equalizer")),
                    (1, app.l("Platformlar", "Platforms")),
                    (2, app.l("Sözler", "Lyrics")),
                    (3, app.l("Performans", "Performance")),
                    (4, app.l("Dil & Diğer", "Language")),
                ] {
                    if liquid_pill_button(ui, lbl, scheme, false, app.settings_subtab == idx, glass)
                        .clicked()
                    {
                        app.settings_subtab = idx;
                    }
                }
            });
            ui.add_space(10.0);
            egui::ScrollArea::vertical().show(ui, |ui| match app.settings_subtab {
                0 => {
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
                    for plat in [
                        "YouTube Music (Aktif · Saf Rust)",
                        "SoundCloud (Aktif)",
                        "Deezer (Aktif)",
                        "Apple Music (Aktif)",
                        "Spotify (Aktarım & Senkron)",
                    ] {
                        ui.label(RichText::new(format!("● {plat}")).size(13.5));
                        ui.add_space(4.0);
                    }
                }
                2 => {
                    ui.checkbox(
                        &mut app.settings.lyrics_translate_enabled,
                        if is_tr {
                            "Şarkı Sözlerini Çevir"
                        } else {
                            "Translate Lyrics"
                        },
                    );
                    ui.add(
                        egui::Slider::new(&mut app.settings.lyrics_offset_ms, -3000..=3000).text(
                            if is_tr {
                                "Genel Senkron (ms)"
                            } else {
                                "Global Sync (ms)"
                            },
                        ),
                    );
                }
                3 => {
                    ui.label(
                        RichText::new(app.l(
                            "Saf Rust motoru · Android OpenGL ES + AAudio/Oboe",
                            "Pure Rust engine · Android OpenGL ES + AAudio/Oboe",
                        ))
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
        }
    }
}

fn render_track_list(app: &mut LumifyMobileApp, ui: &mut Ui, list: &[Track], glass: f32) {
    let scheme = app.active_scheme;
    for tr in list {
        let is_playing = app.current_track().is_some_and(|c| c.id == tr.id);
        let row_bg = if is_playing {
            to_c32(scheme.primary_container)
        } else {
            with_alpha(to_c32(scheme.surface_container), 0.88 - glass * 0.15)
        };
        let resp = Frame::new()
            .fill(row_bg)
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (cov_r, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                    if let Some(tex) = app.cover_textures.get(&tr.id) {
                        ui.painter().image(
                            tex.id(),
                            cov_r,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().rect_filled(
                            cov_r,
                            CornerRadius::same(10),
                            to_c32(scheme.surface_container_highest),
                        );
                    }
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&tr.title)
                                .size(14.0)
                                .strong()
                                .color(to_c32(scheme.on_surface)),
                        );
                        ui.label(
                            RichText::new(&tr.artist)
                                .size(12.0)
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
        ui.add_space(6.0);
    }
}

// ---------------------------------------------------------------------------
// 6. MODALS: Profile & Sync, Jam & Blend (`lumify://`), and Lumify Wrapped!
// ---------------------------------------------------------------------------

fn render_profile_modal(app: &mut LumifyMobileApp, ctx: &egui::Context, glass: f32) {
    let scheme = app.active_scheme;
    egui::Window::new(app.l("Lumify Profil & Senkron", "Lumify Profile & Sync"))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_min_width(300.0);
            ui.label(app.l("Görünen İsim", "Display Name"));
            ui.text_edit_singleline(&mut app.profile_display_input);
            ui.label(app.l("Kullanıcı Adı (@handle)", "Username (@handle)"));
            ui.text_edit_singleline(&mut app.profile_username_input);
            ui.add_space(8.0);

            ui.horizontal_wrapped(|ui| {
                if liquid_pill_button(ui, app.l("Kaydet", "Save"), scheme, true, false, glass)
                    .clicked()
                {
                    app.save_profile();
                }
                if app.settings.profile.signed_in {
                    if liquid_pill_button(ui, app.l("Şimdi Eşitle", "Sync Now"), scheme, false, false, glass)
                        .clicked()
                    {
                        app.trigger_cloud_sync();
                    }
                    if liquid_pill_button(ui, app.l("Çıkış Yap", "Sign Out"), scheme, false, false, glass)
                        .clicked()
                    {
                        app.sign_out();
                    }
                } else {
                    if liquid_pill_button(ui, "Google", scheme, false, false, glass).clicked() {
                        app.start_mobile_oauth("google");
                    }
                    if liquid_pill_button(ui, "Discord", scheme, false, false, glass).clicked() {
                        app.start_mobile_oauth("discord");
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if liquid_pill_button(
                    ui,
                    &format!(
                        "✦ Wrapped {} ({} dk)",
                        app.wrapped_stats.year,
                        app.wrapped_stats.total_minutes()
                    ),
                    scheme,
                    false,
                    false,
                    glass,
                )
                .clicked()
                {
                    app.refresh_wrapped();
                    app.profile_modal_open = false;
                    app.wrapped_modal_open = true;
                }
                if liquid_pill_button(ui, app.l("Kapat", "Close"), scheme, false, false, glass)
                    .clicked()
                {
                    app.profile_modal_open = false;
                }
            });
            if let Some(msg) = &app.profile_status {
                ui.add_space(6.0);
                ui.label(RichText::new(msg).size(12.0).color(to_c32(scheme.primary)));
            }
        });
}

fn render_jam_blend_modal(app: &mut LumifyMobileApp, ctx: &egui::Context, glass: f32) {
    let scheme = app.active_scheme;
    egui::Window::new("Lumify Jam & Blend")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_min_width(310.0);
            ui.horizontal(|ui| {
                if liquid_pill_button(ui, "Jam", scheme, false, app.jam_modal_tab == 0, glass)
                    .clicked()
                {
                    app.jam_modal_tab = 0;
                }
                if liquid_pill_button(ui, "Blend", scheme, false, app.jam_modal_tab == 1, glass)
                    .clicked()
                {
                    app.jam_modal_tab = 1;
                }
            });
            ui.add_space(8.0);

            if app.jam_modal_tab == 0 {
                if let Some(jam) = app.active_jam.clone() {
                    let link = jam.share_link();
                    ui.label(RichText::new(&link).strong().color(to_c32(scheme.primary)));
                    ui.horizontal(|ui| {
                        if liquid_pill_button(ui, app.l("Linki Kopyala", "Copy Link"), scheme, true, false, glass)
                            .clicked()
                        {
                            ctx.copy_text(link);
                        }
                        if liquid_pill_button(ui, app.l("Ayrıl", "Leave"), scheme, false, false, glass)
                            .clicked()
                        {
                            app.leave_jam();
                        }
                    });
                } else {
                    if liquid_pill_button(ui, app.l("Jam Başlat", "Start Jam"), scheme, true, false, glass)
                        .clicked()
                    {
                        app.start_jam();
                    }
                    ui.add_space(6.0);
                    ui.text_edit_singleline(&mut app.jam_input);
                    if liquid_pill_button(ui, app.l("Jam'e Katıl", "Join Jam"), scheme, false, false, glass)
                        .clicked()
                    {
                        app.join_jam();
                    }
                }
            } else {
                if liquid_pill_button(ui, app.l("Blend Linki Oluştur", "Create Blend"), scheme, true, false, glass)
                    .clicked()
                {
                    app.create_blend();
                }
                ui.add_space(6.0);
                ui.text_edit_singleline(&mut app.blend_input);
                if liquid_pill_button(ui, app.l("Blend'e Katıl", "Join Blend"), scheme, false, false, glass)
                    .clicked()
                {
                    app.join_blend();
                }
                if let Some(bl) = app.active_blend.clone() {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!("{} · %{}", bl.share_link(), bl.taste_match_pct))
                            .strong()
                            .color(to_c32(scheme.secondary)),
                    );
                }
            }

            if let Some(msg) = &app.jam_status {
                ui.add_space(6.0);
                ui.label(RichText::new(msg).size(12.0).color(to_c32(scheme.primary)));
            }
            ui.add_space(8.0);
            if liquid_pill_button(ui, app.l("Kapat", "Close"), scheme, false, false, glass)
                .clicked()
            {
                app.jam_modal_open = false;
            }
        });
}

fn render_wrapped_modal(app: &mut LumifyMobileApp, ctx: &egui::Context, glass: f32) {
    let scheme = app.active_scheme;
    let is_tr = app.is_tr();
    let stats = app.wrapped_stats.clone();
    egui::Window::new(format!("✦ Lumify Wrapped {}", stats.year))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_min_width(310.0);
            match app.wrapped_slide {
                0 => {
                    ui.label(
                        RichText::new(format!("{} dk", stats.total_minutes()))
                            .font(FontId::new(36.0, FontFamily::Name("Brand".into())))
                            .color(to_c32(scheme.primary)),
                    );
                    ui.label(format!(
                        "{}: {}",
                        app.l("Zirve Ay (Ocak–Kasım)", "Peak Month (Jan–Nov)"),
                        month_name(stats.peak_month, is_tr)
                    ));
                }
                1 => {
                    ui.label(RichText::new(app.l("En Çok Dinlediğin Sanatçılar", "Top Artists")).strong());
                    for (i, a) in stats.top_artists.iter().take(5).enumerate() {
                        ui.label(format!("#{} {} ({} dk)", i + 1, a.artist, (a.total_ms / 60_000).max(1)));
                    }
                }
                2 => {
                    ui.label(RichText::new(app.l("En Çok Dinlenen Parçalar", "Top Tracks")).strong());
                    for (i, t) in stats.top_tracks.iter().take(5).enumerate() {
                        ui.label(format!("#{} {} — {}", i + 1, t.title, t.artist));
                    }
                }
                3 => {
                    ui.label(RichText::new(app.l("Dinlediğin Diller", "Languages")).strong());
                    for l in stats.languages.iter().take(5) {
                        let lbl = if is_tr { &l.label_tr } else { &l.label_en };
                        ui.label(format!("{lbl}: %{:.0}", l.percent));
                    }
                }
                _ => {
                    ui.label(
                        RichText::new(if is_tr { &stats.persona_tr } else { &stats.persona_en })
                            .font(FontId::new(22.0, FontFamily::Name("Brand".into())))
                            .color(to_c32(scheme.primary)),
                    );
                    ui.label(if is_tr {
                        &stats.persona_desc_tr
                    } else {
                        &stats.persona_desc_en
                    });
                }
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if liquid_pill_button(ui, "←", scheme, false, false, glass).clicked() {
                    app.wrapped_slide = app.wrapped_slide.saturating_sub(1);
                }
                if liquid_pill_button(ui, "→", scheme, true, false, glass).clicked() {
                    app.wrapped_slide = (app.wrapped_slide + 1).min(4);
                }
                if liquid_pill_button(ui, app.l("Kapat", "Close"), scheme, false, false, glass)
                    .clicked()
                {
                    app.wrapped_modal_open = false;
                }
            });
        });
}

fn fmt_ms(ms: u64) -> String {
    let s = ms / 1000;
    format!("{}:{:02}", s / 60, s % 60)
}
