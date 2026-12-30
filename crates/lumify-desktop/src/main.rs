mod shaders;
mod state;
mod style;
mod views;
mod visualizer;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::widget::{container, shader, stack};
use iced::{Element, Fill, Subscription, Task, Theme, window};
use lumify_audio::{AudioEngine, DEMO_SOUNDCHECK_URI};
use lumify_core::{
    LumifyStore, PerformanceMode, PlaybackStatus, RepeatMode, current_process_memory,
};
use lumify_discord::DiscordPresenceManager;
use lumify_lyrics::{active_line_at, parse_lrc};
use lumify_providers::{demo_soundcheck_lrc, demo_soundcheck_track, scan_local_folders};
use lumify_theme::{BackgroundSource, ColorMode, FontChoice, ThemeConfig, ThemeStyle};

use crate::shaders::BackdropProgram;
use crate::state::{LumifyApp, Message, NavTab, OnboardingStep, SpringBank, load_wallpaper_texture};
use crate::style::to_iced;
use crate::views::{onboarding::view_onboarding, shell::view_shell};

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
        // Sound: executed once at process startup before Iced or Tokio spawns any threads.
        unsafe {
            std::env::set_var("ICED_BACKEND", "tiny-skia");
        }
    } else if !use_lite_backend && std::env::var_os("WGPU_POWER_PREFERENCE").is_none() {
        // Prefer low-power/low-VRAM GPU allocation profile for strict memory discipline.
        unsafe {
            std::env::set_var("WGPU_POWER_PREFERENCE", "low");
        }
    }

    iced::application(
        move || boot(use_lite_backend),
        update,
        view,
    )
    .title(|app: &LumifyApp| {
        if let Some(t) = app.current_track() {
            format!("Lumify — {} - {}", t.title, t.artist)
        } else {
            "Lumify".to_string()
        }
    })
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

    let theme_cfg = store
        .as_ref()
        .and_then(|s| s.load_kv("theme_config_toml").ok().flatten())
        .and_then(|raw| ThemeConfig::from_toml(&raw).ok())
        .unwrap_or_else(ThemeConfig::material3_default);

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

    let initial_glass = match theme_cfg.style {
        ThemeStyle::Material3 => 0.0,
        ThemeStyle::LiquidGlass => 1.0,
    };
    let scheme = theme_cfg.scheme();
    let audio = AudioEngine::spawn(settings.volume);
    let discord = DiscordPresenceManager::new(settings.discord.clone());
    let onboarding_active = !settings.onboarding_completed;
    let seed_hex_input = theme_cfg.seed_hex.clone();
    let spotify_username_input = settings.spotify.username.clone().unwrap_or_default();

    let mut startup_tasks = Vec::new();
    if let FontChoice::CustomFile { path, .. } = &theme_cfg.font
        && let Ok(bytes) = std::fs::read(path)
    {
        startup_tasks.push(iced::font::load(bytes).map(Message::FontLoaded));
    }

    let app = LumifyApp {
        store,
        settings,
        theme_cfg,
        presets: ThemeConfig::builtin_presets(),
        active_scheme: scheme,
        target_scheme: scheme,
        springs: SpringBank::new(initial_glass),
        is_lite_runtime,
        pending_restart_for_mode: false,
        active_tab: NavTab::Library,
        onboarding_active,
        onboarding_step: OnboardingStep::Welcome,
        audio,
        tracks,
        current_track_index: None,
        playback_status: PlaybackStatus::Stopped,
        position_ms: 0,
        duration_ms: 0,
        shuffle: false,
        repeat: RepeatMode::Off,
        search_query: String::new(),
        provider_filter: None,
        spotify_username_input,
        lyrics: Vec::new(),
        active_lyric_index: None,
        discord,
        discord_preview: None,
        wallpaper,
        wallpaper_version: 1,
        seed_hex_input,
        notice: None,
        latest_release: None,
        checking_updates: false,
        memory: current_process_memory(),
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

            // Smooth spring-like palette interpolation
            let color_t = (dt * 9.0).clamp(0.0, 1.0);
            app.active_scheme = app.active_scheme.lerp(app.target_scheme, color_t);

            // Poll lightweight audio telemetry
            sync_audio_telemetry(app);
            Task::none()
        }
        Message::SlowTick => {
            app.refresh_memory();
            sync_audio_telemetry(app);
            Task::none()
        }
        Message::SelectTab(tab) => {
            app.active_tab = tab;
            app.springs.press_pulse.impulse(6.5);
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
        Message::OnboardingJump(step) => {
            app.onboarding_step = step;
            app.springs.step_progress.set_target(step.index() as f32);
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
            if app.current_track_index.is_none() {
                if !app.tracks.is_empty() {
                    start_track(app, 0);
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
            app.settings.volume = vol.clamp(0.0, 1.0);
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
                    .set_title("Muzik Klasoru Sec")
                    .pick_folder()
                    .await
                    .map(|h| h.path().to_string_lossy().to_string())
            },
            Message::MusicFolderPicked,
        ),
        Message::MusicFolderPicked(Some(folder)) => {
            if !app.settings.music_folders.contains(&folder) {
                app.settings.music_folders.push(folder.clone());
                app.persist_all();
            }
            rescan_local_library(app);
            app.notice = Some(format!("Klasor eklendi ve tarandi: {folder}"));
            Task::none()
        }
        Message::MusicFolderPicked(None) => Task::none(),
        Message::RescanLibrary => {
            rescan_local_library(app);
            app.notice = Some(format!(
                "Kutuphane guncellendi: {} parca bulundu.",
                app.tracks.len()
            ));
            Task::none()
        }
        Message::SpotifyUsernameChanged(v) => {
            app.spotify_username_input = v;
            Task::none()
        }
        Message::ConnectSpotifyPremium => {
            let trimmed = app.spotify_username_input.trim();
            if trimmed.is_empty() {
                app.notice = Some("Lutfen Spotify Premium kullanici adini gir.".into());
            } else {
                app.settings.spotify.connected = true;
                app.settings.spotify.username = Some(trimmed.to_string());
                app.persist_all();
                app.notice = Some(format!(
                    "Spotify Premium profili kaydedildi ({trimmed}). Faz 2 librespot oturumu icin hazir."
                ));
            }
            Task::none()
        }
        Message::DisconnectSpotifyPremium => {
            app.settings.spotify.connected = false;
            app.settings.spotify.username = None;
            app.persist_all();
            app.notice = Some("Spotify Premium baglantisi kesildi.".into());
            Task::none()
        }
        Message::ApplyPreset(idx) => {
            if let Some(preset) = app.presets.get(idx).cloned() {
                let existing_bg = match &app.theme_cfg.background {
                    BackgroundSource::CustomImage(p) => Some(BackgroundSource::CustomImage(p.clone())),
                    _ => None,
                };
                app.theme_cfg = preset;
                if let Some(bg) = existing_bg {
                    app.theme_cfg.background = bg;
                }
                app.seed_hex_input = app.theme_cfg.seed_hex.clone();
                apply_theme_targets(app);
                app.persist_all();
            }
            Task::none()
        }
        Message::SetThemeStyle(style) => {
            app.theme_cfg.style = style;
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
        Message::SetSeedHex(hex) => {
            app.seed_hex_input = hex.clone();
            if lumify_theme::Rgba::from_hex(&hex).is_some() {
                app.theme_cfg.seed_hex = hex;
                apply_theme_targets(app);
                app.persist_all();
            }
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
        Message::SetGlassRefraction(v) => {
            app.theme_cfg.glass_refraction = v.clamp(0.0, 1.0);
            app.persist_all();
            Task::none()
        }
        Message::SetGlassOpacity(v) => {
            app.theme_cfg.glass_opacity = v.clamp(0.10, 0.85);
            app.persist_all();
            Task::none()
        }
        Message::SetCornerRadius(v) => {
            app.theme_cfg.corner_radius = v.clamp(8.0, 30.0);
            app.persist_all();
            Task::none()
        }
        Message::SetAnimationIntensity(v) => {
            app.theme_cfg.animation_intensity = v.clamp(0.5, 1.5);
            app.springs.press_pulse.impulse(6.0);
            app.persist_all();
            Task::none()
        }
        Message::PickBackgroundImage => Task::perform(
            async {
                rfd::AsyncFileDialog::new()
                    .set_title("Arka Plan Gorseli Sec")
                    .add_filter("Gorseller", &["png", "jpg", "jpeg", "webp"])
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
                    app.notice = Some("Ozel arka plan gorseli yuklendi.".into());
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
                    .set_title("Yazi Tipi Dosyasi Sec")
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
                        family_name: family.clone(),
                    };
                    app.persist_all();
                    app.notice = Some(format!("Ozel yazi tipi yuklendi: {family}"));
                    iced::font::load(bytes).map(Message::FontLoaded)
                }
                Err(err) => {
                    app.notice = Some(format!("Font okunamadi: {err}"));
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
                    app.notice = Some(format!("Tema kaydedildi: {}", out_path.display()));
                }
                Err(err) => {
                    app.notice = Some(format!("Tema disa aktarilamadi: {err}"));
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
            if app.pending_restart_for_mode {
                app.notice = Some(
                    "Cizici motoru (wgpu <-> tiny-skia) degisimi icin Ayarlar'dan yeniden baslatabilirsin."
                        .into(),
                );
            }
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
            app.notice = Some("Yeniden baslatma basarisiz oldu, uygulamayi elle acabilirsin.".into());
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
        Message::ToggleRamTelemetry(v) => {
            app.settings.show_ram_telemetry = v;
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
                        .map_err(|e| format!("Guncelleme denetlenemedi: {e}"))
                },
                Message::UpdateCheckFinished,
            )
        }
        Message::UpdateCheckFinished(res) => {
            app.checking_updates = false;
            match res {
                Ok(info) => {
                    app.latest_release = info.clone();
                    if let Some(r) = info {
                        app.notice = Some(if r.is_newer {
                            format!("Yeni Lumify surumu hazir: {}", r.tag_name)
                        } else {
                            format!("Lumify guncel ({})", r.tag_name)
                        });
                    } else {
                        app.notice = Some("Henuz yayinlanmis GitHub surumu bulunamadi.".into());
                    }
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

    if track.source_uri == DEMO_SOUNDCHECK_URI {
        app.lyrics = parse_lrc(demo_soundcheck_lrc());
    } else {
        // Check sidecar `.lrc` file next to the local audio file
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
    app.springs.play_morph.set_target(if snap.status == PlaybackStatus::Playing {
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
        match app.theme_cfg.style {
            ThemeStyle::Material3 => 0.0,
            ThemeStyle::LiquidGlass => 1.0,
        }
    };
    app.springs.glass_mix.set_target(target_glass);
}

fn subscription(app: &LumifyApp) -> Subscription<Message> {
    let slow = iced::time::every(Duration::from_millis(500)).map(|_| Message::SlowTick);

    let needs_frame_loop = app.springs.any_active()
        || app.active_scheme != app.target_scheme
        || (!app.is_lite_effective() && app.playback_status == PlaybackStatus::Playing)
        || (!app.is_lite_effective() && app.theme_cfg.style == ThemeStyle::LiquidGlass);

    if needs_frame_loop {
        Subscription::batch([slow, window::frames().map(Message::FrameTick)])
    } else {
        slow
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

    let backdrop = shader(BackdropProgram {
        time: app.shader_time,
        blur_intensity: app.theme_cfg.blur_intensity,
        darkness: app.theme_cfg.darkness,
        glass_mix: app.springs.glass_mix.value.clamp(0.0, 1.0),
        audio_energy: app.springs.audio_energy.value.clamp(0.0, 1.0),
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
