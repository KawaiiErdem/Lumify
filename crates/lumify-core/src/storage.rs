use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

use crate::models::{AppSettings, Playlist, ProviderKind, Track};
use crate::wrapped::{ListeningEvent, WrappedMonthRollup};

pub struct LumifyStore {
    conn: Connection,
}

impl LumifyStore {
    pub fn default_data_dir() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("lumify")
    }

    pub fn open_default() -> Result<Self> {
        let dir = Self::default_data_dir();
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("Failed to create Lumify data dir at {}", dir.display()))?;
        Self::open_path(dir.join("lumify.db"))
    }

    pub fn open_path(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path)?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let store = Self { conn };
        store.init_schema()?;
        Ok(store)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS tracks (
                id TEXT PRIMARY KEY,
                provider TEXT NOT NULL,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT NOT NULL,
                duration_ms INTEGER NOT NULL,
                source_uri TEXT NOT NULL,
                cover_path TEXT,
                cover_url TEXT,
                is_downloaded INTEGER NOT NULL DEFAULT 0,
                has_video INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS kv_store (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS play_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                track_id TEXT NOT NULL,
                artist TEXT NOT NULL,
                title TEXT NOT NULL,
                played_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS liked_tracks (
                track_id TEXT PRIMARY KEY,
                liked_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlists (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS playlist_tracks (
                playlist_id TEXT NOT NULL,
                track_id TEXT NOT NULL,
                position INTEGER NOT NULL,
                PRIMARY KEY (playlist_id, track_id)
            );

            CREATE TABLE IF NOT EXISTS listening_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                track_id TEXT NOT NULL,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT NOT NULL,
                cover_url TEXT,
                language TEXT NOT NULL,
                listened_ms INTEGER NOT NULL,
                year INTEGER NOT NULL,
                month INTEGER NOT NULL,
                hour_of_day INTEGER NOT NULL,
                completed INTEGER NOT NULL DEFAULT 0,
                recorded_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_tracks_search
                ON tracks(title, artist, album);
            CREATE INDEX IF NOT EXISTS idx_history_played
                ON play_history(played_at DESC);
            CREATE INDEX IF NOT EXISTS idx_listening_year_month
                ON listening_events(year, month);
            ",
        )?;
        // Idempotent migration: add playlist cover_path column if missing on existing databases
        let _ = self
            .conn
            .execute("ALTER TABLE playlists ADD COLUMN cover_path TEXT", []);
        Ok(())
    }

    pub fn upsert_tracks(&mut self, tracks: &[Track]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO tracks (
                    id, provider, title, artist, album, duration_ms,
                    source_uri, cover_path, cover_url, is_downloaded, has_video
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ON CONFLICT(id) DO UPDATE SET
                    provider = excluded.provider,
                    title = excluded.title,
                    artist = excluded.artist,
                    album = excluded.album,
                    duration_ms = excluded.duration_ms,
                    source_uri = excluded.source_uri,
                    cover_path = excluded.cover_path,
                    cover_url = excluded.cover_url,
                    is_downloaded = excluded.is_downloaded,
                    has_video = excluded.has_video",
            )?;
            for t in tracks {
                let provider_str = serde_json::to_string(&t.provider)?;
                stmt.execute(params![
                    t.id,
                    provider_str,
                    t.title,
                    t.artist,
                    t.album,
                    t.duration_ms as i64,
                    t.source_uri,
                    t.cover_path,
                    t.cover_url,
                    i32::from(t.is_downloaded),
                    i32::from(t.has_video),
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_tracks(&self) -> Result<Vec<Track>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, provider, title, artist, album, duration_ms,
                    source_uri, cover_path, cover_url, is_downloaded, has_video
             FROM tracks
             ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE, title COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], map_track_row)?;
        let mut tracks = Vec::new();
        for row in rows {
            tracks.push(row?);
        }
        Ok(tracks)
    }

    pub fn search_tracks(&self, query: &str) -> Result<Vec<Track>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.list_tracks();
        }
        let pattern = format!("%{trimmed}%");
        let mut stmt = self.conn.prepare(
            "SELECT id, provider, title, artist, album, duration_ms,
                    source_uri, cover_path, cover_url, is_downloaded, has_video
             FROM tracks
             WHERE title LIKE ?1 OR artist LIKE ?1 OR album LIKE ?1
             ORDER BY title COLLATE NOCASE",
        )?;
        let rows = stmt.query_map(params![pattern], map_track_row)?;
        let mut tracks = Vec::new();
        for row in rows {
            tracks.push(row?);
        }
        Ok(tracks)
    }

    pub fn load_settings(&self) -> Result<AppSettings> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM kv_store WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let json = serde_json::to_string(settings)?;
        self.conn.execute(
            "INSERT INTO kv_store (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn load_kv(&self, key: &str) -> Result<Option<String>> {
        let val = self
            .conn
            .query_row(
                "SELECT value FROM kv_store WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(val)
    }

    pub fn save_kv(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO kv_store (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn record_play(&self, track: &Track) -> Result<()> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.conn.execute(
            "INSERT INTO play_history (track_id, artist, title, played_at) VALUES (?1, ?2, ?3, ?4)",
            params![track.id, track.artist, track.title, now],
        )?;
        Ok(())
    }

    pub fn top_artists(&self, limit: usize) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT artist FROM play_history
             WHERE artist != 'Lumify Acoustic Lab' AND artist != ''
             GROUP BY artist
             ORDER BY COUNT(*) DESC, MAX(played_at) DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn clear_history(&self) -> Result<()> {
        self.conn.execute("DELETE FROM play_history", [])?;
        Ok(())
    }

    pub fn toggle_like(&self, track_id: &str) -> Result<bool> {
        let exists: Option<i64> = self
            .conn
            .query_row(
                "SELECT liked_at FROM liked_tracks WHERE track_id = ?1",
                params![track_id],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_some() {
            self.conn
                .execute("DELETE FROM liked_tracks WHERE track_id = ?1", params![track_id])?;
            Ok(false)
        } else {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            self.conn.execute(
                "INSERT INTO liked_tracks (track_id, liked_at) VALUES (?1, ?2)",
                params![track_id, now],
            )?;
            Ok(true)
        }
    }

    pub fn ensure_liked(&self, track_id: &str) -> Result<()> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.conn.execute(
            "INSERT OR IGNORE INTO liked_tracks (track_id, liked_at) VALUES (?1, ?2)",
            params![track_id, now],
        )?;
        Ok(())
    }

    /// Upserts tracks arriving from cloud sync while strictly preserving any existing
    /// local `cover_path` and `is_downloaded` flags on this device.
    pub fn upsert_tracks_preserving_local(&mut self, tracks: &[Track]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO tracks (
                    id, provider, title, artist, album, duration_ms,
                    source_uri, cover_path, cover_url, is_downloaded, has_video
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                ON CONFLICT(id) DO UPDATE SET
                    provider = excluded.provider,
                    title = excluded.title,
                    artist = excluded.artist,
                    album = excluded.album,
                    duration_ms = CASE WHEN excluded.duration_ms > 0 THEN excluded.duration_ms ELSE tracks.duration_ms END,
                    source_uri = CASE WHEN tracks.source_uri = '' OR tracks.source_uri LIKE 'ytm-query:%' THEN excluded.source_uri ELSE tracks.source_uri END,
                    cover_path = COALESCE(tracks.cover_path, excluded.cover_path),
                    cover_url = COALESCE(excluded.cover_url, tracks.cover_url),
                    is_downloaded = MAX(tracks.is_downloaded, excluded.is_downloaded),
                    has_video = MAX(tracks.has_video, excluded.has_video)",
            )?;
            for t in tracks {
                let provider_str = serde_json::to_string(&t.provider)?;
                stmt.execute(params![
                    t.id,
                    provider_str,
                    t.title,
                    t.artist,
                    t.album,
                    t.duration_ms as i64,
                    t.source_uri,
                    t.cover_path,
                    t.cover_url,
                    i32::from(t.is_downloaded),
                    i32::from(t.has_video),
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_liked_ids(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id FROM liked_tracks ORDER BY liked_at DESC")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn upsert_playlist(&mut self, playlist: &Playlist) -> Result<()> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO playlists (id, name, description, cover_path, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                cover_path = COALESCE(excluded.cover_path, playlists.cover_path)",
            params![
                playlist.id,
                playlist.name,
                playlist.description,
                playlist.cover_path,
                now
            ],
        )?;
        tx.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist.id],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position)
                 VALUES (?1, ?2, ?3)",
            )?;
            for (pos, tid) in playlist.track_ids.iter().enumerate() {
                stmt.execute(params![playlist.id, tid, pos as i64])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn list_playlists(&self) -> Result<Vec<Playlist>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description, cover_path FROM playlists ORDER BY created_at DESC",
        )?;
        let base_rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?;
        let mut playlists = Vec::new();
        for row in base_rows {
            let (id, name, description, cover_path) = row?;
            let mut tstmt = self.conn.prepare(
                "SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position ASC",
            )?;
            let tids: Vec<String> = tstmt
                .query_map(params![&id], |r| r.get::<_, String>(0))?
                .filter_map(Result::ok)
                .collect();
            playlists.push(Playlist {
                id,
                name,
                description,
                track_ids: tids,
                cover_path,
            });
        }
        Ok(playlists)
    }

    pub fn update_playlist_cover(&self, playlist_id: &str, cover_path: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE playlists SET cover_path = ?2 WHERE id = ?1",
            params![playlist_id, cover_path],
        )?;
        Ok(())
    }

    pub fn delete_playlist(&self, playlist_id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist_id],
        )?;
        self.conn
            .execute("DELETE FROM playlists WHERE id = ?1", params![playlist_id])?;
        Ok(())
    }

    pub fn update_track_cover(&self, track_id: &str, cover_path: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET cover_path = ?2 WHERE id = ?1",
            params![track_id, cover_path],
        )?;
        Ok(())
    }

    pub fn record_listening_event(&self, ev: &ListeningEvent) -> Result<()> {
        self.conn.execute(
            "INSERT INTO listening_events (
                track_id, title, artist, album, cover_url, language,
                listened_ms, year, month, hour_of_day, completed, recorded_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                ev.track_id,
                ev.title,
                ev.artist,
                ev.album,
                ev.cover_url,
                ev.language,
                ev.listened_ms as i64,
                ev.year,
                i32::from(ev.month),
                i32::from(ev.hour_of_day),
                i32::from(ev.completed),
                ev.recorded_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_listening_events_for_year(&self, year: i32) -> Result<Vec<ListeningEvent>> {
        let mut stmt = self.conn.prepare(
            "SELECT track_id, title, artist, album, cover_url, language,
                    listened_ms, year, month, hour_of_day, completed, recorded_at
             FROM listening_events
             WHERE year = ?1
             ORDER BY recorded_at ASC",
        )?;
        let rows = stmt.query_map(params![year], |r| {
            Ok(ListeningEvent {
                track_id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                cover_url: r.get(4)?,
                language: r.get(5)?,
                listened_ms: r.get::<_, i64>(6)?.max(0) as u64,
                year: r.get(7)?,
                month: r.get::<_, i32>(8)?.clamp(1, 12) as u8,
                hour_of_day: r.get::<_, i32>(9)?.clamp(0, 23) as u8,
                completed: r.get::<_, i32>(10)? != 0,
                recorded_at: r.get(11)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn load_remote_wrapped_rollups(&self) -> Vec<WrappedMonthRollup> {
        self.load_kv("remote_wrapped_rollups")
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_remote_wrapped_rollups(&self, rollups: &[WrappedMonthRollup]) -> Result<()> {
        let json = serde_json::to_string(rollups)?;
        self.save_kv("remote_wrapped_rollups", &json)
    }
}

fn map_track_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
    let provider_raw: String = row.get(1)?;
    let provider: ProviderKind =
        serde_json::from_str(&provider_raw).unwrap_or(ProviderKind::Local);
    Ok(Track {
        id: row.get(0)?,
        provider,
        title: row.get(2)?,
        artist: row.get(3)?,
        album: row.get(4)?,
        duration_ms: row.get::<_, i64>(5)?.max(0) as u64,
        source_uri: row.get(6)?,
        cover_path: row.get(7)?,
        cover_url: row.get(8)?,
        is_downloaded: row.get::<_, i32>(9)? != 0,
        has_video: row.get::<_, i32>(10)? != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{PerformanceMode, ProviderKind};

    #[test]
    fn roundtrip_tracks_and_settings() {
        let mut store = LumifyStore::open_in_memory().expect("in-memory sqlite");
        let track = Track {
            id: "local:test-1".into(),
            provider: ProviderKind::Local,
            title: "Midnight Rain".into(),
            artist: "Kawaii Band".into(),
            album: "First Tape".into(),
            duration_ms: 215_000,
            source_uri: "/tmp/test.flac".into(),
            cover_path: None,
            cover_url: None,
            is_downloaded: true,
            has_video: false,
        };

        store.upsert_tracks(&[track.clone()]).expect("upsert");
        let loaded = store.search_tracks("midnight").expect("search");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0], track);

        let mut settings = AppSettings::default();
        settings.onboarding_completed = true;
        settings.performance_mode = PerformanceMode::UltraLite;
        store.save_settings(&settings).expect("save settings");

        let restored = store.load_settings().expect("load settings");
        assert!(restored.onboarding_completed);
        assert_eq!(restored.performance_mode, PerformanceMode::UltraLite);
    }
}
