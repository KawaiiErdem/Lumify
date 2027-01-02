<div align="center">

<img src="crates/lumify-desktop/assets/lumify-icon.png" alt="Lumify Logo" width="128" height="128" />

# Lumify

**A next-generation, richly animated, ultra-lightweight desktop music streaming & experience app built in 100% Pure Rust.**  
*by **Lumi Studio***

[![Version](https://img.shields.io/badge/version-v1.4.0-F06B9B?style=for-the-badge)](https://github.com/KawaiiErdem/Lumify/releases/tag/v1.4.0)
[![Language](https://img.shields.io/badge/Rust-100%25_Pure-DEA584?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Linux_%7C_Windows_%7C_Android-7E57C2?style=for-the-badge)](https://github.com/KawaiiErdem/Lumify/releases)
[![License](https://img.shields.io/badge/License-MIT-4ED4B4?style=for-the-badge)](LICENSE)

</div>

---

## Why Lumify?

Most modern desktop music players ship an entire Chromium / Electron browser under the hood — burning 500–900 MB of RAM for a single window, capping UI smoothness at 60 FPS, and offering almost zero visual customization.

**Lumify** is built from scratch in **100% pure Rust** (`iced` + `wgpu` + `rodio` + `rusqlite`):
- **140+ FPS GPU-accelerated UI** with hardware **4× MSAA antialiasing**
- **247.5 MB average RAM under live load (Full Mode)** and a **0-VRAM Ultra-Lite CPU Mode**
- **34 MB single binary** — zero Electron bloat, zero browser runtime
- **Spotify, YouTube Music, and SoundCloud** unified in one sleek workspace

---

## Screenshots

### Fullscreen Synced Lyrics & Real-Time 3-Band Visualizer (Dark & Light Mode)
| Dark Mode (3-Band Curtain + Live Karaoke) | Light Mode (Feathered Cover & Crisp Lyrics) |
| :---: | :---: |
| ![Lumify Fullscreen Dark](docs/screenshots/full_06_fullscreen_lyrics_dark.png) | ![Lumify Fullscreen Light](docs/screenshots/full_05_fullscreen_lyrics_light.png) |

### Library, Playlists & Lumiya
| Playlist Hero & Right-Panel Cover Bleed | Lumiya (Optical Frosted Backdrop Blur) |
| :---: | :---: |
| ![Lumify Playlist Hero](docs/screenshots/full_01_playlist_hero_right_bleed.png) | ![Lumify Lumiya](docs/screenshots/full_04_lumiya_blurred_modal.png) |

---

## Lumify v1.0.0 vs Spotify Desktop — Live Benchmarks

<div align="center">
  <img src="docs/screenshots/benchmark_lumify_vs_spotify.png" alt="Lumify v1.0.0 vs Spotify Benchmark" width="100%" />
</div>

*(Measured on Arch Linux / Wayland with the `lumify-desktop v1.0.0` release binary during 6 live scene transitions, GPU shader blur, active audio engine, Discord IPC, and online discovery.)*

| Feature / Metric | **Lumify v1.0.0 (Full — GPU)** | **Lumify v1.0.0 (Ultra-Lite — CPU)** | **Spotify Desktop (Chromium / CEF)** |
| :--- | :---: | :---: | :---: |
| **Architecture** | 100% Pure Rust (`wgpu` + `rodio`) | 100% Pure Rust (`tiny-skia` CPU) | Chromium / CEF + JS (6–9 processes) |
| **Binary / Install Size** | **34 MB** (single binary) | **34 MB** (same binary) | ~350–500 MB |
| **Cold-Start RAM** | **5.4 MB** | **5.4 MB** | ~250+ MB |
| **Avg. RAM Under Live Load (RSS)** | **247.5 MB** | **97.3 MB** | ~450–900 MB |
| **Live Frame Rate (FPS)** | **~141 FPS** (`7.08 ms/frame`) | **~40 FPS** (0 MB VRAM) | 60 FPS (`16.6 ms/frame`) |
| **Antialiasing** | Hardware **4× MSAA** | Software AA | Browser compositor |
| **Theme Engine** | Material, Liquid Glass, Manga, Sakura, 20 Palettes + Custom Backgrounds | Clean flat theme | Single fixed theme |
| **Dynamic Cover Color** | Live dominant color + fullscreen 3-band reactive backdrop | Supported | Limited |
| **Synced Lyrics** | Word/syllable tracking + 20+ language translation + auto slowed/sped-up sync | Supported | Basic line sync (no translation) |
| **Discord Rich Presence** | Built-in, zero config, live lyrics & timestamps | Built-in, zero config | Requires 3rd-party plugin |
| **OS Media Controls** | Universal **MPRIS2** (Linux) + mouse side buttons + Bluetooth headsets | Universal **MPRIS2** | Supported |
| **Real-Time 5-Band EQ + Bass** | Built-in Biquad DSP (10 presets + custom) | Built-in Biquad DSP | Not available on Linux desktop |
| **Offline Downloads** | Single track & full-playlist batch download | Supported | Paid tier + encrypted cache only |
| **Source & License** | **MIT** | **MIT** | Proprietary |

---

## Key Features

- **Theme & Blur Studio**:
  - Switch between **Material**, **Liquid Glass** (optical refraction, rim glow, glass hover spotlight), **Manga Paper**, and **Sakura** (falling blossom petals).
  - **20 curated color palettes** (led by Lumi's signature **Sakura** palette), **Dynamic Cover Color** mode, custom background image support, adjustable blur and darkness.
- **Fluid Synced Lyrics & Fullscreen Visualizer**:
  - Word- and syllable-level karaoke engine with continuous smooth blur & color transitions, plus automatic duration-ratio time scaling for **slowed / sped-up** tracks.
  - **Instant translation**, independent lyrics font selection, and a slow 4-phase GPU blur-morph fullscreen transition.
  - Real-time 3-band PCM audio visualizer modes (`3-Band Curtain`, `Spectrum`, `Aurora Wave`, `Calm`).
- **Smart Playback & Full Session Persistence**:
  - Automatically remembers and restores your **active playlist**, **track**, **exact timestamp**, **shuffle**, and **repeat** mode across restarts.
  - Context-aware smart shuffle/repeat, history-backed *Previous Track*, **AI Smart Mix**, and an organic **liquid-physics loading morph** on the Play/Pause button.
- **Spotify, YouTube Music & SoundCloud Integration**:
  - Spotify PKCE OAuth sign-in, one-click playlist import, and automatic per-track high-resolution cover art resolution.
- **Discord Rich Presence & Universal Media Controls**:
  - Zero-config local Discord IPC showing your track, live lyric line, and progress while keeping playlist names private.
  - Universal Linux **MPRIS2** (`org.mpris.MediaPlayer2.lumify`) integration for desktop media widgets, keyboard media keys, Bluetooth headsets, and mouse side-button navigation (`Back`/`Forward`).
- **20+ Languages** & **In-App Update Badge** (appears automatically in the left rail when a new release is available).

---

## Architecture (9 Pure Rust Crates)

```text
lumify/
├── crates/
│   ├── lumify-core       # SQLite persistence, settings, playlists & domain models
│   ├── lumify-audio      # Rodio audio engine, 5-band biquad EQ DSP & real 3-band PCM analyzer
│   ├── lumify-theme      # 20 palettes, dynamic color extraction, spring physics & theme configs
│   ├── lumify-lyrics     # Strict LRCLIB matcher, slowed/sped-up auto-sync & translation
│   ├── lumify-providers  # Spotify PKCE OAuth, YouTube Music, SoundCloud & yt-dlp cache
│   ├── lumify-discord    # Zero-dependency multi-socket Discord Rich Presence IPC
│   ├── lumify-i18n       # 20+ languages with full Unicode / Turkish character support
│   ├── lumify-updater    # GitHub Releases update checker
│   └── lumify-desktop    # Iced + WGPU desktop UI, custom WGSL shaders & MPRIS2
└── .github/workflows/
    └── release.yml       # Automated Linux & Windows (Lumify.exe) CI/CD Release
```

---

## Download & Build

### Prebuilt Binaries, Installers & Android APK (Linux, Windows & Android)
Grab the latest release from [GitHub Releases](https://github.com/KawaiiErdem/Lumify/releases):
- **Windows Installer (Recommended):** `Lumify-Setup-v1.4.0.exe` — installs to `%LocalAppData%\Programs\Lumify` with Start Menu & Desktop shortcuts, `lumify://` deep-link handler, embedded icon, clean `data\` folder layout, and uninstaller.
- **Windows Zip:** `lumify-windows-x86_64.zip` — contains `Lumify.exe`, `LumifySetup.exe`, and `data/` (helpers & assets tucked cleanly inside `data/`).
- **Linux (`x86_64`):** `lumify-linux-x86_64.tar.gz` — contains `lumify`, `install.sh`, `uninstall.sh`, and `data/` (`./install.sh` adds Lumify + icon + `lumify://` link handler to your desktop).
- **Android (`arm64-v8a` Phone & Tablet):** `Lumify-Android-v1.4.0.apk` — 100% pure Rust, responsive Phone & Tablet UI, Google/Discord cloud sync, Jam & Blend (`lumify://`), and Yearly Wrapped.

### Build From Source
```bash
git clone https://github.com/KawaiiErdem/Lumify.git
cd Lumify
cargo build --release -p lumify-desktop
./target/release/lumify-desktop
```

---

<div align="center">
  <sub>Made with Rust &amp; Sakura by <b>Lumi Studio</b> • MIT License</sub>
</div>
