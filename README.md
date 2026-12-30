# Lumify

Lumify is a pure-Rust, open-source music player for Linux and Windows (with a modular core designed for Android), engineered for tactile Material 3 and Liquid Glass visuals, spring-physics animations, deep customization, and strict memory discipline.

## Highlights

- **100% Pure Rust**: Modular Cargo workspace built on `iced 0.14` (`wgpu` + `tiny-skia`) and `rodio`/`symphonia`.
- **Material 3 & Liquid Glass**: Launches with a clean Material 3 theme and lets you morph into GPU-accelerated Liquid Glass with real WGSL refraction, specular rim lighting, custom background images, adjustable blur, darkness/scrim, accent colors, and custom fonts.
- **Extreme Spring Physics**: Damped harmonic spring engine for tactile controls, navigation morphing, and interactive onboarding.
- **Two Performance Modes**:
  - **Full Mode (<= 250 MB RAM)**: GPU WGSL shaders, backdrop blur, Liquid Glass, animated visualizers, and background media.
  - **Ultra-Lite Mode (~50 MB RAM, 0 MB VRAM)**: Switches to the `tiny-skia` software backend, disables shaders/blur/video caches, and keeps lightweight UI animations and full audio playback active.
- **Multi-Source Architecture**: Local audio library (FLAC, MP3, OGG, WAV, M4A), with modular provider interfaces for YouTube Music, SoundCloud, and Spotify Premium (`librespot`), plus synced LRC lyrics, Discord Rich Presence with live lyrics, offline downloads, and GitHub Releases self-updates.

## Running

```bash
# Full GPU mode (wgpu + Liquid Glass / Dual-Kawase blur shaders)
cargo run --release -p lumify-desktop

# Ultra-Lite mode (~50 MB RAM target, software renderer, 0 MB VRAM)
cargo run --release -p lumify-desktop -- --lite
```

## Workspace Layout

- `crates/lumify-core`: Shared data models, SQLite storage, settings, and live RSS memory monitor.
- `crates/lumify-theme`: Material 3 & Liquid Glass theme engine, TOML presets, and damped spring physics.
- `crates/lumify-audio`: Pure-Rust audio playback engine (`rodio` + `symphonia`).
- `crates/lumify-providers`: `MusicProvider` trait, local folder scanner (`lofty`), and external provider adapters.
- `crates/lumify-lyrics`: Time-synced LRC lyric parser and resolver.
- `crates/lumify-discord`: Cross-platform Discord IPC Rich Presence with rate-limited live lyrics.
- `crates/lumify-updater`: GitHub Releases update checker and verifier.
- `crates/lumify-desktop`: Desktop UI, WGSL shaders, onboarding flow, theme studio, and player views.
