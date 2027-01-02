# Lumify Changelog

## v1.4.2
### Discord Rich Presence Buttons & Universal Zero-Auth Album Search
- **Discord `"Lumify üzerinde oynat"` & `"Birlikte Dinle"` Buttons**: Added interactive Rich Presence buttons backed by Lumify's HTTPS deep-link bridge (`lumify://play?...` & `lumify://jam/...`) so friends on Discord can play your current track or join your live Jam in one click!
- **Zero-Click Auto Listen-Along Jam**: Signed-in Desktop listeners automatically keep a silent background Listen-Along Jam room synced while playing — when a friend clicks **"Birlikte Dinle"** on Discord, they join at the exact timestamp and **`● Jam · 2`** lights up automatically.
- **Universal Online Album & EP Search (Desktop & Android)**: Combines Spotify (when connected), Deezer, and Apple Music / iTunes concurrently with **zero Spotify sign-in required** — finds every studio album and self-titled EP (such as *"Tame Impala - EP"*, *"Currents"*, *"The Slow Rush"*) with real 500×500–600×600 cover art and complete ordered tracklists.

## v1.4.1
### Live Jam, Windows OAuth & Android 1:1 Desktop Tablet Update
- **Live Jam Participant Count on Host**: Fixed host Jam rooms staying at `● Jam · 1` after friends joined — `update_jam_state` now returns the live room representation so hosts see live listener counts (`● Jam · 2, 3...`) update automatically within 3 seconds.
- **Windows OAuth Fix (Google, Discord & Spotify)**: Replaced `cmd /C start` (which truncated `&redirect_to=...&code_challenge=...` on Windows and sent users to `localhost:3000`) with PowerShell single-quoted `Start-Process`, fixing sign-in cleanly across all Windows browsers.
- **Direct Search Cover & Discord Presence Fix**: Playing directly from Search now hydrates cached covers across all lists, fetches missing covers immediately, persists opened Spotify albums, and refreshes Discord Rich Presence right away.
- **Android 1:1 Desktop Tablet & OAuth Fix**: Fixed Android Google/Discord browser sign-in via real `LumifyActivity` JNI reference (`app.activity_as_ptr()`) + `<queries>` + SQLite PKCE persistence; eliminated 4 FPS idle menu stutter (now locked 60–120 FPS during all animations); ported exact Desktop Waterfall ("Şelale") transitions, 5-tab Left Rail with Discover, Desktop Home shelves, and frosted blurred modals.
- **Clean Profile & Monochrome Brand Logos**: Theme-adaptive white/black Google & Discord logos on Desktop & Android, clean Profile modal, and hidden Wrapped UI until November.

## v1.4.0
### Lumify Android (100% Pure Rust — Phone & Tablet APK)
- **Phone Portrait Experience**: 4-tab bottom navigation (`Ana Sayfa` with top search bar & direct recommendations, `Kitaplık`, `Görünüm`, `Ayarlar`), Spotify-style compact bottom Mini-Player dock, GPU blur-morph transitions, and **Now Playing** screen with audio-reactive pulsing glow, progressive blurred lower-edge album cover, and tappable 1–2 line synced lyrics with expand icon.
- **Phone Fullscreen Lyrics (Portrait & Landscape)**: Portrait-locked across the app except Fullscreen Lyrics, which smoothly unlocks landscape rotation with a frosted blur-morph rotation veil, PC-equivalent split-stage landscape layout (icon-only Translate & Font `Aa`, short-label Effect/Strength/Sync, no Cover Size clutter on phones), and custom vertical portrait layout.
- **Tablet 1:1 Desktop Layout**: Exact 1:1 desktop Lumify workspace on Android tablets in both portrait and landscape orientations (72px spinning `L` icon rail with spring-sliding active pill, centered search bar, full-bleed blurred-cover right karaoke lyrics panel, 3-zone playback dock, square cover grids, visual palette studio, and 5-band live EQ).
- **Theme-Adaptive Monochrome OAuth Icons**: Crisp monochrome Google and Discord logos (white in Dark theme, black in Light theme) across Desktop and Android sign-in buttons, plus a streamlined Profile & Sync modal.
- **Pure-Rust Android Audio Engine**: Direct Innertube/Deezer pure-Rust stream resolver (`rodio` + Android AAudio/Oboe, zero `yt-dlp` binary required) plus native Android `MediaSession` lock-screen & Bluetooth controls and `lumify://auth/callback` Google/Discord OAuth PKCE.

### Live Jam & Blend with Clickable `lumify://` Deep Links
- **One-Click `lumify://` Links (Linux, Windows & Android)**: Share `lumify://jam/<CODE>` or `lumify://blend/<CODE>` links anywhere — clicking opens Lumify (or forwards seamlessly to an already-running desktop/mobile instance) and joins immediately!
- **Live Jam (Listen Together)**: Host creates an invite-code-gated live room (`FORCE RLS` + zero-enumeration `SECURITY DEFINER` RPCs) pushing track, play/pause, and timestamp sync in real time.
- **Lumify Blend (Shared Taste Playlist)**: Combines two friends' listening history and likes, computes a real `%` Taste Match score, and saves an interleaved `"Blend: Host × Guest"` playlist straight into Library.

## v1.3.1
### Live Lumify Account, OAuth PKCE & Cross-Device Cloud Sync
- **Live Google & Discord Sign-In (PKCE)**: Full one-click browser OAuth 2.0 PKCE login (`127.0.0.1:43822/auth/callback` with automatic implicit-fragment fallback and `/favicon.ico` protection) directly from the Profile Modal and Onboarding screen.
- **2 MB Cloud Avatar Upload & Cache-Busted Sync**: Local magic-byte + 2 MB validation (`PNG / JPEG / WebP` only) paired with live upload to Supabase Storage (`avatars/<uid>/avatar.<ext>`) and automatic download caching across devices.
- **Smart-Merge Cross-Device Sync (PC ↔ Android Ready)**: Non-destructive union sync for liked tracks, playlists, track metadata, and per-track lyric sync offsets — never overwrites local downloads or offline covers, with automatic startup sync, 12-second debounced background push, and manual **Sync Now** button.
- **Automatic Session Refresh & Zero-Downtime Reliability**: Transparent refresh-token rotation before expiry so sessions stay signed in smoothly, local-first offline resilience, and an automated 3-day Supabase keep-alive health check workflow.

## v1.3.0
### Systemic Lyrics & Karaoke Engine Overhaul
- **Real Word-Level Timestamps**: Parses and preserves real per-word timestamps from TTML `<span>` and Enhanced LRC `<mm:ss.xx>` tags (including in the v2 local disk cache!).
- **Slowed / Sped Up Sync Fix**: Prevented `fetch_better_lyrics` from serving unscaled 1.0x lyrics to `- Slowed`, `- Sped Up`, and `Nightcore` tracks; added strict duration validation across providers and free **NetEase (`music.163.com`)** fallback.
- **Natural Word Pacing**: Short lines (like *"I don't know"*) followed by long pauses now finish naturally instead of dragging out slowly.
- **Zero-Snap Transitions & Consistent `(ad-lib)` Style**: Eliminated the subtle shrink/snap when exiting the active lyric line and kept parenthesized `(ad-libs)` consistently styled before, during, and after singing.
- **Pinned Fine Sync Bar**: Moved `Hassas Senkron` (`-500ms / -100ms / Reset / +100ms / +500ms`) directly under the fixed Fullscreen top bar so it never scrolls off-screen.

### Desktop Mini Player & Responsive Albums
- **Desktop Mini Player**: 1-click toggle into a compact `400×138` always-on-top floating mini-player with cover art, controls, expanding seek bar, and 1-click expand back to full workspace.
- **Full-Width Responsive Albums Grid**: Albums grid now adapts column count dynamically to window width, filling the entire center stage cleanly.

### Studio Mastering Equalizer Overhaul
- **Warm Soft-Clip Mastering DSP**: Replaced harsh `Q=1.15` clipping presets with smooth `Q=0.72` mastering curves, automatic peak headroom protection, and transparent analog-style `tanh` soft limiting.
- **Live 5-Band Visual Curve**: Added an interactive 5-band level visualizer bar display and 1-click Reset in Settings → Equalizer.

### Lumify Profile, Cloud Sync Security & Updater Reliability
- **Top-Right Profile Avatar & Frosted Modal**: Circular avatar button in the top-right corner opening a 24-tap GPU-blurred Profile modal with `@username` validation (`3–24` chars), 2 MB PNG/JPG/WebP magic-byte avatar upload check, and Google/Discord Supabase OAuth PKCE readiness.
- **Onboarding Account Step**: Explains PC ↔ Android sync plus upcoming Jam & Blend (with optional local/account-free use).
- **Hardened Supabase Schema & RLS Suite**: Added `supabase/schema.sql` (`FORCE ROW LEVEL SECURITY` on all tables, 2 MB avatar bucket cap blocking SVG/HTML) + `supabase/verify_rls.sql`.
- **Rate-Limit-Free In-App Updater**: Added automatic GitHub web-redirect + raw `CHANGELOG.md` fallback so updates are always detected even if `api.github.com` hits HTTP 403 rate limits.

## v1.2.0
### Lyrics & Sync Overhaul
- **Instrumental Intro Wait**: Fixed lyrics starting early during instrumental intros (e.g. `Sometimes`); cursor now holds smoothly at `-1.0` with a subtle 3-dot pulse until vocals actually enter.
- **3-Dot Wave Loader & Blur-In Reveal**: Replaced premature "No lyrics found" flashes with a smooth 3-dot sine-wave loader and a soft blur-to-sharp reveal animation when lyrics arrive.
- **Fullscreen Fine Sync Controls**: Added per-track `-500ms / -100ms / Reset / +100ms / +500ms` sync buttons right inside Fullscreen Lyrics.
- **Multi-Source Lyrics + Local Disk Cache**: Added Better Lyrics (keyless cache-hit + optional `X-API-Key` setting) → LRCLIB fallback chain with instant 0ms local `.lrc` disk caching.

### Fullscreen Effects, Themes & Window Polish
- **Persistent Effect Mode & Effect Strength**: Selected fullscreen visualizer mode is now saved across restarts, and a new **Strength (`0.6x–2.6x`)** control lets you dial up the reactive edge intensity (stronger `1.45x` default).
- **Extra Dark (OLED) Theme**: Replaced `Liquid Material` with pure `#000000` OLED black surfaces.
- **Minimum Window Size**: Added `920×620` minimum window bounds so the UI never collapses when resized.

### Albums, Audio Quality, Shared Downloads, 5 Platforms & Discord
- **No More Empty Album Pages**: Opening any album with fewer than 2 local tracks automatically fetches its full tracklist & covers from Spotify, Deezer, Apple Music, or YouTube Music.
- **Instant 0ms Shared Downloads**: Fixed the 5-second reload bug on downloaded tracks — all playlists now share one verified download/stream store and reconcile `is_downloaded` against real files on disk.
- **Higher Audio Quality**: Upgraded `yt-dlp` format sorting (`-S abr,ext:m4a`) to prefer highest-bitrate audio streams (`>=128kbps` M4A/Opus/FLAC) and avoid low-bitrate fallbacks.
- **5 Music Platforms**: Expanded Lumify's provider ecosystem to **Spotify, YouTube Music, SoundCloud, Deezer, and Apple Music**.
- **Discord Live Lyrics Reliability**: Fixed Discord Rich Presence lyric freezing by coalescing updates to respect Discord's 5/20s RPC rate limit while delivering track switches immediately.
- **Android Blueprint**: Added pure-Rust Android architecture plan (`docs/ANDROID_ARCHITECTURE.md`) for tablet & phone layouts.

## v1.1.5
### What's New
- **Frosted In-App Update Modal**: Clicking the update button opens a GPU-blurred frosted modal showing full release notes, version diff, live download progress bar, and a 1-click **Download & Install Now** button.
- **Release Notes in Lumiya Modal**: Clicking the `L` logo 5× now also displays the current version's release notes cleanly inside the frosted Lumiya card.
- **Automated GitHub Release Changelogs**: GitHub Releases now pull rich, human-readable notes directly from `CHANGELOG.md` so every future update (starting with `v1.2.0`!) displays its full highlights inside Lumify.

## v1.1.4
### Fixes
- Gated lyric timestamp scaling strictly to tempo-variant titles (`Slowed`, `Sped Up`, `Nightcore`, etc.) so normal-speed tracks are never stretched.
- Filtered corrupt LRCLIB entries whose timestamps exceed their reported duration.

## v1.1.3
### Fixes
- Fixed Linux in-app self-update (`ETXTBSY: Text file busy`) by switching `install.sh` to atomic temp-file + `mv -f` replacement.
- Prioritized native `Slowed` / `Sped Up` LRCLIB entries before falling back to stripped base titles.

## v1.1.2
### What's New & Fixes
- Pre-volume audio reactivity: background glow & 3-band visualizers now pulse at full musical dynamics even at low volume.
- Added dedicated **Albums** view in Library and click-to-album navigation while playing.
- Added Spotify album & track search when connected to Spotify.
