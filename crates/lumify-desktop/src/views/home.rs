use iced::widget::{
    Column, Row, Space, column, container, image, row, text, text_input,
};
use iced::{Alignment, Background, Border, ContentFit, Element, Fill, Length};
use lumify_core::{PlaybackStatus, Track, format_duration_ms};
use lumify_providers::DISCOVER_CATEGORIES;
use lumify_theme::Rgba;

use crate::state::{LumifyApp, Message, NavTab};
use crate::style::{
    input_style, lumify_brand_font, resolve_font, resolve_font_semibold, surface_card_style,
    to_iced,
};
use crate::widgets::{
    ButtonVariant, IconKind, horizontal_wheel_row, icon_canvas, motion_button, waterfall_item,
};

fn effective_glass(app: &LumifyApp) -> f32 {
    if app.is_lite_effective() {
        0.0
    } else {
        app.springs.glass_mix.value.clamp(0.0, 1.0)
    }
}

// ---------------------------------------------------------------------------
// Spotify-Style Home Feed ("Ana Sayfa")
// ---------------------------------------------------------------------------

pub fn view_home(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    // If user typed a search query, show live online search results at top!
    if !app.search_query.trim().is_empty() {
        return view_search_results(app);
    }

    let mut sections = Column::new().spacing(22).width(Fill);
    let mut wf_idx = 0usize;

    // Start directly with "Bugün senin için önerilenler" / "Made for you today" horizontal shelf!
    let rec_source: &[Track] = if !app.recommended_tracks.is_empty() {
        &app.recommended_tracks
    } else {
        &app.tracks
    };

    let rec_header = row![
        column![
            text(app.l("SON DİNLEMELERİNE GÖRE", "BASED ON YOUR LISTENING"))
                .size(10)
                .font(font_bold)
                .color(to_iced(scheme.on_surface_variant)),
            text(app.l("Bugün senin için önerilenler", "Made for you today"))
                .size(21)
                .font(font_bold)
                .color(to_iced(scheme.on_surface)),
        ]
        .spacing(2)
        .width(Fill),
        motion_button(text("Yenile").size(12).font(font), scheme, g)
            .variant(ButtonVariant::Ghost { selected: false })
            .padding([6, 12])
            .on_press(Message::RefreshRecommendations),
    ]
    .align_y(Alignment::End);

    sections = sections.push(waterfall_item(
        rec_header,
        app.waterfall_motion(wf_idx),
        scheme.surface_container,
    ));
    wf_idx += 1;

    if rec_source.is_empty() {
        sections = sections.push(waterfall_item(
            text(if app.searching_online {
                app.l("Senin için müzikler hazırlanıyor...", "Preparing picks for you...")
            } else {
                app.l("Öneriler yükleniyor...", "Loading recommendations...")
            })
            .size(13)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
            app.waterfall_motion(wf_idx),
            scheme.surface_container,
        ));
    } else {
        let mut shelf = Row::new().spacing(14).padding([4, 4]);
        for track in rec_source.iter().take(12) {
            shelf = shelf.push(album_card(app, track));
        }
        sections = sections.push(waterfall_item(
            horizontal_wheel_row(shelf),
            app.waterfall_motion(wf_idx),
            scheme.surface_container,
        ));
    }
    wf_idx += 1;

    // 4. "Keşif Seçkileri" horizontal shelf from discover_tracks
    if !app.discover_tracks.is_empty() {
        let disc_header = row![
            text(app.l("Beğenebileceğin yeni keşifler", "Fresh discoveries for you"))
                .size(20)
                .font(font_bold)
                .color(to_iced(scheme.on_surface))
                .width(Fill),
            motion_button(text(app.l("Tümünü Gör", "See All")).size(12).font(font_bold), scheme, g)
                .variant(ButtonVariant::Ghost { selected: false })
                .padding([6, 12])
                .on_press(Message::SelectTab(NavTab::Discover)),
        ]
        .align_y(Alignment::Center);

        sections = sections.push(waterfall_item(
            disc_header,
            app.waterfall_motion(wf_idx),
            scheme.surface_container,
        ));
        wf_idx += 1;

        let mut disc_shelf = Row::new().spacing(14).padding([4, 4]);
        for track in app.discover_tracks.iter().take(12) {
            disc_shelf = disc_shelf.push(album_card(app, track));
        }
        sections = sections.push(waterfall_item(
            horizontal_wheel_row(disc_shelf),
            app.waterfall_motion(wf_idx),
            scheme.surface_container,
        ));
        wf_idx += 1;
    }

    // 5. Active Queue / Track list rows (0% hover scaling!)
    let list_header = row![
        text(app.l("Hızlı Çalma Sırası", "Quick Pick Queue"))
            .size(18)
            .font(font_bold)
            .color(to_iced(scheme.on_surface))
            .width(Fill),
        text(format!("{} parça", app.tracks.len()))
            .size(12)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
    ]
    .align_y(Alignment::Center);
    sections = sections.push(waterfall_item(
        list_header,
        app.waterfall_motion(wf_idx),
        scheme.surface_container,
    ));
    wf_idx += 1;

    // Each individual song cascades out & in one by one in the Waterfall ("Şelale")!
    let mut rows_col = Column::new().spacing(4).width(Fill);
    for (idx, track) in app.tracks.iter().take(20).enumerate() {
        rows_col = rows_col.push(waterfall_item(
            track_row(app, idx + 1, track),
            app.waterfall_motion(wf_idx + idx),
            scheme.surface_container,
        ));
    }
    sections = sections.push(rows_col);

    sections.into()
}

// ---------------------------------------------------------------------------
// Dedicated Discover Page ("Keşfet")
// ---------------------------------------------------------------------------

pub fn view_discover(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let mut col = Column::new().spacing(18).width(Fill);

    col = col.push(waterfall_item(
        column![
            text(app.l("Keşfet", "Discover"))
                .size(28)
                .font(font_bold)
                .color(to_iced(scheme.on_surface)),
            text(app.l(
                "YouTube Music üzerinden ruh haline göre yeni resmi şarkılar keşfet.",
                "Discover official songs by mood powered by YouTube Music.",
            ))
                .size(13)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
        ]
        .spacing(4),
        app.waterfall_motion(0),
        scheme.surface_container,
    ));

    // Horizontal wheel-scrollable category pills
    let mut cat_row = Row::new().spacing(8).padding([4, 4]);
    for (i, cat) in DISCOVER_CATEGORIES.iter().enumerate() {
        let sel = app.discover_category_idx == i;
        cat_row = cat_row.push(
            motion_button(text(cat.label).size(13).font(font_bold), scheme, g)
                .variant(ButtonVariant::Surface { selected: sel })
                .padding([9, 16])
                .radius(999.0)
                .morph_to(14.0)
                .prism(cfg.prism_border)
                .on_press(Message::SelectDiscoverCategory(i)),
        );
    }
    col = col.push(waterfall_item(
        horizontal_wheel_row(cat_row),
        app.waterfall_motion(1),
        scheme.surface_container,
    ));

    // Responsive Genre Browse Cards (5 columns wide, 2 columns narrow — zero text overflow!)
    let genre_cols = if app.window_size.0 < 1260.0 { 2 } else { 5 };
    let mut browse_grid = Column::new().spacing(10).width(Fill);
    for chunk in DISCOVER_CATEGORIES.chunks(genre_cols) {
        let mut r = Row::new().spacing(10).width(Fill);
        for cat in chunk {
            let idx = DISCOVER_CATEGORIES
                .iter()
                .position(|c| c.id == cat.id)
                .unwrap_or(0);
            let accent = Rgba::from_hex(cat.accent_hex).unwrap_or(scheme.primary);
            let sel = app.discover_category_idx == idx;
            r = r.push(
                motion_button(
                    container(
                        column![
                            container(
                                Space::new()
                                    .width(Length::Fixed(24.0))
                                    .height(Length::Fixed(5.0))
                            )
                            .style(move |_| container::Style {
                                background: Some(Background::Color(to_iced(accent))),
                                border: Border {
                                    radius: 99.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                            text(cat.label)
                                .size(13)
                                .font(font_bold)
                                .wrapping(text::Wrapping::None)
                                .color(to_iced(scheme.on_surface)),
                            text(cat.provider.display_name())
                                .size(11)
                                .font(font)
                                .wrapping(text::Wrapping::None)
                                .color(to_iced(scheme.on_surface_variant)),
                        ]
                        .spacing(5)
                        .width(Fill),
                    )
                    .width(Fill)
                    .clip(true),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Card { selected: sel })
                .padding(12)
                .width(Fill)
                .height(Length::Fixed(74.0))
                .radius(14.0)
                .on_press(Message::SelectDiscoverCategory(idx)),
            );
        }
        browse_grid = browse_grid.push(r);
    }
    col = col.push(waterfall_item(
        browse_grid,
        app.waterfall_motion(2),
        scheme.surface_container,
    ));

    // Live discovered tracks
    if app.searching_online {
        col = col.push(waterfall_item(
            text(app.l("Yeni şarkılar keşfediliyor...", "Discovering new tracks..."))
                .size(14)
                .font(font)
                .color(to_iced(scheme.primary)),
            app.waterfall_motion(3),
            scheme.surface_container,
        ));
    }

    if !app.discover_tracks.is_empty() {
        let mut shelf = Row::new().spacing(14).padding([4, 4]);
        for track in app.discover_tracks.iter().take(10) {
            shelf = shelf.push(album_card(app, track));
        }
        col = col.push(waterfall_item(
            horizontal_wheel_row(shelf),
            app.waterfall_motion(3),
            scheme.surface_container,
        ));

        let mut list = Column::new().spacing(4).width(Fill);
        for (idx, track) in app.discover_tracks.iter().enumerate() {
            list = list.push(waterfall_item(
                track_row(app, idx + 1, track),
                app.waterfall_motion(4 + idx),
                scheme.surface_container,
            ));
        }
        col = col.push(list);
    }

    col.into()
}

// ---------------------------------------------------------------------------
// Search Results View (Live YouTube Music & SoundCloud Search)
// ---------------------------------------------------------------------------

fn view_search_results(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);
    let sp_connected = app
        .spotify_access_token
        .as_deref()
        .is_some_and(|t| !t.trim().is_empty());

    let mut col = Column::new().spacing(14).width(Fill);

    let heading = if sp_connected {
        format!("Spotify & YouTube Music: \"{}\"", app.search_query)
    } else {
        format!("{} \"{}\"", app.l("Arama:", "Search:"), app.search_query)
    };
    col = col.push(
        row![
            text(heading)
                .size(20)
                .font(font_bold)
                .color(to_iced(scheme.on_surface))
                .width(Fill),
            motion_button(
                text(app.l("Ara", "Search")).size(12).font(font_bold),
                scheme,
                g,
            )
            .variant(ButtonVariant::Primary)
            .padding([6, 16])
            .radius(999.0)
            .on_press(Message::SubmitOnlineSearch),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    );

    if app.searching_online {
        col = col.push(
            text(app.l("Çevrimiçi aranıyor...", "Searching online..."))
                .size(14)
                .font(font)
                .color(to_iced(scheme.primary)),
        );
    }

    // Matching Albums Shelf (Spotify API albums when connected + matching local/library albums!)
    let q_low = app.search_query.trim().to_lowercase();
    let mut local_albums: Vec<(String, String, Option<String>)> = Vec::new();
    for t in app.search_results.iter().chain(app.tracks.iter()) {
        let alb = t.album.trim();
        if alb.is_empty() || alb.eq_ignore_ascii_case("Spotify") {
            continue;
        }
        let matches = alb.to_lowercase().contains(&q_low)
            || t.artist.to_lowercase().contains(&q_low)
            || t.title.to_lowercase().contains(&q_low);
        if matches
            && !local_albums
                .iter()
                .any(|(n, _, _)| n.eq_ignore_ascii_case(alb))
            && !app
                .search_albums
                .iter()
                .any(|a| a.name.eq_ignore_ascii_case(alb))
        {
            local_albums.push((alb.to_string(), t.artist.clone(), t.cover_path.clone()));
            if local_albums.len() >= 8 {
                break;
            }
        }
    }

    if !app.search_albums.is_empty() || !local_albums.is_empty() {
        col = col.push(
            text(app.l("Albümler", "Albums"))
                .size(16)
                .font(font_bold)
                .color(to_iced(scheme.on_surface)),
        );
        let mut alb_row = Row::new().spacing(12).padding([2, 2]);
        for sp_alb in &app.search_albums {
            let art_sz = 124.0_f32;
            let cov: Element<'_, Message> = if let Some(path) = app.search_album_covers.get(&sp_alb.id) {
                image(image::Handle::from_path(path))
                    .width(Length::Fixed(art_sz))
                    .height(Length::Fixed(art_sz))
                    .border_radius(12.0)
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                container(
                    text("L")
                        .size(32)
                        .font(lumify_brand_font())
                        .color(to_iced(scheme.primary)),
                )
                .width(Length::Fixed(art_sz))
                .height(Length::Fixed(art_sz))
                .center_x(Length::Fixed(art_sz))
                .center_y(Length::Fixed(art_sz))
                .style(move |_| container::Style {
                    background: Some(Background::Gradient(iced::Gradient::Linear(
                        iced::gradient::Linear::new(iced::Radians(2.35))
                            .add_stop(0.0, to_iced(scheme.primary_container))
                            .add_stop(1.0, to_iced(scheme.surface_container_highest)),
                    ))),
                    border: Border {
                        radius: 12.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
            };
            let sub = if sp_alb.total_tracks > 0 {
                format!("{} · {}", truncate_str(&sp_alb.artist, 14), sp_alb.total_tracks)
            } else {
                truncate_str(&sp_alb.artist, 18)
            };
            alb_row = alb_row.push(
                motion_button(
                    column![
                        cov,
                        Space::new().height(Length::Fixed(4.0)),
                        text(truncate_str(&sp_alb.name, 16))
                            .size(12)
                            .font(font_bold)
                            .color(to_iced(scheme.on_surface)),
                        text(sub)
                            .size(11)
                            .font(font)
                            .color(to_iced(scheme.on_surface_variant)),
                    ]
                    .spacing(2)
                    .width(Length::Fixed(art_sz)),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Surface { selected: false })
                .padding(8)
                .radius(14.0)
                .intensity(cfg.animation_intensity)
                .on_press(Message::OpenSpotifyAlbum {
                    id: sp_alb.id.clone(),
                    name: sp_alb.name.clone(),
                    cover_url: sp_alb.cover_url.clone(),
                }),
            );
        }
        for (alb_name, alb_artist, cov_path) in &local_albums {
            let art_sz = 124.0_f32;
            let cov: Element<'_, Message> = if let Some(path) = cov_path {
                image(image::Handle::from_path(path))
                    .width(Length::Fixed(art_sz))
                    .height(Length::Fixed(art_sz))
                    .border_radius(12.0)
                    .content_fit(ContentFit::Cover)
                    .into()
            } else {
                container(
                    text("L")
                        .size(32)
                        .font(lumify_brand_font())
                        .color(to_iced(scheme.primary)),
                )
                .width(Length::Fixed(art_sz))
                .height(Length::Fixed(art_sz))
                .center_x(Length::Fixed(art_sz))
                .center_y(Length::Fixed(art_sz))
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
            alb_row = alb_row.push(
                motion_button(
                    column![
                        cov,
                        Space::new().height(Length::Fixed(4.0)),
                        text(truncate_str(alb_name, 16))
                            .size(12)
                            .font(font_bold)
                            .color(to_iced(scheme.on_surface)),
                        text(truncate_str(alb_artist, 18))
                            .size(11)
                            .font(font)
                            .color(to_iced(scheme.on_surface_variant)),
                    ]
                    .spacing(2)
                    .width(Length::Fixed(art_sz)),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Surface { selected: false })
                .padding(8)
                .radius(14.0)
                .intensity(cfg.animation_intensity)
                .on_press(Message::SelectPlaylist(Some(format!("__album__:{alb_name}")))),
            );
        }
        col = col.push(horizontal_wheel_row(alb_row));
    }

    let results = if !app.search_results.is_empty() {
        &app.search_results
    } else {
        &app.tracks
    };

    col = col.push(
        text(app.l("Şarkılar", "Songs"))
            .size(16)
            .font(font_bold)
            .color(to_iced(scheme.on_surface)),
    );
    let mut rows = Column::new().spacing(4).width(Fill);
    for (idx, track) in results.iter().enumerate() {
        rows = rows.push(track_row(app, idx + 1, track));
    }
    col = col.push(rows);
    col.into()
}

// ---------------------------------------------------------------------------
// Spotify-Grade Playlist & Library Page ("Kitaplığın" — Hero Cover, Gradient, Actions, Clean Table!)
// ---------------------------------------------------------------------------

pub fn view_library(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let mut col = Column::new().spacing(16).width(Fill);
    let mut wf = 0usize;

    // 1. Sleek Top Switcher Strip: 54x54 cover-art squares for ALL collections (All, Liked, Downloaded, Playlists)
    let tile_sz = 54.0_f32;
    let build_special_tile = |icon: IconKind, c1: Rgba, c2: Rgba, sel: bool, msg: Message| -> Element<'_, Message> {
        let tile = container(icon_canvas(icon, 24.0, Rgba::rgb(0.98, 0.98, 1.0)))
            .width(Length::Fixed(tile_sz))
            .height(Length::Fixed(tile_sz))
            .center_x(Length::Fixed(tile_sz))
            .center_y(Length::Fixed(tile_sz))
            .style(move |_| container::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    iced::gradient::Linear::new(iced::Radians(2.35))
                        .add_stop(0.0, to_iced(c1))
                        .add_stop(1.0, to_iced(c2)),
                ))),
                border: Border {
                    color: if sel {
                        to_iced(scheme.primary)
                    } else {
                        to_iced(scheme.outline_variant.with_alpha(0.18))
                    },
                    width: if sel { 2.2 } else { 0.8 },
                    radius: 14.0.into(),
                },
                ..Default::default()
            });
        motion_button(tile, scheme, g)
            .variant(ButtonVariant::Ghost { selected: false })
            .padding(0)
            .radius(14.0)
            .morph_to(18.0)
            .intensity(cfg.animation_intensity)
            .on_press(msg)
            .into()
    };

    let mut pl_row = Row::new().spacing(10).padding([4, 2]).align_y(Alignment::Center);
    pl_row = pl_row.push(build_special_tile(
        IconKind::Library,
        scheme.primary,
        scheme.tertiary,
        app.selected_playlist_id.is_none(),
        Message::SelectPlaylist(None),
    ));
    pl_row = pl_row.push(build_special_tile(
        IconKind::Heart(true),
        Rgba::rgb(0.92, 0.32, 0.56),
        Rgba::rgb(0.45, 0.16, 0.42),
        app.selected_playlist_id.as_deref() == Some("__liked__"),
        Message::SelectPlaylist(Some("__liked__".into())),
    ));
    pl_row = pl_row.push(build_special_tile(
        IconKind::Download(false),
        Rgba::rgb(0.18, 0.68, 0.56),
        Rgba::rgb(0.12, 0.34, 0.44),
        app.selected_playlist_id.as_deref() == Some("__downloaded__"),
        Message::SelectPlaylist(Some("__downloaded__".into())),
    ));
    pl_row = pl_row.push(build_special_tile(
        IconKind::Discover,
        Rgba::rgb(0.56, 0.38, 0.92),
        Rgba::rgb(0.24, 0.16, 0.48),
        app.selected_playlist_id.as_deref() == Some("__albums__"),
        Message::SelectPlaylist(Some("__albums__".into())),
    ));
    for pl in &app.playlists {
        let sel = app.selected_playlist_id.as_deref() == Some(pl.id.as_str());
        let mini_cover = pl.cover_path.clone().or_else(|| {
            pl.track_ids
                .iter()
                .find_map(|tid| app.tracks.iter().find(|t| &t.id == tid)?.cover_path.clone())
        });
        let inner: Element<'_, Message> = if let Some(cpath) = mini_cover {
            image(image::Handle::from_path(cpath))
                .width(Length::Fixed(tile_sz))
                .height(Length::Fixed(tile_sz))
                .border_radius(13.0)
                .content_fit(ContentFit::Cover)
                .into()
        } else {
            let initial = pl
                .name
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "♪".to_string());
            container(
                text(initial)
                    .size(20)
                    .font(font_bold)
                    .color(to_iced(scheme.on_primary_container)),
            )
            .width(Length::Fixed(tile_sz))
            .height(Length::Fixed(tile_sz))
            .center_x(Length::Fixed(tile_sz))
            .center_y(Length::Fixed(tile_sz))
            .style(move |_| container::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    iced::gradient::Linear::new(iced::Radians(2.35))
                        .add_stop(0.0, to_iced(scheme.primary_container))
                        .add_stop(1.0, to_iced(scheme.surface_container_highest)),
                ))),
                border: Border {
                    radius: 13.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        };
        let cover_tile = container(inner)
            .width(Length::Fixed(tile_sz))
            .height(Length::Fixed(tile_sz))
            .style(move |_| container::Style {
                border: Border {
                    color: if sel {
                        to_iced(scheme.primary)
                    } else {
                        to_iced(scheme.outline_variant.with_alpha(0.18))
                    },
                    width: if sel { 2.2 } else { 0.8 },
                    radius: 14.0.into(),
                },
                ..Default::default()
            });
        pl_row = pl_row.push(
            motion_button(cover_tile, scheme, g)
                .variant(ButtonVariant::Ghost { selected: false })
                .padding(0)
                .radius(14.0)
                .morph_to(18.0)
                .intensity(cfg.animation_intensity)
                .on_press(Message::SelectPlaylist(Some(pl.id.clone()))),
        );
    }

    let top_bar = row![
        container(horizontal_wheel_row(pl_row)).width(Fill),
        motion_button(
            row![
                icon_canvas(IconKind::Plus, 13.0, scheme.on_surface),
                text(app.l("Oluştur", "New")).size(12).font(font_bold),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
            scheme,
            g,
        )
        .variant(ButtonVariant::Surface {
            selected: app.show_create_playlist,
        })
        .padding([7, 13])
        .radius(999.0)
        .morph_to(12.0)
        .intensity(cfg.animation_intensity)
        .on_press(Message::ToggleCreatePlaylistBox),
        motion_button(
            text(if app.importing_spotify {
                app.l("Aktarılıyor...", "Importing...")
            } else {
                "Spotify Aktar"
            })
            .size(12)
            .font(font_bold),
            scheme,
            g,
        )
        .variant(ButtonVariant::Surface {
            selected: app.show_spotify_import,
        })
        .padding([7, 13])
        .radius(999.0)
        .morph_to(12.0)
        .intensity(cfg.animation_intensity)
        .on_press(Message::ToggleSpotifyImportBox),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Fill);

    col = col.push(waterfall_item(
        top_bar,
        app.waterfall_motion(wf),
        scheme.surface_container,
    ));
    wf += 1;

    // Optional clean collapsible Create Playlist / Spotify Import bar (ONLY visible when toggled!)
    if app.show_create_playlist {
        let create_bar = container(
            row![
                text_input(app.l("Yeni çalma listesi adı...", "New playlist name..."), &app.new_playlist_name)
                    .on_input(Message::NewPlaylistNameChanged)
                    .on_submit(Message::CreatePlaylist)
                    .padding(10)
                    .width(Fill)
                    .style(move |_, status| input_style(scheme, g, status)),
                motion_button(text(app.l("Oluştur", "Create")).size(13).font(font_bold), scheme, g)
                    .variant(ButtonVariant::Primary)
                    .padding([10, 20])
                    .radius(999.0)
                    .morph_to(12.0)
                    .intensity(cfg.animation_intensity)
                    .on_press(Message::CreatePlaylist),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([10, 14])
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));
        col = col.push(create_bar);
    } else if app.show_spotify_import {
        let import_bar = container(
            row![
                text_input(
                    app.l("Spotify çalma listesi linki: https://open.spotify.com/playlist/...", "Spotify playlist URL: https://open.spotify.com/playlist/..."),
                    &app.spotify_import_input
                )
                .on_input(Message::SpotifyImportInputChanged)
                .on_submit(Message::ImportSpotifyPlaylist)
                .padding(10)
                .width(Fill)
                .style(move |_, status| input_style(scheme, g, status)),
                motion_button(
                    text(if app.importing_spotify {
                        app.l("Aktarılıyor...", "Importing...")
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
                .morph_to(12.0)
                .intensity(cfg.animation_intensity)
                .on_press(Message::ImportSpotifyPlaylist),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([10, 14])
        .width(Fill)
        .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));
        col = col.push(import_bar);
    }

    // Dedicated Albums Grid View when "__albums__" is selected
    if app.selected_playlist_id.as_deref() == Some("__albums__") {
        let mut album_groups: Vec<(String, String, Option<String>, usize)> = Vec::new();
        for t in &app.tracks {
            let alb = t.album.trim();
            if alb.is_empty() {
                continue;
            }
            if let Some(entry) = album_groups.iter_mut().find(|(n, _, _, _)| n.eq_ignore_ascii_case(alb)) {
                entry.3 += 1;
                if entry.2.is_none() {
                    entry.2 = t.cover_path.clone();
                }
            } else {
                album_groups.push((alb.to_string(), t.artist.clone(), t.cover_path.clone(), 1));
            }
        }
        album_groups.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

        col = col.push(
            text(app.l("Albümler", "Albums"))
                .size(26)
                .font(font_bold)
                .color(to_iced(scheme.on_surface)),
        );

        if album_groups.is_empty() {
            col = col.push(
                text(app.l("Henüz albüm bilgisi olan parça yok.", "No tracks with album metadata yet."))
                    .size(13)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            );
        } else {
            // Responsive full-width Albums grid — fills the entire available center stage with ZERO empty right gap!
            let right_panel_w = if app.settings.lyrics_panel_open { 340.0 } else { 0.0 };
            let avail_w = (app.window_size.0 - 140.0 - right_panel_w).max(360.0);
            let cols = ((avail_w + 14.0) / 182.0).floor().clamp(2.0, 10.0) as usize;
            let mut grid = Column::new().spacing(14).width(Fill);
            for chunk in album_groups.chunks(cols) {
                let mut r = Row::new().spacing(14).width(Fill);
                for (alb_name, alb_artist, cov_path, count) in chunk {
                    let art_sz = 148.0_f32;
                    let cov: Element<'_, Message> = if let Some(path) = cov_path {
                        image(image::Handle::from_path(path))
                            .width(Length::Fixed(art_sz))
                            .height(Length::Fixed(art_sz))
                            .border_radius(12.0)
                            .content_fit(ContentFit::Cover)
                            .into()
                    } else {
                        container(
                            text("L")
                                .size(36)
                                .font(lumify_brand_font())
                                .color(to_iced(scheme.primary)),
                        )
                        .width(Length::Fixed(art_sz))
                        .height(Length::Fixed(art_sz))
                        .center_x(Length::Fixed(art_sz))
                        .center_y(Length::Fixed(art_sz))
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
                    let card = motion_button(
                        column![
                            cov,
                            Space::new().height(Length::Fixed(6.0)),
                            text(truncate_str(alb_name, 20))
                                .size(13)
                                .font(font_bold)
                                .color(to_iced(scheme.on_surface)),
                            text(format!("{} · {count}", truncate_str(alb_artist, 16)))
                                .size(11)
                                .font(font)
                                .color(to_iced(scheme.on_surface_variant)),
                        ]
                        .spacing(2)
                        .width(Length::Fixed(art_sz)),
                        scheme,
                        g,
                    )
                    .variant(ButtonVariant::Surface { selected: false })
                    .padding(10)
                    .radius(14.0)
                    .intensity(cfg.animation_intensity)
                    .on_press(Message::SelectPlaylist(Some(format!("__album__:{alb_name}"))));
                    r = r.push(card);
                }
                grid = grid.push(r);
            }
            col = col.push(grid);
        }
        return col.into();
    }

    // Resolve active playlist metadata + filtered track list
    let active_custom_pl = app
        .selected_playlist_id
        .as_deref()
        .and_then(|pid| app.playlists.iter().find(|p| p.id == pid));

    let active_album_name = app
        .selected_playlist_id
        .as_deref()
        .and_then(|s| s.strip_prefix("__album__:"));

    let all_in_view: Vec<&Track> = match app.selected_playlist_id.as_deref() {
        Some("__liked__") => app
            .tracks
            .iter()
            .filter(|t| app.is_liked(&t.id))
            .collect(),
        Some("__downloaded__") => app.tracks.iter().filter(|t| t.is_downloaded).collect(),
        Some(_) => {
            if let Some(alb_name) = active_album_name {
                app.tracks
                    .iter()
                    .filter(|t| t.album.trim().eq_ignore_ascii_case(alb_name))
                    .collect()
            } else if let Some(pl) = active_custom_pl {
                pl.track_ids
                    .iter()
                    .filter_map(|tid| app.tracks.iter().find(|t| &t.id == tid))
                    .collect()
            } else {
                Vec::new()
            }
        }
        None => app.tracks.iter().collect(),
    };

    let filter_q = app.playlist_search.trim().to_lowercase();
    let shown: Vec<&Track> = if filter_q.is_empty() {
        all_in_view.clone()
    } else {
        all_in_view
            .iter()
            .copied()
            .filter(|t| {
                t.title.to_lowercase().contains(&filter_q)
                    || t.artist.to_lowercase().contains(&filter_q)
                    || t.album.to_lowercase().contains(&filter_q)
            })
            .collect()
    };

    let total_ms: u64 = all_in_view.iter().map(|t| t.duration_ms).sum();
    let total_mins = total_ms / 60_000;
    let dur_label = if total_mins >= 60 {
        format!("{} sa {} dk", total_mins / 60, total_mins % 60)
    } else {
        format!("{total_mins} dk")
    };

    let (eyebrow, hero_title, hero_cover_path) = match app.selected_playlist_id.as_deref() {
        Some("__liked__") => (app.l("Koleksiyon", "Collection"), app.l("Beğenilen Şarkılar", "Liked Songs"), None),
        Some("__downloaded__") => (app.l("Çevrimdışı", "Offline"), app.l("İndirilenler", "Downloads"), None),
        Some(_) => {
            if let Some(alb_name) = active_album_name {
                (
                    app.l("Albüm", "Album"),
                    alb_name,
                    all_in_view.iter().find_map(|t| t.cover_path.clone()),
                )
            } else if let Some(pl) = active_custom_pl {
                let cov = pl.cover_path.clone().or_else(|| {
                    all_in_view.iter().find_map(|t| t.cover_path.clone())
                });
                (
                    if pl.description.is_empty() {
                        app.l("Çalma Listesi", "Playlist")
                    } else {
                        pl.description.as_str()
                    },
                    pl.name.as_str(),
                    cov,
                )
            } else {
                (app.l("Kitaplığın", "Your Library"), app.l("Tüm Parçalar", "All Tracks"), None)
            }
        }
        None => (
            app.l("Kitaplığın", "Your Library"),
            app.l("Tüm Parçalar", "All Tracks"),
            all_in_view.iter().find_map(|t| t.cover_path.clone()),
        ),
    };

    // 2. Spotify-Style Hero Banner: 176x176 rounded Cover Art + Large Bold Title + Soft Theme Gradient!
    let hero_art_sz = 172.0_f32;
    let hero_cover_inner: Element<'_, Message> = if let Some(path) = &hero_cover_path {
        image(image::Handle::from_path(path))
            .width(Length::Fixed(hero_art_sz))
            .height(Length::Fixed(hero_art_sz))
            .border_radius(16.0)
            .content_fit(ContentFit::Cover)
            .into()
    } else if app.selected_playlist_id.as_deref() == Some("__liked__") {
        container(icon_canvas(IconKind::Heart(true), 64.0, scheme.on_primary))
            .width(Length::Fixed(hero_art_sz))
            .height(Length::Fixed(hero_art_sz))
            .center_x(Length::Fixed(hero_art_sz))
            .center_y(Length::Fixed(hero_art_sz))
            .style(move |_| container::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    iced::gradient::Linear::new(iced::Radians(2.35))
                        .add_stop(0.0, to_iced(scheme.primary))
                        .add_stop(1.0, to_iced(scheme.tertiary)),
                ))),
                border: Border {
                    radius: 16.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    } else if app.selected_playlist_id.as_deref() == Some("__downloaded__") {
        container(icon_canvas(IconKind::Download(true), 58.0, scheme.on_primary))
            .width(Length::Fixed(hero_art_sz))
            .height(Length::Fixed(hero_art_sz))
            .center_x(Length::Fixed(hero_art_sz))
            .center_y(Length::Fixed(hero_art_sz))
            .style(move |_| container::Style {
                background: Some(Background::Gradient(iced::Gradient::Linear(
                    iced::gradient::Linear::new(iced::Radians(2.35))
                        .add_stop(0.0, to_iced(scheme.secondary))
                        .add_stop(1.0, to_iced(scheme.primary)),
                ))),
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
                text("L")
                    .size(54)
                    .font(lumify_brand_font())
                    .color(to_iced(scheme.primary)),
                text("Lumify")
                    .size(12)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(2)
            .align_x(Alignment::Center),
        )
        .width(Length::Fixed(hero_art_sz))
        .height(Length::Fixed(hero_art_sz))
        .center_x(Length::Fixed(hero_art_sz))
        .center_y(Length::Fixed(hero_art_sz))
        .style(move |_| container::Style {
            background: Some(Background::Gradient(iced::Gradient::Linear(
                iced::gradient::Linear::new(iced::Radians(2.35))
                    .add_stop(0.0, to_iced(scheme.primary_container))
                    .add_stop(1.0, to_iced(scheme.surface_container_highest)),
            ))),
            border: Border {
                radius: 16.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    };

    let hero_cover: Element<'_, Message> = if let Some(pl) = active_custom_pl {
        iced::widget::mouse_area(hero_cover_inner)
            .on_press(Message::PickPlaylistCover(pl.id.clone()))
            .into()
    } else {
        hero_cover_inner
    };

    let hero_banner = container(
        row![
            hero_cover,
            column![
                text(eyebrow)
                    .size(12)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface_variant)),
                text(hero_title)
                    .size(46)
                    .font(font_bold)
                    .color(to_iced(scheme.on_surface)),
                Space::new().height(Length::Fixed(6.0)),
                text(format!(
                    "Lumify  •  {} parça  •  {}",
                    all_in_view.len(),
                    dur_label
                ))
                .size(13)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(4)
            .width(Fill),
        ]
        .spacing(22)
        .align_y(Alignment::End)
        .width(Fill),
    )
    .padding([22, 22])
    .width(Fill)
    .style(move |_| container::Style {
        background: Some(Background::Gradient(iced::Gradient::Linear(
            iced::gradient::Linear::new(iced::Radians(std::f32::consts::PI))
                .add_stop(
                    0.0,
                    to_iced(scheme.primary_container.with_alpha(0.72 - g * 0.25)),
                )
                .add_stop(
                    1.0,
                    to_iced(scheme.surface_container.with_alpha(0.18)),
                ),
        ))),
        border: Border {
            color: to_iced(scheme.outline_variant.with_alpha(0.22)),
            width: 1.0,
            radius: 20.0.into(),
        },
        ..Default::default()
    });

    col = col.push(waterfall_item(
        hero_banner,
        app.waterfall_motion(wf),
        scheme.surface_container,
    ));
    wf += 1;

    // 3. Spotify-Style Action Bar: Big Play + Shuffle + Listeyi İndir + Cover Picker + Delete + Inline Filter!
    let mut action_row = Row::new().spacing(10).align_y(Alignment::Center).width(Fill);
    action_row = action_row.push(
        motion_button(
            icon_canvas(IconKind::PlayPause(0.0), 22.0, scheme.on_primary),
            scheme,
            g,
        )
        .variant(ButtonVariant::Primary)
        .padding(14)
        .radius(999.0)
        .morph_to(16.0)
        .prism(cfg.prism_border)
        .intensity(cfg.animation_intensity)
        .on_press(Message::PlayCurrentPlaylist),
    );
    action_row = action_row.push(
        motion_button(
            icon_canvas(
                IconKind::Shuffle(app.shuffle_mode),
                20.0,
                if app.shuffle_mode != lumify_core::ShuffleMode::Off {
                    scheme.primary
                } else {
                    scheme.on_surface_variant
                },
            ),
            scheme,
            g,
        )
        .variant(ButtonVariant::Ghost { selected: false })
        .padding(10)
        .radius(999.0)
        .intensity(cfg.animation_intensity)
        .on_press(Message::ToggleShuffle),
    );

    if app.selected_playlist_id.as_deref() != Some("__downloaded__") && !all_in_view.is_empty() {
        let pending_dl = all_in_view
            .iter()
            .filter(|t| t.source_uri != "lumify://demo-soundcheck" && !t.is_downloaded)
            .count();
        let batch_busy = app.playlist_download_total > 0
            && app.playlist_download_done < app.playlist_download_total;
        let all_downloaded = pending_dl == 0 && !batch_busy;

        let dl_label = if batch_busy {
            format!(
                "{} ({}/{})",
                app.l("İndiriliyor", "Downloading"),
                app.playlist_download_done,
                app.playlist_download_total
            )
        } else if all_downloaded {
            app.l("Tümü İndirildi", "All Downloaded").to_string()
        } else {
            app.l("Listeyi İndir", "Download Playlist").to_string()
        };

        let dl_icon_col = if batch_busy {
            scheme.on_primary
        } else if all_downloaded {
            scheme.primary
        } else {
            scheme.on_surface
        };

        action_row = action_row.push(
            motion_button(
                row![
                    icon_canvas(IconKind::Download(all_downloaded), 15.0, dl_icon_col),
                    text(dl_label).size(12).font(font_bold),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scheme,
                g,
            )
            .variant(if batch_busy {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Surface {
                    selected: all_downloaded,
                }
            })
            .padding([8, 14])
            .radius(999.0)
            .morph_to(12.0)
            .intensity(cfg.animation_intensity)
            .on_press(Message::DownloadCurrentPlaylist),
        );
    }

    if let Some(pl) = active_custom_pl {
        action_row = action_row.push(
            motion_button(text(app.l("Kapak Seç", "Set Cover")).size(12).font(font_bold), scheme, g)
                .variant(ButtonVariant::Surface { selected: false })
                .padding([8, 14])
                .radius(999.0)
                .morph_to(12.0)
                .intensity(cfg.animation_intensity)
                .on_press(Message::PickPlaylistCover(pl.id.clone())),
        );
        action_row = action_row.push(
            motion_button(text("Listeyi Sil").size(12).font(font), scheme, g)
                .variant(ButtonVariant::Ghost { selected: false })
                .padding([8, 13])
                .radius(999.0)
                .intensity(cfg.animation_intensity)
                .on_press(Message::DeletePlaylist(pl.id.clone())),
        );
    }

    action_row = action_row.push(Space::new().width(Fill));
    action_row = action_row.push(
        container(
            row![
                icon_canvas(IconKind::Search, 14.0, scheme.on_surface_variant),
                text_input("Listede ara...", &app.playlist_search)
                    .on_input(Message::PlaylistSearchChanged)
                    .padding([6, 4])
                    .size(12)
                    .font(font)
                    .width(Length::Fixed(155.0))
                    .style(move |_, s| {
                        let mut st = input_style(scheme, g, s);
                        st.background = Background::Color(iced::Color::TRANSPARENT);
                        st.border.width = 0.0;
                        st
                    }),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([2, 10])
        .style(move |_| container::Style {
            background: Some(Background::Color(to_iced(
                scheme.surface_container_high.with_alpha(0.65 - g * 0.25),
            ))),
            border: Border {
                color: to_iced(scheme.outline_variant.with_alpha(0.28)),
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        }),
    );

    col = col.push(waterfall_item(
        action_row,
        app.waterfall_motion(wf),
        scheme.surface_container,
    ));
    wf += 1;

    // 4. Spotify-Style Table Column Header (# | Başlık | Süre) + Hairline Divider
    let table_header = column![
        row![
            text("#")
                .size(11)
                .font(font_bold)
                .color(to_iced(scheme.on_surface_variant))
                .width(Length::Fixed(28.0)),
            text(app.l("Başlık", "Title"))
                .size(11)
                .font(font_bold)
                .color(to_iced(scheme.on_surface_variant))
                .width(Fill),
            text(app.l("Süre", "Duration"))
                .size(11)
                .font(font_bold)
                .color(to_iced(scheme.on_surface_variant))
                .width(Length::Fixed(124.0)),
        ]
        .padding([0, 10])
        .spacing(12)
        .align_y(Alignment::Center),
        container(Space::new().height(Length::Fixed(1.0)).width(Fill)).style(move |_| {
            container::Style {
                background: Some(Background::Color(to_iced(
                    scheme.outline_variant.with_alpha(0.32),
                ))),
                ..Default::default()
            }
        }),
    ]
    .spacing(6)
    .width(Fill);

    col = col.push(waterfall_item(
        table_header,
        app.waterfall_motion(wf),
        scheme.surface_container,
    ));
    wf += 1;

    if shown.is_empty() {
        col = col.push(waterfall_item(
            text(app.l(
                "Bu çalma listesinde henüz şarkı yok. Keşfet'ten, aramadan veya Spotify'dan şarkı ekleyebilirsin.",
                "No tracks in this playlist yet. Add songs from Discover, Search, or Spotify.",
            ))
                .size(13)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
            app.waterfall_motion(wf),
            scheme.surface_container,
        ));
    } else {
        let context_tracks = std::sync::Arc::new(
            shown.iter().map(|t| (*t).clone()).collect::<Vec<Track>>(),
        );
        let active_pl_id = active_custom_pl.map(|p| p.id.as_str());
        let animate_wf = app.tab_transition < 0.995;
        let mut list = Column::new().spacing(4).width(Fill);
        for (idx, track) in shown.iter().enumerate() {
            let row_el =
                track_row_in_context(app, idx + 1, track, Some(&context_tracks), active_pl_id);
            if animate_wf && idx < 18 {
                list = list.push(waterfall_item(
                    row_el,
                    app.waterfall_motion(wf + idx),
                    scheme.surface_container,
                ));
            } else {
                list = list.push(row_el);
            }
        }
        col = col.push(list);
    }

    col.into()
}

// ---------------------------------------------------------------------------
// Reusable Spotify-Style Album Card & Clean Non-Scaling Track Row
// ---------------------------------------------------------------------------

fn album_card<'a>(app: &'a LumifyApp, track: &'a Track) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);
    let is_current = app.current_track().is_some_and(|c| c.id == track.id);

    let art_sz = 148.0_f32;
    let cover: Element<'a, Message> = if let Some(path) = &track.cover_path {
        image(image::Handle::from_path(path))
            .width(Length::Fixed(art_sz))
            .height(Length::Fixed(art_sz))
            .border_radius(12.0)
            .content_fit(ContentFit::Cover)
            .into()
    } else {
        let tint = scheme.primary_container.lerp(scheme.tertiary, 0.25);
        container(
            column![
                text("L")
                    .size(34)
                    .font(lumify_brand_font())
                    .color(to_iced(scheme.primary)),
                text(track.provider.display_name())
                    .size(10)
                    .font(font)
                    .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(4)
            .align_x(Alignment::Center),
        )
        .width(Length::Fixed(art_sz))
        .height(Length::Fixed(art_sz))
        .center_x(Length::Fixed(art_sz))
        .center_y(Length::Fixed(art_sz))
        .style(move |_| container::Style {
            background: Some(Background::Color(to_iced(tint))),
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    };

    let title_short = truncate_str(&track.title, 20);
    let artist_short = truncate_str(&track.artist, 22);

    motion_button(
        column![
            cover,
            Space::new().height(Length::Fixed(6.0)),
            text(title_short)
                .size(13)
                .font(font_bold)
                .color(to_iced(if is_current {
                    scheme.primary
                } else {
                    scheme.on_surface
                })),
            text(artist_short)
                .size(11)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
        ]
        .spacing(2)
        .width(Length::Fixed(art_sz)),
        scheme,
        g,
    )
    .variant(ButtonVariant::Card {
        selected: is_current,
    })
    .padding(10)
    .width(Length::Fixed(art_sz + 20.0))
    .height(Length::Fixed(218.0))
    .radius(16.0)
    .morph_to(18.0)
    .prism(cfg.prism_border)
    .on_press(Message::PlayTrack(track.clone()))
    .into()
}

pub fn track_row<'a>(app: &'a LumifyApp, number: usize, track: &'a Track) -> Element<'a, Message> {
    track_row_in_context(app, number, track, None, None)
}

fn track_row_in_context<'a>(
    app: &'a LumifyApp,
    number: usize,
    track: &'a Track,
    context: Option<&std::sync::Arc<Vec<Track>>>,
    remove_from_pl_id: Option<&str>,
) -> Element<'a, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let is_current = app.current_track().is_some_and(|c| c.id == track.id);
    let is_playing = is_current && app.playback_status == PlaybackStatus::Playing;
    let is_resolving = app.resolving_track_id.as_deref() == Some(track.id.as_str());
    let liked = app.is_liked(&track.id);

    let thumb: Element<'a, Message> = if let Some(path) = &track.cover_path {
        image(image::Handle::from_path(path))
            .width(Length::Fixed(40.0))
            .height(Length::Fixed(40.0))
            .border_radius(8.0)
            .content_fit(ContentFit::Cover)
            .into()
    } else {
        container(
            text(if is_playing { "▶" } else { "♪" })
                .size(14)
                .font(font_bold)
                .color(to_iced(scheme.primary)),
        )
        .width(Length::Fixed(40.0))
        .height(Length::Fixed(40.0))
        .center_x(Length::Fixed(40.0))
        .center_y(Length::Fixed(40.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(to_iced(scheme.surface_container_highest))),
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .into()
    };

    let play_msg = if let Some(ctx) = context {
        Message::PlayFromList {
            track: track.clone(),
            context: std::sync::Arc::clone(ctx),
        }
    } else {
        Message::PlayTrack(track.clone())
    };

    let main_btn = motion_button(
        row![
            container(
                text(if is_resolving {
                    "...".to_string()
                } else {
                    format!("{number}")
                })
                .size(12)
                .font(font_bold)
                .color(to_iced(if is_current {
                    scheme.primary
                } else {
                    scheme.on_surface_variant
                }))
            )
            .width(Length::Fixed(24.0))
            .center_x(Length::Fixed(24.0)),
            thumb,
            column![
                text(truncate_str(&track.title, 48))
                    .size(14)
                    .font(if is_current { font_bold } else { font })
                    .color(to_iced(if is_current {
                        scheme.primary
                    } else {
                        scheme.on_surface
                    })),
                text(format!(
                    "{} • {}",
                    truncate_str(&track.artist, 30),
                    track.provider.display_name()
                ))
                .size(11)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
            ]
            .spacing(2)
            .width(Fill),
            text(format_duration_ms(track.duration_ms))
                .size(12)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        scheme,
        g,
    )
    .variant(ButtonVariant::Row {
        selected: is_current,
    })
    .padding([7, 10])
    .width(Fill)
    .radius(10.0)
    .on_press(play_msg);

    let add_pl_btn = motion_button(
        icon_canvas(IconKind::Plus, 15.0, scheme.on_surface_variant),
        scheme,
        g,
    )
    .variant(ButtonVariant::Ghost { selected: false })
    .padding(8)
    .radius(999.0)
    .on_press(Message::OpenPlaylistPicker(track.clone()));

    let like_btn = motion_button(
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
    .on_press(Message::ToggleLike(track.id.clone()));

    let dl_btn = motion_button(
        icon_canvas(
            IconKind::Download(track.is_downloaded),
            16.0,
            if track.is_downloaded {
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
    .on_press(Message::DownloadTrackOffline(track.clone()));

    let mut r = row![main_btn, add_pl_btn, like_btn, dl_btn]
        .spacing(2)
        .align_y(Alignment::Center)
        .width(Fill);

    if let Some(pid) = remove_from_pl_id {
        r = r.push(
            motion_button(
                icon_canvas(IconKind::Close, 13.0, scheme.on_surface_variant),
                scheme,
                g,
            )
            .variant(ButtonVariant::Ghost { selected: false })
            .padding(8)
            .radius(999.0)
            .on_press(Message::RemoveTrackFromPlaylist {
                playlist_id: pid.to_string(),
                track_id: track.id.clone(),
            }),
        );
    }

    r.into()
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let taken: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{taken}…")
    } else {
        taken
    }
}
