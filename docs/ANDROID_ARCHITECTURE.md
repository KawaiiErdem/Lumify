# Lumify Android & Cross-Device Sync — Pure Rust Architecture (`v1.4.0`)

Lumify shares 100% pure-Rust crates (`lumify-core`, `lumify-theme`, `lumify-lyrics`, `lumify-providers`, `lumify-i18n`, `lumify-audio`) across Linux, Windows, and Android. All spring animations, themes (Material 3, Liquid Glass, Extra Dark OLED, Sakura Blossom, Manga Paper + 20 Palettes), synced karaoke lyrics, Jam & Blend (`lumify://`), and Yearly Wrapped telemetry run natively in Rust on ARM64 Android.

## 1. Phone Layout (`min(width, height) < 600dp`, Portrait-Locked except Fullscreen Lyrics)
- **Bottom Navigation Bar (4 Tabs)**:
  1. **Ana Sayfa (Home)** — Top search bar + personalized recommendations directly (no Discover tab), plus top-right Profile avatar & Jam/Blend button.
  2. **Kitaplık (Library)** — Playlists (including Blend playlists), Liked, Downloads, Albums.
  3. **Görünüm (Appearance)** — Exact same 4 sub-tabs (`Stil & Yüzey`, `Renkler (20 + Özel)`, `Arka Plan & Blur`, `Yazı Tipi`).
  4. **Ayarlar (Settings)** — Exact same sub-tabs (`Ekolayzır`, `Platformlar`, `Sözler`, `Performans`, `Dil & Diğer`); AI Smart Mix stays on the player's Shuffle button (omitted from Settings).
- **Mini-Player Dock (above Bottom Nav)**:
  - Spotify-style compact bar showing cover, title/artist, play/pause + next controls, and progress hairline.
  - Tapping launches a frosted blur-morph transition into the **Now Playing** screen.
- **Now Playing Screen**:
  - Audio-reactive pulsing ambient glow behind the cover art.
  - Large album cover at the top with progressive **blurred lower edge** melting into the background.
  - Compact 1–2 line tappable synced lyrics preview directly below the cover + dedicated fullscreen expand icon.
  - Full spring-animated playback controls (Shuffle / AI Smart Mix, Prev, Liquid Play/Pause, Next, Repeat) & One UI expanding seek slider.
- **Fullscreen Lyrics (Mobile)**:
  - Dynamically unlocks landscape rotation via JNI (`LumifyActivity.setAllowLandscape(true)`), snapping back to portrait when closed.
  - **Landscape Layout**: PC-equivalent split-stage design (left blurred cover + reactive glow + controls, right smooth karaoke lyrics). Compact top bar: **Translate (`文`)** and **Font (`Aa`)** are **icon-only**, remaining controls (`Efekt`, `Güç`, `Senkron`) use short labels, and **Cover Size** is omitted on phones.
  - **Portrait Layout**: Compact blurred cover + title/artist header at the top, full-height centered karaoke lyrics in the middle, and floating controls at the bottom.
  - **Portrait ↔ Landscape Rotation Transition**: Frosted blur-morph veil on orientation change.

## 2. Tablet Layout (`min(width, height) >= 600dp`)
- Keeps the full desktop 3-column layout (Left Rail + Center Stage + Right Lyrics/Now Playing Panel + Bottom Playback Dock) in **both portrait and landscape** orientations.

## 3. Native Android Layer (`crates/lumify-android` + `android/`)
- **Rendering**: `eframe` + `egui` (`glow` OpenGL ES 3.0 + `android-native-activity`) compiling to `liblumify_android.so` (`aarch64-linux-android`).
- **Audio Engine**: `lumify-audio` (`rodio` + `cpal` Android AAudio/Oboe) paired with `lumify-providers::android_stream` pure-Rust Innertube/Deezer stream resolver (zero external `yt-dlp` binary needed).
- **Deep Links & Auth**: `LumifyActivity.java` registers `lumify://jam/...`, `lumify://blend/...`, and `lumify://auth/callback` (Google/Discord OAuth 2.0 PKCE) with `launchMode="singleTask"` and native `android.media.session.MediaSession` lock-screen/Bluetooth controls.
- **Reproducible APK Build**: `scripts/android/build_apk.sh` builds, `aapt2`-links, `d8`-dexes, `zipalign`s, and `apksigner`-signs `dist/Lumify-Android-v<VER>.apk` both locally and in GitHub Actions (`.github/workflows/release.yml`).
