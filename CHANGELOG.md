# Lumify Changelog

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
