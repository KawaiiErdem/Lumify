#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod media_controls;
mod shaders;
mod state;
mod style;
mod views;
mod widgets;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::widget::{container, shader, stack};
use iced::{Element, Event, Fill, Subscription, Task, Theme, event, window};
use lumify_audio::{AudioEngine, DEMO_SOUNDCHECK_URI};
use lumify_core::{
    ListeningEvent, LumifyDeepLink, LumifyStore, MIN_WRAPPED_LISTEN_MS, PerformanceMode,
    PlaybackStatus, Playlist, ProviderKind, RepeatMode, ShuffleMode, Track, build_month_rollups,
    compute_wrapped_stats, current_process_memory, current_utc_ymdh, detect_track_language,
    parse_lumify_link,
};
use lumify_discord::DiscordPresenceManager;
use lumify_i18n::Language;
use lumify_lyrics::{active_line_at, fetch_lyrics_smart, parse_lrc, song_rate, translate_lyrics};
use lumify_providers::{
    CURATED_MIXES, CloudSyncPayload, DISCOVER_CATEGORIES, SyncedTrackMeta,
    authenticate_spotify_pkce, authenticate_supabase_oauth, build_recommendation_queries,
    create_blend_session, create_jam_session, delete_jam_session, demo_soundcheck_lrc,
    demo_soundcheck_track, download_and_stage_remote_avatar, effective_supabase_config,
    ensure_fresh_session, ensure_rounded_cover_sync, fetch_album_tracks_online,
    fetch_and_cache_cover, fetch_universal_album_tracks, find_local_audio_for_track,
    import_spotify_playlist, is_track_downloaded_on_disk, join_blend_session, join_jam_session,
    merge_sync_payload, open_url_in_browser, poll_jam_session, pull_cloud_sync_state,
    push_cloud_sync_state, resolve_and_download_audio, resolve_lazy_track_ytm,
    search_albums_universal, search_catalog_smart, search_online, sign_out_supabase,
    update_jam_state, upload_profile_avatar, upsert_cloud_profile, validate_and_stage_avatar,
    validate_username,
};
use lumify_theme::{
    BackgroundSource, BlurLayout, ColorMode, FontChoice, ThemeConfig, ThemeStyle,
};

use crate::shaders::BackdropProgram;
use crate::state::{
    CloudSyncOutcome, HomeFilter, LumifyApp, Message, NavTab, OnboardingStep, SearchTarget,
    SettingsTab, SpringBank, StudioTab, VerifySuiteState, load_wallpaper_texture,
};
use crate::style::{
    extract_dominant_color_hex, image_average_luma, resolve_font, set_lite_renderer, to_iced,
};
use crate::views::{onboarding::view_onboarding, shell::view_shell};

const FONT_FREDOKA_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Fredoka-SemiBold.ttf");
const FONT_MPLUS_ROUNDED_MEDIUM: &[u8] =
    include_bytes!("../assets/fonts/MPLUSRounded1c-Medium.ttf");
const FONT_OUTFIT_REGULAR: &[u8] = include_bytes!("../assets/fonts/Outfit-Regular.ttf");
const FONT_OUTFIT_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Outfit-Medium.ttf");
const FONT_OUTFIT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Outfit-SemiBold.ttf");
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/lumify-icon-128.png");

/// Onboarding opens only on first launch (`!settings.onboarding_completed`).
const DEV_ALWAYS_OPEN_ONBOARDING: bool = false;

fn parse_verify_suite_dir() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--verify-suite" {
            return Some(
                args.next()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("/tmp/lumify-verify")),
            );
        }
    }
    None
}

fn parse_cli_deeplink() -> Option<String> {
    std::env::args()
        .skip(1)
        .find(|a| a.to_ascii_lowercase().starts_with("lumify://"))
}

fn try_forward_deeplink_to_running_instance(link: &str) -> bool {
    use std::io::Write;
    use std::net::{SocketAddr, TcpStream};
    let addr: SocketAddr = "127.0.0.1:43823".parse().unwrap();
    if let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(180)) {
        let _ = stream.write_all(format!("{link}\n").as_bytes());
        let _ = stream.flush();
        return true;
    }
    false
}

fn spawn_deeplink_ipc_listener() -> std::sync::Arc<std::sync::Mutex<Vec<String>>> {
    let inbox = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let inbox_bg = inbox.clone();
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader};
        let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:43823") else {
            return;
        };
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            if reader.read_line(&mut line).is_ok() {
                let clean = line.trim().to_string();
                if clean.to_ascii_lowercase().starts_with("lumify://")
                    && let Ok(mut q) = inbox_bg.lock()
                {
                    q.push(clean);
                }
            }
        }
    });
    inbox
}

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "lumify=info,warn".into()),
        )
        .init();

    let startup_deeplink = parse_cli_deeplink();
    if let Some(ref link) = startup_deeplink
        && try_forward_deeplink_to_running_instance(link)
    {
        return Ok(());
    }
    let deeplink_inbox = spawn_deeplink_ipc_listener();

    let cli_lite = std::env::args().any(|a| a == "--lite" || a == "--ultra-lite");
    let cli_full = std::env::args().any(|a| a == "--full");
    let verify_dir = parse_verify_suite_dir();

    let persisted_lite = LumifyStore::open_default()
        .ok()
        .and_then(|s| s.load_settings().ok())
        .is_some_and(|cfg| cfg.performance_mode.is_lite());

    let use_lite_backend = if cli_full {
        false
    } else if cli_lite {
        true
    } else {
        persisted_lite
    };

    // Crucial fix: cleanly manage ICED_BACKEND so switching Lite -> Full NEVER stays stuck on tiny-skia!
    if use_lite_backend {
        unsafe {
            std::env::set_var("ICED_BACKEND", "tiny-skia");
        }
    } else {
        if std::env::var("ICED_BACKEND").ok().as_deref() == Some("tiny-skia") {
            unsafe {
                std::env::remove_var("ICED_BACKEND");
            }
        }
        // Prefer low-power integrated GPU on hybrid laptops to keep RAM well under 250 MB while running 60-144 FPS.
        if std::env::var_os("WGPU_POWER_PREFERENCE").is_none() {
            unsafe {
                std::env::set_var("WGPU_POWER_PREFERENCE", "low");
            }
        }
    }

    let actual_lite =
        use_lite_backend || std::env::var("ICED_BACKEND").ok().as_deref() == Some("tiny-skia");
    set_lite_renderer(actual_lite);

    iced::application(
        move || {
            boot(
                actual_lite,
                verify_dir.clone(),
                startup_deeplink.clone(),
                deeplink_inbox.clone(),
            )
        },
        update,
        view,
    )
    .title(|_app: &LumifyApp| "Lumify".to_string())
    .font(FONT_FREDOKA_SEMIBOLD)
    .font(FONT_MPLUS_ROUNDED_MEDIUM)
    .font(FONT_OUTFIT_REGULAR)
    .font(FONT_OUTFIT_MEDIUM)
    .font(FONT_OUTFIT_SEMIBOLD)
    .default_font(resolve_font(&FontChoice::Outfit))
    .subscription(subscription)
    .theme(theme)
    .window(window::Settings {
        size: iced::Size::new(1340.0, 840.0),
        min_size: Some(iced::Size::new(920.0, 620.0)),
        position: window::Position::Centered,
        icon: window::icon::from_file_data(APP_ICON_PNG, None).ok(),
        ..window::Settings::default()
    })
    .antialiasing(true)
    .run()
}

fn boot(
    is_lite_runtime: bool,
    verify_dir: Option<PathBuf>,
    startup_deeplink: Option<String>,
    deeplink_inbox: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
) -> (LumifyApp, Task<Message>) {
    let store = LumifyStore::open_default().ok();
    let mut settings = store
        .as_ref()
        .and_then(|s| s.load_settings().ok())
        .unwrap_or_default();

    settings.performance_mode = if is_lite_runtime {
        PerformanceMode::UltraLite
    } else {
        PerformanceMode::Full
    };

    let language = Language::from_code(&settings.language);

    let mut theme_cfg = store
        .as_ref()
        .and_then(|s| s.load_kv("theme_config_toml").ok().flatten())
        .and_then(|raw| ThemeConfig::from_toml(&raw).ok())
        .unwrap_or_else(ThemeConfig::material3_sakura);

    if !theme_cfg.prism_border {
        theme_cfg.glass_dispersion = 0.0;
    }

    let mut tracks = store
        .as_ref()
        .and_then(|s| s.list_tracks().ok())
        .unwrap_or_default();
    // Streaming-only YouTube Music library: keep YouTube Music tracks & built-in soundcheck
    tracks.retain(|t| t.provider == ProviderKind::YouTubeMusic || t.source_uri == DEMO_SOUNDCHECK_URI);
    // Upgrade cached cover PNGs to anti-aliased rounded `_r.png` so Lite (tiny-skia) mode ALSO has rounded covers!
    for t in &mut tracks {
        if let Some(p) = &t.cover_path {
            let pb = PathBuf::from(p);
            if p.ends_with(".png") && pb.exists() {
                if let Some(rounded) = ensure_rounded_cover_sync(&pb) {
                    t.cover_path = Some(rounded);
                }
            } else {
                t.cover_path = None;
            }
        }
    }
    if !tracks.iter().any(|t| t.source_uri == DEMO_SOUNDCHECK_URI) {
        tracks.insert(0, demo_soundcheck_track());
    }

    let liked_ids = store
        .as_ref()
        .and_then(|s| s.list_liked_ids().ok())
        .unwrap_or_default();
    let mut playlists = store
        .as_ref()
        .and_then(|s| s.list_playlists().ok())
        .unwrap_or_default();
    for pl in &mut playlists {
        if let Some(p) = &pl.cover_path {
            let pb = PathBuf::from(p);
            if pb.exists() {
                if let Some(rounded) = ensure_rounded_cover_sync(&pb) {
                    pl.cover_path = Some(rounded);
                }
            } else {
                pl.cover_path = None;
            }
        }
    }
    let top_artists = store
        .as_ref()
        .and_then(|s| s.top_artists(4).ok())
        .unwrap_or_default();

    let wallpaper = match &theme_cfg.background {
        BackgroundSource::CustomImage(path) if !is_lite_runtime => {
            load_wallpaper_texture(PathBuf::from(path).as_path(), 1).ok()
        }
        _ => None,
    };

    let initial_glass = if is_lite_runtime {
        0.0
    } else {
        theme_cfg.target_glass_mix()
    };
    let springs = SpringBank::new(initial_glass);
    let scheme = theme_cfg.scheme();
    let audio = AudioEngine::spawn_with_eq(settings.volume, settings.eq.clone());
    let discord = DiscordPresenceManager::new(settings.discord.clone());
    let media_controls = crate::media_controls::OsMediaControls::new();
    let onboarding_active = if verify_dir.is_some() {
        true
    } else {
        DEV_ALWAYS_OPEN_ONBOARDING || !settings.onboarding_completed
    };
    let spotify_client_id_input = settings.spotify.client_id.clone().unwrap_or_default();
    let discord_client_id_input = if settings.discord.client_id == "1324567890123456789" {
        String::new()
    } else {
        settings.discord.client_id.clone()
    };
    let saved_shuffle = store
        .as_ref()
        .and_then(|s| s.load_kv("shuffle_mode").ok().flatten());
    let shuffle_mode = match saved_shuffle.as_deref() {
        Some("off") => ShuffleMode::Off,
        Some("normal") => ShuffleMode::Normal,
        Some("ai") => ShuffleMode::SmartAi,
        _ => {
            if settings.ai_smart_mix {
                ShuffleMode::SmartAi
            } else {
                ShuffleMode::Off
            }
        }
    };
    let saved_repeat = store
        .as_ref()
        .and_then(|s| s.load_kv("repeat_mode").ok().flatten());
    let repeat_mode = match saved_repeat.as_deref() {
        Some("all") => RepeatMode::All,
        Some("one") => RepeatMode::One,
        _ => RepeatMode::Off,
    };
    let playing_from_playlist = store
        .as_ref()
        .and_then(|s| s.load_kv("playing_from_playlist").ok().flatten())
        .as_deref()
        == Some("1");
    let pre_mute_volume = settings.volume.max(0.5);

    let mut startup_tasks = Vec::new();
    if let FontChoice::CustomFile { path, .. } = &theme_cfg.font
        && let Ok(bytes) = std::fs::read(path)
    {
        startup_tasks.push(iced::font::load(bytes).map(Message::FontLoaded));
    }

    // Detect Spotify-imported tracks whose cover is missing, unresolved (`ytm-query:`), or stamped
    // with a shared duplicate playlist cover URL (>= 3 tracks sharing the exact same cover_url),
    // and queue them for real per-track YouTube Music artwork & URI resolution!
    let mut url_counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for t in &tracks {
        if let Some(u) = &t.cover_url {
            *url_counts.entry(u.clone()).or_insert(0) += 1;
        }
    }
    let mut pending_metadata_resolve = Vec::new();
    for t in &mut tracks {
        let is_dup_cover = t.id.starts_with("sp:")
            && t.cover_url
                .as_ref()
                .is_some_and(|u| url_counts.get(u).copied().unwrap_or(0) >= 3);
        let needs_ytm = t.source_uri.starts_with("ytm-query:")
            || (t.id.starts_with("sp:") && (t.cover_path.is_none() || is_dup_cover));
        if needs_ytm {
            if is_dup_cover || t.source_uri.starts_with("ytm-query:") {
                t.cover_path = None;
                t.cover_url = None;
            }
            pending_metadata_resolve.push(t.clone());
        }
    }

    // Fetch ALL missing cover art for tracks already in SQLite so every single row has its real cover!
    startup_tasks.push(spawn_cover_fetches(&tracks));

    // Automatically populate Home Recommendations & Discover feed asynchronously on boot!
    let rec_queries = build_recommendation_queries(&top_artists, None);
    let first_rec_q = rec_queries
        .into_iter()
        .next()
        .unwrap_or_else(|| "chill indie aesthetic official audio".to_string());
    startup_tasks.push(Task::perform(
        async move {
            search_online(ProviderKind::YouTubeMusic, &first_rec_q, 10)
                .await
                .map_err(|e| format!("{e}"))
        },
        |results| Message::OnlineSearchCompleted {
            target: SearchTarget::HomeRecommendations,
            results,
        },
    ));

    if verify_dir.is_none() && settings.updater.auto_check {
        let repo = settings.updater.github_repo.clone();
        let ver = env!("CARGO_PKG_VERSION").to_string();
        startup_tasks.push(Task::perform(
            async move {
                lumify_updater::check_for_updates(&repo, &ver)
                    .await
                    .map_err(|e| format!("{e}"))
            },
            Message::UpdateCheckFinished,
        ));
    }

    let disc_cat = DISCOVER_CATEGORIES[0];
    startup_tasks.push(Task::perform(
        async move {
            search_online(disc_cat.provider, disc_cat.query, 10)
                .await
                .map_err(|e| format!("{e}"))
        },
        |results| Message::OnlineSearchCompleted {
            target: SearchTarget::Discover,
            results,
        },
    ));

    let verify_suite = verify_dir.map(|out_dir| {
        let _ = std::fs::create_dir_all(&out_dir);
        VerifySuiteState {
            out_dir,
            stage: 0,
            frame_deltas_ms: Vec::with_capacity(240),
            awaiting_capture: false,
        }
    });

    let saved_last_track_id = store
        .as_ref()
        .and_then(|s| s.load_kv("last_track_id").ok().flatten());
    let saved_last_pos_ms = store
        .as_ref()
        .and_then(|s| s.load_kv("last_position_ms").ok().flatten())
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let saved_active_playlist_id = store
        .as_ref()
        .and_then(|s| s.load_kv("active_playlist_id").ok().flatten())
        .filter(|s| !s.is_empty());

    // Rebuild the exact playback_queue from the saved active playlist so Next/Prev stay strictly
    // inside that playlist even after closing and reopening Lumify!
    let initial_playback_queue: Vec<Track> = match saved_active_playlist_id.as_deref() {
        Some("__liked__") => tracks
            .iter()
            .filter(|t| liked_ids.contains(&t.id))
            .cloned()
            .collect(),
        Some("__downloaded__") => tracks.iter().filter(|t| t.is_downloaded).cloned().collect(),
        Some(pl_id) => playlists
            .iter()
            .find(|p| p.id == pl_id)
            .map(|pl| {
                pl.track_ids
                    .iter()
                    .filter_map(|tid| tracks.iter().find(|t| &t.id == tid).cloned())
                    .collect()
            })
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let initial_playback_queue = if initial_playback_queue.is_empty() {
        tracks.clone()
    } else {
        initial_playback_queue
    };

    // Resume from the last played track inside the restored queue (or first real non-demo track);
    // only fall back to the built-in Glass Horizon demo when the library has no other tracks!
    let initial_track_idx = saved_last_track_id
        .as_deref()
        .and_then(|id| initial_playback_queue.iter().position(|t| t.id == id))
        .or_else(|| {
            initial_playback_queue
                .iter()
                .position(|t| t.source_uri != DEMO_SOUNDCHECK_URI)
        })
        .or_else(|| (!initial_playback_queue.is_empty()).then_some(0));

    let initial_track = initial_track_idx
        .and_then(|i| initial_playback_queue.get(i))
        .cloned();
    let initial_duration_ms = initial_track
        .as_ref()
        .map(|t| t.duration_ms.max(1_000))
        .unwrap_or(28_000);
    let initial_pos_ms = if initial_track
        .as_ref()
        .is_some_and(|t| saved_last_track_id.as_deref() == Some(t.id.as_str()))
    {
        saved_last_pos_ms.min(initial_duration_ms.saturating_sub(500))
    } else {
        0
    };
    let pending_resume_seek_ms = (initial_pos_ms > 1_500).then_some(initial_pos_ms);
    let is_initial_demo = initial_track
        .as_ref()
        .is_some_and(|t| t.source_uri == DEMO_SOUNDCHECK_URI);
    let (init_lyrics, init_rate, init_focus) = if is_initial_demo {
        let l = parse_lrc(demo_soundcheck_lrc());
        let r = song_rate(&l);
        let f = vec![0.0; l.len()];
        (l, r, f)
    } else {
        (Vec::new(), 1.0, Vec::new())
    };
    if let Some(t) = &initial_track
        && t.source_uri != DEMO_SOUNDCHECK_URI
    {
        let l_id = t.id.clone();
        let l_title = t.title.clone();
        let l_artist = t.artist.clone();
        let l_album = t.album.clone();
        let l_dur = t.duration_ms / 1000;
        let l_cache = LumifyStore::default_data_dir().join("cache");
        let l_bl_key = settings.better_lyrics_api_key.clone();
        startup_tasks.push(Task::perform(
            async move {
                let lines = fetch_lyrics_smart(
                    &l_title,
                    &l_artist,
                    &l_album,
                    l_dur,
                    Some(&l_cache),
                    Some(&l_bl_key),
                )
                .await
                .unwrap_or_default();
                (l_id, lines)
            },
            |(track_id, lines)| Message::LyricsFetched { track_id, lines },
        ));
    }

    // Reconcile `is_downloaded` against actual files on disk (shared across ALL playlists!)
    let boot_cache_dir = LumifyStore::default_data_dir().join("cache");
    let boot_dl_dir = settings.downloads_dir.as_ref().map(PathBuf::from);
    for t in &mut tracks {
        if t.source_uri != DEMO_SOUNDCHECK_URI {
            t.is_downloaded = is_track_downloaded_on_disk(t, &boot_cache_dir, boot_dl_dir.as_deref());
        }
    }
    let saved_fs_viz = settings.fullscreen_visualizer_mode % 4;
    let init_prof_user = settings.profile.username.clone();
    let init_prof_display = settings.profile.display_name.clone();
    let init_lyrics_loading = initial_track_idx.is_some() && init_lyrics.is_empty();
    let init_wrapped_stats = {
        let (cur_year, cur_month, _, _) = current_utc_ymdh();
        let evs = store
            .as_ref()
            .and_then(|s| s.list_listening_events_for_year(cur_year).ok())
            .unwrap_or_default();
        let remote = store
            .as_ref()
            .map(|s| s.load_remote_wrapped_rollups())
            .unwrap_or_default();
        compute_wrapped_stats(cur_year, &evs, &remote, cur_month)
    };

    let mut app = LumifyApp {
        store,
        settings,
        language,
        theme_cfg,
        active_scheme: scheme,
        target_scheme: scheme,
        dynamic_seed_hex: None,
        springs,
        is_lite_runtime,
        pending_restart_for_mode: false,
        active_tab: NavTab::Home,
        prev_tab: None,
        tab_transition: 1.0,
        studio_tab: StudioTab::Surface,
        settings_tab: SettingsTab::AudioEq,
        home_filter: HomeFilter::All,
        onboarding_active,
        onboarding_step: OnboardingStep::Welcome,
        logo_clicks: 0,
        last_logo_click: None,
        easter_egg_open: false,
        update_modal_open: false,
        mini_player_mode: false,
        profile_modal_open: false,
        profile_username_input: init_prof_user,
        profile_display_input: init_prof_display,
        profile_status_msg: None,
        supabase_auth_busy: false,
        cloud_sync_busy: false,
        cloud_sync_dirty_since: None,
        jam_modal_open: false,
        jam_modal_tab: 0,
        jam_join_input: String::new(),
        blend_join_input: String::new(),
        jam_status_msg: None,
        jam_busy: false,
        active_jam: None,
        is_jam_host: false,
        auto_discord_jam: false,
        last_jam_sync: Instant::now(),
        active_blend: None,
        pending_deeplink: startup_deeplink.clone(),
        deeplink_inbox,
        wrapped_modal_open: false,
        wrapped_slide: 0,
        wrapped_stats: init_wrapped_stats,
        listen_accum_ms: 0,
        listen_track_id: None,
        easter_blur_texture: None,
        window_size: (1340.0, 840.0),
        audio,
        playback_queue: initial_playback_queue,
        up_next_queue: Vec::new(),
        shuffle_order: Vec::new(),
        ai_mix_track_ids: Vec::new(),
        active_play_abort: None,
        playlist_picker_track: None,
        tracks,
        recommended_tracks: Vec::new(),
        discover_tracks: Vec::new(),
        discover_category_idx: 0,
        search_results: Vec::new(),
        search_albums: Vec::new(),
        search_album_covers: std::collections::HashMap::new(),
        loading_album_id: None,
        searching_online: true,
        resolving_track_id: None,
        downloading_track_id: None,
        playlist_download_queue: Vec::new(),
        playlist_download_done: 0,
        playlist_download_total: 0,
        playlist_download_active: 0,
        pending_metadata_resolve,
        metadata_resolving_active: 0,
        liked_ids,
        playlists,
        selected_playlist_id: None,
        show_create_playlist: false,
        show_spotify_import: false,
        playlist_search: String::new(),
        current_track_index: initial_track_idx,
        play_request_seq: 0,
        playback_status: PlaybackStatus::Stopped,
        position_ms: initial_pos_ms,
        smooth_pos_secs: initial_pos_ms as f32 / 1000.0,
        duration_ms: initial_duration_ms,
        pre_mute_volume,
        shuffle_mode,
        playing_from_playlist: playing_from_playlist || saved_active_playlist_id.is_some(),
        active_playlist_id: saved_active_playlist_id,
        play_history: Vec::new(),
        pending_resume_seek_ms,
        last_pos_save: Instant::now(),
        repeat: repeat_mode,
        search_query: String::new(),
        search_debounce_at: None,
        provider_filter: None,
        spotify_client_id_input,
        spotify_guide_open: false,
        spotify_auth_busy: false,
        spotify_access_token: None,
        spotify_user_playlists: Vec::new(),
        spotify_import_input: String::new(),
        importing_spotify: false,
        new_playlist_name: String::new(),
        discord_client_id_input,
        fullscreen_lyrics: false,
        fs_viz_mode: u32::from(saved_fs_viz),
        fullscreen_editor_open: false,
        fullscreen_sync_open: false,
        lyrics_loading: init_lyrics_loading,
        fullscreen_cover_size: 320.0,
        active_cover_texture: None,
        active_cover_luma: None,
        lyrics: init_lyrics,
        lyrics_rate: init_rate,
        lyric_focus: init_focus,
        translated_lyrics: Vec::new(),
        translating_lyrics: false,
        active_lyric_index: None,
        discord,
        media_controls,
        discord_preview: None,
        last_discord_key: (None, None, false),
        wallpaper,
        wallpaper_version: 1,
        notice: None,
        latest_release: None,
        checking_updates: false,
        updating_in_progress: false,
        update_progress: std::sync::Arc::new(std::sync::atomic::AtomicU8::new(0)),
        update_status_text: None,
        dirty_since: None,
        last_frame: Instant::now(),
        shader_time: 0.0,
        verify_suite,
    };

    // Load resumed track's cover texture + dynamic color immediately on startup so right panel & fullscreen are ready!
    if let Some(t) = &initial_track
        && let Some(path) = &t.cover_path
    {
        app.active_cover_luma = image_average_luma(PathBuf::from(path).as_path());
        if !app.is_lite_effective() {
            app.wallpaper_version += 1;
            app.active_cover_texture =
                load_wallpaper_texture(PathBuf::from(path).as_path(), app.wallpaper_version).ok();
        }
        if app.theme_cfg.dynamic_color_mode
            && let Some(hex) = extract_dominant_color_hex(PathBuf::from(path).as_path())
        {
            app.dynamic_seed_hex = Some(hex);
            apply_theme_targets(&mut app);
        }
    }
    if app.shuffle_mode != ShuffleMode::Off {
        rebuild_shuffle_order(&mut app);
    }

    let heal_task = pump_metadata_resolves(&mut app);
    startup_tasks.push(heal_task);

    if app.settings.profile.signed_in && app.settings.profile.user_id.is_some() {
        startup_tasks.push(Task::done(Message::SyncCloudNow));
    }
    if let Some(link) = startup_deeplink {
        startup_tasks.push(Task::done(Message::HandleDeepLink(link)));
    }

    (app, Task::batch(startup_tasks))
}

fn update(app: &mut LumifyApp, message: Message) -> Task<Message> {
    match message {
        Message::FrameTick(now) => {
            let raw_dt_ms = (now - app.last_frame).as_secs_f32() * 1000.0;
            let dt = (now - app.last_frame).as_secs_f32().clamp(0.001, 0.05);
            app.last_frame = now;

            if let Some(vs) = app.verify_suite.as_mut()
                && raw_dt_ms > 0.1
                && raw_dt_ms < 500.0
            {
                vs.frame_deltas_ms.push(raw_dt_ms);
            }

            if !app.is_lite_effective() {
                app.shader_time += dt;
            }
            app.springs.step(dt, app.theme_cfg.animation_intensity);

            // Crisp, silky-smooth Waterfall ("Şelale") tab transition
            if app.prev_tab.is_some() {
                app.tab_transition += dt * (1.58 * app.theme_cfg.animation_intensity.clamp(0.6, 1.5));
                if app.tab_transition >= 1.0 {
                    app.tab_transition = 1.0;
                    app.prev_tab = None;
                }
            }

            let color_t = (dt * 9.0).clamp(0.0, 1.0);
            app.active_scheme = app.active_scheme.lerp(app.target_scheme, color_t);

            // Monotonic 140 FPS smooth lyric clock (zero jitter, zero accidental jump-back!)
            if app.playback_status == PlaybackStatus::Playing {
                let max_sec = (app.duration_ms as f32 / 1000.0).max(1.0) + 0.5;
                app.smooth_pos_secs = (app.smooth_pos_secs + dt).min(max_sec);
                let eff_ms = (app.effective_lyric_time_sec() * 1000.0) as u64;
                app.active_lyric_index = active_line_at(&app.lyrics, eff_ms).map(|(i, _)| i);
            }

            // Smooth continuous per-line lyric focus interpolation (silky line-to-line cross-fade & scale!)
            if app.lyric_focus.len() != app.lyrics.len() {
                app.lyric_focus.resize(app.lyrics.len(), 0.0);
            }
            let lyric_factor = 1.0 - (-8.5 * dt).exp();
            for (i, f) in app.lyric_focus.iter_mut().enumerate() {
                let target = if app.active_lyric_index == Some(i) {
                    1.0
                } else {
                    0.0
                };
                if (*f - target).abs() < 0.004 {
                    *f = target;
                } else {
                    *f += (target - *f) * lyric_factor;
                }
            }

            // Non-blocking audio snapshot on FrameTick!
            if let Some(snap) = app.audio.try_snapshot() {
                return apply_audio_snapshot(app, snap);
            }
            Task::none()
        }
        Message::SlowTick => {
            app.flush_dirty(false);
            let mut tasks = Vec::new();
            // Auto-fire live search 380ms after user stops typing (no Enter key required!)
            if let Some(due) = app.search_debounce_at
                && Instant::now() >= due
            {
                app.search_debounce_at = None;
                if !app.search_query.trim().is_empty() {
                    tasks.push(update(app, Message::SubmitOnlineSearch));
                }
            }
            // Periodically persist exact playback position every 2s so closing the app NEVER loses your spot!
            if app.playback_status == PlaybackStatus::Playing
                && app.last_pos_save.elapsed() >= Duration::from_secs(2)
            {
                app.last_pos_save = Instant::now();
                if let Some(st) = &app.store {
                    let _ = st.save_kv("last_position_ms", &app.position_ms.to_string());
                }
            }
            // Accumulate real listening telemetry for Jan–Nov Wrapped surprise (flushes every 60s!)
            if app.playback_status == PlaybackStatus::Playing {
                app.listen_accum_ms = app.listen_accum_ms.saturating_add(160);
                if app.listen_accum_ms >= 60_000 {
                    flush_listening_telemetry(app, false);
                }
            }
            // Drain incoming lumify://jam/... or lumify://blend/... links from single-instance IPC
            if let Ok(mut inbox) = app.deeplink_inbox.lock() {
                while !inbox.is_empty() {
                    let link = inbox.remove(0);
                    tasks.push(Task::done(Message::HandleDeepLink(link)));
                }
            }
            // Auto-provision a silent Listen-Along Jam room when signed in & playing with Discord Presence enabled,
            // so friends clicking "Birlikte Dinle" on the user's Discord profile can join live with zero manual setup!
            if app.active_jam.is_none()
                && !app.jam_busy
                && app.settings.discord.enabled
                && app.settings.profile.signed_in
                && app.playback_status == PlaybackStatus::Playing
                && let Some(uid) = app.settings.profile.user_id.clone()
                && let Some(access_tok) = app.settings.profile.access_token.clone()
            {
                let (sb_url, sb_key) = effective_supabase_config(
                    &app.settings.supabase_url,
                    &app.settings.supabase_anon_key,
                );
                let host_name = if !app.settings.profile.display_name.trim().is_empty() {
                    app.settings.profile.display_name.clone()
                } else {
                    app.settings.profile.username.clone()
                };
                let refresh_tok = app.settings.profile.refresh_token.clone();
                let expires_at = app.settings.profile.token_expires_at;
                let tr = app.current_track().cloned();
                let pos = app.position_ms;
                app.jam_busy = true;
                tasks.push(Task::perform(
                    async move {
                        let (tok, _, _) = ensure_fresh_session(
                            &sb_url,
                            &sb_key,
                            &access_tok,
                            refresh_tok.as_deref(),
                            expires_at,
                        )
                        .await
                        .map_err(|e| format!("{e}"))?;
                        create_jam_session(
                            &sb_url,
                            &sb_key,
                            &tok,
                            &uid,
                            &host_name,
                            tr.as_ref(),
                            pos,
                            true,
                        )
                        .await
                        .map_err(|e| format!("{e}"))
                    },
                    Message::SilentJamCreated,
                ));
            }

            // Live Jam sync loop (host pushes every 3s; guest polls every 2.5s)
            if let Some(jam) = app.active_jam.clone()
                && app.settings.profile.signed_in
                && app.last_jam_sync.elapsed() >= Duration::from_millis(if app.is_jam_host { 3000 } else { 2500 })
            {
                app.last_jam_sync = Instant::now();
                let (sb_url, sb_key) = effective_supabase_config(
                    &app.settings.supabase_url,
                    &app.settings.supabase_anon_key,
                );
                let tok = app
                    .settings
                    .profile
                    .access_token
                    .clone()
                    .unwrap_or_default();
                let code = jam.invite_code.clone();
                if app.is_jam_host {
                    let tr = app.current_track().cloned();
                    let pos = app.position_ms;
                    let playing = app.playback_status == PlaybackStatus::Playing;
                    tasks.push(Task::perform(
                        async move {
                            update_jam_state(
                                &sb_url,
                                &sb_key,
                                &tok,
                                &code,
                                tr.as_ref(),
                                pos,
                                playing,
                            )
                            .await
                            .map_err(|e| format!("{e}"))
                        },
                        Message::JamPolled,
                    ));
                } else {
                    tasks.push(Task::perform(
                        async move {
                            poll_jam_session(&sb_url, &sb_key, &tok, &code)
                                .await
                                .map_err(|e| format!("{e}"))
                        },
                        Message::JamPolled,
                    ));
                }
            }
            let current_tr = app.current_track().cloned();
            app.media_controls.sync(
                current_tr.as_ref(),
                app.playback_status,
                app.position_ms,
                app.duration_ms,
            );
            let media_events = app.media_controls.drain_events();
            for ev in media_events {
                use souvlaki::MediaControlEvent;
                match ev {
                    MediaControlEvent::Play => {
                        if app.playback_status != PlaybackStatus::Playing {
                            tasks.push(update(app, Message::TogglePlayPause));
                        }
                    }
                    MediaControlEvent::Pause => {
                        if app.playback_status == PlaybackStatus::Playing {
                            tasks.push(update(app, Message::TogglePlayPause));
                        }
                    }
                    MediaControlEvent::Toggle => {
                        tasks.push(update(app, Message::TogglePlayPause));
                    }
                    MediaControlEvent::Next => {
                        tasks.push(update(app, Message::NextTrack));
                    }
                    MediaControlEvent::Previous => {
                        tasks.push(update(app, Message::PrevTrack));
                    }
                    MediaControlEvent::Stop => {
                        app.audio.stop();
                        app.playback_status = PlaybackStatus::Stopped;
                        app.springs.play_morph.set_target(0.0);
                    }
                    MediaControlEvent::SetPosition(souvlaki::MediaPosition(dur)) => {
                        if app.duration_ms > 0 {
                            let ratio = (dur.as_millis() as f32 / app.duration_ms as f32).clamp(0.0, 1.0);
                            tasks.push(update(app, Message::SeekToRatio(ratio)));
                        }
                    }
                    _ => {}
                }
            }
            if let Some(snap) = app.audio.try_snapshot() {
                tasks.push(apply_audio_snapshot(app, snap));
            }
            if app.settings.profile.signed_in
                && !app.cloud_sync_busy
                && app
                    .cloud_sync_dirty_since
                    .is_some_and(|ts| ts.elapsed().as_secs() >= 12)
            {
                app.cloud_sync_dirty_since = None;
                tasks.push(spawn_cloud_push(app));
            }
            Task::batch(tasks)
        }
        Message::WindowResized(w, h) => {
            app.window_size = (w.max(760.0), h.max(520.0));
            Task::none()
        }
        Message::SelectTab(tab) => {
            if app.active_tab != tab {
                if app.theme_cfg.waterfall_transitions && !app.is_lite_effective() {
                    app.prev_tab = Some(app.active_tab);
                    app.tab_transition = 0.0;
                }
                app.active_tab = tab;
                app.springs.nav_pill_y.set_target(tab.index() as f32 * 54.0);
                app.springs.press_pulse.impulse(6.0);
            }
            if tab == NavTab::Home {
                app.search_query.clear();
            }
            Task::none()
        }
        Message::SelectStudioTab(tab) => {
            if app.studio_tab != tab {
                app.studio_tab = tab;
                app.springs.studio_fade.value = 0.0;
                app.springs.studio_fade.set_target(1.0);
                app.springs.press_pulse.impulse(5.0);
            }
            Task::none()
        }
        Message::SelectSettingsTab(tab) => {
            if app.active_tab != NavTab::Settings {
                if app.theme_cfg.waterfall_transitions && !app.is_lite_effective() {
                    app.prev_tab = Some(app.active_tab);
                    app.tab_transition = 0.0;
                }
                app.active_tab = NavTab::Settings;
                app.springs
                    .nav_pill_y
                    .set_target(NavTab::Settings.index() as f32 * 54.0);
            }
            if app.settings_tab != tab {
                app.settings_tab = tab;
                app.springs.studio_fade.value = 0.0;
                app.springs.studio_fade.set_target(1.0);
                app.springs.press_pulse.impulse(5.0);
            }
            Task::none()
        }
        Message::SelectHomeFilter(f) => {
            app.home_filter = f;
            app.springs.press_pulse.impulse(4.5);
            if f == HomeFilter::Discover {
                return update(app, Message::SelectTab(NavTab::Discover));
            }
            Task::none()
        }
        Message::SelectLanguage(lang) => {
            app.language = lang;
            app.settings.language = lang.code().to_string();
            app.springs.press_pulse.impulse(5.0);
            app.mark_dirty();
            Task::none()
        }
        Message::OnboardingNext => {
            if let Some(next) = app.onboarding_step.next() {
                app.onboarding_step = next;
                app.springs.step_progress.set_target(next.index() as f32);
                app.springs.onboarding_fade.value = 0.25;
                app.springs.onboarding_fade.set_target(1.0);
                app.springs.press_pulse.impulse(6.5);
            }
            Task::none()
        }
        Message::OnboardingPrev => {
            if let Some(prev) = app.onboarding_step.prev() {
                app.onboarding_step = prev;
                app.springs.step_progress.set_target(prev.index() as f32);
                app.springs.onboarding_fade.value = 0.25;
                app.springs.onboarding_fade.set_target(1.0);
                app.springs.press_pulse.impulse(5.0);
            }
            Task::none()
        }
        Message::CompleteOnboarding => {
            app.onboarding_active = false;
            app.settings.onboarding_completed = true;
            app.flush_dirty(true);
            app.persist_all();
            Task::none()
        }
        Message::ReopenOnboarding => {
            app.onboarding_active = true;
            app.onboarding_step = OnboardingStep::Welcome;
            app.springs.step_progress.set_target(0.0);
            app.springs.onboarding_fade.value = 0.25;
            app.springs.onboarding_fade.set_target(1.0);
            Task::none()
        }
        Message::LogoClicked => {
            // Smooth spin on every tap!
            let next_angle = app.springs.logo_angle.target + std::f32::consts::TAU;
            app.springs.logo_angle.set_target(next_angle);
            app.springs.logo_angle.impulse(8.0);

            let now = Instant::now();
            if let Some(prev) = app.last_logo_click
                && now.duration_since(prev) <= Duration::from_secs(3)
            {
                app.logo_clicks = app.logo_clicks.saturating_add(1);
            } else {
                app.logo_clicks = 1;
            }
            app.last_logo_click = Some(now);

            if app.logo_clicks >= 5 {
                app.logo_clicks = 0;
                app.easter_egg_open = true;
                app.springs.easter_fade.set_target(1.0);
                if !app.is_lite_effective() {
                    return window::latest().then(|opt| match opt {
                        Some(id) => window::screenshot(id).map(Message::EasterBackdropCaptured),
                        None => Task::none(),
                    });
                }
            }
            Task::none()
        }
        Message::CloseEasterEgg => {
            app.easter_egg_open = false;
            app.springs.easter_fade.set_target(0.0);
            Task::none()
        }
        Message::EasterBackdropCaptured(shot) => {
            if shot.size.width > 8 && shot.size.height > 8 {
                let sw = shot.size.width as usize;
                let sh = shot.size.height as usize;
                let step = if sw > 900 { 2usize } else { 1usize };
                let dw = (sw / step).max(1);
                let dh = (sh / step).max(1);
                let mut down = vec![0u8; dw * dh * 4];
                let raw = shot.rgba.as_ref();
                if raw.len() >= sw * sh * 4 {
                    for y in 0..dh {
                        let sy = (y * step).min(sh - 1);
                        for x in 0..dw {
                            let sx = (x * step).min(sw - 1);
                            let si = (sy * sw + sx) * 4;
                            let di = (y * dw + x) * 4;
                            down[di..di + 4].copy_from_slice(&raw[si..si + 4]);
                        }
                    }
                    app.wallpaper_version += 1;
                    app.easter_blur_texture = Some(crate::shaders::WallpaperTexture {
                        version: app.wallpaper_version,
                        width: dw as u32,
                        height: dh as u32,
                        rgba: std::sync::Arc::new(down),
                    });
                }
            }
            Task::none()
        }
        Message::PlayTrack(track) => {
            app.playing_from_playlist = false;
            app.active_playlist_id = None;
            app.pending_resume_seek_ms = None;
            if app.repeat == RepeatMode::All {
                app.repeat = RepeatMode::Off;
            }
            if app.shuffle_mode == ShuffleMode::Normal {
                app.shuffle_mode = ShuffleMode::Off;
                app.shuffle_order.clear();
            }
            if let Some(st) = &app.store {
                let _ = st.save_kv("playing_from_playlist", "0");
                let _ = st.save_kv("active_playlist_id", "");
                let _ = st.save_kv(
                    "repeat_mode",
                    match app.repeat {
                        RepeatMode::Off => "off",
                        RepeatMode::All => "all",
                        RepeatMode::One => "one",
                    },
                );
                let _ = st.save_kv(
                    "shuffle_mode",
                    match app.shuffle_mode {
                        ShuffleMode::Off => "off",
                        ShuffleMode::Normal => "normal",
                        ShuffleMode::SmartAi => "ai",
                    },
                );
            }
            play_track_async(app, track)
        }
        Message::PlayFromList { track, context } => {
            app.playing_from_playlist = true;
            app.pending_resume_seek_ms = None;
            app.active_playlist_id = app.selected_playlist_id.clone();
            if let Some(st) = &app.store {
                let _ = st.save_kv("playing_from_playlist", "1");
                let _ = st.save_kv(
                    "active_playlist_id",
                    app.active_playlist_id.as_deref().unwrap_or(""),
                );
            }
            if !context.is_empty() {
                app.playback_queue = (*context).clone();
                rebuild_shuffle_order(app);
            }
            play_track_async(app, track)
        }
        Message::OpenActivePlaylist => {
            let target_id = app.active_playlist_id.clone().or_else(|| {
                app.current_track()
                    .map(|t| t.album.trim())
                    .filter(|a| !a.is_empty())
                    .map(|a| format!("__album__:{a}"))
            });
            if let Some(pl_id) = target_id {
                if app.active_tab != NavTab::Library {
                    if app.theme_cfg.waterfall_transitions && !app.is_lite_effective() {
                        app.prev_tab = Some(app.active_tab);
                        app.tab_transition = 0.0;
                    }
                    app.active_tab = NavTab::Library;
                    app.springs
                        .nav_pill_y
                        .set_target(NavTab::Library.index() as f32 * 54.0);
                }
                app.selected_playlist_id = Some(pl_id);
                app.springs.press_pulse.impulse(5.5);
            }
            Task::none()
        }
        Message::EnqueueTrackNext(track) => {
            app.up_next_queue.push(track);
            app.playlist_picker_track = None;
            app.springs.press_pulse.impulse(5.0);
            Task::none()
        }
        Message::PlayDemoSoundcheck => {
            if let Some(t) = app
                .tracks
                .iter()
                .find(|t| t.source_uri == DEMO_SOUNDCHECK_URI)
                .cloned()
            {
                return play_track_async(app, t);
            }
            Task::none()
        }
        Message::TogglePlayPause => {
            app.springs.press_pulse.impulse(8.0);
            if app.playback_status == PlaybackStatus::Stopped {
                let idx = app.current_track_index.unwrap_or(0);
                if let Some(t) = app
                    .playback_queue
                    .get(idx)
                    .or_else(|| app.tracks.get(idx))
                    .cloned()
                {
                    return play_track_async(app, t);
                }
            } else {
                app.audio.toggle_pause();
                if let Some(st) = &app.store {
                    let _ = st.save_kv("last_position_ms", &app.position_ms.to_string());
                }
            }
            Task::none()
        }
        Message::NextTrack => {
            app.pending_resume_seek_ms = None;
            // Explicit "Sıraya Ekle" tracks ALWAYS play next!
            if !app.up_next_queue.is_empty() {
                let next_tr = app.up_next_queue.remove(0);
                return play_track_async(app, next_tr);
            }
            if let Some(next_idx) = compute_next_queue_index(app)
                && let Some(t) = app.playback_queue.get(next_idx).cloned()
            {
                return play_track_async(app, t);
            }
            Task::none()
        }
        Message::PrevTrack => {
            app.pending_resume_seek_ms = None;
            // 1. Pop actual previously played track from history if it belongs to current queue
            while let Some(prev_id) = app.play_history.pop() {
                if let Some(t) = app.playback_queue.iter().find(|x| x.id == prev_id).cloned() {
                    return play_track_async_no_history(app, t);
                }
            }
            // 2. Otherwise follow shuffle_order if shuffling, else sequential previous inside playback_queue
            if !app.playback_queue.is_empty() {
                let prev = if app.shuffle_mode != ShuffleMode::Off && !app.shuffle_order.is_empty() {
                    if let Some(cur) = app.current_track_index
                        && let Some(pos) = app.shuffle_order.iter().position(|&idx| idx == cur)
                    {
                        let p = if pos == 0 {
                            app.shuffle_order.len() - 1
                        } else {
                            pos - 1
                        };
                        app.shuffle_order[p]
                    } else {
                        app.shuffle_order[0]
                    }
                } else {
                    match app.current_track_index {
                        Some(0) | None => app.playback_queue.len() - 1,
                        Some(i) => i - 1,
                    }
                };
                if let Some(t) = app.playback_queue.get(prev).cloned() {
                    return play_track_async_no_history(app, t);
                }
            }
            Task::none()
        }
        Message::SeekToRatio(ratio) => {
            let target_ms = (ratio.clamp(0.0, 1.0) * app.duration_ms as f32) as u64;
            app.position_ms = target_ms;
            app.smooth_pos_secs = target_ms as f32 / 1000.0;
            let eff_ms = (app.effective_lyric_time_sec() * 1000.0) as u64;
            app.active_lyric_index = active_line_at(&app.lyrics, eff_ms).map(|(i, _)| i);
            app.audio.seek(Duration::from_millis(target_ms));
            if let Some(st) = &app.store {
                let _ = st.save_kv("last_position_ms", &target_ms.to_string());
            }
            Task::none()
        }
        Message::SetVolume(vol) => {
            let v = vol.clamp(0.0, 1.0);
            if v > 0.05 {
                app.pre_mute_volume = v;
            }
            app.settings.volume = v;
            app.audio.set_volume(v);
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleMute => {
            if app.settings.volume > 0.01 {
                app.pre_mute_volume = app.settings.volume;
                app.settings.volume = 0.0;
            } else {
                app.settings.volume = app.pre_mute_volume.max(0.4);
            }
            app.audio.set_volume(app.settings.volume);
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleShuffle => {
            let was_ai = app.shuffle_mode == ShuffleMode::SmartAi;
            app.shuffle_mode = if app.playing_from_playlist {
                app.shuffle_mode.next()
            } else {
                // Outside a playlist, only AI Smart Mix makes sense (no normal playlist shuffle!)
                match app.shuffle_mode {
                    ShuffleMode::SmartAi => ShuffleMode::Off,
                    _ => ShuffleMode::SmartAi,
                }
            };
            app.settings.ai_smart_mix = app.shuffle_mode == ShuffleMode::SmartAi;
            app.springs.press_pulse.impulse(5.5);
            app.mark_dirty();
            if let Some(st) = &app.store {
                let _ = st.save_kv(
                    "shuffle_mode",
                    match app.shuffle_mode {
                        ShuffleMode::Off => "off",
                        ShuffleMode::Normal => "normal",
                        ShuffleMode::SmartAi => "ai",
                    },
                );
            }
            if was_ai && app.shuffle_mode != ShuffleMode::SmartAi {
                cleanup_ai_mix_tracks(app);
            }
            match app.shuffle_mode {
                ShuffleMode::Off => {
                    app.shuffle_order.clear();
                }
                ShuffleMode::Normal => {
                    rebuild_shuffle_order(app);
                }
                ShuffleMode::SmartAi => {
                    rebuild_shuffle_order(app);
                    return spawn_ai_mix_task(app);
                }
            }
            Task::none()
        }
        Message::CycleRepeat => {
            app.repeat = if app.playing_from_playlist {
                match app.repeat {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                }
            } else {
                // Outside a playlist, toggle only single-track repeat (Off <-> One)
                match app.repeat {
                    RepeatMode::One => RepeatMode::Off,
                    _ => RepeatMode::One,
                }
            };
            if let Some(st) = &app.store {
                let _ = st.save_kv(
                    "repeat_mode",
                    match app.repeat {
                        RepeatMode::Off => "off",
                        RepeatMode::All => "all",
                        RepeatMode::One => "one",
                    },
                );
            }
            app.springs.press_pulse.impulse(5.0);
            Task::none()
        }
        Message::ToggleAiSmartMix(v) => {
            app.settings.ai_smart_mix = v;
            app.shuffle_mode = if v {
                ShuffleMode::SmartAi
            } else {
                cleanup_ai_mix_tracks(app);
                ShuffleMode::Off
            };
            app.mark_dirty();
            if v {
                rebuild_shuffle_order(app);
                return spawn_ai_mix_task(app);
            }
            Task::none()
        }
        Message::ToggleAutoPlaySimilar(v) => {
            app.settings.auto_play_similar = v;
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleLike(track_id) => {
            if let Some(store) = &app.store
                && let Ok(now_liked) = store.toggle_like(&track_id)
            {
                if now_liked {
                    if !app.liked_ids.contains(&track_id) {
                        app.liked_ids.insert(0, track_id);
                    }
                } else {
                    app.liked_ids.retain(|id| id != &track_id);
                }
            }
            app.springs.press_pulse.impulse(5.0);
            app.mark_dirty();
            Task::none()
        }
        Message::DownloadTrackOffline(track) => {
            if track.source_uri == DEMO_SOUNDCHECK_URI {
                return Task::none();
            }
            app.downloading_track_id = Some(track.id.clone());
            app.notice = Some(format!("Çevrimdışı indiriliyor: {}...", track.title));
            let cache_dir = LumifyStore::default_data_dir().join("cache");
            let dl_dir = app.settings.downloads_dir.as_ref().map(PathBuf::from);
            let t_clone = track.clone();
            Task::perform(
                async move {
                    let res = resolve_and_download_audio(
                        &t_clone,
                        &cache_dir,
                        dl_dir.as_deref(),
                        true,
                    )
                    .await
                    .map_err(|e| format!("{e}"));
                    (t_clone, res)
                },
                |(track, local_path)| Message::TrackAudioResolved {
                    request_seq: 0,
                    track,
                    local_path,
                    offline_save: true,
                },
            )
        }
        Message::DownloadCurrentPlaylist => {
            if app.playlist_download_total > 0
                && app.playlist_download_done < app.playlist_download_total
            {
                return Task::none();
            }
            let targets: Vec<Track> = match app.selected_playlist_id.as_deref() {
                Some("__liked__") => app
                    .tracks
                    .iter()
                    .filter(|t| {
                        app.is_liked(&t.id)
                            && t.source_uri != DEMO_SOUNDCHECK_URI
                            && !t.is_downloaded
                    })
                    .cloned()
                    .collect(),
                Some("__downloaded__") => Vec::new(),
                Some(pid) => app
                    .playlists
                    .iter()
                    .find(|p| p.id == pid)
                    .map(|pl| {
                        pl.track_ids
                            .iter()
                            .filter_map(|tid| app.tracks.iter().find(|t| &t.id == tid))
                            .filter(|t| t.source_uri != DEMO_SOUNDCHECK_URI && !t.is_downloaded)
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default(),
                None => app
                    .tracks
                    .iter()
                    .filter(|t| t.source_uri != DEMO_SOUNDCHECK_URI && !t.is_downloaded)
                    .cloned()
                    .collect(),
            };
            if targets.is_empty() {
                return Task::none();
            }
            app.playlist_download_total = targets.len();
            app.playlist_download_done = 0;
            app.playlist_download_active = 0;
            app.playlist_download_queue = targets;
            app.springs.press_pulse.impulse(6.5);
            pump_playlist_downloads(app)
        }
        Message::PlaylistTrackDownloaded { track_id, ok } => {
            app.playlist_download_active = app.playlist_download_active.saturating_sub(1);
            app.playlist_download_done = app.playlist_download_done.saturating_add(1);
            if ok {
                let mut updated_track: Option<Track> = None;
                for list in [
                    &mut app.tracks,
                    &mut app.recommended_tracks,
                    &mut app.discover_tracks,
                    &mut app.search_results,
                ] {
                    if let Some(existing) = list.iter_mut().find(|x| x.id == track_id) {
                        existing.is_downloaded = true;
                        if updated_track.is_none() {
                            updated_track = Some(existing.clone());
                        }
                    }
                }
                if let (Some(st), Some(tr)) = (app.store.as_mut(), updated_track) {
                    let _ = st.upsert_tracks(&[tr]);
                }
            }
            let next_task = pump_playlist_downloads(app);
            if app.playlist_download_active == 0 && app.playlist_download_queue.is_empty() {
                app.playlist_download_total = 0;
                app.playlist_download_done = 0;
            }
            next_task
        }
        Message::TrackMetadataResolved(opt) => {
            app.metadata_resolving_active = app.metadata_resolving_active.saturating_sub(1);
            if let Some(resolved) = opt {
                if let Some(existing) = app.tracks.iter_mut().find(|x| x.id == resolved.id) {
                    existing.source_uri = resolved.source_uri.clone();
                    existing.duration_ms = resolved.duration_ms;
                    existing.cover_url = resolved.cover_url.clone();
                    existing.cover_path = resolved.cover_path.clone();
                }
                if let Some(st) = app.store.as_mut() {
                    let _ = st.upsert_tracks(&[resolved.clone()]);
                }
                if app.current_track().is_some_and(|c| c.id == resolved.id)
                    && let Some(path) = &resolved.cover_path
                {
                    app.active_cover_luma = image_average_luma(PathBuf::from(path).as_path());
                    if !app.is_lite_effective() {
                        app.wallpaper_version += 1;
                        app.active_cover_texture = load_wallpaper_texture(
                            PathBuf::from(path).as_path(),
                            app.wallpaper_version,
                        )
                        .ok();
                    }
                    if app.theme_cfg.dynamic_color_mode
                        && let Some(hex) = extract_dominant_color_hex(PathBuf::from(path).as_path())
                    {
                        app.dynamic_seed_hex = Some(hex);
                        apply_theme_targets(app);
                    }
                }
            }
            pump_metadata_resolves(app)
        }
        Message::TrackAudioResolved {
            request_seq,
            mut track,
            local_path,
            offline_save,
        } => {
            if offline_save {
                app.downloading_track_id = None;
            } else {
                // Ignore stale downloads if user already clicked a newer song!
                if request_seq != app.play_request_seq {
                    return Task::none();
                }
                app.resolving_track_id = None;
            }
            match local_path {
                Ok(path) => {
                    if offline_save {
                        track.is_downloaded = true;
                        for list in [
                            &mut app.tracks,
                            &mut app.recommended_tracks,
                            &mut app.discover_tracks,
                            &mut app.search_results,
                        ] {
                            if let Some(existing) = list.iter_mut().find(|x| x.id == track.id) {
                                existing.is_downloaded = true;
                            }
                        }
                        if let Some(st) = app.store.as_mut() {
                            let _ = st.upsert_tracks(&[track.clone()]);
                        }
                        app.notice = Some(format!("İndirildi: {}", track.title));
                    } else {
                        app.audio.play_uri(path, track.duration_ms);
                        if let Some(resume_ms) = app.pending_resume_seek_ms.take() {
                            app.position_ms = resume_ms;
                            app.smooth_pos_secs = resume_ms as f32 / 1000.0;
                            app.audio.seek(Duration::from_millis(resume_ms));
                        }
                        app.playback_status = PlaybackStatus::Playing;
                        app.springs.play_morph.set_target(1.0);
                        // Background pre-fetch the NEXT track in queue so pressing Next is INSTANT!
                        return spawn_prefetch_next(app);
                    }
                }
                Err(err) => {
                    tracing::warn!("Audio resolution failed for '{}': {err}", track.title);
                    if !offline_save {
                        app.playback_status = PlaybackStatus::Stopped;
                        app.springs.play_morph.set_target(0.0);
                    }
                    app.notice = Some(err);
                }
            }
            Task::none()
        }
        Message::PreFetchDone => Task::none(),
        Message::CoverDownloaded {
            track_id,
            cover_path,
        } => {
            if let Some(st) = &app.store {
                let _ = st.update_track_cover(&track_id, &cover_path);
            }
            for list in [
                &mut app.tracks,
                &mut app.playback_queue,
                &mut app.recommended_tracks,
                &mut app.discover_tracks,
                &mut app.search_results,
            ] {
                if let Some(t) = list.iter_mut().find(|x| x.id == track_id) {
                    t.cover_path = Some(cover_path.clone());
                }
            }
            if app.current_track().is_some_and(|c| c.id == track_id) {
                app.last_discord_key = (None, None, false);
                app.active_cover_luma = image_average_luma(PathBuf::from(&cover_path).as_path());
                if !app.is_lite_effective() {
                    app.wallpaper_version += 1;
                    app.active_cover_texture =
                        load_wallpaper_texture(PathBuf::from(&cover_path).as_path(), app.wallpaper_version).ok();
                }
                if app.theme_cfg.dynamic_color_mode
                    && let Some(hex) = extract_dominant_color_hex(PathBuf::from(&cover_path).as_path())
                {
                    app.dynamic_seed_hex = Some(hex);
                    apply_theme_targets(app);
                }
            }
            Task::none()
        }
        // Equalizer DSP
        Message::ToggleEqEnabled(en) => {
            app.settings.eq.enabled = en;
            app.audio.set_eq(app.settings.eq.clone());
            app.mark_dirty();
            Task::none()
        }
        Message::SelectEqPreset(preset) => {
            app.settings.eq.apply_preset(preset);
            app.audio.set_eq(app.settings.eq.clone());
            app.springs.press_pulse.impulse(5.5);
            app.mark_dirty();
            Task::none()
        }
        Message::SetEqBand(band_idx, db) => {
            if band_idx < 5 {
                app.settings.eq.bands_db[band_idx] = db.clamp(-12.0, 12.0);
                app.settings.eq.preset = lumify_core::EqPreset::Custom;
                app.settings.eq.enabled = true;
                app.audio.set_eq(app.settings.eq.clone());
                app.mark_dirty();
            }
            Task::none()
        }
        Message::SetBassBoost(db) => {
            app.settings.eq.bass_boost_db = db.clamp(0.0, 10.0);
            app.audio.set_eq(app.settings.eq.clone());
            app.mark_dirty();
            Task::none()
        }
        Message::SetPreamp(db) => {
            app.settings.eq.preamp_db = db.clamp(-6.0, 6.0);
            app.audio.set_eq(app.settings.eq.clone());
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleNormalizeVolume(v) => {
            app.settings.normalize_volume = v;
            app.mark_dirty();
            Task::none()
        }
        Message::SetCrossfade(secs) => {
            app.settings.crossfade_secs = secs.clamp(0.0, 12.0);
            app.mark_dirty();
            Task::none()
        }
        // Search, Discover & Recommendations
        Message::SearchChanged(q) => {
            let trimmed_empty = q.trim().is_empty();
            app.search_query = q;
            if trimmed_empty {
                app.search_debounce_at = None;
                app.search_results.clear();
                app.search_albums.clear();
                app.searching_online = false;
            } else {
                app.active_tab = NavTab::Home;
                app.springs
                    .nav_pill_y
                    .set_target(NavTab::Home.index() as f32 * 54.0);
                app.searching_online = true;
                app.search_debounce_at = Some(Instant::now() + Duration::from_millis(380));
            }
            Task::none()
        }
        Message::SubmitOnlineSearch => {
            app.search_debounce_at = None;
            let q = app.search_query.trim().to_string();
            if q.is_empty() {
                return Task::none();
            }
            app.searching_online = true;
            let sp_tok = app.spotify_access_token.clone();
            let q_tracks = q.clone();
            let sp_tok_tracks = sp_tok.clone();
            let track_task = Task::perform(
                async move {
                    search_catalog_smart(&q_tracks, 14, sp_tok_tracks.as_deref())
                        .await
                        .map_err(|e| format!("{e}"))
                },
                |results| Message::OnlineSearchCompleted {
                    target: SearchTarget::Search,
                    results,
                },
            );
            let alb_task = Task::perform(
                async move {
                    search_albums_universal(&q, 14, sp_tok.as_deref()).await
                },
                Message::SpotifyAlbumsSearchCompleted,
            );
            Task::batch([track_task, alb_task])
        }
        Message::SpotifyAlbumsSearchCompleted(albums) => {
            let cover_dir = LumifyStore::default_data_dir().join("covers");
            let mut tasks = Vec::new();
            for alb in &albums {
                if !app.search_album_covers.contains_key(&alb.id)
                    && let Some(url) = alb.cover_url.clone()
                {
                    let aid = alb.id.clone();
                    let dir = cover_dir.clone();
                    tasks.push(Task::perform(
                        async move {
                            fetch_and_cache_cover(&url, &format!("alb_{aid}"), &dir)
                                .await
                                .ok()
                                .map(|p| (aid, p))
                        },
                        |opt| match opt {
                            Some((album_id, cover_path)) => Message::AlbumCoverDownloaded {
                                album_id,
                                cover_path,
                            },
                            None => Message::NoOp,
                        },
                    ));
                }
            }
            app.search_albums = albums;
            if tasks.is_empty() {
                Task::none()
            } else {
                Task::batch(tasks)
            }
        }
        Message::AlbumCoverDownloaded {
            album_id,
            cover_path,
        } => {
            app.search_album_covers.insert(album_id, cover_path);
            Task::none()
        }
        Message::OpenSpotifyAlbum { id, name, cover_url: _ } => {
            let sp_tok = app.spotify_access_token.clone();
            app.loading_album_id = Some(id.clone());
            app.notice = Some(format!(
                "{}: {name}",
                app.l("Albüm yükleniyor", "Loading album")
            ));
            Task::perform(
                async move {
                    fetch_universal_album_tracks(&id, sp_tok.as_deref())
                        .await
                        .map_err(|e| format!("{e}"))
                },
                Message::SpotifyAlbumTracksLoaded,
            )
        }
        Message::SpotifyAlbumTracksLoaded(res) => {
            app.loading_album_id = None;
            match res {
                Ok((alb_name, _cover_url, fetched)) => {
                    if let Some(st) = app.store.as_mut() {
                        let _ = st.upsert_tracks_preserving_local(&fetched);
                    }
                    for tr in &fetched {
                        if !app.tracks.iter().any(|x| x.id == tr.id) {
                            app.tracks.push(tr.clone());
                        }
                    }
                    let cover_task = spawn_cover_fetches(&fetched);
                    app.search_query.clear();
                    app.search_results.clear();
                    app.search_albums.clear();
                    app.active_tab = NavTab::Library;
                    app.springs
                        .nav_pill_y
                        .set_target(NavTab::Library.index() as f32 * 54.0);
                    app.selected_playlist_id = Some(format!("__album__:{alb_name}"));
                    app.notice = None;
                    cover_task
                }
                Err(e) => {
                    app.notice = Some(format!(
                        "{}: {e}",
                        app.l("Albüm yüklenemedi", "Failed to load album")
                    ));
                    Task::none()
                }
            }
        }
        Message::FilterProvider(kind) => {
            app.provider_filter = kind;
            if !app.search_query.trim().is_empty() {
                return update(app, Message::SubmitOnlineSearch);
            }
            Task::none()
        }
        Message::SelectDiscoverCategory(idx) => {
            let idx = idx.min(DISCOVER_CATEGORIES.len() - 1);
            app.discover_category_idx = idx;
            app.searching_online = true;
            let cat = DISCOVER_CATEGORIES[idx];
            let sp_tok = app.spotify_access_token.clone();
            Task::perform(
                async move {
                    search_catalog_smart(cat.query, 12, sp_tok.as_deref())
                        .await
                        .map_err(|e| format!("{e}"))
                },
                |results| Message::OnlineSearchCompleted {
                    target: SearchTarget::Discover,
                    results,
                },
            )
        }
        Message::LoadQuickMix(mix_idx) => {
            let Some(mix) = CURATED_MIXES.get(mix_idx) else {
                return Task::none();
            };
            app.searching_online = true;
            let q = mix.query.to_string();
            let sp_tok = app.spotify_access_token.clone();
            Task::perform(
                async move {
                    search_catalog_smart(&q, 10, sp_tok.as_deref())
                        .await
                        .map_err(|e| format!("{e}"))
                },
                |results| Message::OnlineSearchCompleted {
                    target: SearchTarget::HomeRecommendations,
                    results,
                },
            )
        }
        Message::RefreshRecommendations => {
            app.searching_online = true;
            let top = app
                .store
                .as_ref()
                .and_then(|s| s.top_artists(4).ok())
                .unwrap_or_default();
            let seed = app.current_track().map(|t| t.artist.as_str());
            let q = build_recommendation_queries(&top, seed)
                .into_iter()
                .next()
                .unwrap_or_else(|| "chill indie aesthetic official audio".to_string());
            let sp_tok = app.spotify_access_token.clone();
            Task::perform(
                async move {
                    search_catalog_smart(&q, 12, sp_tok.as_deref())
                        .await
                        .map_err(|e| format!("{e}"))
                },
                |results| Message::OnlineSearchCompleted {
                    target: SearchTarget::HomeRecommendations,
                    results,
                },
            )
        }
        Message::OnlineSearchCompleted { target, results } => {
            app.searching_online = false;
            match results {
                Ok(found) => {
                    // NEVER pollute SQLite library (`app.tracks`) with casual Search/Discover/AI Mix results!
                    match target {
                        SearchTarget::Search => app.search_results = found.clone(),
                        SearchTarget::HomeRecommendations => app.recommended_tracks = found.clone(),
                        SearchTarget::Discover => app.discover_tracks = found.clone(),
                        SearchTarget::AiMixAppend => {
                            if app.shuffle_mode == ShuffleMode::SmartAi {
                                for t in &found {
                                    if !app.playback_queue.iter().any(|x| x.id == t.id) {
                                        app.playback_queue.push(t.clone());
                                        app.ai_mix_track_ids.push(t.id.clone());
                                    }
                                }
                                rebuild_shuffle_order(app);
                            }
                        }
                    }
                    return spawn_cover_fetches(&found);
                }
                Err(err) => {
                    if target == SearchTarget::Search {
                        app.notice = Some(err);
                    }
                }
            }
            Task::none()
        }
        Message::SpotifyImportInputChanged(v) => {
            app.spotify_import_input = v;
            Task::none()
        }
        Message::ImportSpotifyPlaylist => {
            let input = app.spotify_import_input.trim().to_string();
            if input.is_empty() || app.importing_spotify {
                return Task::none();
            }
            app.importing_spotify = true;
            let token = app.spotify_access_token.clone();
            Task::perform(
                async move {
                    import_spotify_playlist(&input, token.as_deref())
                        .await
                        .map_err(|e| format!("{e}"))
                },
                Message::SpotifyImportCompleted,
            )
        }
        Message::ImportSpotifyPlaylistById(pid) => {
            app.spotify_import_input = format!("https://open.spotify.com/playlist/{pid}");
            update(app, Message::ImportSpotifyPlaylist)
        }
        Message::SpotifyImportCompleted(res) => {
            app.importing_spotify = false;
            match res {
                Ok((name, cover_url, tracks)) => {
                    let ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
                    let pl_id = format!("sp:{}", ids.first().cloned().unwrap_or_else(|| name.clone()));
                    let pl = Playlist {
                        id: pl_id.clone(),
                        name: name.clone(),
                        description: "Spotify'dan aktarıldı".to_string(),
                        track_ids: ids,
                        cover_path: None,
                    };
                    if let Some(st) = app.store.as_mut() {
                        let _ = st.upsert_tracks(&tracks);
                        let _ = st.upsert_playlist(&pl);
                    }
                    for t in &tracks {
                        if !app.tracks.iter().any(|x| x.id == t.id) {
                            app.tracks.push(t.clone());
                        }
                    }
                    app.playlists.retain(|p| p.id != pl.id);
                    app.playlists.insert(0, pl.clone());
                    app.selected_playlist_id = Some(pl.id);
                    app.spotify_import_input.clear();
                    app.show_spotify_import = false;

                    let mut tasks = vec![spawn_cover_fetches(&tracks)];
                    // Queue all remaining lazy Spotify tracks (9..N) for parallel YouTube Music cover & URI resolution!
                    for t in &tracks {
                        if t.source_uri.starts_with("ytm-query:") || t.cover_url.is_none() {
                            app.pending_metadata_resolve.push(t.clone());
                        }
                    }
                    tasks.push(pump_metadata_resolves(app));
                    if let Some(url) = cover_url {
                        let dir = LumifyStore::default_data_dir().join("covers");
                        let pid = pl_id.clone();
                        tasks.push(Task::perform(
                            async move {
                                fetch_and_cache_cover(&url, &format!("pl:{pid}"), &dir)
                                    .await
                                    .ok()
                                    .map(|p| (pid, p))
                            },
                            |opt| match opt {
                                Some((playlist_id, cover_path)) => Message::PlaylistCoverDownloaded {
                                    playlist_id,
                                    cover_path,
                                },
                                None => Message::ClearNotice,
                            },
                        ));
                    }
                    return Task::batch(tasks);
                }
                Err(err) => {
                    app.notice = Some(err);
                }
            }
            Task::none()
        }
        Message::SpotifyClientIdChanged(v) => {
            app.spotify_client_id_input = v.clone();
            app.settings.spotify.client_id = Some(v);
            app.mark_dirty();
            Task::none()
        }
        Message::OpenSpotifyLogin => {
            if app.spotify_client_id_input.trim().len() >= 16 {
                return update(app, Message::StartSpotifyOAuth);
            }
            app.spotify_guide_open = true;
            let _ = open_url_in_browser("https://developer.spotify.com/dashboard");
            app.notice = Some("Tarayıcıda Spotify Developer Dashboard açıldı — talimatları takip et.".to_string());
            Task::none()
        }
        Message::StartSpotifyOAuth => {
            if app.spotify_auth_busy {
                return Task::none();
            }
            let cid = app.spotify_client_id_input.trim().to_string();
            app.spotify_auth_busy = true;
            app.notice = Some("Tarayıcıda Spotify giriş sayfası açılıyor...".to_string());
            Task::perform(
                async move {
                    authenticate_spotify_pkce(&cid)
                        .await
                        .map_err(|e| format!("{e}"))
                },
                Message::SpotifyOAuthCompleted,
            )
        }
        Message::SpotifyOAuthCompleted(res) => {
            app.spotify_auth_busy = false;
            match res {
                Ok(session) => {
                    app.settings.spotify.connected = true;
                    app.settings.spotify.username = Some(session.display_name.clone());
                    app.spotify_access_token = Some(session.access_token);
                    app.spotify_user_playlists = session.playlists;
                    app.mark_dirty();
                }
                Err(err) => {
                    app.notice = Some(err);
                }
            }
            Task::none()
        }
        Message::DisconnectSpotifyPremium => {
            app.settings.spotify.connected = false;
            app.settings.spotify.username = None;
            app.spotify_access_token = None;
            app.spotify_user_playlists.clear();
            app.mark_dirty();
            Task::none()
        }
        Message::SelectPlaylist(pid) => {
            app.selected_playlist_id = pid.clone();
            app.playlist_search.clear();
            let mut tasks = Vec::new();
            if app.active_tab != NavTab::Library {
                tasks.push(update(app, Message::SelectTab(NavTab::Library)));
            }
            // If opening an Album view (`__album__:<name>`) that has < 2 tracks in local library,
            // fetch its full tracklist online (Spotify -> Deezer -> Apple Music -> YouTube Music)!
            if let Some(alb_name) = pid.as_deref().and_then(|s| s.strip_prefix("__album__:")) {
                let local_count = app
                    .tracks
                    .iter()
                    .filter(|t| t.album.trim().eq_ignore_ascii_case(alb_name))
                    .count();
                if local_count < 2 {
                    let alb_owned = alb_name.to_string();
                    let artist_hint = app
                        .tracks
                        .iter()
                        .chain(app.search_results.iter())
                        .chain(app.playback_queue.iter())
                        .find(|t| t.album.trim().eq_ignore_ascii_case(alb_name))
                        .map(|t| t.artist.clone());
                    let sp_tok = app.spotify_access_token.clone();
                    tasks.push(Task::perform(
                        async move {
                            let tracks = fetch_album_tracks_online(
                                &alb_owned,
                                artist_hint.as_deref(),
                                sp_tok.as_deref(),
                            )
                            .await
                            .unwrap_or_default();
                            Message::AlbumTracksResolved {
                                album_name: alb_owned,
                                tracks,
                            }
                        },
                        |m| m,
                    ));
                }
            }
            if tasks.is_empty() {
                Task::none()
            } else {
                Task::batch(tasks)
            }
        }
        Message::AlbumTracksResolved { album_name, tracks } => {
            if tracks.is_empty() {
                return Task::none();
            }
            let mut added = Vec::new();
            for mut tr in tracks {
                if tr.album.trim().is_empty() {
                    tr.album = album_name.clone();
                }
                if !app.tracks.iter().any(|x| x.id == tr.id) {
                    app.tracks.push(tr.clone());
                    added.push(tr);
                }
            }
            if !added.is_empty() {
                return spawn_cover_fetches(&added);
            }
            Task::none()
        }
        Message::ToggleCreatePlaylistBox => {
            app.show_create_playlist = !app.show_create_playlist;
            if app.show_create_playlist {
                app.show_spotify_import = false;
            }
            Task::none()
        }
        Message::ToggleSpotifyImportBox => {
            app.show_spotify_import = !app.show_spotify_import;
            if app.show_spotify_import {
                app.show_create_playlist = false;
            }
            Task::none()
        }
        Message::PlaylistSearchChanged(q) => {
            app.playlist_search = q;
            Task::none()
        }
        Message::PlayCurrentPlaylist => {
            let ctx: Vec<Track> = match app.selected_playlist_id.as_deref() {
                Some("__liked__") => app
                    .tracks
                    .iter()
                    .filter(|t| app.is_liked(&t.id))
                    .cloned()
                    .collect(),
                Some("__downloaded__") => {
                    app.tracks.iter().filter(|t| t.is_downloaded).cloned().collect()
                }
                Some(pid) => app
                    .playlists
                    .iter()
                    .find(|p| p.id == pid)
                    .map(|pl| {
                        pl.track_ids
                            .iter()
                            .filter_map(|tid| app.tracks.iter().find(|t| &t.id == tid).cloned())
                            .collect()
                    })
                    .unwrap_or_default(),
                None => app.tracks.clone(),
            };
            if let Some(first) = ctx.first().cloned() {
                app.playback_queue = ctx;
                rebuild_shuffle_order(app);
                return play_track_async(app, first);
            }
            Task::none()
        }
        Message::PickPlaylistCover(pid) => Task::perform(
            async move {
                let picked = rfd::AsyncFileDialog::new()
                    .set_title("Çalma Listesi Kapağı Seç")
                    .add_filter("Görseller", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
                    .await
                    .map(|h| h.path().to_string_lossy().to_string());
                (pid, picked)
            },
            |(pid, path)| Message::PlaylistCoverPicked(pid, path),
        ),
        Message::PlaylistCoverPicked(pid, Some(src_path)) => {
            let rounded = ensure_rounded_cover_sync(PathBuf::from(&src_path).as_path())
                .unwrap_or(src_path);
            if let Some(st) = &app.store {
                let _ = st.update_playlist_cover(&pid, &rounded);
            }
            if let Some(pl) = app.playlists.iter_mut().find(|p| p.id == pid) {
                pl.cover_path = Some(rounded);
            }
            Task::none()
        }
        Message::PlaylistCoverPicked(_, None) => Task::none(),
        Message::PlaylistCoverDownloaded {
            playlist_id,
            cover_path,
        } => {
            if let Some(st) = &app.store {
                let _ = st.update_playlist_cover(&playlist_id, &cover_path);
            }
            if let Some(pl) = app.playlists.iter_mut().find(|p| p.id == playlist_id) {
                pl.cover_path = Some(cover_path);
            }
            Task::none()
        }
        Message::NewPlaylistNameChanged(v) => {
            app.new_playlist_name = v;
            Task::none()
        }
        Message::CreatePlaylist => {
            let name = app.new_playlist_name.trim().to_string();
            if name.is_empty() {
                return Task::none();
            }
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            let pl = Playlist {
                id: format!("pl:{now_ms}"),
                name: name.clone(),
                description: "Özel çalma listesi".to_string(),
                track_ids: Vec::new(),
                cover_path: None,
            };
            if let Some(st) = app.store.as_mut() {
                let _ = st.upsert_playlist(&pl);
            }
            app.selected_playlist_id = Some(pl.id.clone());
            app.playlists.insert(0, pl);
            app.new_playlist_name.clear();
            app.show_create_playlist = false;
            app.mark_dirty();
            Task::none()
        }
        Message::DeletePlaylist(pid) => {
            if let Some(st) = &app.store {
                let _ = st.delete_playlist(&pid);
            }
            app.playlists.retain(|p| p.id != pid);
            if app.selected_playlist_id.as_deref() == Some(pid.as_str()) {
                app.selected_playlist_id = None;
            }
            app.mark_dirty();
            Task::none()
        }
        Message::OpenPlaylistPicker(track) => {
            app.playlist_picker_track = Some(track);
            Task::none()
        }
        Message::ClosePlaylistPicker => {
            app.playlist_picker_track = None;
            Task::none()
        }
        Message::AddTrackToSpecificPlaylist { playlist_id, track } => {
            if !app.tracks.iter().any(|t| t.id == track.id) {
                app.tracks.push(track.clone());
            }
            if let Some(st) = app.store.as_mut() {
                let _ = st.upsert_tracks(&[track.clone()]);
            }
            if let Some(pl) = app.playlists.iter_mut().find(|p| p.id == playlist_id) {
                if !pl.track_ids.contains(&track.id) {
                    pl.track_ids.push(track.id);
                    let cloned = pl.clone();
                    if let Some(st) = app.store.as_mut() {
                        let _ = st.upsert_playlist(&cloned);
                    }
                }
            }
            app.playlist_picker_track = None;
            app.mark_dirty();
            Task::none()
        }
        Message::RemoveTrackFromPlaylist {
            playlist_id,
            track_id,
        } => {
            if let Some(pl) = app.playlists.iter_mut().find(|p| p.id == playlist_id) {
                pl.track_ids.retain(|id| id != &track_id);
                let cloned = pl.clone();
                if let Some(st) = app.store.as_mut() {
                    let _ = st.upsert_playlist(&cloned);
                }
                app.mark_dirty();
            }
            Task::none()
        }
        Message::AddTrackToPlaylist(track_id) => {
            if let Some(tr) = app
                .tracks
                .iter()
                .chain(app.recommended_tracks.iter())
                .chain(app.discover_tracks.iter())
                .chain(app.search_results.iter())
                .find(|t| t.id == track_id)
                .cloned()
            {
                app.playlist_picker_track = Some(tr);
            }
            Task::none()
        }
        Message::ClearListeningHistory => {
            if let Some(st) = &app.store {
                let _ = st.clear_history();
            }
            Task::none()
        }
        // Lyrics Side Panel, Fullscreen Lyrics (0ms-hitch GPU transition!), Visualizer & Translation
        Message::ToggleLyricsPanel => {
            app.settings.lyrics_panel_open = !app.settings.lyrics_panel_open;
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleFullscreenLyrics => {
            app.fullscreen_lyrics = !app.fullscreen_lyrics;
            app.springs
                .fullscreen_fade
                .set_target(if app.fullscreen_lyrics { 1.0 } else { 0.0 });
            Task::none()
        }
        Message::CycleFsVizMode => {
            app.fs_viz_mode = (app.fs_viz_mode + 1) % 4;
            app.settings.fullscreen_visualizer_mode = app.fs_viz_mode as u8;
            app.mark_dirty();
            app.springs.press_pulse.impulse(5.0);
            Task::none()
        }
        Message::CycleFsEffectStrength => {
            let steps = [0.65_f32, 1.0, 1.45, 2.0, 2.6];
            let cur = app.settings.fullscreen_effect_strength;
            let next = steps
                .iter()
                .copied()
                .find(|&s| s > cur + 0.08)
                .unwrap_or(steps[0]);
            app.settings.fullscreen_effect_strength = next;
            app.mark_dirty();
            app.springs.press_pulse.impulse(5.0);
            Task::none()
        }
        Message::ToggleFullscreenSyncPanel => {
            app.fullscreen_sync_open = !app.fullscreen_sync_open;
            Task::none()
        }
        Message::NudgeTrackLyricsOffset(delta_ms) => {
            if let Some(tid) = app.current_track().map(|t| t.id.clone()) {
                let entry = app
                    .settings
                    .lyrics_track_offsets_ms
                    .entry(tid)
                    .or_insert(0);
                *entry = (*entry + delta_ms).clamp(-10_000, 10_000);
                app.mark_dirty();
            } else {
                app.settings.lyrics_offset_ms =
                    (app.settings.lyrics_offset_ms + delta_ms).clamp(-10_000, 10_000);
                app.mark_dirty();
            }
            let eff_ms = (app.effective_lyric_time_sec() * 1000.0) as u64;
            app.active_lyric_index = active_line_at(&app.lyrics, eff_ms).map(|(i, _)| i);
            Task::none()
        }
        Message::ResetTrackLyricsOffset => {
            if let Some(tid) = app.current_track().map(|t| t.id.clone()) {
                app.settings.lyrics_track_offsets_ms.remove(&tid);
                app.mark_dirty();
            }
            let eff_ms = (app.effective_lyric_time_sec() * 1000.0) as u64;
            app.active_lyric_index = active_line_at(&app.lyrics, eff_ms).map(|(i, _)| i);
            Task::none()
        }
        Message::SetBetterLyricsApiKey(key) => {
            app.settings.better_lyrics_api_key = key;
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleFullscreenEditor => {
            app.fullscreen_editor_open = !app.fullscreen_editor_open;
            Task::none()
        }
        Message::SetFullscreenCoverSize(sz) => {
            app.fullscreen_cover_size = sz.clamp(200.0, 440.0);
            Task::none()
        }
        Message::LyricsFetched { track_id, lines } => {
            if app.current_track().is_some_and(|t| t.id == track_id) {
                app.lyrics_loading = false;
                app.lyrics_rate = song_rate(&lines);
                app.lyric_focus = vec![0.0; lines.len()];
                app.lyrics = lines;
                app.translated_lyrics.clear();
                // Trigger soft blur/fade reveal when lyrics arrive!
                if !app.lyrics.is_empty() {
                    app.springs.lyrics_reveal.value = 0.0;
                    app.springs.lyrics_reveal.velocity = 0.0;
                    app.springs.lyrics_reveal.set_target(1.0);
                }
                let eff_ms = (app.effective_lyric_time_sec() * 1000.0) as u64;
                app.active_lyric_index = active_line_at(&app.lyrics, eff_ms).map(|(i, _)| i);
                if app.settings.lyrics_translate_enabled && !app.lyrics.is_empty() {
                    return spawn_lyrics_translation(app);
                }
            }
            Task::none()
        }
        Message::ToggleLyricsTranslate => {
            app.settings.lyrics_translate_enabled = !app.settings.lyrics_translate_enabled;
            app.mark_dirty();
            if app.settings.lyrics_translate_enabled {
                return spawn_lyrics_translation(app);
            }
            Task::none()
        }
        Message::SelectLyricsTranslateLang(lang) => {
            app.settings.lyrics_translate_lang = lang.code().to_string();
            app.settings.lyrics_translate_enabled = true;
            app.translated_lyrics.clear();
            app.mark_dirty();
            spawn_lyrics_translation(app)
        }
        Message::LyricsTranslated {
            track_id,
            lang,
            translated,
        } => {
            app.translating_lyrics = false;
            if app.current_track().is_some_and(|t| t.id == track_id)
                && app.settings.lyrics_translate_lang == lang
                && let Ok(lines) = translated
            {
                app.translated_lyrics = lines;
            }
            Task::none()
        }
        Message::SelectLyricsFont(choice) => {
            app.theme_cfg.lyrics_font = choice;
            app.mark_dirty();
            Task::none()
        }
        Message::CycleLyricsFont => {
            app.theme_cfg.lyrics_font = match app.theme_cfg.lyrics_font {
                FontChoice::Outfit => FontChoice::Fredoka,
                FontChoice::Fredoka => FontChoice::RoundedMplus,
                FontChoice::RoundedMplus => FontChoice::SerifEditorial,
                FontChoice::SerifEditorial => FontChoice::MonoTechnical,
                _ => FontChoice::Outfit,
            };
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleLyricsBlur(v) => {
            app.settings.lyrics_blur_inactive = v;
            app.mark_dirty();
            Task::none()
        }
        Message::SetLyricsOffset(ms) => {
            app.settings.lyrics_offset_ms = ms.clamp(-2000, 2000);
            app.mark_dirty();
            Task::none()
        }
        // Theme, Dynamic Color & Custom Optics
        Message::SetThemeStyle(style) => {
            app.theme_cfg.apply_surface_style(style);
            app.springs.press_pulse.impulse(8.0);
            apply_theme_targets(app);
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleColorMode => {
            app.theme_cfg.color_mode = match app.theme_cfg.color_mode {
                ColorMode::Dark => ColorMode::Light,
                ColorMode::Light => ColorMode::Dark,
            };
            apply_theme_targets(app);
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleDynamicColor(enabled) => {
            app.theme_cfg.dynamic_color_mode = enabled;
            if enabled
                && let Some(path) = app.current_track().and_then(|t| t.cover_path.as_ref())
            {
                app.dynamic_seed_hex = extract_dominant_color_hex(PathBuf::from(path).as_path());
            }
            apply_theme_targets(app);
            app.mark_dirty();
            Task::none()
        }
        Message::TogglePrismBorder(enabled) => {
            app.theme_cfg.prism_border = enabled;
            app.theme_cfg.glass_dispersion = if enabled { 0.65 } else { 0.0 };
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleSakuraPetals(v) => {
            app.theme_cfg.sakura_petals = v;
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleWaterfall(v) => {
            app.theme_cfg.waterfall_transitions = v;
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleSmoothScroll(v) => {
            app.theme_cfg.smooth_scrolling = v;
            app.mark_dirty();
            Task::none()
        }
        Message::SetGlassRefraction(v) => {
            app.theme_cfg.glass_refraction = v.clamp(0.0, 1.0);
            if app.theme_cfg.style == ThemeStyle::Material3 && v > 0.05 {
                app.theme_cfg.style = ThemeStyle::Custom;
            }
            apply_theme_targets(app);
            app.mark_dirty();
            Task::none()
        }
        Message::SetGlassRimGlow(v) => {
            app.theme_cfg.glass_rim_glow = v.clamp(0.0, 1.0);
            app.mark_dirty();
            Task::none()
        }
        Message::SetGlassOpacity(v) => {
            app.theme_cfg.glass_opacity = v.clamp(0.10, 0.96);
            apply_theme_targets(app);
            app.mark_dirty();
            Task::none()
        }
        Message::SetBorderWidth(v) => {
            app.theme_cfg.border_width = v.clamp(0.0, 2.5);
            app.mark_dirty();
            Task::none()
        }
        Message::SetCornerRadius(v) => {
            app.theme_cfg.corner_radius = v.clamp(4.0, 30.0);
            app.mark_dirty();
            Task::none()
        }
        Message::SetAnimationIntensity(v) => {
            app.theme_cfg.animation_intensity = v.clamp(0.4, 1.6);
            app.springs.press_pulse.impulse(6.0);
            app.mark_dirty();
            Task::none()
        }
        Message::SelectPalette(idx) => {
            app.theme_cfg.palette_index = idx;
            app.theme_cfg.use_custom_palette = false;
            app.theme_cfg.dynamic_color_mode = false;
            app.springs.press_pulse.impulse(6.0);
            apply_theme_targets(app);
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleCustomPalette(enabled) => {
            app.theme_cfg.use_custom_palette = enabled;
            if enabled {
                app.theme_cfg.dynamic_color_mode = false;
            }
            apply_theme_targets(app);
            app.mark_dirty();
            Task::none()
        }
        Message::CustomPrimaryChanged(hex) => {
            app.theme_cfg.custom_palette.primary_hex = hex;
            app.theme_cfg.use_custom_palette = true;
            apply_theme_targets(app);
            app.mark_dirty();
            Task::none()
        }
        Message::CustomSecondaryChanged(hex) => {
            app.theme_cfg.custom_palette.secondary_hex = hex;
            app.theme_cfg.use_custom_palette = true;
            apply_theme_targets(app);
            app.mark_dirty();
            Task::none()
        }
        Message::CustomTertiaryChanged(hex) => {
            app.theme_cfg.custom_palette.tertiary_hex = hex;
            app.theme_cfg.use_custom_palette = true;
            apply_theme_targets(app);
            app.mark_dirty();
            Task::none()
        }
        Message::CustomBackgroundChanged(hex) => {
            app.theme_cfg.custom_palette.background_hex = hex;
            app.theme_cfg.use_custom_palette = true;
            apply_theme_targets(app);
            app.mark_dirty();
            Task::none()
        }
        Message::CustomSurfaceChanged(hex) => {
            app.theme_cfg.custom_palette.surface_hex = hex;
            app.theme_cfg.use_custom_palette = true;
            apply_theme_targets(app);
            app.mark_dirty();
            Task::none()
        }
        Message::SetBlurLayout(layout) => {
            app.theme_cfg.blur_layout = layout;
            app.springs.press_pulse.impulse(6.0);
            app.mark_dirty();
            Task::none()
        }
        Message::SetBlur(v) => {
            app.theme_cfg.blur_intensity = v.clamp(0.0, 1.0);
            app.mark_dirty();
            Task::none()
        }
        Message::SetDarkness(v) => {
            app.theme_cfg.darkness = v.clamp(0.0, 0.92);
            app.mark_dirty();
            Task::none()
        }
        Message::SetBlurAnchorX(v) => {
            app.theme_cfg.blur_anchor_x = v.clamp(0.0, 1.0);
            app.theme_cfg.blur_layout = BlurLayout::CustomAnchor;
            app.mark_dirty();
            Task::none()
        }
        Message::SetBlurAnchorY(v) => {
            app.theme_cfg.blur_anchor_y = v.clamp(0.0, 1.0);
            app.theme_cfg.blur_layout = BlurLayout::CustomAnchor;
            app.mark_dirty();
            Task::none()
        }
        Message::SetBlurSpread(v) => {
            app.theme_cfg.blur_spread = v.clamp(0.15, 1.0);
            app.mark_dirty();
            Task::none()
        }
        Message::SetBlurMotionSpeed(v) => {
            app.theme_cfg.blur_motion_speed = v.clamp(0.0, 2.0);
            app.mark_dirty();
            Task::none()
        }
        Message::SetMusicReactivity(v) => {
            app.theme_cfg.music_reactivity = v.clamp(0.0, 1.5);
            app.mark_dirty();
            Task::none()
        }
        Message::PickBackgroundImage => Task::perform(
            async {
                rfd::AsyncFileDialog::new()
                    .set_title("Arka Plan Görseli Seç")
                    .add_filter("Görseller", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
                    .await
                    .map(|h| h.path().to_string_lossy().to_string())
            },
            Message::BackgroundImagePicked,
        ),
        Message::BackgroundImagePicked(Some(path)) => {
            app.wallpaper_version += 1;
            match load_wallpaper_texture(PathBuf::from(&path).as_path(), app.wallpaper_version) {
                Ok(tex) => {
                    app.wallpaper = Some(tex);
                    app.theme_cfg.background = BackgroundSource::CustomImage(path);
                    app.mark_dirty();
                }
                Err(err) => app.notice = Some(err),
            }
            Task::none()
        }
        Message::BackgroundImagePicked(None) => Task::none(),
        Message::ClearBackgroundImage => {
            app.wallpaper = None;
            app.theme_cfg.background = BackgroundSource::DynamicCover;
            app.mark_dirty();
            Task::none()
        }
        Message::SelectFont(choice) => {
            app.theme_cfg.font = choice;
            app.mark_dirty();
            Task::none()
        }
        Message::PickCustomFont => Task::perform(
            async {
                rfd::AsyncFileDialog::new()
                    .set_title("Yazı Tipi Dosyası Seç")
                    .add_filter("Font", &["ttf", "otf"])
                    .pick_file()
                    .await
                    .map(|h| h.path().to_string_lossy().to_string())
            },
            Message::CustomFontPicked,
        ),
        Message::CustomFontPicked(Some(path)) => {
            let p = PathBuf::from(&path);
            let family = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("CustomFont")
                .to_string();
            match std::fs::read(&p) {
                Ok(bytes) => {
                    app.theme_cfg.font = FontChoice::CustomFile {
                        path,
                        family_name: family,
                    };
                    app.mark_dirty();
                    iced::font::load(bytes).map(Message::FontLoaded)
                }
                Err(err) => {
                    app.notice = Some(format!("Font okunamadı: {err}"));
                    Task::none()
                }
            }
        }
        Message::CustomFontPicked(None) => Task::none(),
        Message::FontLoaded(_) => Task::none(),
        Message::ExportThemeToml => {
            let out_dir = LumifyStore::default_data_dir().join("themes");
            let _ = std::fs::create_dir_all(&out_dir);
            let out_path = out_dir.join("lumify-theme.toml");
            match app
                .theme_cfg
                .to_toml()
                .and_then(|s| Ok(std::fs::write(&out_path, s)?))
            {
                Ok(()) => app.notice = Some(format!("Tema kaydedildi: {}", out_path.display())),
                Err(err) => app.notice = Some(format!("{err}")),
            }
            Task::none()
        }
        Message::SetPerformanceMode(mode) => {
            app.settings.performance_mode = mode;
            if mode.is_lite() {
                app.wallpaper = None;
                app.springs.glass_mix.set_target(0.0);
            } else {
                apply_theme_targets(app);
            }
            app.pending_restart_for_mode = mode.is_lite() != app.is_lite_runtime;
            app.persist_all();
            Task::none()
        }
        Message::RelaunchForRenderer => {
            app.flush_dirty(true);
            app.persist_all();
            if let Ok(exe) = std::env::current_exe() {
                let mut cmd = std::process::Command::new(exe);
                if app.settings.performance_mode.is_lite() {
                    cmd.arg("--lite").env("ICED_BACKEND", "tiny-skia");
                } else {
                    // Crucial fix: strip ICED_BACKEND so Full Mode ALWAYS starts on GPU!
                    cmd.arg("--full").env_remove("ICED_BACKEND");
                }
                if cmd.spawn().is_ok() {
                    return iced::exit();
                }
            }
            Task::none()
        }
        Message::ToggleDiscordEnabled(v) => {
            app.settings.discord.enabled = v;
            app.discord.update_config(app.settings.discord.clone());
            app.mark_dirty();
            Task::none()
        }
        Message::ToggleDiscordLyrics(v) => {
            app.settings.discord.show_live_lyrics = v;
            app.discord.update_config(app.settings.discord.clone());
            app.mark_dirty();
            Task::none()
        }
        Message::DiscordClientIdChanged(v) => {
            app.discord_client_id_input = v.clone();
            app.settings.discord.client_id = v.trim().to_string();
            app.discord.update_config(app.settings.discord.clone());
            app.last_discord_key = (None, None, false);
            app.mark_dirty();
            Task::none()
        }
        Message::OpenDiscordDevPortal => {
            let _ = open_url_in_browser("https://discord.com/developers/applications");
            app.notice = Some("Tarayıcıda Discord Developer Portal açıldı — 'New Application' ile 'Lumify' oluşturup Application ID'yi yapıştır.".to_string());
            Task::none()
        }
        Message::CheckForUpdates => {
            app.checking_updates = true;
            let repo = app.settings.updater.github_repo.clone();
            let ver = env!("CARGO_PKG_VERSION").to_string();
            Task::perform(
                async move {
                    lumify_updater::check_for_updates(&repo, &ver)
                        .await
                        .map_err(|e| format!("{e}"))
                },
                Message::UpdateCheckFinished,
            )
        }
        Message::UpdateCheckFinished(res) => {
            app.checking_updates = false;
            match res {
                Ok(Some(info)) => {
                    if info.is_newer {
                        app.update_status_text = Some(format!(
                            "{}: {}",
                            app.l("Yeni sürüm mevcut", "Update available"),
                            info.tag_name
                        ));
                    } else {
                        app.update_status_text = Some(
                            app.l("Lumify en güncel sürümde!", "Lumify is up to date!")
                                .to_string(),
                        );
                    }
                    app.latest_release = Some(info);
                }
                Ok(None) => {
                    app.update_status_text = Some(
                        app.l("Lumify en güncel sürümde!", "Lumify is up to date!")
                            .to_string(),
                    );
                }
                Err(err) => {
                    app.update_status_text = Some(err);
                }
            }
            Task::none()
        }
        Message::OpenUpdateModal => {
            app.update_modal_open = true;
            app.springs.update_modal_fade.set_target(1.0);
            if !app.is_lite_effective() {
                return window::latest().then(|opt| match opt {
                    Some(id) => window::screenshot(id).map(Message::EasterBackdropCaptured),
                    None => Task::none(),
                });
            }
            Task::none()
        }
        Message::CloseUpdateModal => {
            app.update_modal_open = false;
            app.springs.update_modal_fade.set_target(0.0);
            Task::none()
        }
        Message::ToggleMiniPlayer => {
            app.mini_player_mode = !app.mini_player_mode;
            if app.mini_player_mode {
                app.fullscreen_lyrics = false;
                app.springs.fullscreen_fade.set_target(0.0);
            }
            let mini = app.mini_player_mode;
            window::latest().then(move |opt| match opt {
                Some(id) => {
                    if mini {
                        Task::batch([
                            window::set_min_size(id, Some(iced::Size::new(340.0, 120.0))),
                            window::resize(id, iced::Size::new(400.0, 138.0)),
                            window::set_level(id, window::Level::AlwaysOnTop),
                        ])
                    } else {
                        Task::batch([
                            window::set_level(id, window::Level::Normal),
                            window::set_min_size(id, Some(iced::Size::new(920.0, 620.0))),
                            window::resize(id, iced::Size::new(1340.0, 840.0)),
                        ])
                    }
                }
                None => Task::none(),
            })
        }
        Message::OpenProfileModal => {
            app.profile_modal_open = true;
            app.profile_username_input = app.settings.profile.username.clone();
            app.profile_display_input = app.settings.profile.display_name.clone();
            app.profile_status_msg = None;
            app.springs.profile_modal_fade.set_target(1.0);
            if !app.is_lite_effective() {
                return window::latest().then(|opt| match opt {
                    Some(id) => window::screenshot(id).map(Message::EasterBackdropCaptured),
                    None => Task::none(),
                });
            }
            Task::none()
        }
        Message::CloseProfileModal => {
            app.profile_modal_open = false;
            app.springs.profile_modal_fade.set_target(0.0);
            Task::none()
        }
        Message::ProfileUsernameChanged(v) => {
            app.profile_username_input = v;
            Task::none()
        }
        Message::ProfileDisplayNameChanged(v) => {
            app.profile_display_input = v;
            Task::none()
        }
        Message::SaveProfileDetails => {
            match validate_username(&app.profile_username_input) {
                Ok(clean_user) => {
                    let clean_display: String =
                        app.profile_display_input.trim().chars().take(40).collect();
                    app.settings.profile.username = clean_user.clone();
                    app.settings.profile.display_name = clean_display.clone();
                    app.profile_username_input = clean_user.clone();
                    app.mark_dirty();
                    if app.settings.profile.signed_in
                        && let (Some(uid), Some(tok)) = (
                            app.settings.profile.user_id.clone(),
                            app.settings.profile.access_token.clone(),
                        )
                    {
                        let (sb_url, sb_key) = effective_supabase_config(
                            &app.settings.supabase_url,
                            &app.settings.supabase_anon_key,
                        );
                        let av_url = app.settings.profile.avatar_url.clone();
                        app.profile_status_msg = Some(
                            app.l("Profil buluta kaydediliyor...", "Saving profile to cloud...")
                                .to_string(),
                        );
                        return Task::perform(
                            async move {
                                upsert_cloud_profile(
                                    &sb_url,
                                    &sb_key,
                                    &tok,
                                    &uid,
                                    &clean_user,
                                    &clean_display,
                                    av_url.as_deref(),
                                )
                                .await
                                .map_err(|e| format!("{e}"))
                            },
                            Message::CloudProfileSaved,
                        );
                    }
                    app.profile_status_msg = Some(
                        app.l("Profil yerel olarak kaydedildi!", "Profile saved locally!")
                            .to_string(),
                    );
                }
                Err(e) => {
                    app.profile_status_msg = Some(format!("{e}"));
                }
            }
            Task::none()
        }
        Message::CloudProfileSaved(Ok(())) => {
            app.profile_status_msg = Some(
                app.l(
                    "Profil buluta güvenle kaydedildi!",
                    "Profile saved securely to cloud!",
                )
                .to_string(),
            );
            Task::none()
        }
        Message::CloudProfileSaved(Err(err)) => {
            app.profile_status_msg = Some(err);
            Task::none()
        }
        Message::PickProfileAvatar => Task::perform(
            async {
                rfd::AsyncFileDialog::new()
                    .set_title("Profil Fotoğrafı Seç (Maks. 2 MB)")
                    .add_filter("Görsel", &["png", "jpg", "jpeg", "webp"])
                    .pick_file()
                    .await
                    .map(|f| f.path().to_path_buf())
            },
            Message::ProfileAvatarPicked,
        ),
        Message::ProfileAvatarPicked(Some(src)) => {
            let prof_dir = LumifyStore::default_data_dir().join("profile");
            match validate_and_stage_avatar(&src, &prof_dir) {
                Ok(staged) => {
                    app.settings.profile.avatar_path =
                        Some(staged.to_string_lossy().to_string());
                    app.mark_dirty();
                    if app.settings.profile.signed_in
                        && let (Some(uid), Some(tok)) = (
                            app.settings.profile.user_id.clone(),
                            app.settings.profile.access_token.clone(),
                        )
                    {
                        let (sb_url, sb_key) = effective_supabase_config(
                            &app.settings.supabase_url,
                            &app.settings.supabase_anon_key,
                        );
                        let uname = app.settings.profile.username.clone();
                        let dname = app.settings.profile.display_name.clone();
                        app.profile_status_msg = Some(
                            app.l(
                                "Fotoğraf buluta yükleniyor (2 MB doğrulandı)...",
                                "Uploading photo to cloud (2 MB verified)...",
                            )
                            .to_string(),
                        );
                        return Task::perform(
                            async move {
                                let pub_url = upload_profile_avatar(
                                    &sb_url, &sb_key, &tok, &uid, &staged,
                                )
                                .await
                                .map_err(|e| format!("{e}"))?;
                                if !uname.is_empty() {
                                    let _ = upsert_cloud_profile(
                                        &sb_url,
                                        &sb_key,
                                        &tok,
                                        &uid,
                                        &uname,
                                        &dname,
                                        Some(&pub_url),
                                    )
                                    .await;
                                }
                                Ok(pub_url)
                            },
                            Message::CloudAvatarUploaded,
                        );
                    }
                    app.profile_status_msg = Some(
                        app.l(
                            "Profil fotoğrafı güncellendi (2 MB güvenlik kontrolünden geçti).",
                            "Profile photo updated (passed 2 MB security check).",
                        )
                        .to_string(),
                    );
                }
                Err(e) => {
                    app.profile_status_msg = Some(format!("{e}"));
                }
            }
            Task::none()
        }
        Message::ProfileAvatarPicked(None) => Task::none(),
        Message::CloudAvatarUploaded(Ok(pub_url)) => {
            app.settings.profile.avatar_url = Some(pub_url);
            app.profile_status_msg = Some(
                app.l(
                    "Profil fotoğrafı tüm cihazların için buluta yüklendi!",
                    "Profile photo uploaded to cloud for all your devices!",
                )
                .to_string(),
            );
            app.mark_dirty();
            Task::none()
        }
        Message::CloudAvatarUploaded(Err(err)) => {
            app.profile_status_msg = Some(err);
            Task::none()
        }
        Message::SignInSupabase(provider) => {
            if app.supabase_auth_busy {
                return Task::none();
            }
            app.supabase_auth_busy = true;
            app.profile_status_msg = Some(
                app.l(
                    "Tarayıcıda güvenli giriş ekranı açıldı, onay bekleniyor...",
                    "Secure sign-in opened in your browser, waiting for confirmation...",
                )
                .to_string(),
            );
            let (sb_url, sb_key) = effective_supabase_config(
                &app.settings.supabase_url,
                &app.settings.supabase_anon_key,
            );
            let local_u = app.settings.profile.username.clone();
            let local_d = app.settings.profile.display_name.clone();
            let prof_dir = LumifyStore::default_data_dir().join("profile");
            Task::perform(
                async move {
                    let res = authenticate_supabase_oauth(
                        &sb_url, &sb_key, &provider, &local_u, &local_d,
                    )
                    .await
                    .map_err(|e| format!("{e}"))?;
                    let cached_av = if let Some(av_url) = res.avatar_url.as_deref() {
                        download_and_stage_remote_avatar(av_url, &prof_dir)
                            .await
                            .ok()
                    } else {
                        None
                    };
                    Ok((res, cached_av))
                },
                Message::SupabaseAuthFinished,
            )
        }
        Message::SupabaseAuthFinished(Ok((res, cached_avatar))) => {
            app.supabase_auth_busy = false;
            app.settings.profile.signed_in = true;
            app.settings.profile.user_id = Some(res.user_id);
            app.settings.profile.email = res.email;
            app.settings.profile.access_token = Some(res.access_token);
            app.settings.profile.refresh_token = res.refresh_token;
            app.settings.profile.token_expires_at = res.expires_at;
            app.settings.profile.username = res.username.clone();
            app.settings.profile.display_name = res.display_name.clone();
            app.settings.profile.auth_provider = Some(res.provider);
            if let Some(av_url) = res.avatar_url {
                app.settings.profile.avatar_url = Some(av_url);
            }
            if let Some(local_av) = cached_avatar {
                app.settings.profile.avatar_path = Some(local_av.to_string_lossy().to_string());
            }
            app.profile_username_input = res.username;
            app.profile_display_input = res.display_name;
            app.profile_status_msg = Some(
                app.l(
                    "Giriş başarılı! Kitaplığın bulutla eşitleniyor...",
                    "Signed in! Syncing your library with cloud...",
                )
                .to_string(),
            );
            app.persist_all();
            let mut after = vec![update(app, Message::SyncCloudNow)];
            if let Some(pending) = app.pending_deeplink.take() {
                after.push(Task::done(Message::HandleDeepLink(pending)));
            }
            Task::batch(after)
        }
        Message::SupabaseAuthFinished(Err(err)) => {
            app.supabase_auth_busy = false;
            app.profile_status_msg = Some(err);
            Task::none()
        }
        Message::SyncCloudNow => {
            if app.cloud_sync_busy || !app.settings.profile.signed_in {
                return Task::none();
            }
            let Some(uid) = app.settings.profile.user_id.clone() else {
                return Task::none();
            };
            let access_tok = app
                .settings
                .profile
                .access_token
                .clone()
                .unwrap_or_default();
            let refresh_tok = app.settings.profile.refresh_token.clone();
            let expires_at = app.settings.profile.token_expires_at;
            let (sb_url, sb_key) = effective_supabase_config(
                &app.settings.supabase_url,
                &app.settings.supabase_anon_key,
            );
            app.cloud_sync_busy = true;
            Task::perform(
                async move {
                    let (fresh_at, fresh_rt, new_exp) = ensure_fresh_session(
                        &sb_url,
                        &sb_key,
                        &access_tok,
                        refresh_tok.as_deref(),
                        expires_at,
                    )
                    .await
                    .map_err(|e| format!("{e}"))?;
                    let remote_payload =
                        pull_cloud_sync_state(&sb_url, &sb_key, &fresh_at, &uid)
                            .await
                            .map_err(|e| format!("{e}"))?;
                    Ok(CloudSyncOutcome {
                        access_token: fresh_at,
                        refresh_token: fresh_rt,
                        expires_at: new_exp,
                        remote_payload,
                    })
                },
                Message::CloudSyncPulled,
            )
        }
        Message::CloudSyncPulled(Ok(outcome)) => {
            app.settings.profile.access_token = Some(outcome.access_token);
            if outcome.refresh_token.is_some() {
                app.settings.profile.refresh_token = outcome.refresh_token;
            }
            app.settings.profile.token_expires_at = outcome.expires_at;

            let mut newly_added_tracks: Vec<Track> = Vec::new();
            if let Some(remote) = outcome.remote_payload {
                let (merged_likes, merged_pls, new_tracks, merged_offsets) = merge_sync_payload(
                    &app.liked_ids,
                    &app.playlists,
                    &app.tracks,
                    &app.settings.lyrics_track_offsets_ms,
                    &remote,
                );
                app.liked_ids = merged_likes.clone();
                app.playlists = merged_pls.clone();
                app.settings.lyrics_track_offsets_ms = merged_offsets;
                if !new_tracks.is_empty() {
                    if let Some(store) = app.store.as_mut() {
                        let _ = store.upsert_tracks_preserving_local(&new_tracks);
                    }
                    for t in &new_tracks {
                        app.tracks.push(t.clone());
                    }
                    newly_added_tracks = new_tracks;
                }
                if let Some(store) = app.store.as_mut() {
                    for lid in &merged_likes {
                        let _ = store.ensure_liked(lid);
                    }
                    for pl in &merged_pls {
                        let _ = store.upsert_playlist(pl);
                    }
                    if !remote.wrapped_rollups.is_empty() {
                        let _ = store.save_remote_wrapped_rollups(&remote.wrapped_rollups);
                    }
                }
                refresh_wrapped_stats(app);
            }
            app.persist_all();
            let mut tasks = vec![spawn_cloud_push(app)];
            if !newly_added_tracks.is_empty() {
                tasks.push(spawn_cover_fetches(&newly_added_tracks));
            }
            Task::batch(tasks)
        }
        Message::CloudSyncPulled(Err(err)) => {
            app.cloud_sync_busy = false;
            if app.profile_modal_open {
                app.profile_status_msg = Some(err);
            }
            Task::none()
        }
        Message::CloudSyncPushed(Ok(())) => {
            app.cloud_sync_busy = false;
            app.cloud_sync_dirty_since = None;
            let now_label = format!("UTC {}", chrono_like_hm());
            app.settings.profile.last_synced_at = Some(now_label);
            if app.profile_modal_open {
                app.profile_status_msg = Some(
                    app.l(
                        "Bulut senkronizasyonu tamamlandı! (PC ↔ Android hazır)",
                        "Cloud sync complete! (PC ↔ Android ready)",
                    )
                    .to_string(),
                );
            }
            app.persist_all();
            Task::none()
        }
        Message::CloudSyncPushed(Err(err)) => {
            app.cloud_sync_busy = false;
            if app.profile_modal_open {
                app.profile_status_msg = Some(err);
            }
            Task::none()
        }
        Message::SignOutProfile => {
            let old_tok = app.settings.profile.access_token.take();
            let (sb_url, sb_key) = effective_supabase_config(
                &app.settings.supabase_url,
                &app.settings.supabase_anon_key,
            );
            app.settings.profile.signed_in = false;
            app.settings.profile.user_id = None;
            app.settings.profile.email = None;
            app.settings.profile.refresh_token = None;
            app.settings.profile.token_expires_at = 0;
            app.settings.profile.auth_provider = None;
            app.settings.profile.last_synced_at = None;
            app.cloud_sync_busy = false;
            app.cloud_sync_dirty_since = None;
            app.profile_status_msg = Some(
                app.l(
                    "Oturum kapatıldı (yerel müziklerin güvende).",
                    "Signed out (your local library is safe).",
                )
                .to_string(),
            );
            app.persist_all();
            if let Some(tok) = old_tok {
                return Task::perform(
                    async move {
                        sign_out_supabase(&sb_url, &sb_key, &tok).await;
                    },
                    |_| Message::NoOp,
                );
            }
            Task::none()
        }
        Message::OpenJamBlendModal(tab) => {
            app.jam_modal_open = true;
            app.jam_modal_tab = tab.min(1);
            app.jam_status_msg = None;
            app.springs.jam_modal_fade.set_target(1.0);
            if !app.is_lite_effective() {
                return window::latest().then(|opt| match opt {
                    Some(id) => window::screenshot(id).map(Message::EasterBackdropCaptured),
                    None => Task::none(),
                });
            }
            Task::none()
        }
        Message::CloseJamBlendModal => {
            app.jam_modal_open = false;
            app.springs.jam_modal_fade.set_target(0.0);
            Task::none()
        }
        Message::SelectJamBlendTab(tab) => {
            app.jam_modal_tab = tab.min(1);
            app.jam_status_msg = None;
            Task::none()
        }
        Message::JamJoinInputChanged(v) => {
            app.jam_join_input = v;
            Task::none()
        }
        Message::BlendJoinInputChanged(v) => {
            app.blend_join_input = v;
            Task::none()
        }
        Message::StartJamSession => {
            if app.jam_busy {
                return Task::none();
            }
            if !app.settings.profile.signed_in {
                app.jam_status_msg = Some(
                    app.l(
                        "Jam başlatmak için önce Profil'den Google veya Discord ile giriş yap!",
                        "Sign in with Google or Discord in Profile first to start a Jam!",
                    )
                    .to_string(),
                );
                return Task::none();
            }
            let Some(uid) = app.settings.profile.user_id.clone() else {
                return Task::none();
            };
            let host_name = if !app.settings.profile.display_name.is_empty() {
                app.settings.profile.display_name.clone()
            } else {
                app.settings.profile.username.clone()
            };
            let (sb_url, sb_key) = effective_supabase_config(
                &app.settings.supabase_url,
                &app.settings.supabase_anon_key,
            );
            let access_tok = app
                .settings
                .profile
                .access_token
                .clone()
                .unwrap_or_default();
            let refresh_tok = app.settings.profile.refresh_token.clone();
            let expires_at = app.settings.profile.token_expires_at;
            let tr = app.current_track().cloned();
            let pos = app.position_ms;
            let playing = app.playback_status == PlaybackStatus::Playing;
            app.jam_busy = true;
            app.jam_status_msg = Some(app.l("Jam odası açılıyor...", "Starting Jam room...").to_string());
            Task::perform(
                async move {
                    let (tok, _, _) = ensure_fresh_session(
                        &sb_url,
                        &sb_key,
                        &access_tok,
                        refresh_tok.as_deref(),
                        expires_at,
                    )
                    .await
                    .map_err(|e| format!("{e}"))?;
                    create_jam_session(
                        &sb_url,
                        &sb_key,
                        &tok,
                        &uid,
                        &host_name,
                        tr.as_ref(),
                        pos,
                        playing,
                    )
                    .await
                    .map_err(|e| format!("{e}"))
                },
                Message::JamCreated,
            )
        }
        Message::JamCreated(Ok(session)) => {
            app.jam_busy = false;
            let link = session.share_link();
            app.active_jam = Some(session);
            app.is_jam_host = true;
            app.auto_discord_jam = false;
            app.last_discord_key = (None, None, false);
            app.last_jam_sync = Instant::now();
            app.jam_status_msg = Some(format!(
                "{} {link}",
                app.l("Jam hazır! Link panoya kopyalandı:", "Jam live! Link copied:")
            ));
            iced::clipboard::write(link)
        }
        Message::SilentJamCreated(Ok(session)) => {
            app.jam_busy = false;
            if app.active_jam.is_none() {
                app.active_jam = Some(session);
                app.is_jam_host = true;
                app.auto_discord_jam = true;
                app.last_discord_key = (None, None, false);
                app.last_jam_sync = Instant::now();
            }
            Task::none()
        }
        Message::SilentJamCreated(Err(_)) => {
            app.jam_busy = false;
            Task::none()
        }
        Message::JamCreated(Err(err)) => {
            app.jam_busy = false;
            app.jam_status_msg = Some(err);
            Task::none()
        }
        Message::JoinJamByInput => {
            if app.jam_busy {
                return Task::none();
            }
            if !app.settings.profile.signed_in {
                app.pending_deeplink = Some(app.jam_join_input.clone());
                app.jam_status_msg = Some(
                    app.l(
                        "Jam'e katılmak için önce Profil'den giriş yap (girişten sonra otomatik katılacaksın!).",
                        "Sign in via Profile first to join this Jam (you'll auto-join right after!).",
                    )
                    .to_string(),
                );
                return Task::none();
            }
            let input = app.jam_join_input.trim().to_string();
            if input.is_empty() {
                return Task::none();
            }
            let (sb_url, sb_key) = effective_supabase_config(
                &app.settings.supabase_url,
                &app.settings.supabase_anon_key,
            );
            let access_tok = app
                .settings
                .profile
                .access_token
                .clone()
                .unwrap_or_default();
            let refresh_tok = app.settings.profile.refresh_token.clone();
            let expires_at = app.settings.profile.token_expires_at;
            app.jam_busy = true;
            app.jam_status_msg = Some(app.l("Jam odasına bağlanılıyor...", "Joining Jam room...").to_string());
            Task::perform(
                async move {
                    let (tok, _, _) = ensure_fresh_session(
                        &sb_url,
                        &sb_key,
                        &access_tok,
                        refresh_tok.as_deref(),
                        expires_at,
                    )
                    .await
                    .map_err(|e| format!("{e}"))?;
                    join_jam_session(&sb_url, &sb_key, &tok, &input)
                        .await
                        .map_err(|e| format!("{e}"))
                },
                Message::JamJoined,
            )
        }
        Message::JamJoined(Ok(session)) => {
            app.jam_busy = false;
            let host = if session.host_name.is_empty() {
                "Jam".to_string()
            } else {
                session.host_name.clone()
            };
            app.jam_status_msg = Some(format!(
                "{host} {}",
                app.l("Jam odasına katıldın! Müzik canlı senkronlanıyor.", "Jam joined! Live playback syncing.")
            ));
            let sync_task = apply_jam_playback_sync(app, &session);
            app.active_jam = Some(session);
            app.is_jam_host = false;
            app.last_jam_sync = Instant::now();
            sync_task
        }
        Message::JamJoined(Err(err)) => {
            app.jam_busy = false;
            app.jam_status_msg = Some(err);
            Task::none()
        }
        Message::JamPolled(Ok(Some(session))) => {
            if app.is_jam_host {
                // Once a friend joins via Discord "Birlikte Dinle", promote the room to visible in the top bar!
                if session.participant_count >= 2 {
                    app.auto_discord_jam = false;
                }
                app.active_jam = Some(session);
                Task::none()
            } else {
                app.auto_discord_jam = false;
                let sync_task = apply_jam_playback_sync(app, &session);
                app.active_jam = Some(session);
                sync_task
            }
        }
        Message::JamPolled(Ok(None)) => {
            app.active_jam = None;
            app.is_jam_host = false;
            app.jam_status_msg = Some(
                app.l("Ev sahibi Jam odasını kapattı.", "Host ended the Jam session.")
                    .to_string(),
            );
            Task::none()
        }
        Message::JamPolled(Err(_)) => Task::none(),
        Message::LeaveOrEndJam => {
            let ended = app.active_jam.take();
            let was_host = app.is_jam_host;
            app.is_jam_host = false;
            app.jam_status_msg = Some(
                app.l("Jam oturumu sonlandırıldı.", "Left Jam session.").to_string(),
            );
            if was_host
                && let Some(jam) = ended
                && let Some(tok) = app.settings.profile.access_token.clone()
            {
                let (sb_url, sb_key) = effective_supabase_config(
                    &app.settings.supabase_url,
                    &app.settings.supabase_anon_key,
                );
                let code = jam.invite_code;
                return Task::perform(
                    async move {
                        delete_jam_session(&sb_url, &sb_key, &tok, &code).await;
                    },
                    |_| Message::NoOp,
                );
            }
            Task::none()
        }
        Message::CreateBlendSession => {
            if app.jam_busy {
                return Task::none();
            }
            if !app.settings.profile.signed_in {
                app.jam_status_msg = Some(
                    app.l(
                        "Blend oluşturmak için önce Profil'den Google veya Discord ile giriş yap!",
                        "Sign in with Google or Discord in Profile first to create a Blend!",
                    )
                    .to_string(),
                );
                return Task::none();
            }
            let Some(uid) = app.settings.profile.user_id.clone() else {
                return Task::none();
            };
            let host_name = if !app.settings.profile.display_name.is_empty() {
                app.settings.profile.display_name.clone()
            } else {
                app.settings.profile.username.clone()
            };
            let taste_tracks = collect_user_taste_tracks(app);
            let (sb_url, sb_key) = effective_supabase_config(
                &app.settings.supabase_url,
                &app.settings.supabase_anon_key,
            );
            let access_tok = app
                .settings
                .profile
                .access_token
                .clone()
                .unwrap_or_default();
            let refresh_tok = app.settings.profile.refresh_token.clone();
            let expires_at = app.settings.profile.token_expires_at;
            app.jam_busy = true;
            app.jam_status_msg = Some(app.l("Blend daveti hazırlanıyor...", "Creating Blend invite...").to_string());
            Task::perform(
                async move {
                    let (tok, _, _) = ensure_fresh_session(
                        &sb_url,
                        &sb_key,
                        &access_tok,
                        refresh_tok.as_deref(),
                        expires_at,
                    )
                    .await
                    .map_err(|e| format!("{e}"))?;
                    create_blend_session(&sb_url, &sb_key, &tok, &uid, &host_name, &taste_tracks)
                        .await
                        .map_err(|e| format!("{e}"))
                },
                Message::BlendCreated,
            )
        }
        Message::BlendCreated(Ok(session)) => {
            app.jam_busy = false;
            let link = session.share_link();
            app.active_blend = Some(session);
            app.jam_status_msg = Some(format!(
                "{} {link}",
                app.l(
                    "Blend linkin hazır ve panoya kopyalandı! Arkadaşına gönder:",
                    "Blend link ready & copied! Share with a friend:",
                )
            ));
            iced::clipboard::write(link)
        }
        Message::BlendCreated(Err(err)) => {
            app.jam_busy = false;
            app.jam_status_msg = Some(err);
            Task::none()
        }
        Message::JoinBlendByInput => {
            if app.jam_busy {
                return Task::none();
            }
            if !app.settings.profile.signed_in {
                app.pending_deeplink = Some(app.blend_join_input.clone());
                app.jam_status_msg = Some(
                    app.l(
                        "Blend'e katılmak için önce Profil'den giriş yap (girişten sonra otomatik birleşecek!).",
                        "Sign in via Profile first to join this Blend (it will merge automatically!).",
                    )
                    .to_string(),
                );
                return Task::none();
            }
            let input = app.blend_join_input.trim().to_string();
            if input.is_empty() {
                return Task::none();
            }
            let guest_name = if !app.settings.profile.display_name.is_empty() {
                app.settings.profile.display_name.clone()
            } else {
                app.settings.profile.username.clone()
            };
            let taste_tracks = collect_user_taste_tracks(app);
            let (sb_url, sb_key) = effective_supabase_config(
                &app.settings.supabase_url,
                &app.settings.supabase_anon_key,
            );
            let access_tok = app
                .settings
                .profile
                .access_token
                .clone()
                .unwrap_or_default();
            let refresh_tok = app.settings.profile.refresh_token.clone();
            let expires_at = app.settings.profile.token_expires_at;
            app.jam_busy = true;
            app.jam_status_msg = Some(app.l("Zevkleriniz birleştiriliyor...", "Blending your music tastes...").to_string());
            Task::perform(
                async move {
                    let (tok, _, _) = ensure_fresh_session(
                        &sb_url,
                        &sb_key,
                        &access_tok,
                        refresh_tok.as_deref(),
                        expires_at,
                    )
                    .await
                    .map_err(|e| format!("{e}"))?;
                    join_blend_session(
                        &sb_url,
                        &sb_key,
                        &tok,
                        &input,
                        &guest_name,
                        &taste_tracks,
                    )
                    .await
                    .map_err(|e| format!("{e}"))
                },
                Message::BlendJoined,
            )
        }
        Message::BlendJoined(Ok(session)) => {
            app.jam_busy = false;
            let (pl, tracks) = session.to_playlist_and_tracks();
            if !tracks.is_empty() {
                if let Some(st) = app.store.as_mut() {
                    let _ = st.upsert_tracks_preserving_local(&tracks);
                    let _ = st.upsert_playlist(&pl);
                }
                for t in &tracks {
                    if !app.tracks.iter().any(|x| x.id == t.id) {
                        app.tracks.push(t.clone());
                    }
                }
                app.playlists.retain(|p| p.id != pl.id);
                app.playlists.insert(0, pl.clone());
                app.selected_playlist_id = Some(pl.id.clone());
                app.active_tab = NavTab::Library;
                app.mark_dirty();
            }
            let pct = session.taste_match_pct;
            app.active_blend = Some(session);
            app.jam_status_msg = Some(format!(
                "%{} {} — '{}' {}",
                pct,
                app.l("Müzik Uyumu!", "Taste Match!"),
                pl.name,
                app.l("Kitaplığına eklendi!", "added to your Library!")
            ));
            spawn_cover_fetches(&tracks)
        }
        Message::BlendJoined(Err(err)) => {
            app.jam_busy = false;
            app.jam_status_msg = Some(err);
            Task::none()
        }
        Message::CopyShareLink(link) => {
            app.jam_status_msg = Some(format!(
                "{} {link}",
                app.l("Link kopyalandı:", "Link copied:")
            ));
            iced::clipboard::write(link)
        }
        Message::HandleDeepLink(raw_link) => {
            match parse_lumify_link(&raw_link) {
                Some(LumifyDeepLink::Jam(code)) => {
                    app.jam_modal_open = true;
                    app.jam_modal_tab = 0;
                    app.jam_join_input = format!("lumify://jam/{code}");
                    app.springs.jam_modal_fade.set_target(1.0);
                    if app.settings.profile.signed_in {
                        return update(app, Message::JoinJamByInput);
                    } else {
                        app.pending_deeplink = Some(raw_link);
                        app.jam_status_msg = Some(
                            app.l(
                                "Jam linki algılandı! Katılmak için Profil'den Google/Discord ile giriş yap.",
                                "Jam link detected! Sign in via Profile to auto-join.",
                            )
                            .to_string(),
                        );
                    }
                }
                Some(LumifyDeepLink::Blend(code)) => {
                    app.jam_modal_open = true;
                    app.jam_modal_tab = 1;
                    app.blend_join_input = format!("lumify://blend/{code}");
                    app.springs.jam_modal_fade.set_target(1.0);
                    if app.settings.profile.signed_in {
                        return update(app, Message::JoinBlendByInput);
                    } else {
                        app.pending_deeplink = Some(raw_link);
                        app.jam_status_msg = Some(
                            app.l(
                                "Blend linki algılandı! Birleştirmek için Profil'den Google/Discord ile giriş yap.",
                                "Blend link detected! Sign in via Profile to auto-blend.",
                            )
                            .to_string(),
                        );
                    }
                }
                Some(LumifyDeepLink::Play {
                    title,
                    artist,
                    uri,
                    pos_secs,
                }) => {
                    let q = format!("{} {}", artist.trim(), title.trim())
                        .trim()
                        .to_string();
                    let sp_tok = app.spotify_access_token.clone();
                    if !q.is_empty() {
                        return Task::perform(
                            async move {
                                let found = search_catalog_smart(&q, 1, sp_tok.as_deref())
                                    .await
                                    .ok()
                                    .and_then(|v| v.into_iter().next())
                                    .or_else(|| {
                                        if !uri.is_empty() {
                                            Some(Track {
                                                id: format!("dl:{}", title.to_lowercase()),
                                                provider: ProviderKind::YouTubeMusic,
                                                title,
                                                artist,
                                                album: String::new(),
                                                duration_ms: 0,
                                                source_uri: uri,
                                                cover_path: None,
                                                cover_url: None,
                                                is_downloaded: false,
                                                has_video: false,
                                            })
                                        } else {
                                            None
                                        }
                                    });
                                (found, pos_secs)
                            },
                            |(track, pos_secs)| Message::PlayDeepLinkResolved { track, pos_secs },
                        );
                    }
                }
                _ => {}
            }
            Task::none()
        }
        Message::PlayDeepLinkResolved { track, pos_secs } => {
            if let Some(tr) = track {
                app.pending_resume_seek_ms = if pos_secs > 0 {
                    Some(pos_secs * 1000)
                } else {
                    None
                };
                return play_track_async(app, tr);
            }
            Task::none()
        }
        Message::OpenWrappedModal => {
            flush_listening_telemetry(app, false);
            refresh_wrapped_stats(app);
            app.wrapped_modal_open = true;
            app.wrapped_slide = 0;
            app.springs.wrapped_modal_fade.set_target(1.0);
            if !app.is_lite_effective() {
                return window::latest().then(|opt| match opt {
                    Some(id) => window::screenshot(id).map(Message::EasterBackdropCaptured),
                    None => Task::none(),
                });
            }
            Task::none()
        }
        Message::CloseWrappedModal => {
            app.wrapped_modal_open = false;
            app.springs.wrapped_modal_fade.set_target(0.0);
            Task::none()
        }
        Message::WrappedSlidePrev => {
            app.wrapped_slide = app.wrapped_slide.saturating_sub(1);
            Task::none()
        }
        Message::WrappedSlideNext => {
            app.wrapped_slide = (app.wrapped_slide + 1).min(4);
            Task::none()
        }
        Message::WrappedSlideSelect(idx) => {
            app.wrapped_slide = idx.min(4);
            Task::none()
        }
        Message::NoOp => Task::none(),
        Message::StartInAppUpdate => {
            if app.updating_in_progress {
                return Task::none();
            }
            let Some(rel) = app.latest_release.clone().filter(|r| r.is_newer) else {
                return update(app, Message::CheckForUpdates);
            };
            let Some(asset_url) = rel.asset_url.clone() else {
                let _ = open_url_in_browser(&rel.html_url);
                return Task::none();
            };
            let file_name = rel
                .asset_name
                .clone()
                .unwrap_or_else(|| "lumify-update.bin".to_string());
            let known_size = rel.asset_size;
            let dest_dir = dirs::cache_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("lumify")
                .join("updates");

            app.updating_in_progress = true;
            app.update_progress
                .store(1, std::sync::atomic::Ordering::Relaxed);
            app.update_status_text = Some(
                app.l("Güncelleme indiriliyor...", "Downloading update...")
                    .to_string(),
            );
            let prog = std::sync::Arc::clone(&app.update_progress);

            Task::perform(
                async move {
                    let path = lumify_updater::download_update_with_progress(
                        &asset_url,
                        &file_name,
                        &dest_dir,
                        known_size,
                        prog,
                    )
                    .await
                    .map_err(|e| format!("{e}"))?;
                    lumify_updater::apply_downloaded_update(&path)
                        .await
                        .map_err(|e| format!("{e}"))
                },
                Message::UpdateInstallFinished,
            )
        }
        Message::UpdateInstallFinished(res) => {
            app.updating_in_progress = false;
            match res {
                Ok(maybe_new_bin) => {
                    app.update_progress
                        .store(100, std::sync::atomic::Ordering::Relaxed);
                    app.update_status_text = Some(
                        app.l("Güncelleme uygulanıyor...", "Applying update...")
                            .to_string(),
                    );
                    if let Some(bin) = maybe_new_bin {
                        let _ = std::process::Command::new(bin).spawn();
                    }
                    std::process::exit(0);
                }
                Err(err) => {
                    app.update_progress
                        .store(0, std::sync::atomic::Ordering::Relaxed);
                    app.update_status_text = Some(err);
                }
            }
            Task::none()
        }
        Message::ClearNotice => {
            app.notice = None;
            Task::none()
        }
        // Automated Real GPU + Lite Mode Visual & FPS Self-Test Runner
        Message::VerifyTick => run_verify_step(app),
        Message::VerifyCaptureDone => {
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.awaiting_capture = false;
                vs.stage += 1;
            }
            Task::none()
        }
    }
}

fn run_verify_step(app: &mut LumifyApp) -> Task<Message> {
    let Some((stage, awaiting, out_dir)) = app
        .verify_suite
        .as_ref()
        .map(|vs| (vs.stage, vs.awaiting_capture, vs.out_dir.clone()))
    else {
        return Task::none();
    };
    if awaiting {
        return Task::none();
    }
    let mode_tag = if app.is_lite_runtime { "lite" } else { "full" };

    // Two-phase state machine: even stages switch UI & let Iced render; odd stages capture real compositor pixels!
    match stage {
        0 => {
            // Stage 1: Spotify-style Playlist Hero Page + Full-Bleed Blurred Right Panel Cover + Rounded Bottom Mini Thumb!
            app.onboarding_active = false;
            app.active_tab = NavTab::Library;
            app.prev_tab = None;
            app.springs.nav_pill_y.value = NavTab::Library.index() as f32 * 54.0;
            app.springs.nav_pill_y.set_target(NavTab::Library.index() as f32 * 54.0);
            app.settings.lyrics_panel_open = true;
            app.theme_cfg.apply_surface_style(ThemeStyle::Material3);
            app.theme_cfg.color_mode = ColorMode::Dark;
            app.theme_cfg.palette_index = 0;
            apply_theme_targets(app);
            app.active_scheme = app.target_scheme;
            if let Some(first_pl) = app.playlists.first() {
                app.selected_playlist_id = Some(first_pl.id.clone());
            }
            if let Some((idx, path)) = app
                .playback_queue
                .iter()
                .enumerate()
                .find_map(|(i, t)| t.cover_path.clone().map(|p| (i, p)))
            {
                app.current_track_index = Some(idx);
                app.active_cover_luma = image_average_luma(PathBuf::from(&path).as_path());
                if !app.is_lite_effective() {
                    app.wallpaper_version += 1;
                    app.active_cover_texture =
                        load_wallpaper_texture(PathBuf::from(&path).as_path(), app.wallpaper_version).ok();
                }
            }
            app.lyrics = parse_lrc(demo_soundcheck_lrc());
            app.lyrics_rate = song_rate(&app.lyrics);
            app.lyric_focus = vec![0.0; app.lyrics.len()];
            if app.lyric_focus.len() > 2 {
                app.lyric_focus[2] = 1.0;
            }
            app.active_lyric_index = Some(2);
            app.position_ms = 10_200;
            app.smooth_pos_secs = 10.2;
            app.duration_ms = 28_000;
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.stage = 1;
            }
            Task::none()
        }
        1 => {
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.awaiting_capture = true;
            }
            capture_real_window(out_dir.join(format!("{mode_tag}_01_playlist_hero_right_bleed.png")))
        }
        2 => {
            // Stage 2: Same Playlist Hero + Right Panel Cover Bleed in LIGHT MODE!
            app.theme_cfg.color_mode = ColorMode::Light;
            apply_theme_targets(app);
            app.active_scheme = app.target_scheme;
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.stage = 3;
            }
            Task::none()
        }
        3 => {
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.awaiting_capture = true;
            }
            capture_real_window(out_dir.join(format!("{mode_tag}_02_playlist_hero_light.png")))
        }
        4 => {
            // Stage 3: Mid-Waterfall transition (frozen at outgoing slide t=0.20) to PROVE ZERO right-panel overlap!
            app.prev_tab = Some(NavTab::Library);
            app.active_tab = NavTab::Home;
            app.tab_transition = 0.20;
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.stage = 5;
            }
            Task::none()
        }
        5 => {
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.awaiting_capture = true;
            }
            capture_real_window(out_dir.join(format!("{mode_tag}_03_waterfall_mid_clip.png")))
        }
        6 => {
            // Stage 4: Lumiya Easter Egg Modal with TRUE GPU Frosted Backdrop Blur!
            app.prev_tab = None;
            app.tab_transition = 1.0;
            app.active_tab = NavTab::Library;
            app.easter_egg_open = true;
            app.springs.easter_fade.value = 1.0;
            app.springs.easter_fade.set_target(1.0);
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.stage = 7;
            }
            if !app.is_lite_effective() {
                return window::latest().then(|opt| match opt {
                    Some(id) => window::screenshot(id).map(Message::EasterBackdropCaptured),
                    None => Task::none(),
                });
            }
            Task::none()
        }
        7 => {
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.awaiting_capture = true;
            }
            capture_real_window(out_dir.join(format!("{mode_tag}_04_lumiya_blurred_modal.png")))
        }
        8 => {
            // Stage 5: Fullscreen Lyrics in LIGHT MODE with bouncing dot
            app.easter_egg_open = false;
            app.springs.easter_fade.value = 0.0;
            app.springs.easter_fade.set_target(0.0);
            app.fullscreen_lyrics = true;
            app.fullscreen_editor_open = false;
            app.theme_cfg.color_mode = ColorMode::Light;
            apply_theme_targets(app);
            app.active_scheme = app.target_scheme;
            app.springs.fullscreen_fade.value = 1.0;
            app.springs.fullscreen_fade.set_target(1.0);
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.stage = 9;
            }
            Task::none()
        }
        9 => {
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.awaiting_capture = true;
            }
            capture_real_window(out_dir.join(format!("{mode_tag}_05_fullscreen_lyrics_light.png")))
        }
        10 => {
            // Stage 6: Fullscreen Lyrics in DARK MODE
            app.theme_cfg.color_mode = ColorMode::Dark;
            apply_theme_targets(app);
            app.active_scheme = app.target_scheme;
            app.fullscreen_editor_open = true;
            app.position_ms = 11_150;
            app.smooth_pos_secs = 11.15;
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.stage = 11;
            }
            Task::none()
        }
        11 => {
            if let Some(vs) = app.verify_suite.as_mut() {
                vs.awaiting_capture = true;
            }
            capture_real_window(out_dir.join(format!("{mode_tag}_06_fullscreen_lyrics_dark.png")))
        }
        _ => {
            let mem = current_process_memory();
            let (avg_ms, max_ms, frames) = if let Some(vs) = app.verify_suite.as_ref() {
                let avg = if vs.frame_deltas_ms.is_empty() {
                    0.0
                } else {
                    vs.frame_deltas_ms.iter().sum::<f32>() / vs.frame_deltas_ms.len() as f32
                };
                let max = vs.frame_deltas_ms.iter().copied().fold(0.0_f32, f32::max);
                (avg, max, vs.frame_deltas_ms.len())
            } else {
                (0.0, 0.0, 0)
            };
            println!(
                "VERIFY_METRICS mode={} rss_mb={:.1} avg_ms={:.2} max_ms={:.2} frames={} rec_tracks={} discover_tracks={}",
                mode_tag,
                mem.rss_mb(),
                avg_ms,
                max_ms,
                frames,
                app.recommended_tracks.len(),
                app.discover_tracks.len(),
            );
            iced::exit()
        }
    }
}

fn capture_real_window(out_path: PathBuf) -> Task<Message> {
    Task::perform(
        async move {
            // Query Hyprland for the exact Lumify window geometry and capture real Wayland pixels with grim!
            let geom = tokio::process::Command::new("sh")
                .arg("-c")
                .arg(
                    r#"hyprctl clients -j 2>/dev/null | python3 -c 'import json,sys
for c in json.load(sys.stdin):
    if "lumify" in (c.get("class","")+c.get("title","")).lower():
        x,y = c["at"]; w,h = c["size"]
        print(f"{x},{y} {w}x{h}")
        break'"#,
                )
                .output()
                .await
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .filter(|s| !s.is_empty());

            let mut cmd = tokio::process::Command::new("grim");
            if let Some(g) = geom {
                cmd.args(["-g", &g]);
            }
            cmd.arg(&out_path);
            let _ = cmd.status().await;
            println!("VERIFY_SAVED={}", out_path.display());
        },
        |_| Message::VerifyCaptureDone,
    )
}

fn play_track_async(app: &mut LumifyApp, track: Track) -> Task<Message> {
    if let Some(cur) = app.current_track()
        && cur.id != track.id
    {
        app.play_history.push(cur.id.clone());
        if app.play_history.len() > 50 {
            app.play_history.remove(0);
        }
    }
    play_track_async_no_history(app, track)
}

fn play_track_async_no_history(app: &mut LumifyApp, mut track: Track) -> Task<Message> {
    // Hydrate cached local cover_path from ANY in-memory list so playing directly from Search
    // behaves identically to playing from an Album or Library!
    if track.cover_path.is_none() {
        track.cover_path = app
            .tracks
            .iter()
            .chain(app.search_results.iter())
            .chain(app.recommended_tracks.iter())
            .chain(app.discover_tracks.iter())
            .chain(app.playback_queue.iter())
            .find(|x| x.id == track.id && x.cover_path.is_some())
            .and_then(|x| x.cover_path.clone());
    }
    // Place track inside active playback_queue (without polluting SQLite library `app.tracks`!)
    let idx = if let Some(pos) = app.playback_queue.iter().position(|t| t.id == track.id) {
        if app.playback_queue[pos].cover_path.is_none() && track.cover_path.is_some() {
            app.playback_queue[pos].cover_path = track.cover_path.clone();
        }
        if app.playback_queue[pos].cover_url.is_none() && track.cover_url.is_some() {
            app.playback_queue[pos].cover_url = track.cover_url.clone();
        }
        pos
    } else {
        app.playback_queue.push(track.clone());
        app.playback_queue.len() - 1
    };

    flush_listening_telemetry(app, false);
    // IMMEDIATELY abort any in-flight yt-dlp download so zombie processes NEVER choke bandwidth!
    if let Some(handle) = app.active_play_abort.take() {
        handle.abort();
    }
    app.play_request_seq = app.play_request_seq.wrapping_add(1);
    let seq = app.play_request_seq;
    app.audio.stop();
    app.listen_track_id = Some(track.id.clone());
    app.listen_accum_ms = 0;

    app.current_track_index = Some(idx);
    app.duration_ms = track.duration_ms;
    let resume_ms = app.pending_resume_seek_ms.unwrap_or(0);
    app.position_ms = resume_ms;
    app.smooth_pos_secs = resume_ms as f32 / 1000.0;
    app.active_lyric_index = None;
    app.translated_lyrics.clear();
    app.springs.press_pulse.impulse(8.5);

    if let Some(st) = &app.store {
        let _ = st.record_play(&track);
        let _ = st.save_kv("last_track_id", &track.id);
        let _ = st.save_kv("last_position_ms", &resume_ms.to_string());
    }

    // Load active cover texture for Fullscreen Lyrics dynamic split blur + Dynamic Color extraction
    if let Some(path) = &track.cover_path {
        app.active_cover_luma = image_average_luma(PathBuf::from(path).as_path());
        if !app.is_lite_effective() {
            app.wallpaper_version += 1;
            app.active_cover_texture =
                load_wallpaper_texture(PathBuf::from(path).as_path(), app.wallpaper_version).ok();
        }
        if app.theme_cfg.dynamic_color_mode
            && let Some(hex) = extract_dominant_color_hex(PathBuf::from(path).as_path())
        {
            app.dynamic_seed_hex = Some(hex);
            apply_theme_targets(app);
        }
    } else {
        app.active_cover_texture = None;
        app.active_cover_luma = None;
    }

    let mut tasks = Vec::new();
    if track.cover_path.is_none() && track.cover_url.is_some() {
        tasks.push(spawn_cover_fetches(std::slice::from_ref(&track)));
    }

    if track.source_uri == DEMO_SOUNDCHECK_URI {
        app.lyrics = parse_lrc(demo_soundcheck_lrc());
        app.lyrics_rate = song_rate(&app.lyrics);
        app.lyric_focus = vec![0.0; app.lyrics.len()];
        app.audio.play_uri(track.source_uri.clone(), track.duration_ms);
        app.playback_status = PlaybackStatus::Playing;
        app.springs.play_morph.set_target(1.0);
        if app.settings.lyrics_translate_enabled {
            tasks.push(spawn_lyrics_translation(app));
        }
        return Task::batch(tasks);
    }

    // Fetch synced lyrics via smart chain (local disk cache -> Better Lyrics cache-hit -> LRCLIB)
    let l_id = track.id.clone();
    let l_title = track.title.clone();
    let l_artist = track.artist.clone();
    let l_album = track.album.clone();
    let l_dur = track.duration_ms / 1000;
    let l_cache = LumifyStore::default_data_dir().join("cache");
    let l_bl_key = app.settings.better_lyrics_api_key.clone();
    app.lyrics.clear();
    app.lyric_focus.clear();
    app.lyrics_loading = true;
    app.springs.lyrics_reveal.value = 0.0;
    app.springs.lyrics_reveal.set_target(0.0);
    tasks.push(Task::perform(
        async move {
            let lines = fetch_lyrics_smart(
                &l_title,
                &l_artist,
                &l_album,
                l_dur,
                Some(&l_cache),
                Some(&l_bl_key),
            )
            .await
            .unwrap_or_default();
            (l_id, lines)
        },
        |(track_id, lines)| Message::LyricsFetched { track_id, lines },
    ));

    // Fast 0ms shared-storage check: if already downloaded/cached in ANY playlist, start playing immediately!
    let cache_dir = LumifyStore::default_data_dir().join("cache");
    let dl_dir = app.settings.downloads_dir.as_ref().map(PathBuf::from);
    if let Some(instant_local) = find_local_audio_for_track(&track, &cache_dir, dl_dir.as_deref()) {
        app.resolving_track_id = None;
        app.audio.play_uri(instant_local, track.duration_ms);
        if resume_ms > 0 {
            app.audio.seek(Duration::from_millis(resume_ms));
            app.pending_resume_seek_ms = None;
        }
        app.playback_status = PlaybackStatus::Playing;
        app.springs.play_morph.set_target(1.0);
        return Task::batch(tasks);
    }

    // Resolve stream via yt-dlp to cached .m4a (abortable so switching tracks kills stale yt-dlp instantly!)
    app.resolving_track_id = Some(track.id.clone());
    app.playback_status = PlaybackStatus::Buffering;
    let t_clone = track.clone();
    let (dl_task, abort_handle) = Task::perform(
        async move {
            let res =
                resolve_and_download_audio(&t_clone, &cache_dir, dl_dir.as_deref(), false)
                    .await
                    .map_err(|e| format!("{e}"));
            (t_clone, res)
        },
        move |(track, local_path)| Message::TrackAudioResolved {
            request_seq: seq,
            track,
            local_path,
            offline_save: false,
        },
    )
    .abortable();
    app.active_play_abort = Some(abort_handle);
    tasks.push(dl_task);

    // If AI Smart Shuffle is enabled and queue is running low, weave in fresh taste-matched tracks!
    if app.shuffle_mode == ShuffleMode::SmartAi && idx + 2 >= app.playback_queue.len() {
        tasks.push(spawn_ai_mix_task(app));
    }

    Task::batch(tasks)
}

/// Real Fisher-Yates shuffle over `app.playback_queue` (replaces broken `(cur + 3) % len`!).
fn rebuild_shuffle_order(app: &mut LumifyApp) {
    let n = app.playback_queue.len();
    if n <= 1 {
        app.shuffle_order.clear();
        return;
    }
    let mut order: Vec<usize> = (0..n).collect();
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    for i in (1..n).rev() {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = ((seed >> 33) as usize) % (i + 1);
        order.swap(i, j);
    }
    app.shuffle_order = order;
}

/// Computes the ACTUAL next track index in `playback_queue`, respecting real Fisher-Yates Shuffle!
fn compute_next_queue_index(app: &LumifyApp) -> Option<usize> {
    let n = app.playback_queue.len();
    if n == 0 {
        return None;
    }
    let cur = app.current_track_index.unwrap_or(0);
    if app.shuffle_mode != ShuffleMode::Off && n > 1 {
        if app.shuffle_order.len() == n
            && let Some(pos) = app.shuffle_order.iter().position(|&idx| idx == cur)
        {
            return Some(app.shuffle_order[(pos + 1) % n]);
        }
        return Some((cur + 1) % n);
    }
    Some((cur + 1) % n)
}

/// Removes all AI-injected tracks from `playback_queue` immediately when AI Mix is turned OFF!
fn cleanup_ai_mix_tracks(app: &mut LumifyApp) {
    if app.ai_mix_track_ids.is_empty() {
        return;
    }
    let current_id = app.current_track().map(|t| t.id.clone());
    app.playback_queue.retain(|t| {
        current_id.as_deref() == Some(t.id.as_str()) || !app.ai_mix_track_ids.contains(&t.id)
    });
    app.ai_mix_track_ids.clear();
    if let Some(cid) = current_id {
        app.current_track_index = app.playback_queue.iter().position(|t| t.id == cid);
    }
    app.shuffle_order.clear();
}

/// Silently pre-fetches the ACTUAL next track (up_next_queue or shuffled/sequential next) so Next is INSTANT!
fn spawn_prefetch_next(app: &LumifyApp) -> Task<Message> {
    let next_track = if let Some(t) = app.up_next_queue.first().cloned() {
        t
    } else if let Some(idx) = compute_next_queue_index(app)
        && let Some(t) = app.playback_queue.get(idx).cloned()
    {
        t
    } else {
        return Task::none();
    };
    if next_track.source_uri == DEMO_SOUNDCHECK_URI {
        return Task::none();
    }
    let cache_dir = LumifyStore::default_data_dir().join("cache");
    let dl_dir = app.settings.downloads_dir.as_ref().map(PathBuf::from);
    Task::perform(
        async move {
            let _ =
                resolve_and_download_audio(&next_track, &cache_dir, dl_dir.as_deref(), false).await;
        },
        |_| Message::PreFetchDone,
    )
}

fn spawn_ai_mix_task(app: &LumifyApp) -> Task<Message> {
    let top = app
        .store
        .as_ref()
        .and_then(|s| s.top_artists(3).ok())
        .unwrap_or_default();
    let seed = app.current_track().map(|t| t.artist.as_str());
    let q = build_recommendation_queries(&top, seed)
        .into_iter()
        .next()
        .unwrap_or_else(|| "indie electronic discovery official audio".to_string());

    let sp_tok = app.spotify_access_token.clone();
    Task::perform(
        async move {
            search_catalog_smart(&q, 6, sp_tok.as_deref())
                .await
                .map_err(|e| format!("{e}"))
        },
        |results| Message::OnlineSearchCompleted {
            target: SearchTarget::AiMixAppend,
            results,
        },
    )
}

fn spawn_cover_fetches(tracks: &[Track]) -> Task<Message> {
    let cover_dir = LumifyStore::default_data_dir().join("covers");
    let mut tasks = Vec::new();
    for t in tracks.iter().take(60) {
        if t.cover_path.is_none()
            && let Some(url) = t.cover_url.clone()
        {
            let tid = t.id.clone();
            let dir = cover_dir.clone();
            tasks.push(Task::perform(
                async move {
                    fetch_and_cache_cover(&url, &tid, &dir)
                        .await
                        .ok()
                        .map(|p| (tid, p))
                },
                |opt| match opt {
                    Some((track_id, cover_path)) => Message::CoverDownloaded {
                        track_id,
                        cover_path,
                    },
                    None => Message::ClearNotice,
                },
            ));
        }
    }
    Task::batch(tasks)
}

/// Pumps up to 6 concurrent background YouTube Music metadata & cover art resolvers
/// so every imported Spotify track gets its real unique album cover & instant stream URI!
fn pump_metadata_resolves(app: &mut LumifyApp) -> Task<Message> {
    const MAX_CONCURRENT: usize = 6;
    let cover_dir = LumifyStore::default_data_dir().join("covers");
    let mut tasks = Vec::new();
    while app.metadata_resolving_active < MAX_CONCURRENT
        && !app.pending_metadata_resolve.is_empty()
    {
        let tr = app.pending_metadata_resolve.remove(0);
        let dir = cover_dir.clone();
        app.metadata_resolving_active += 1;
        tasks.push(Task::perform(
            async move { resolve_lazy_track_ytm(tr, &dir).await },
            Message::TrackMetadataResolved,
        ));
    }
    Task::batch(tasks)
}

/// Pumps up to 2 concurrent offline playlist track downloads in the background.
fn pump_playlist_downloads(app: &mut LumifyApp) -> Task<Message> {
    const MAX_CONCURRENT_DL: usize = 2;
    let cache_dir = LumifyStore::default_data_dir().join("cache");
    let dl_dir = app.settings.downloads_dir.as_ref().map(PathBuf::from);
    let mut tasks = Vec::new();
    while app.playlist_download_active < MAX_CONCURRENT_DL
        && !app.playlist_download_queue.is_empty()
    {
        let tr = app.playlist_download_queue.remove(0);
        let tid = tr.id.clone();
        let cdir = cache_dir.clone();
        let ddir = dl_dir.clone();
        app.playlist_download_active += 1;
        tasks.push(Task::perform(
            async move {
                let ok = resolve_and_download_audio(&tr, &cdir, ddir.as_deref(), true)
                    .await
                    .is_ok();
                (tid, ok)
            },
            |(track_id, ok)| Message::PlaylistTrackDownloaded { track_id, ok },
        ));
    }
    Task::batch(tasks)
}

fn spawn_lyrics_translation(app: &mut LumifyApp) -> Task<Message> {
    let Some(tid) = app.current_track().map(|t| t.id.clone()) else {
        return Task::none();
    };
    if app.lyrics.is_empty() {
        return Task::none();
    }
    app.translating_lyrics = true;
    let lang = app.settings.lyrics_translate_lang.clone();
    let lines = app.lyrics.clone();
    Task::perform(
        async move {
            let res = translate_lyrics(&lines, &lang)
                .await
                .map_err(|e| format!("{e}"));
            (tid, lang, res)
        },
        |(track_id, lang, translated)| Message::LyricsTranslated {
            track_id,
            lang,
            translated,
        },
    )
}

fn apply_audio_snapshot(
    app: &mut LumifyApp,
    snap: lumify_audio::AudioSnapshot,
) -> Task<Message> {
    if app.resolving_track_id.is_none() {
        app.playback_status = snap.status;
    }
    if app.verify_suite.is_none() || snap.status == PlaybackStatus::Playing {
        app.position_ms = snap.position_ms;
        if snap.duration_ms > 0 {
            app.duration_ms = snap.duration_ms;
            if let Some(cur_id) = app.current_track().map(|t| t.id.clone()) {
                for list in [&mut app.playback_queue, &mut app.tracks] {
                    if let Some(tr) = list.iter_mut().find(|x| x.id == cur_id)
                        && tr.duration_ms != snap.duration_ms
                    {
                        tr.duration_ms = snap.duration_ms;
                    }
                }
            }
        }
        let audio_sec = snap.position_ms as f32 / 1000.0;
        if snap.status != PlaybackStatus::Playing {
            app.smooth_pos_secs = audio_sec;
        } else {
            // Smooth drift lock: never jump backward on tiny audio jitter, snap only on real seek!
            let diff = audio_sec - app.smooth_pos_secs;
            if diff.abs() > 0.65 {
                app.smooth_pos_secs = audio_sec;
            } else if diff > 0.04 {
                app.smooth_pos_secs += diff * 0.28;
            } else if diff < -0.20 {
                app.smooth_pos_secs += diff * 0.16;
            }
        }
        let eff_ms = (app.effective_lyric_time_sec() * 1000.0) as u64;
        app.active_lyric_index = active_line_at(&app.lyrics, eff_ms).map(|(i, _)| i);
    }
    app.springs
        .play_morph
        .set_target(if snap.status == PlaybackStatus::Playing {
            1.0
        } else {
            0.0
        });
    app.springs.audio_energy.set_target(snap.energy);
    app.springs.audio_bass.set_target(snap.bass);
    app.springs.audio_mid.set_target(snap.mid);
    app.springs.audio_treble.set_target(snap.treble);

    if let Some(err) = snap.last_error {
        app.notice = Some(err);
    }

    // Only notify Discord worker when actual state changes (Vynz-grade live timestamps + paused display!)
    let cur_id = app.current_track().map(|t| t.id.clone());
    let lyric_line = app.active_lyric_text().map(str::to_string);
    let is_playing = app.playback_status == PlaybackStatus::Playing;
    let key = (cur_id, lyric_line.clone(), is_playing);
    if key != app.last_discord_key {
        app.last_discord_key = key;
        let current = app.current_track().cloned();
        let jam_code = app.active_jam.as_ref().map(|j| j.invite_code.as_str());
        app.discord_preview = app.discord.sync_now_playing_with_jam(
            current.as_ref(),
            lyric_line.as_deref(),
            is_playing,
            app.position_ms,
            app.duration_ms,
            jam_code,
        );
    }

    if snap.track_finished {
        app.audio.acknowledge_finished();
        match app.repeat {
            RepeatMode::One => {
                if let Some(t) = app.current_track().cloned() {
                    return play_track_async(app, t);
                }
            }
            RepeatMode::All => {
                return update(app, Message::NextTrack);
            }
            RepeatMode::Off => {
                if app.settings.auto_play_similar || app.settings.ai_smart_mix {
                    return update(app, Message::NextTrack);
                }
            }
        }
    }
    Task::none()
}

fn apply_theme_targets(app: &mut LumifyApp) {
    app.target_scheme = app
        .theme_cfg
        .scheme_with_dynamic_seed(app.dynamic_seed_hex.as_deref());
    let target_glass = if app.is_lite_effective() {
        0.0
    } else {
        app.theme_cfg.target_glass_mix()
    };
    app.springs.glass_mix.set_target(target_glass);
}

fn subscription(app: &LumifyApp) -> Subscription<Message> {
    let slow = iced::time::every(Duration::from_millis(160)).map(|_| Message::SlowTick);

    let win_events = event::listen_with(|ev, _status, _id| match ev {
        Event::Window(window::Event::Resized(sz)) => Some(Message::WindowResized(sz.width, sz.height)),
        Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Back)) => {
            Some(Message::PrevTrack)
        }
        Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Forward)) => {
            Some(Message::NextTrack)
        }
        _ => None,
    });

    let mut subs = vec![slow, win_events];

    if app.verify_suite.is_some() {
        subs.push(iced::time::every(Duration::from_millis(900)).map(|_| Message::VerifyTick));
    }

    let needs_frame_loop = app.springs.any_active()
        || app.prev_tab.is_some()
        || app.lyrics_animating()
        || app.active_scheme != app.target_scheme
        || app.verify_suite.is_some()
        || app.playback_status == PlaybackStatus::Buffering
        || app.resolving_track_id.is_some()
        || (!app.is_lite_effective() && app.theme_cfg.sakura_petals)
        || (!app.is_lite_effective() && app.playback_status == PlaybackStatus::Playing);

    if needs_frame_loop {
        subs.push(window::frames().map(Message::FrameTick));
    }

    Subscription::batch(subs)
}

fn theme(app: &LumifyApp) -> Theme {
    match app.theme_cfg.color_mode {
        ColorMode::Dark => Theme::Dark,
        ColorMode::Light => Theme::Light,
    }
}

fn view(app: &LumifyApp) -> Element<'_, Message> {
    let foreground: Element<'_, Message> = if app.onboarding_active {
        if app.profile_modal_open || app.springs.profile_modal_fade.value > 0.02 {
            stack![view_onboarding(app), views::shell::view_profile_modal(app)]
                .width(Fill)
                .height(Fill)
                .into()
        } else {
            view_onboarding(app)
        }
    } else {
        view_shell(app)
    };

    if app.is_lite_effective() {
        let bg = to_iced(app.active_scheme.background);
        return container(foreground)
            .width(Fill)
            .height(Fill)
            .style(move |_| container::Style {
                background: Some(iced::Background::Color(bg)),
                ..Default::default()
            })
            .into();
    }

    let fs_p = app.springs.fullscreen_fade.value.clamp(0.0, 1.0);
    let use_fs_split = !app.onboarding_active && (app.fullscreen_lyrics || fs_p > 0.02);
    let chosen_tex = if use_fs_split {
        app.active_cover_texture.clone().or_else(|| app.wallpaper.clone())
    } else {
        app.wallpaper.clone()
    };

    // Dynamically track the exact live album cover position so the halo ALWAYS sits behind the cover
    // and flies smoothly Right -> Left during the Fullscreen Lyrics transition!
    let (win_w, win_h) = (app.window_size.0.max(760.0), app.window_size.1.max(520.0));
    let normal_cover_anchor = if app.settings.lyrics_panel_open {
        [
            1.0 - (176.0 / win_w).clamp(0.10, 0.34),
            (220.0 / win_h).clamp(0.16, 0.42),
        ]
    } else {
        [
            (46.0 / win_w).clamp(0.02, 0.12),
            1.0 - (46.0 / win_h).clamp(0.04, 0.12),
        ]
    };
    let fs_cover_anchor = [0.22_f32, 0.44_f32];
    let live_anchor = if use_fs_split {
        let ease = 1.0 - (1.0 - fs_p).powi(3);
        [
            normal_cover_anchor[0] + (fs_cover_anchor[0] - normal_cover_anchor[0]) * ease,
            normal_cover_anchor[1] + (fs_cover_anchor[1] - normal_cover_anchor[1]) * ease,
        ]
    } else if app.theme_cfg.blur_layout == BlurLayout::CoverHalo {
        normal_cover_anchor
    } else {
        [app.theme_cfg.blur_anchor_x, app.theme_cfg.blur_anchor_y]
    };

    let fs_t = ((fs_p - 0.32) / 0.46).clamp(0.0, 1.0);
    let fs_ease = fs_t * fs_t * (3.0 - 2.0 * fs_t);
    let backdrop = shader(BackdropProgram {
        time: app.shader_time,
        blur_intensity: app.theme_cfg.blur_intensity,
        darkness: app.theme_cfg.darkness,
        glass_mix: app.springs.glass_mix.value.clamp(0.0, 1.0),
        audio_energy: app.springs.audio_energy.value.clamp(0.0, 1.0),
        audio_bands: [
            app.springs.audio_bass.value.clamp(0.0, 1.0),
            app.springs.audio_mid.value.clamp(0.0, 1.0),
            app.springs.audio_treble.value.clamp(0.0, 1.0),
            fs_ease,
        ],
        blur_layout: app.theme_cfg.blur_layout,
        fullscreen_split_blur: use_fs_split,
        fs_viz_mode: app.fs_viz_mode,
        anchor: live_anchor,
        blur_spread: app.theme_cfg.blur_spread,
        motion_speed: app.theme_cfg.blur_motion_speed,
        music_reactivity: if fs_ease > 0.25 {
            app.settings.fullscreen_effect_strength.clamp(0.4, 2.8)
        } else {
            app.theme_cfg.music_reactivity
        },
        primary: app.active_scheme.primary,
        secondary: app.active_scheme.secondary,
        tertiary: app.active_scheme.tertiary,
        surface: app.active_scheme.background,
        wallpaper: chosen_tex,
    })
    .width(Fill)
    .height(Fill);

    stack![backdrop, foreground].width(Fill).height(Fill).into()
}

fn spawn_cloud_push(app: &mut LumifyApp) -> Task<Message> {
    let Some(uid) = app.settings.profile.user_id.clone() else {
        app.cloud_sync_busy = false;
        return Task::none();
    };
    let access_tok = app
        .settings
        .profile
        .access_token
        .clone()
        .unwrap_or_default();
    let refresh_tok = app.settings.profile.refresh_token.clone();
    let expires_at = app.settings.profile.token_expires_at;
    let (sb_url, sb_key) =
        effective_supabase_config(&app.settings.supabase_url, &app.settings.supabase_anon_key);

    let now_epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let wrapped_rollups = app
        .store
        .as_ref()
        .and_then(|st| {
            let (cur_year, _, _, _) = current_utc_ymdh();
            st.list_listening_events_for_year(cur_year)
                .ok()
                .map(|evs| build_month_rollups(cur_year, &evs))
        })
        .unwrap_or_default();

    let payload = CloudSyncPayload {
        liked_track_ids: app.liked_ids.clone(),
        playlists: app.playlists.clone(),
        tracks: app.tracks.iter().map(SyncedTrackMeta::from).collect(),
        playlists_json: String::new(),
        theme_toml: app.theme_cfg.to_toml().unwrap_or_default(),
        language: app.settings.language.clone(),
        lyrics_offset_ms: app.settings.lyrics_offset_ms,
        lyrics_track_offsets_ms: app.settings.lyrics_track_offsets_ms.clone(),
        wrapped_rollups,
        updated_at_epoch: now_epoch,
    };

    app.cloud_sync_busy = true;
    Task::perform(
        async move {
            let (fresh_at, _fresh_rt, _new_exp) = ensure_fresh_session(
                &sb_url,
                &sb_key,
                &access_tok,
                refresh_tok.as_deref(),
                expires_at,
            )
            .await
            .map_err(|e| format!("{e}"))?;
            push_cloud_sync_state(&sb_url, &sb_key, &fresh_at, &uid, &payload)
                .await
                .map_err(|e| format!("{e}"))
        },
        Message::CloudSyncPushed,
    )
}

fn chrono_like_hm() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mins_today = (secs % 86_400) / 60;
    let h = mins_today / 60;
    let m = mins_today % 60;
    format!("{h:02}:{m:02}")
}

fn flush_listening_telemetry(app: &mut LumifyApp, completed: bool) {
    if app.listen_accum_ms < MIN_WRAPPED_LISTEN_MS {
        return;
    }
    let listened_ms = app.listen_accum_ms;
    app.listen_accum_ms = 0;

    let Some(track) = app.current_track().cloned() else {
        return;
    };
    if track.artist == "Lumify Acoustic Lab" {
        return;
    }
    let lyrics_sample: String = app
        .lyrics
        .iter()
        .take(8)
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let language = detect_track_language(
        &track.title,
        &track.artist,
        if lyrics_sample.is_empty() {
            None
        } else {
            Some(lyrics_sample.as_str())
        },
    );
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (year, month, _, hour_of_day) = current_utc_ymdh();
    let is_completed =
        completed || (track.duration_ms > 0 && listened_ms >= (track.duration_ms * 3) / 4);
    let ev = ListeningEvent {
        track_id: track.id,
        title: track.title,
        artist: track.artist,
        album: track.album,
        cover_url: track.cover_url,
        language,
        listened_ms,
        year,
        month,
        hour_of_day,
        completed: is_completed,
        recorded_at: now_secs,
    };
    if let Some(st) = &app.store {
        let _ = st.record_listening_event(&ev);
    }
    refresh_wrapped_stats(app);
}

fn refresh_wrapped_stats(app: &mut LumifyApp) {
    let (cur_year, cur_month, _, _) = current_utc_ymdh();
    let evs = app
        .store
        .as_ref()
        .and_then(|s| s.list_listening_events_for_year(cur_year).ok())
        .unwrap_or_default();
    let remote = app
        .store
        .as_ref()
        .map(|s| s.load_remote_wrapped_rollups())
        .unwrap_or_default();
    app.wrapped_stats = compute_wrapped_stats(cur_year, &evs, &remote, cur_month);
}

fn collect_user_taste_tracks(app: &LumifyApp) -> Vec<Track> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for lid in &app.liked_ids {
        if let Some(t) = app.tracks.iter().find(|t| &t.id == lid)
            && seen.insert(t.id.clone())
        {
            out.push(t.clone());
        }
        if out.len() >= 20 {
            break;
        }
    }
    for t in app.tracks.iter().chain(app.recommended_tracks.iter()) {
        if t.artist != "Lumify Acoustic Lab" && seen.insert(t.id.clone()) {
            out.push(t.clone());
        }
        if out.len() >= 30 {
            break;
        }
    }
    out
}

fn apply_jam_playback_sync(
    app: &mut LumifyApp,
    session: &lumify_providers::JamSession,
) -> Task<Message> {
    let Some(remote_meta) = &session.current_track else {
        return Task::none();
    };
    let cur_id = app.current_track().map(|t| t.id.as_str());
    if cur_id != Some(remote_meta.id.as_str()) {
        let track = remote_meta.clone().into_track();
        app.pending_resume_seek_ms = Some(session.position_ms);
        return play_track_async(app, track);
    }
    // Sync play/pause & seek drift (> 3.5s) on same track
    if session.is_playing && app.playback_status == PlaybackStatus::Paused {
        app.audio.resume();
        app.playback_status = PlaybackStatus::Playing;
    } else if !session.is_playing && app.playback_status == PlaybackStatus::Playing {
        app.audio.pause();
        app.playback_status = PlaybackStatus::Paused;
    }
    let drift = app.position_ms.abs_diff(session.position_ms);
    if drift > 3_500 && app.duration_ms > 0 {
        let ratio = (session.position_ms as f32 / app.duration_ms as f32).clamp(0.0, 0.99);
        return update(app, Message::SeekToRatio(ratio));
    }
    Task::none()
}
