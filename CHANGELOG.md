# Lumify Changelog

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
