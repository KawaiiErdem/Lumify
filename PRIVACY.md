# Lumify Privacy Policy

**Last Updated:** 2027-01-02  
**Developer:** Lumi Studio (`KawaiiErdem/Lumify`)

Lumify is a privacy-first, open-source music streaming client built in Rust. This Privacy Policy explains what minimal information is collected when you optionally sign in with a Lumify Account (via Google or Discord) and how it is protected.

## 1. Local-First Usage (No Account Required)

You can use Lumify without creating an account. All local playback history, playlists, preferences, and downloaded audio remain strictly on your device in your local SQLite database.

## 2. Information Collected When You Sign In

When you voluntarily sign in with Google or Discord via Supabase Auth to enable cross-device sync (Desktop & Android) and Jam/Blend features, Lumify requests only minimal basic identity scopes (`openid`, basic profile, and email for authentication). Lumify **never** requests access to your Gmail, Google Drive, Contacts, Calendar, or Discord messages/servers.

Specifically, our Supabase PostgreSQL database stores only:
- **Public Display Profile (`profiles`):** Your chosen `@username`, optional display name, and optional profile avatar URL. Your email address is never exposed in public profiles.
- **Private Music Sync State (`user_sync_state`):** Your liked tracks, playlists, theme/appearance preferences, and per-track lyric sync offsets — strictly isolated to your authenticated user ID via PostgreSQL `FORCE ROW LEVEL SECURITY`.
- **Profile Avatars (`avatars` storage bucket):** Strictly validated image files (PNG, JPEG, or WebP only, maximum 2 MB server-side cap).

## 3. Data Security & Isolation

- Every database table enforces PostgreSQL `ENABLE` and `FORCE ROW LEVEL SECURITY (RLS)` with default-deny policies.
- No other user can read, modify, or delete your private sync state.
- OAuth client secrets are stored exclusively on the authentication server and are never embedded in the Lumify desktop or mobile application.

## 4. Data Sharing

Lumify does **not** sell, rent, share, or transfer your personal data to third parties or advertisers.

## 5. Data Deletion & User Control

You may sign out, update your username/avatar, or permanently delete your synced profile and music data at any time from within Lumify or by opening a deletion request on the [Lumify GitHub repository](https://github.com/KawaiiErdem/Lumify/issues).

## 6. Contact

For privacy questions or data requests, contact Lumi Studio via [GitHub Issues](https://github.com/KawaiiErdem/Lumify/issues).
