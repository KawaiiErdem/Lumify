# Lumify Android & Cross-Device Sync — Pure Rust Architecture Specification

Lumify shares 100% pure-Rust crates (`lumify-core`, `lumify-theme`, `lumify-lyrics`, `lumify-providers`, `lumify-i18n`, `lumify-audio`) across Linux, Windows, and Android. All spring animations, liquid glass shaders, themes (including Extra Dark OLED), and audio-reactive effects stay identical across desktop and mobile — only sizing & layout adapt cleanly.

## 1. Phone Layout Specification (Portrait-Locked, except Fullscreen Lyrics)
- **Bottom Navigation Bar (4 Tabs)**:
  1. **Ana Sayfa (Home)** — Top search bar + personalized recommendations directly (no separate Discover tab).
  2. **Kitaplık (Library)** — Playlists, Liked, Downloads, Albums.
  3. **Görünüm Özelleştirme (Appearance)** — Exact same 4 sub-tabs (`Stil & Yüzey`, `Renkler (20 + Özel)`, `Arka Plan & Hareketli Blur`, `Yazı Tipi`).
  4. **Ayarlar (Settings)** — Exact same sub-tabs (`Ekolayzır`, `Platformlar`, `Sözler`, `Performans`, `Dil & Diğer`); AI Smart Mix stays on the player's Shuffle button (not cluttering Settings).
- **Mini-Player Dock (above Bottom Nav)**:
  - Spotify-style compact bar showing cover, title/artist, and compact play/pause + next controls.
  - Tapping the mini-player launches our GPU blur-morph transition into the **Now Playing** sheet.
- **Now Playing Screen**:
  - Audio-reactive pulsing ambient glow behind the cover art.
  - Large album cover at the top with progressive **blurred lower edge** melting into the background.
  - Compact 1–2 line synced lyrics preview directly below the cover (tappable + dedicated fullscreen expand icon next to it).
  - Full spring-animated playback controls & expanding seek slider underneath.
- **Fullscreen Lyrics (Mobile)**:
  - Triggered by tapping the lyrics preview or expand icon.
  - Supports **both vertical (portrait) AND horizontal (landscape)** rotation — the ONLY screen on phones allowed to rotate to landscape; all other phone views stay locked to portrait.
  - **Landscape Layout**: Identical split-stage design to PC (left blurred cover + 3-band reactive visuals, right synced karaoke lyrics). Compact top bar: **Translate** and **Font (`Aa`)** are **icon-only**, remaining controls (`Efekt`, `Güç`, `Senkron`) use short labels, and **Cover Size** editor is omitted on phones.
  - **Portrait Layout**: Compact header bar at the top with rounded cover art + title/artist melting downward with an audio-reactive blurred glow, full-height centered karaoke lyrics in the middle, and compact floating playback controls + icon-only lyric tools at the bottom.
  - **Portrait ↔ Landscape Rotation Transition**: Smooth **GPU blur-morph veil** so orientation changes feel fluid rather than snapping.

## 2. Tablet Layout Specification
- Keeps the full desktop three-column layout in **both landscape and portrait** orientations thanks to the larger viewport, with touch-friendly hit targets.

## 3. Desktop Companion Feature (`v1.3.0`)
- **Desktop Mini Player**: 1-click toggle into a compact, always-on-top floating mini-player window on Linux & Windows (cover art, title/artist, play/pause/prev/next, mini seek bar, and 1-click expand back to full workspace).

## 3. Cross-Device Account & Cloud Sync (PC ↔ Android)
- Unified **Lumify Account** (`lumify-sync` crate) syncing liked tracks, custom playlists, listening history, theme preset/colors, per-track lyric offsets, and settings in real time between Linux/Windows desktop and Android.

## 4. Platform Layer Roadmap
1. **Rendering**: `iced` + `wgpu` targeting Android Vulkan (`cargo-apk` / `xbuild`).
2. **Audio Output**: `rodio` / `cpal` backed by Android `Oboe` / `AAudio` with real-time 3-band PCM energy extraction.
3. **Background Service & Controls**: Android Foreground Media Service + `MediaSession` for lock-screen controls, Bluetooth/headset keys, and media notification art.
4. **Pure-Rust Stream Resolution**: Native Rust Innertube / Deezer / Apple Music / SoundCloud resolver (replacing desktop `yt-dlp` subprocesses on Android).
5. **Equalizer Overhaul**: Reworked warm, musical EQ curve & UI planned for the next minor release.
