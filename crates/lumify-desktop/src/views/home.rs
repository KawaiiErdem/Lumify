use iced::widget::{
    Column, Row, Space, column, container, image, row, text, text_input,
};
use iced::{Alignment, Background, Border, ContentFit, Element, Fill, Length};
use lumify_core::{PlaybackStatus, ProviderKind, Track, format_duration_ms};
use lumify_providers::{CURATED_MIXES, DISCOVER_CATEGORIES};
use lumify_theme::Rgba;

use crate::state::{HomeFilter, LumifyApp, Message, NavTab};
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

    // 1. Spotify-style top filter pills
    let filters = [
        ("Tümü", HomeFilter::All),
        ("Müzik", HomeFilter::Music),
        ("Keşfet", HomeFilter::Discover),
        ("AI Karışım", HomeFilter::AiMix),
    ];
    let mut pill_row = Row::new().spacing(8).align_y(Alignment::Center);
    for (label, f) in filters {
        let sel = app.home_filter == f;
        pill_row = pill_row.push(
            motion_button(text(label).size(13).font(font_bold), scheme, g)
                .variant(ButtonVariant::Surface { selected: sel })
                .padding([7, 16])
                .radius(999.0)
                .morph_to(14.0)
                .prism(cfg.prism_border)
                .on_press(Message::SelectHomeFilter(f)),
        );
    }
    pill_row = pill_row.push(Space::new().width(Fill));
    pill_row = pill_row.push(
        motion_button(
            row![
                icon_canvas(
                    IconKind::Sparkles,
                    14.0,
                    if app.settings.ai_smart_mix {
                        scheme.on_primary
                    } else {
                        scheme.primary
                    }
                ),
                text(if app.settings.ai_smart_mix {
                    "AI Mix: Açık"
                } else {
                    "AI Mix"
                })
                .size(12)
                .font(font_bold)
                .wrapping(text::Wrapping::None),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            scheme,
            g,
        )
        .variant(if app.settings.ai_smart_mix {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Surface { selected: false }
        })
        .padding([7, 14])
        .radius(999.0)
        .on_press(Message::ToggleAiSmartMix(!app.settings.ai_smart_mix)),
    );
    sections = sections.push(waterfall_item(pill_row, app.waterfall_offset(wf_idx)));
    wf_idx += 1;

    // 2. Responsive Spotify-style Quick-Access Mix Grid (2x4 on wide screens, 4x2 on narrow half-screen!)
    let mix_cols = if app.window_size.0 < 1240.0 { 2 } else { 4 };
    let mut grid = Column::new().spacing(10).width(Fill);
    for chunk in CURATED_MIXES.chunks(mix_cols) {
        let mut r = Row::new().spacing(10).width(Fill);
        for mix in chunk {
            let mix_idx = CURATED_MIXES
                .iter()
                .position(|m| m.id == mix.id)
                .unwrap_or(0);
            let accent = Rgba::from_hex(mix.accent_hex).unwrap_or(scheme.primary);
            let tile = motion_button(
                row![
                    container(
                        text(&mix.title[..1])
                            .size(20)
                            .font(lumify_brand_font())
                            .color(to_iced(Rgba::rgb(0.08, 0.06, 0.08)))
                    )
                    .width(Length::Fixed(46.0))
                    .height(Length::Fixed(46.0))
                    .center_x(Length::Fixed(46.0))
                    .center_y(Length::Fixed(46.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(to_iced(accent))),
                        border: Border {
                            radius: 10.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
                    container(
                        column![
                            text(mix.title)
                                .size(13)
                                .font(font_bold)
                                .wrapping(text::Wrapping::None)
                                .color(to_iced(scheme.on_surface)),
                            text(mix.subtitle)
                                .size(11)
                                .font(font)
                                .wrapping(text::Wrapping::None)
                                .color(to_iced(scheme.on_surface_variant)),
                        ]
                        .spacing(2)
                        .width(Fill)
                    )
                    .width(Fill)
                    .clip(true),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                scheme,
                g,
            )
            .variant(ButtonVariant::Card { selected: false })
            .padding([6, 10])
            .width(Fill)
            .height(Length::Fixed(62.0))
            .radius(12.0)
            .morph_to(14.0)
            .prism(cfg.prism_border)
            .on_press(Message::LoadQuickMix(mix_idx));
            r = r.push(tile);
        }
        grid = grid.push(r);
    }
    sections = sections.push(waterfall_item(grid, app.waterfall_offset(wf_idx)));
    wf_idx += 1;

    // 3. "Bugün senin için önerilenler" horizontal wheel-scrollable album card shelf
    let rec_source: &[Track] = if !app.recommended_tracks.is_empty() {
        &app.recommended_tracks
    } else {
        &app.tracks
    };

    let rec_header = row![
        column![
            text("SON DİNLEMELERİNE GÖRE")
                .size(10)
                .font(font_bold)
                .color(to_iced(scheme.on_surface_variant)),
            text("Bugün senin için önerilenler")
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

    sections = sections.push(waterfall_item(rec_header, app.waterfall_offset(wf_idx)));
    wf_idx += 1;

    if rec_source.is_empty() {
        sections = sections.push(waterfall_item(
            text(if app.searching_online {
                "Senin için müzikler hazırlanıyor..."
            } else {
                "Öneriler yükleniyor..."
            })
            .size(13)
            .font(font)
            .color(to_iced(scheme.on_surface_variant)),
            app.waterfall_offset(wf_idx),
        ));
    } else {
        let mut shelf = Row::new().spacing(14).padding([4, 4]);
        for track in rec_source.iter().take(12) {
            shelf = shelf.push(album_card(app, track));
        }
        sections = sections.push(waterfall_item(
            horizontal_wheel_row(shelf),
            app.waterfall_offset(wf_idx),
        ));
    }
    wf_idx += 1;

    // 4. "Keşif Seçkileri" horizontal shelf from discover_tracks
    if !app.discover_tracks.is_empty() {
        let disc_header = row![
            text("Beğenebileceğin yeni keşifler")
                .size(20)
                .font(font_bold)
                .color(to_iced(scheme.on_surface))
                .width(Fill),
            motion_button(text("Tümünü Gör").size(12).font(font_bold), scheme, g)
                .variant(ButtonVariant::Ghost { selected: false })
                .padding([6, 12])
                .on_press(Message::SelectTab(NavTab::Discover)),
        ]
        .align_y(Alignment::Center);

        sections = sections.push(waterfall_item(disc_header, app.waterfall_offset(wf_idx)));
        wf_idx += 1;

        let mut disc_shelf = Row::new().spacing(14).padding([4, 4]);
        for track in app.discover_tracks.iter().take(12) {
            disc_shelf = disc_shelf.push(album_card(app, track));
        }
        sections = sections.push(waterfall_item(
            horizontal_wheel_row(disc_shelf),
            app.waterfall_offset(wf_idx),
        ));
        wf_idx += 1;
    }

    // 5. Active Queue / Track list rows (0% hover scaling!)
    let list_header = row![
        text("Hızlı Çalma Sırası")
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
    sections = sections.push(waterfall_item(list_header, app.waterfall_offset(wf_idx)));
    wf_idx += 1;

    // Each individual song cascades out & in one by one in the Waterfall ("Şelale")!
    let mut rows_col = Column::new().spacing(4).width(Fill);
    for (idx, track) in app.tracks.iter().take(20).enumerate() {
        rows_col = rows_col.push(waterfall_item(
            track_row(app, idx + 1, track),
            app.waterfall_offset(wf_idx + idx),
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
            text("Keşfet")
                .size(28)
                .font(font_bold)
                .color(to_iced(scheme.on_surface)),
            text("YouTube Music ve SoundCloud üzerinden ruh haline göre yeni parçalar keşfet.")
                .size(13)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
        ]
        .spacing(4),
        app.waterfall_offset(0),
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
        app.waterfall_offset(1),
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
    col = col.push(waterfall_item(browse_grid, app.waterfall_offset(2)));

    // Live discovered tracks
    if app.searching_online {
        col = col.push(waterfall_item(
            text("Yeni şarkılar keşfediliyor...")
                .size(14)
                .font(font)
                .color(to_iced(scheme.primary)),
            app.waterfall_offset(3),
        ));
    }

    if !app.discover_tracks.is_empty() {
        let mut shelf = Row::new().spacing(14).padding([4, 4]);
        for track in app.discover_tracks.iter().take(10) {
            shelf = shelf.push(album_card(app, track));
        }
        col = col.push(waterfall_item(
            horizontal_wheel_row(shelf),
            app.waterfall_offset(3),
        ));

        let mut list = Column::new().spacing(4).width(Fill);
        for (idx, track) in app.discover_tracks.iter().enumerate() {
            list = list.push(waterfall_item(
                track_row(app, idx + 1, track),
                app.waterfall_offset(4 + idx),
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

    let mut col = Column::new().spacing(14).width(Fill);

    col = col.push(
        row![
            text(format!("Arama: \"{}\"", app.search_query))
                .size(20)
                .font(font_bold)
                .color(to_iced(scheme.on_surface))
                .width(Fill),
            motion_button(text("YouTube Music").size(12).font(font), scheme, g)
                .variant(ButtonVariant::Surface {
                    selected: app.provider_filter != Some(ProviderKind::SoundCloud),
                })
                .padding([6, 12])
                .radius(999.0)
                .on_press(Message::FilterProvider(Some(ProviderKind::YouTubeMusic))),
            motion_button(text("SoundCloud").size(12).font(font), scheme, g)
                .variant(ButtonVariant::Surface {
                    selected: app.provider_filter == Some(ProviderKind::SoundCloud),
                })
                .padding([6, 12])
                .radius(999.0)
                .on_press(Message::FilterProvider(Some(ProviderKind::SoundCloud))),
            motion_button(text("Ara").size(12).font(font_bold), scheme, g)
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
            text("Çevrimiçi aranıyor...")
                .size(14)
                .font(font)
                .color(to_iced(scheme.primary)),
        );
    }

    let results = if !app.search_results.is_empty() {
        &app.search_results
    } else {
        &app.tracks
    };

    let mut rows = Column::new().spacing(4).width(Fill);
    for (idx, track) in results.iter().enumerate() {
        rows = rows.push(track_row(app, idx + 1, track));
    }
    col = col.push(rows);
    col.into()
}

// ---------------------------------------------------------------------------
// Library Page ("Kitaplığın" — Liked, Downloads, Playlists & Spotify Importer)
// ---------------------------------------------------------------------------

pub fn view_library(app: &LumifyApp) -> Element<'_, Message> {
    let scheme = app.active_scheme;
    let cfg = &app.theme_cfg;
    let g = effective_glass(app);
    let font = resolve_font(&cfg.font);
    let font_bold = resolve_font_semibold(&cfg.font);

    let mut col = Column::new().spacing(18).width(Fill);

    col = col.push(waterfall_item(
        text("Kitaplığın")
            .size(28)
            .font(font_bold)
            .color(to_iced(scheme.on_surface)),
        app.waterfall_offset(0),
    ));

    // Spotify Playlist Importer card right in Library!
    let import_card = container(
        column![
            text("Spotify'dan Çalma Listesi Aktar")
                .size(16)
                .font(font_bold)
                .color(to_iced(scheme.on_surface)),
            text("Spotify çalma listesi bağlantısını yapıştır; tüm şarkılar Lumify kütüphanene aktarılsın.")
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
                        "Listeyi Aktar"
                    })
                    .size(13)
                    .font(font_bold),
                    scheme,
                    g,
                )
                .variant(ButtonVariant::Primary)
                .padding([10, 20])
                .radius(999.0)
                .on_press(Message::ImportSpotifyPlaylist),
            ]
            .spacing(10),
        ]
        .spacing(8),
    )
    .padding(16)
    .width(Fill)
    .style(move |_| surface_card_style(scheme, cfg, g, true, app.is_lite_effective()));

    col = col.push(waterfall_item(import_card, app.waterfall_offset(1)));

    // Playlist pills (All, Liked, Downloaded, + Imported/Custom Playlists)
    let mut pl_row = Row::new().spacing(8).padding([4, 4]);
    pl_row = pl_row.push(
        motion_button(text("Tüm Parçalar").size(12).font(font_bold), scheme, g)
            .variant(ButtonVariant::Surface {
                selected: app.selected_playlist_id.is_none(),
            })
            .padding([8, 14])
            .radius(999.0)
            .on_press(Message::SelectPlaylist(None)),
    );
    pl_row = pl_row.push(
        motion_button(
            text(format!("Beğenilenler ({})", app.liked_ids.len()))
                .size(12)
                .font(font_bold),
            scheme,
            g,
        )
        .variant(ButtonVariant::Surface {
            selected: app.selected_playlist_id.as_deref() == Some("__liked__"),
        })
        .padding([8, 14])
        .radius(999.0)
        .on_press(Message::SelectPlaylist(Some("__liked__".into()))),
    );
    pl_row = pl_row.push(
        motion_button(text("İndirilenler").size(12).font(font_bold), scheme, g)
            .variant(ButtonVariant::Surface {
                selected: app.selected_playlist_id.as_deref() == Some("__downloaded__"),
            })
            .padding([8, 14])
            .radius(999.0)
            .on_press(Message::SelectPlaylist(Some("__downloaded__".into()))),
    );
    for pl in &app.playlists {
        let sel = app.selected_playlist_id.as_deref() == Some(pl.id.as_str());
        pl_row = pl_row.push(
            motion_button(
                text(format!("{} ({})", pl.name, pl.track_ids.len()))
                    .size(12)
                    .font(font_bold),
                scheme,
                g,
            )
            .variant(ButtonVariant::Surface { selected: sel })
            .padding([8, 14])
            .radius(999.0)
            .on_press(Message::SelectPlaylist(Some(pl.id.clone()))),
        );
    }
    col = col.push(waterfall_item(
        horizontal_wheel_row(pl_row),
        app.waterfall_offset(2),
    ));

    // Filtered tracks for selected playlist
    let shown: Vec<&Track> = match app.selected_playlist_id.as_deref() {
        Some("__liked__") => app
            .tracks
            .iter()
            .filter(|t| app.is_liked(&t.id))
            .collect(),
        Some("__downloaded__") => app.tracks.iter().filter(|t| t.is_downloaded).collect(),
        Some(pid) => {
            if let Some(pl) = app.playlists.iter().find(|p| p.id == pid) {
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

    if shown.is_empty() {
        col = col.push(waterfall_item(
            text("Bu bölümde henüz şarkı yok. Keşfet'ten veya aramadan şarkı beğenip indirebilirsin.")
                .size(13)
                .font(font)
                .color(to_iced(scheme.on_surface_variant)),
            app.waterfall_offset(3),
        ));
    } else {
        let mut list = Column::new().spacing(4).width(Fill);
        for (idx, track) in shown.iter().enumerate() {
            list = list.push(waterfall_item(
                track_row(app, idx + 1, track),
                app.waterfall_offset(3 + idx),
            ));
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
        container(
            image(image::Handle::from_path(path))
                .width(Length::Fixed(art_sz))
                .height(Length::Fixed(art_sz))
                .content_fit(ContentFit::Cover),
        )
        .width(Length::Fixed(art_sz))
        .height(Length::Fixed(art_sz))
        .clip(true)
        .style(|_| container::Style {
            border: Border {
                radius: 12.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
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
        container(
            image(image::Handle::from_path(path))
                .width(Length::Fixed(40.0))
                .height(Length::Fixed(40.0))
                .content_fit(ContentFit::Cover),
        )
        .width(Length::Fixed(40.0))
        .height(Length::Fixed(40.0))
        .clip(true)
        .style(|_| container::Style {
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        })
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
    .on_press(Message::PlayTrack(track.clone()));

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

    row![main_btn, like_btn, dl_btn]
        .spacing(4)
        .align_y(Alignment::Center)
        .width(Fill)
        .into()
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
