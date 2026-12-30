mod shaders;
mod state;
mod style;
mod views;
mod visualizer;
mod widgets;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::widget::{container, shader, stack};
use iced::{Element, Event, Fill, Subscription, Task, Theme, event, mouse, window};
use lumify_audio::{AudioEngine, DEMO_SOUNDCHECK_URI};
use lumify_core::{LumifyStore, PerformanceMode, PlaybackStatus, RepeatMode};
use lumify_discord::DiscordPresenceManager;
use lumify_i18n::Language;
use lumify_lyrics::{active_line_at, parse_lrc};
use lumify_providers::{demo_soundcheck_lrc, demo_soundcheck_track, scan_local_folders};
use lumify_theme::{
    BackgroundSource, BlurLayout, ColorMode, CoverPlacement, FontChoice, LayoutConfig,
    ThemeConfig, ThemeStyle,
};

use crate::shaders::BackdropProgram;
use crate::state::{
    LumifyApp, Message, NavTab, OnboardingStep, SpringBank, StudioTab, load_wallpaper_texture,
};
use crate::style::{resolve_font, to_iced};
use crate::views::{onboarding::view_onboarding, shell::view_shell};

const FONT_FREDOKA_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Fredoka-SemiBold.ttf");
const FONT_MPLUS_ROUNDED_MEDIUM: &[u8] =
    include_bytes!("../assets/fonts/MPLUSRounded1c-Medium.ttf");
const FONT_OUTFIT_REGULAR: &[u8] = include_bytes!("../assets/fonts/Outfit-Regular.ttf");
const FONT_OUTFIT_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Outfit-Medium.ttf");
const FONT_OUTFIT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Outfit-SemiBold.ttf");

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "lumify=info,warn".into()),
        )
        .init();

    let cli_lite = std::env::args().any(|a| a == "--lite" || a == "--ultra-lite");
    let persisted_lite = LumifyStore::open_default()
        .ok()
        .and_then(|s| s.load_settings().ok())
        .is_some_and(|cfg| cfg.performance_mode.is_lite());

    let use_lite_backend = cli_lite || persisted_lite;
    if use_lite_backend && std::env::var_os("ICED_BACKEND").is_none() {
        unsafe {
            std::env::set_var("ICED_BACKEND", "tiny-skia");
        }
    } else if !use_lite_backend && std::env::var_os("WGPU_POWER_PREFERENCE").is_none() {
        unsafe {
            std::env::set_var("WGPU_POWER_PREFERENCE", "low");
        }
    }

    iced::application(move || boot(use_lite_backend), update, view)
        .title(|app: &LumifyApp| {
            if let Some(t) = app.current_track() {
                format!("Lumify — {} - {}", t.title, t.artist)
            } else {
                "Lumify".to_string()
            }
        })
        .font(FONT_FREDOKA_SEMIBOLD)
        .font(FONT_MPLUS_ROUNDED_MEDIUM)
        .font(FONT_OUTFIT_REGULAR)
        .font(FONT_OUTFIT_MEDIUM)
        .font(FONT_OUTFIT_SEMIBOLD)
        .default_font(resolve_font(&FontChoice::Outfit))
        .subscription(subscription)
        .theme(theme)
        .window_size((1260.0, 810.0))
        .centered()
        .antialiasing(false)
        .run()
}

fn boot(is_lite_runtime: bool) -> (LumifyApp, Task<Message>) {
    let mut store = LumifyStore::open_default().ok();
    let mut settings = store
        .as_ref()
        .and_then(|s| s.load_settings().ok())
        .unwrap_or_default();

    if is_lite_runtime {
        settings.performance_mode = PerformanceMode::UltraLite;
    }

    let language = Language::from_code(&settings.language);

    let mut theme_cfg = store
        .as_ref()
        .and_then(|s| s.load_kv("theme_config_toml").ok().flatten())
        .and_then(|raw| ThemeConfig::from_toml(&raw).ok())
        .unwrap_or_else(ThemeConfig::material3_sakura);

    // Ensure rainbow prism border is never unexpectedly on unless explicitly toggled
    if !theme_cfg.prism_border {
        theme_cfg.glass_dispersion = 0.0;
    }

    let cover_dir = LumifyStore::default_data_dir().join("covers");
    let mut tracks = store
        .as_ref()
        .and_then(|s| s.list_tracks().ok())
        .unwrap_or_default();

    if tracks.is_empty()
        && !settings.music_folders.is_empty()
        && let Ok(scanned) = scan_local_folders(&settings.music_folders, &cover_dir)
        && !scanned.is_empty()
    {
        if let Some(st) = store.as_mut() {
            let _ = st.upsert_tracks(&scanned);
        }
        tracks = scanned;
    }

    if !tracks.iter().any(|t| t.source_uri == DEMO_SOUNDCHECK_URI) {
        tracks.insert(0, demo_soundcheck_track());
    }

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
    let cover_uv = theme_cfg.layout.cover_placement.approximate_uv();
    let springs = SpringBank::new(
        initial_glass,
        theme_cfg.layout.cover_size,
        cover_uv,
        theme_cfg.layout.dock_scale,
    );
    let scheme = theme_cfg.scheme();
    let audio = AudioEngine::spawn(settings.volume);
    let discord = DiscordPresenceManager::new(settings.discord.clone());
    let onboarding_active = !settings.onboarding_completed;
    let spotify_username_input = settings.spotify.username.clone().unwrap_or_default();
    let pre_mute_volume = settings.volume.max(0.5);

    let mut startup_tasks = Vec::new();
    if let FontChoice::CustomFile { path, .. } = &theme_cfg.font
        && let Ok(bytes) = std::fs::read(path)
    {
        startup_tasks.push(iced::font::load(bytes).map(Message::FontLoaded));
    }

    let app = LumifyApp {
        store,
        settings,
        language,
        theme_cfg,
        active_scheme: scheme,
        target_scheme: scheme,
        springs,
        is_lite_runtime,
        pending_restart_for_mode: false,
        active_tab: NavTab::Home,
        studio_tab: StudioTab::Surface,
        onboarding_active,
        onboarding_step: OnboardingStep::Welcome,
        edit_layout_mode: false,
        dragging_cover: false,
        window_size: (1260.0, 810.0),
        audio,
        tracks,
        current_track_index: Some(0),
        playback_status: PlaybackStatus::Stopped,
        position_ms: 0,
        duration_ms: 28_000,
        pre_mute_volume,
        shuffle: false,
        repeat: RepeatMode::Off,
        search_query: String::new(),
        provider_filter: None,
        spotify_username_input,
        lyrics: parse_lrc(demo_soundcheck_lrc()),
        active_lyric_index: None,
        discord,
        discord_preview: None,
        wallpaper,
        wallpaper_version: 1,
        notice: None,
        latest_release: None,
        checking_updates: false,
        last_frame: Instant::now(),
        shader_time: 0.0,
    };

    (app, Task::batch(startup_tasks))
}

fn update(app: &mut LumifyApp, message: Message) -> Task<Message> {
    match message {
        Message::FrameTick(now) => {
            let dt = (now - app.last_frame).as_secs_f32().clamp(0.001, 0.05);
            app.last_frame = now;

            if !app.is_lite_effective() {
                app.shader_time += dt;
            }
            app.springs.step(dt, app.theme_cfg.animation_intensity);

            let color_t = (dt * 9.0).clamp(0.0, 1.0);
            app.active_scheme = app.active_scheme.lerp(app.target_scheme, color_t);

            sync_audio_telemetry(app);
            Task::none()
        }
        Message::SlowTick => {
            sync_audio_telemetry(app);
            Task::none()
        }
        Message::WindowEvent {
            cursor,
            released,
            resized,
        } => {
            if let Some(sz) = resized {
                app.window_size = (sz.0.max(640.0), sz.1.max(480.0));
            }
            if app.dragging_cover {
                if let Some((cx, cy)) = cursor {
                    let nx = (cx / app.window_size.0.max(1.0)).clamp(0.06, 0.94);
                    let ny = (cy / app.window_size.1.max(1.0)).clamp(0.08, 0.85);
                    app.theme_cfg.layout.cover_placement =
                        CoverPlacement::FreeFloat { x: nx, y: ny };
                    app.springs.cover_x.set_target(nx);
                    app.springs.cover_y.set_target(ny);
                }
                if released {
                    app.dragging_cover = false;
                    app.persist_all();
                }
            }
            Task::none()
        }
        Message::SelectTab(tab) => {
            app.active_tab = tab;
            app.springs.press_pulse.impulse(6.5);
            Task::none()
        }
        Message::SelectStudioTab(tab) => {
            app.studio_tab = tab;
            app.springs.press_pulse.impulse(5.0);
            Task::none()
        }
        Message::SelectLanguage(lang) => {
            app.language = lang;
            app.settings.language = lang.code().to_string();
            app.springs.press_pulse.impulse(5.0);
            app.persist_all();
            Task::none()
        }
        Message::OnboardingNext => {
            if let Some(next) = app.onboarding_step.next() {
                app.onboarding_step = next;
                app.springs.step_progress.set_target(next.index() as f32);
                app.springs.press_pulse.impulse(7.0);
            }
            Task::none()
        }
        Message::OnboardingPrev => {
            if let Some(prev) = app.onboarding_step.prev() {
                app.onboarding_step = prev;
                app.springs.step_progress.set_target(prev.index() as f32);
                app.springs.press_pulse.impulse(5.0);
            }
            Task::none()
        }
        Message::CompleteOnboarding => {
            app.onboarding_active = false;
            app.settings.onboarding_completed = true;
            app.persist_all();
            Task::none()
        }
        Message::ReopenOnboarding => {
            app.onboarding_active = true;
            app.onboarding_step = OnboardingStep::Welcome;
            app.springs.step_progress.set_target(0.0);
            Task::none()
        }
        Message::ToggleEditLayout => {
            app.edit_layout_mode = !app.edit_layout_mode;
            app.dragging_cover = false;
            app.springs
                .edit_bar
                .set_target(if app.edit_layout_mode { 1.0 } else { 0.0 });
            app.springs.press_pulse.impulse(7.0);
            Task::none()
        }
        Message::SetCoverPlacement(placement) => {
            app.theme_cfg.layout.cover_placement = placement;
            let uv = placement.approximate_uv();
            app.springs.cover_x.set_target(uv[0]);
            app.springs.cover_y.set_target(uv[1]);
            app.springs.cover_size.impulse(8.0);
            app.persist_all();
            Task::none()
        }
        Message::SetCoverSize(sz) => {
            let clamped = sz.clamp(120.0, 340.0);
            app.theme_cfg.layout.cover_size = clamped;
            app.springs.cover_size.set_target(clamped);
            app.persist_all();
            Task::none()
        }
        Message::BeginCoverDrag => {
            if app.edit_layout_mode {
                let uv = app.theme_cfg.layout.cover_placement.approximate_uv();
                app.theme_cfg.layout.cover_placement =
                    CoverPlacement::FreeFloat { x: uv[0], y: uv[1] };
                app.dragging_cover = true;
                app.springs.cover_size.impulse(6.0);
            }
            Task::none()
        }
        Message::SetNavLayout(nl) => {
            app.theme_cfg.layout.nav_layout = nl;
            app.springs.press_pulse.impulse(6.0);
            app.persist_all();
            Task::none()
        }
        Message::SetDockLayout(dl) => {
            app.theme_cfg.layout.dock_layout = dl;
            app.springs.press_pulse.impulse(6.0);
            app.persist_all();
            Task::none()
        }
        Message::SetDockScale(sc) => {
            let c = sc.clamp(0.85, 1.25);
            app.theme_cfg.layout.dock_scale = c;
            app.springs.dock_scale.set_target(c);
            app.persist_all();
            Task::none()
        }
        Message::ResetLayout => {
            let def = LayoutConfig::default();
            app.theme_cfg.layout = def;
            let uv = def.cover_placement.approximate_uv();
            app.springs.cover_size.set_target(def.cover_size);
            app.springs.cover_x.set_target(uv[0]);
            app.springs.cover_y.set_target(uv[1]);
            app.springs.dock_scale.set_target(def.dock_scale);
            app.persist_all();
            Task::none()
        }
        Message::PlayTrackByIndex(idx) => {
            start_track(app, idx);
            Task::none()
        }
        Message::PlayDemoSoundcheck => {
            if let Some(idx) = app
                .tracks
                .iter()
                .position(|t| t.source_uri == DEMO_SOUNDCHECK_URI)
            {
                start_track(app, idx);
            }
            Task::none()
        }
        Message::TogglePlayPause => {
            app.springs.press_pulse.impulse(8.5);
            if app.playback_status == PlaybackStatus::Stopped {
                let idx = app.current_track_index.unwrap_or(0);
                if !app.tracks.is_empty() {
                    start_track(app, idx.min(app.tracks.len() - 1));
                }
            } else {
                app.audio.toggle_pause();
                sync_audio_telemetry(app);
            }
            Task::none()
        }
        Message::NextTrack => {
            if !app.tracks.is_empty() {
                let next = match app.current_track_index {
                    Some(i) => (i + 1) % app.tracks.len(),
                    None => 0,
                };
                start_track(app, next);
            }
            Task::none()
        }
        Message::PrevTrack => {
            if !app.tracks.is_empty() {
                let prev = match app.current_track_index {
                    Some(0) | None => app.tracks.len() - 1,
                    Some(i) => i - 1,
                };
                start_track(app, prev);
            }
            Task::none()
        }
        Message::SeekToRatio(ratio) => {
            let target_ms = (ratio.clamp(0.0, 1.0) * app.duration_ms as f32) as u64;
            app.position_ms = target_ms;
            app.audio.seek(Duration::from_millis(target_ms));
            Task::none()
        }
        Message::SetVolume(vol) => {
            let v = vol.clamp(0.0, 1.0);
            if v > 0.05 {
                app.pre_mute_volume = v;
            }
            app.settings.volume = v;
            app.audio.set_volume(v);
            app.persist_all();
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
            app.persist_all();
            Task::none()
        }
        Message::ToggleShuffle => {
            app.shuffle = !app.shuffle;
            app.springs.press_pulse.impulse(5.0);
            Task::none()
        }
        Message::CycleRepeat => {
            app.repeat = match app.repeat {
                RepeatMode::Off => RepeatMode::All,
                RepeatMode::All => RepeatMode::One,
                RepeatMode::One => RepeatMode::Off,
            };
            app.springs.press_pulse.impulse(5.0);
            Task::none()
        }
        Message::SearchChanged(q) => {
            app.search_query = q;
            Task::none()
        }
        Message::FilterProvider(kind) => {
            app.provider_filter = kind;
            Task::none()
        }
        Message::PickMusicFolder => Task::perform(
            async {
                rfd::AsyncFileDialog::new()
                    .set_title("Müzik Klasörü Seç")
                    .pick_folder()
                    .await
                    .map(|h| h.path().to_string_lossy().to_string())
            },
            Message::MusicFolderPicked,
        ),
        Message::MusicFolderPicked(Some(folder)) => {
            if !app.settings.music_folders.contains(&folder) {
                app.settings.music_folders.push(folder);
                app.persist_all();
            }
            rescan_local_library(app);
            Task::none()
        }
        Message::MusicFolderPicked(None) => Task::none(),
        Message::RescanLibrary => {
            rescan_local_library(app);
            Task::none()
        }
        Message::SpotifyUsernameChanged(v) => {
            app.spotify_username_input = v;
            Task::none()
        }
        Message::ConnectSpotifyPremium => {
            let trimmed = app.spotify_username_input.trim();
            if !trimmed.is_empty() {
                app.settings.spotify.connected = true;
                app.settings.spotify.username = Some(trimmed.to_string());
                app.persist_all();
            }
            Task::none()
        }
        Message::DisconnectSpotifyPremium => {
            app.settings.spotify.connected = false;
            app.settings.spotify.username = None;
            app.persist_all();
            Task::none()
        }
        Message::SetThemeStyle(style) => {
            app.theme_cfg.apply_surface_style(style);
            app.springs.press_pulse.impulse(8.0);
            apply_theme_targets(app);
            app.persist_all();
            Task::none()
        }
        Message::ToggleColorMode => {
            app.theme_cfg.color_mode = match app.theme_cfg.color_mode {
                ColorMode::Dark => ColorMode::Light,
                ColorMode::Light => ColorMode::Dark,
            };
            apply_theme_targets(app);
            app.persist_all();
            Task::none()
        }
        Message::TogglePrismBorder(enabled) => {
            app.theme_cfg.prism_border = enabled;
            app.theme_cfg.glass_dispersion = if enabled { 0.65 } else { 0.0 };
            app.persist_all();
            Task::none()
        }
        Message::SetGlassRefraction(v) => {
            app.theme_cfg.glass_refraction = v.clamp(0.0, 1.0);
            if app.theme_cfg.style == ThemeStyle::Material3 && v > 0.05 {
                app.theme_cfg.style = ThemeStyle::Custom;
            }
            apply_theme_targets(app);
            app.persist_all();
            Task::none()
        }
        Message::SetGlassDispersion(v) => {
            app.theme_cfg.glass_dispersion = v.clamp(0.0, 1.0);
            app.persist_all();
            Task::none()
        }
        Message::SetGlassRimGlow(v) => {
            app.theme_cfg.glass_rim_glow = v.clamp(0.0, 1.0);
            app.persist_all();
            Task::none()
        }
        Message::SetGlassOpacity(v) => {
            app.theme_cfg.glass_opacity = v.clamp(0.10, 0.96);
            apply_theme_targets(app);
            app.persist_all();
            Task::none()
        }
        Message::SetBorderWidth(v) => {
            app.theme_cfg.border_width = v.clamp(0.0, 2.5);
            app.persist_all();
            Task::none()
        }
        Message::SetCornerRadius(v) => {
            app.theme_cfg.corner_radius = v.clamp(8.0, 30.0);
            app.persist_all();
            Task::none()
        }
        Message::SetAnimationIntensity(v) => {
            app.theme_cfg.animation_intensity = v.clamp(0.4, 1.6);
            app.springs.press_pulse.impulse(6.0);
            app.persist_all();
            Task::none()
        }
        Message::SelectPalette(idx) => {
            app.theme_cfg.palette_index = idx;
            app.theme_cfg.use_custom_palette = false;
            app.springs.press_pulse.impulse(6.0);
            apply_theme_targets(app);
            app.persist_all();
            Task::none()
        }
        Message::ToggleCustomPalette(enabled) => {
            app.theme_cfg.use_custom_palette = enabled;
            apply_theme_targets(app);
            app.persist_all();
            Task::none()
        }
        Message::CustomPrimaryChanged(hex) => {
            app.theme_cfg.custom_palette.primary_hex = hex;
            app.theme_cfg.use_custom_palette = true;
            apply_theme_targets(app);
            app.persist_all();
            Task::none()
        }
        Message::CustomSecondaryChanged(hex) => {
            app.theme_cfg.custom_palette.secondary_hex = hex;
            app.theme_cfg.use_custom_palette = true;
            apply_theme_targets(app);
            app.persist_all();
            Task::none()
        }
        Message::CustomTertiaryChanged(hex) => {
            app.theme_cfg.custom_palette.tertiary_hex = hex;
            app.theme_cfg.use_custom_palette = true;
            apply_theme_targets(app);
            app.persist_all();
            Task::none()
        }
        Message::CustomBackgroundChanged(hex) => {
            app.theme_cfg.custom_palette.background_hex = hex;
            app.theme_cfg.use_custom_palette = true;
            apply_theme_targets(app);
            app.persist_all();
            Task::none()
        }
        Message::CustomSurfaceChanged(hex) => {
            app.theme_cfg.custom_palette.surface_hex = hex;
            app.theme_cfg.use_custom_palette = true;
            apply_theme_targets(app);
            app.persist_all();
            Task::none()
        }
        Message::SetBlurLayout(layout) => {
            app.theme_cfg.blur_layout = layout;
            app.springs.press_pulse.impulse(6.0);
            app.persist_all();
            Task::none()
        }
        Message::SetBlur(v) => {
            app.theme_cfg.blur_intensity = v.clamp(0.0, 1.0);
            app.persist_all();
            Task::none()
        }
        Message::SetDarkness(v) => {
            app.theme_cfg.darkness = v.clamp(0.0, 0.92);
            app.persist_all();
            Task::none()
        }
        Message::SetBlurAnchorX(v) => {
            app.theme_cfg.blur_anchor_x = v.clamp(0.0, 1.0);
            app.theme_cfg.blur_layout = BlurLayout::CustomAnchor;
            app.persist_all();
            Task::none()
        }
        Message::SetBlurAnchorY(v) => {
            app.theme_cfg.blur_anchor_y = v.clamp(0.0, 1.0);
            app.theme_cfg.blur_layout = BlurLayout::CustomAnchor;
            app.persist_all();
            Task::none()
        }
        Message::SetBlurSpread(v) => {
            app.theme_cfg.blur_spread = v.clamp(0.15, 1.0);
            app.persist_all();
            Task::none()
        }
        Message::SetBlurMotionSpeed(v) => {
            app.theme_cfg.blur_motion_speed = v.clamp(0.0, 2.0);
            app.persist_all();
            Task::none()
        }
        Message::SetMusicReactivity(v) => {
            app.theme_cfg.music_reactivity = v.clamp(0.0, 1.5);
            app.persist_all();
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
                    app.persist_all();
                }
                Err(err) => {
                    app.notice = Some(err);
                }
            }
            Task::none()
        }
        Message::BackgroundImagePicked(None) => Task::none(),
        Message::ClearBackgroundImage => {
            app.wallpaper = None;
            app.theme_cfg.background = BackgroundSource::DynamicCover;
            app.persist_all();
            Task::none()
        }
        Message::SelectFont(choice) => {
            app.theme_cfg.font = choice;
            app.persist_all();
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
                    app.persist_all();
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
                Ok(()) => {
                    app.notice = Some(format!("{}", out_path.display()));
                }
                Err(err) => {
                    app.notice = Some(format!("{err}"));
                }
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
            if let Ok(exe) = std::env::current_exe() {
                let mut cmd = std::process::Command::new(exe);
                if app.settings.performance_mode.is_lite() {
                    cmd.arg("--lite");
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
            app.persist_all();
            Task::none()
        }
        Message::ToggleDiscordLyrics(v) => {
            app.settings.discord.show_live_lyrics = v;
            app.discord.update_config(app.settings.discord.clone());
            app.persist_all();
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
                Ok(info) => {
                    app.latest_release = info;
                }
                Err(err) => {
                    app.notice = Some(err);
                }
            }
            Task::none()
        }
        Message::ClearNotice => {
            app.notice = None;
            Task::none()
        }
    }
}

fn start_track(app: &mut LumifyApp, idx: usize) {
    let Some(track) = app.tracks.get(idx).cloned() else {
        return;
    };
    app.current_track_index = Some(idx);
    app.duration_ms = track.duration_ms;
    app.position_ms = 0;
    app.playback_status = PlaybackStatus::Playing;
    app.springs.play_morph.set_target(1.0);
    app.springs.press_pulse.impulse(9.0);
    app.springs.cover_size.impulse(7.0);

    if track.source_uri == DEMO_SOUNDCHECK_URI {
        app.lyrics = parse_lrc(demo_soundcheck_lrc());
    } else {
        let lrc_path = PathBuf::from(&track.source_uri).with_extension("lrc");
        if let Ok(raw) = std::fs::read_to_string(&lrc_path) {
            app.lyrics = parse_lrc(&raw);
        } else {
            app.lyrics.clear();
        }
    }
    app.active_lyric_index = None;
    app.audio.play_uri(track.source_uri, track.duration_ms);
}

fn sync_audio_telemetry(app: &mut LumifyApp) {
    let snap = app.audio.snapshot();
    app.playback_status = snap.status;
    app.position_ms = snap.position_ms;
    if snap.duration_ms > 0 {
        app.duration_ms = snap.duration_ms;
    }
    app.springs
        .play_morph
        .set_target(if snap.status == PlaybackStatus::Playing {
            1.0
        } else {
            0.0
        });
    app.springs.audio_energy.set_target(snap.energy);

    if let Some(err) = snap.last_error {
        app.notice = Some(err);
    }

    if snap.track_finished {
        app.audio.acknowledge_finished();
        match app.repeat {
            RepeatMode::One => {
                if let Some(i) = app.current_track_index {
                    start_track(app, i);
                }
            }
            RepeatMode::All => {
                if !app.tracks.is_empty() {
                    let next = app
                        .current_track_index
                        .map(|i| (i + 1) % app.tracks.len())
                        .unwrap_or(0);
                    start_track(app, next);
                }
            }
            RepeatMode::Off => {}
        }
    }

    app.active_lyric_index = active_line_at(&app.lyrics, app.position_ms).map(|(i, _)| i);
    let current = app.current_track().cloned();
    let lyric_line = app.active_lyric_text().map(str::to_string);
    app.discord_preview = app.discord.sync_now_playing(
        current.as_ref(),
        lyric_line.as_deref(),
        app.playback_status == PlaybackStatus::Playing,
    );
}

fn rescan_local_library(app: &mut LumifyApp) {
    let cover_dir = LumifyStore::default_data_dir().join("covers");
    if let Ok(mut scanned) = scan_local_folders(&app.settings.music_folders, &cover_dir) {
        if let Some(store) = app.store.as_mut() {
            let _ = store.upsert_tracks(&scanned);
        }
        if !scanned.iter().any(|t| t.source_uri == DEMO_SOUNDCHECK_URI) {
            scanned.insert(0, demo_soundcheck_track());
        }
        app.tracks = scanned;
    }
}

fn apply_theme_targets(app: &mut LumifyApp) {
    app.target_scheme = app.theme_cfg.scheme();
    let target_glass = if app.is_lite_effective() {
        0.0
    } else {
        app.theme_cfg.target_glass_mix()
    };
    app.springs.glass_mix.set_target(target_glass);
}

fn subscription(app: &LumifyApp) -> Subscription<Message> {
    let slow = iced::time::every(Duration::from_millis(500)).map(|_| Message::SlowTick);

    let win_events = event::listen_with(|ev, _status, _id| match ev {
        Event::Window(window::Event::Resized(sz)) => Some(Message::WindowEvent {
            cursor: None,
            released: false,
            resized: Some((sz.width, sz.height)),
        }),
        Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::WindowEvent {
            cursor: Some((position.x, position.y)),
            released: false,
            resized: None,
        }),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
            Some(Message::WindowEvent {
                cursor: None,
                released: true,
                resized: None,
            })
        }
        _ => None,
    });

    let needs_frame_loop = app.springs.any_active()
        || app.active_scheme != app.target_scheme
        || (!app.is_lite_effective() && app.theme_cfg.blur_motion_speed > 0.01)
        || (!app.is_lite_effective() && app.playback_status == PlaybackStatus::Playing);

    if needs_frame_loop {
        Subscription::batch([slow, win_events, window::frames().map(Message::FrameTick)])
    } else {
        Subscription::batch([slow, win_events])
    }
}

fn theme(app: &LumifyApp) -> Theme {
    match app.theme_cfg.color_mode {
        ColorMode::Dark => Theme::Dark,
        ColorMode::Light => Theme::Light,
    }
}

fn view(app: &LumifyApp) -> Element<'_, Message> {
    let foreground = if app.onboarding_active {
        view_onboarding(app)
    } else {
        view_shell(app)
    };

    if app.is_lite_effective() {
        let bg = to_iced(app.active_scheme.background);
        return container(foreground)
            .width(Fill)
            .height(Fill)
            .style(move |_| iced::widget::container::Style {
                background: Some(iced::Background::Color(bg)),
                ..Default::default()
            })
            .into();
    }

    // In CoverHalo mode, the GPU background blur dynamically follows the live spring-animated cover position!
    let live_anchor = if app.theme_cfg.blur_layout == BlurLayout::CoverHalo {
        [
            app.springs.cover_x.value.clamp(0.05, 0.95),
            app.springs.cover_y.value.clamp(0.05, 0.95),
        ]
    } else {
        [app.theme_cfg.blur_anchor_x, app.theme_cfg.blur_anchor_y]
    };

    let backdrop = shader(BackdropProgram {
        time: app.shader_time,
        blur_intensity: app.theme_cfg.blur_intensity,
        darkness: app.theme_cfg.darkness,
        glass_mix: app.springs.glass_mix.value.clamp(0.0, 1.0),
        audio_energy: app.springs.audio_energy.value.clamp(0.0, 1.0),
        blur_layout: app.theme_cfg.blur_layout,
        anchor: live_anchor,
        blur_spread: app.theme_cfg.blur_spread,
        motion_speed: app.theme_cfg.blur_motion_speed,
        music_reactivity: app.theme_cfg.music_reactivity,
        primary: app.active_scheme.primary,
        secondary: app.active_scheme.secondary,
        tertiary: app.active_scheme.tertiary,
        surface: app.active_scheme.background,
        wallpaper: app.wallpaper.clone(),
    })
    .width(Fill)
    .height(Fill);

    stack![backdrop, foreground].width(Fill).height(Fill).into()
}
