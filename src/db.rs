use rusqlite::{params, Connection, OptionalExtension, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Track {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub source_url: String,
    pub stream_url: String,
    pub duration_ms: i64,
    pub play_count: i64,
    pub skip_count: i64,
    pub last_played_at: f64,
    pub cooldown_until: f64,
    pub lrc_json: String,
    pub plain_lyrics: String,
    pub tags_json: String,
    pub audio_fp_json: String,
    pub is_liked: bool,
    pub local_path: String,
    pub thumb_url: String,
    #[serde(default)]
    pub match_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MomentRow {
    pub track_id: String,
    pub event_type: String,
    pub from_ms: i64,
    pub to_ms: i64,
    pub created_at: f64,
    pub time_bucket: String,
}

/// Compact ~120-byte local fingerprint stored in `tracks.audio_fp_json`.
/// Zero cloud AI, zero disk bloat!
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AudioFingerprint {
    #[serde(default)]
    pub bpm: f64,
    #[serde(default)]
    pub energy: f64,     // 0.0..1.0 RMS loudness
    #[serde(default)]
    pub bass: f64,       // 0.0..1.0 low-end punch ratio
    #[serde(default)]
    pub brightness: f64, // 0.0..1.0 spectral ZCR brightness
    #[serde(default)]
    pub script: String,  // "hindi", "punjabi", "english", "roman"
    #[serde(default)]
    pub mood: String,    // "dard", "sufi", "romance", "hype", "chill", "neutral"
    #[serde(default)]
    pub wpm: f64,        // lyric words per minute
}

impl AudioFingerprint {
    pub fn has_beat(&self) -> bool {
        self.bpm > 10.0 || self.energy > 0.01
    }
}

impl Track {
    pub fn yt_id(&self) -> String {
        if let Some(rest) = self.track_id.strip_prefix("yt:") {
            return rest.to_string();
        }
        if let Some(idx) = self.source_url.find("v=") {
            let s = &self.source_url[idx + 2..];
            return s.split('&').next().unwrap_or("").to_string();
        }
        String::new()
    }

    pub fn square_thumb_url(&self) -> String {
        let u = self.thumb_url.trim();
        if !u.is_empty() {
            if u.contains("googleusercontent.com") {
                if let Some(pos) = u.find("=w") {
                    return format!("{}=w544-h544-l90-rj", &u[..pos]);
                }
                if let Some(pos) = u.find("=s") {
                    return format!("{}=w544-h544-l90-rj", &u[..pos]);
                }
            }
            return u.to_string();
        }
        let yt = self.yt_id();
        if !yt.is_empty() {
            return format!("https://i.ytimg.com/vi/{yt}/hqdefault.jpg");
        }
        String::new()
    }

    pub fn is_offline(&self) -> bool {
        !self.local_path.is_empty() && Path::new(&self.local_path).exists()
    }

    pub fn fingerprint(&self) -> AudioFingerprint {
        serde_json::from_str::<AudioFingerprint>(&self.audio_fp_json).unwrap_or_default()
    }
}

pub fn now_ts() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PinnedLyric {
    pub track_id: String,
    pub title: String,
    pub text: String,
    pub created_at: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    pub track_ids: Vec<String>,
    pub created_at: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionState {
    pub track_id: String,
    pub pos_s: f64,
    pub queue_ids: Vec<String>,
    pub protected_ids: Vec<String>,
    pub queue_pos: usize,
    pub jaddu_active: bool,
    pub active_vibe: String,
    pub saved_at: f64,
}


pub fn current_clock_ist() -> String {
    let secs = now_ts() as i64;
    let ist = secs + 19_800;
    let h24 = (ist / 3600).rem_euclid(24);
    let m = (ist / 60).rem_euclid(60);
    let (h12, ampm) = match h24 {
        0 => (12, "AM"),
        1..=11 => (h24, "AM"),
        12 => (12, "PM"),
        _ => (h24 - 12, "PM"),
    };
    format!("{h12}:{m:02} {ampm}")
}

pub fn current_time_bucket() -> String {
    // Local approximate hour using UNIX epoch + IST (+5:30) fallback if TZ env unset
    let secs = now_ts() as i64;
    let ist_hour = ((secs + 19_800) / 3600).rem_euclid(24);
    match ist_hour {
        5..=11 => "morning".to_string(),
        12..=16 => "afternoon".to_string(),
        17..=21 => "evening".to_string(),
        _ => "night".to_string(),
    }
}

pub struct TasteDb {
    conn: Connection,
}

impl TasteDb {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS tracks (
                track_id       TEXT PRIMARY KEY,
                title          TEXT NOT NULL,
                artist         TEXT NOT NULL DEFAULT '',
                source_url     TEXT NOT NULL DEFAULT '',
                stream_url     TEXT NOT NULL DEFAULT '',
                stream_expires REAL NOT NULL DEFAULT 0,
                duration_ms    INTEGER NOT NULL DEFAULT 0,
                play_count     INTEGER NOT NULL DEFAULT 0,
                skip_count     INTEGER NOT NULL DEFAULT 0,
                last_played_at REAL NOT NULL DEFAULT 0,
                cooldown_until REAL NOT NULL DEFAULT 0,
                lrc_json       TEXT NOT NULL DEFAULT '[]',
                plain_lyrics   TEXT NOT NULL DEFAULT '',
                lrc_status     TEXT NOT NULL DEFAULT 'pending',
                preview_url    TEXT NOT NULL DEFAULT '',
                tags_json      TEXT NOT NULL DEFAULT '[]',
                created_at     REAL NOT NULL,
                audio_fp_json  TEXT NOT NULL DEFAULT '{}',
                is_liked       INTEGER NOT NULL DEFAULT 0,
                local_path     TEXT NOT NULL DEFAULT '',
                thumb_url      TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE IF NOT EXISTS moments (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                track_id    TEXT NOT NULL,
                event_type  TEXT NOT NULL,
                from_ms     INTEGER NOT NULL,
                to_ms       INTEGER NOT NULL,
                delta_ms    INTEGER NOT NULL,
                lyric_slice TEXT NOT NULL DEFAULT '',
                session_id  TEXT NOT NULL DEFAULT '',
                created_at  REAL NOT NULL,
                time_bucket TEXT NOT NULL DEFAULT '',
                FOREIGN KEY (track_id) REFERENCES tracks(track_id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS taste_state (
                key        TEXT PRIMARY KEY,
                value_json TEXT NOT NULL,
                updated_at REAL NOT NULL
            );
            "#,
        )?;
        Ok(())
    }

    fn row_to_track(row: &rusqlite::Row<'_>) -> Result<Track> {
        let is_liked_int: i64 = row.get("is_liked").unwrap_or(0);
        Ok(Track {
            track_id: row.get("track_id")?,
            title: row.get("title")?,
            artist: row.get("artist").unwrap_or_default(),
            source_url: row.get("source_url").unwrap_or_default(),
            stream_url: row.get("stream_url").unwrap_or_default(),
            duration_ms: row.get("duration_ms").unwrap_or(0),
            play_count: row.get("play_count").unwrap_or(0),
            skip_count: row.get("skip_count").unwrap_or(0),
            last_played_at: row.get("last_played_at").unwrap_or(0.0),
            cooldown_until: row.get("cooldown_until").unwrap_or(0.0),
            lrc_json: row.get("lrc_json").unwrap_or_else(|_| "[]".into()),
            plain_lyrics: row.get("plain_lyrics").unwrap_or_default(),
            tags_json: row.get("tags_json").unwrap_or_else(|_| "[]".into()),
            audio_fp_json: row.get("audio_fp_json").unwrap_or_else(|_| "{}".into()),
            is_liked: is_liked_int != 0,
            local_path: row.get("local_path").unwrap_or_default(),
            thumb_url: row.get("thumb_url").unwrap_or_default(),
            match_label: String::new(),
        })
    }

    pub fn upsert_track(&self, t: &Track) -> Result<()> {
        let ts = now_ts();
        self.conn.execute(
            r#"
            INSERT INTO tracks (
                track_id, title, artist, source_url, stream_url, duration_ms,
                thumb_url, created_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(track_id) DO UPDATE SET
                title = excluded.title,
                artist = CASE WHEN excluded.artist != '' THEN excluded.artist ELSE tracks.artist END,
                source_url = CASE WHEN excluded.source_url != '' THEN excluded.source_url ELSE tracks.source_url END,
                duration_ms = CASE WHEN excluded.duration_ms > 0 THEN excluded.duration_ms ELSE tracks.duration_ms END,
                thumb_url = CASE WHEN excluded.thumb_url != '' THEN excluded.thumb_url ELSE tracks.thumb_url END
            "#,
            params![
                t.track_id,
                t.title,
                t.artist,
                t.source_url,
                t.stream_url,
                t.duration_ms,
                t.thumb_url,
                ts,
            ],
        )?;
        Ok(())
    }

    pub fn mark_played(&self, track_id: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET play_count = play_count + 1, last_played_at = ?1 WHERE track_id = ?2",
            params![now_ts(), track_id],
        )?;
        Ok(())
    }

    pub fn mark_skipped(&self, track_id: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET skip_count = skip_count + 1 WHERE track_id = ?1",
            params![track_id],
        )?;
        Ok(())
    }

    pub fn set_local_path(&self, track_id: &str, path: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET local_path = ?1 WHERE track_id = ?2",
            params![path, track_id],
        )?;
        Ok(())
    }

    pub fn set_lrc(&self, track_id: &str, lrc_json: &str, plain: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET lrc_json = ?1, plain_lyrics = ?2, lrc_status = 'ok' WHERE track_id = ?3",
            params![lrc_json, plain, track_id],
        )?;
        Ok(())
    }

    pub fn set_audio_fp(&self, track_id: &str, fp: &AudioFingerprint) -> Result<()> {
        if let Ok(j) = serde_json::to_string(fp) {
            self.conn.execute(
                "UPDATE tracks SET audio_fp_json = ?1 WHERE track_id = ?2",
                params![j, track_id],
            )?;
        }
        Ok(())
    }

    pub fn toggle_like(&self, track_id: &str) -> Result<bool> {
        let cur: Option<i64> = self
            .conn
            .query_row(
                "SELECT is_liked FROM tracks WHERE track_id = ?1",
                params![track_id],
                |r| r.get(0),
            )
            .optional()?;
        let next = if cur.unwrap_or(0) == 0 { 1 } else { 0 };
        self.conn.execute(
            "UPDATE tracks SET is_liked = ?1 WHERE track_id = ?2",
            params![next, track_id],
        )?;
        Ok(next == 1)
    }

    pub fn get_track(&self, track_id: &str) -> Option<Track> {
        self.conn
            .query_row(
                "SELECT * FROM tracks WHERE track_id = ?1",
                params![track_id],
                Self::row_to_track,
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn recent_tracks(&self, limit: usize) -> Vec<Track> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT * FROM tracks WHERE last_played_at > 0 ORDER BY last_played_at DESC LIMIT ?1",
        ) {
            if let Ok(rows) = stmt.query_map(params![limit as i64], Self::row_to_track) {
                for r in rows.flatten() {
                    out.push(r);
                }
            }
        }
        out
    }

    pub fn get_regular_tracks(&self, limit: usize) -> Vec<Track> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT * FROM tracks ORDER BY (is_liked * 5 + play_count * 2 - skip_count) DESC, last_played_at DESC LIMIT ?1",
        ) {
            if let Ok(rows) = stmt.query_map(params![limit as i64], Self::row_to_track) {
                for r in rows.flatten() {
                    out.push(r);
                }
            }
        }
        out
    }

    pub fn get_liked_tracks(&self) -> Vec<Track> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self
            .conn
            .prepare("SELECT * FROM tracks WHERE is_liked = 1 ORDER BY last_played_at DESC")
        {
            if let Ok(rows) = stmt.query_map([], Self::row_to_track) {
                for r in rows.flatten() {
                    out.push(r);
                }
            }
        }
        out
    }

    pub fn get_offline_tracks(&self) -> Vec<Track> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self
            .conn
            .prepare("SELECT * FROM tracks WHERE local_path != '' ORDER BY last_played_at DESC")
        {
            if let Ok(rows) = stmt.query_map([], Self::row_to_track) {
                for r in rows.flatten() {
                    if Path::new(&r.local_path).exists() {
                        out.push(r);
                    }
                }
            }
        }
        out
    }

    pub fn log_moment(&self, track_id: &str, event_type: &str, from_ms: i64, to_ms: i64) {
        let bucket = current_time_bucket();
        let _ = self.conn.execute(
            "INSERT INTO moments (track_id, event_type, from_ms, to_ms, delta_ms, created_at, time_bucket) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![track_id, event_type, from_ms, to_ms, to_ms - from_ms, now_ts(), bucket],
        );
    }

    pub fn recent_moments(&self, limit: usize) -> Vec<MomentRow> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT track_id, event_type, from_ms, to_ms, created_at, time_bucket FROM moments ORDER BY created_at DESC LIMIT ?1",
        ) {
            if let Ok(rows) = stmt.query_map(params![limit as i64], |r| {
                Ok(MomentRow {
                    track_id: r.get(0)?,
                    event_type: r.get(1)?,
                    from_ms: r.get(2)?,
                    to_ms: r.get(3)?,
                    created_at: r.get(4)?,
                    time_bucket: r.get(5).unwrap_or_default(),
                })
            }) {
                for row in rows.flatten() {
                    out.push(row);
                }
            }
        }
        out
    }

    pub fn record_transition(&self, from_id: &str, to_id: &str) {
        if from_id.is_empty() || to_id.is_empty() || from_id == to_id {
            return;
        }
        let mut map = self.get_transitions();
        let key = format!("{from_id}->{to_id}");
        *map.entry(key).or_insert(0.0) += 1.0;
        if map.len() > 250 {
            if let Some((min_k, _)) = map
                .iter()
                .min_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(k, v)| (k.clone(), *v))
            {
                map.remove(&min_k);
            }
        }
        if let Ok(j) = serde_json::to_string(&map) {
            self.set_state_json("markov_transitions", &j);
        }
    }

    pub fn get_transitions(&self) -> HashMap<String, f64> {
        self.get_state_json("markov_transitions")
            .and_then(|s| serde_json::from_str::<HashMap<String, f64>>(&s).ok())
            .unwrap_or_default()
    }

    pub fn get_state_json(&self, key: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT value_json FROM taste_state WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten()
    }

    pub fn set_state_json(&self, key: &str, value_json: &str) {
        let _ = self.conn.execute(
            "INSERT INTO taste_state (key, value_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            params![key, value_json, now_ts()],
        );
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        self.get_state_json(key)
            .and_then(|s| serde_json::from_str::<bool>(&s).ok())
            .unwrap_or(default)
    }

    pub fn set_bool(&self, key: &str, val: bool) {
        self.set_state_json(key, if val { "true" } else { "false" });
    }

    pub fn get_i64(&self, key: &str, default: i64) -> i64 {
        self.get_state_json(key)
            .and_then(|s| serde_json::from_str::<i64>(&s).ok())
            .unwrap_or(default)
    }

    pub fn set_i64(&self, key: &str, val: i64) {
        self.set_state_json(key, &val.to_string());
    }

    pub fn get_string(&self, key: &str, default: &str) -> String {
        self.get_state_json(key)
            .and_then(|s| serde_json::from_str::<String>(&s).ok())
            .unwrap_or_else(|| default.to_string())
    }

    pub fn set_string(&self, key: &str, val: &str) {
        if let Ok(j) = serde_json::to_string(val) {
            self.set_state_json(key, &j);
        }
    }

    pub fn get_banned_tracks(&self) -> Vec<String> {
        self.get_state_json("banned_tracks")
            .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
            .unwrap_or_default()
    }

    pub fn ban_track(&self, track_id: &str) {
        let mut banned = self.get_banned_tracks();
        if !banned.iter().any(|x| x == track_id) {
            banned.push(track_id.to_string());
            if let Ok(j) = serde_json::to_string(&banned) {
                self.set_state_json("banned_tracks", &j);
            }
        }
    }

    pub fn unban_track(&self, track_id: &str) {
        let mut banned = self.get_banned_tracks();
        let before = banned.len();
        banned.retain(|x| x != track_id);
        if banned.len() != before {
            if let Ok(j) = serde_json::to_string(&banned) {
                self.set_state_json("banned_tracks", &j);
            }
        }
    }

    pub fn rename_playlist(&self, old_name: &str, new_name: &str) -> bool {
        let nn = new_name.trim();
        if nn.is_empty() || nn.eq_ignore_ascii_case("Jaadu Mix") {
            return false;
        }
        let mut list = self.get_playlists();
        if list.iter().any(|p| p.name.eq_ignore_ascii_case(nn) && !p.name.eq_ignore_ascii_case(old_name)) {
            return false;
        }
        if let Some(pl) = list.iter_mut().find(|p| p.name == old_name) {
            pl.name = nn.to_string();
            self.save_playlists(&list);
            return true;
        }
        false
    }

    pub fn create_playlist_with_tracks(&self, name: &str, track_ids: &[String]) -> bool {
        let nn = name.trim();
        if nn.is_empty() || nn.eq_ignore_ascii_case("Jaadu Mix") {
            return false;
        }
        let mut list = self.get_playlists();
        let mut unique_ids = Vec::new();
        for id in track_ids {
            if !unique_ids.iter().any(|x| x == id) {
                unique_ids.push(id.clone());
            }
        }
        if let Some(pl) = list.iter_mut().find(|p| p.name.eq_ignore_ascii_case(nn)) {
            pl.track_ids = unique_ids;
        } else {
            list.push(Playlist {
                name: nn.to_string(),
                track_ids: unique_ids,
                created_at: now_ts(),
            });
        }
        self.save_playlists(&list);
        true
    }

    pub fn record_jaadu_mix_outcome(&self, track_id: &str, title: &str, artist: &str, outcome: &str) {
        let mut items: Vec<serde_json::Value> = self
            .get_state_json("last_jaadu_mix_outcome")
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if let Some(existing) = items.iter_mut().find(|v| v.get("id").and_then(|x| x.as_str()) == Some(track_id)) {
            existing["outcome"] = serde_json::Value::String(outcome.to_string());
        } else {
            items.push(serde_json::json!({
                "id": track_id,
                "title": title,
                "artist": artist,
                "outcome": outcome,
            }));
        }
        if items.len() > 40 {
            let start = items.len() - 40;
            items = items.split_off(start);
        }
        if let Ok(j) = serde_json::to_string(&items) {
            self.set_state_json("last_jaadu_mix_outcome", &j);
        }
    }

    pub fn get_last_jaadu_mix_outcomes(&self, limit: usize) -> Vec<(String, String, String, String)> {
        let items: Vec<serde_json::Value> = self
            .get_state_json("last_jaadu_mix_outcome")
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        items
            .into_iter()
            .rev()
            .take(limit)
            .filter_map(|v| {
                let id = v.get("id")?.as_str()?.to_string();
                let title = v.get("title")?.as_str()?.to_string();
                let artist = v.get("artist")?.as_str()?.to_string();
                let out = v.get("outcome")?.as_str()?.to_string();
                Some((id, title, artist, out))
            })
            .collect()
    }

    pub fn clear_fatigue(&self) {
        self.set_state_json("fatigue_map", "{}");
    }

    pub fn get_pinned_lyrics(&self) -> Vec<PinnedLyric> {
        self.get_state_json("pinned_lyrics")
            .and_then(|s| serde_json::from_str::<Vec<PinnedLyric>>(&s).ok())
            .unwrap_or_default()
    }

    pub fn pin_lyric(&self, track_id: &str, title: &str, text: &str) {
        let clean = text.trim();
        if clean.is_empty() {
            return;
        }
        let mut pins = self.get_pinned_lyrics();
        pins.retain(|p| !(p.track_id == track_id && p.text == clean));
        pins.insert(
            0,
            PinnedLyric {
                track_id: track_id.to_string(),
                title: title.to_string(),
                text: clean.to_string(),
                created_at: now_ts(),
            },
        );
        pins.truncate(30);
        if let Ok(j) = serde_json::to_string(&pins) {
            self.set_state_json("pinned_lyrics", &j);
        }
    }

    pub fn get_replayed_tracks(&self, limit: usize) -> Vec<Track> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT DISTINCT t.* FROM tracks t
             JOIN moments m ON m.track_id = t.track_id
             WHERE m.event_type IN ('seek_back', 'replay')
             ORDER BY m.created_at DESC LIMIT ?1",
        ) {
            if let Ok(rows) = stmt.query_map(params![limit as i64], Self::row_to_track) {
                for r in rows.flatten() {
                    out.push(r);
                }
            }
        }
        out
    }

    pub fn get_throwback_tracks(&self, limit: usize) -> Vec<Track> {
        let now = now_ts();
        let cutoff = now - (3.0 * 86_400.0); // older than 3 days (prefers 10-45 days favorites)
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare(
            "SELECT * FROM tracks
             WHERE last_played_at > 0 AND last_played_at < ?1
               AND (is_liked = 1 OR play_count >= 2)
             ORDER BY (is_liked * 4 + play_count - skip_count) DESC, last_played_at ASC
             LIMIT ?2",
        ) {
            if let Ok(rows) = stmt.query_map(params![cutoff, limit as i64], Self::row_to_track) {
                for r in rows.flatten() {
                    out.push(r);
                }
            }
        }
        if out.len() < 4 {
            // Fallback to highest-played library favorites so Throwback always works
            if let Ok(mut stmt) = self.conn.prepare(
                "SELECT * FROM tracks ORDER BY (is_liked * 5 + play_count * 2 - skip_count) DESC, last_played_at ASC LIMIT ?1",
            ) {
                if let Ok(rows) = stmt.query_map(params![limit as i64], Self::row_to_track) {
                    for r in rows.flatten() {
                        if !out.iter().any(|x| x.track_id == r.track_id) {
                            out.push(r);
                        }
                    }
                }
            }
        }
        out
    }

    /// Pin or unpin a favorite lyric line. Returns `true` if now pinned, `false` if unpinned.
    pub fn toggle_pin_lyric(&self, track_id: &str, title: &str, text: &str) -> bool {
        let clean = text.trim();
        if clean.is_empty() {
            return false;
        }
        let mut pins = self.get_pinned_lyrics();
        if let Some(pos) = pins.iter().position(|p| p.track_id == track_id && p.text == clean) {
            pins.remove(pos);
            if let Ok(j) = serde_json::to_string(&pins) {
                self.set_state_json("pinned_lyrics", &j);
            }
            return false;
        }
        pins.insert(
            0,
            PinnedLyric {
                track_id: track_id.to_string(),
                title: title.to_string(),
                text: clean.to_string(),
                created_at: now_ts(),
            },
        );
        pins.truncate(30);
        if let Ok(j) = serde_json::to_string(&pins) {
            self.set_state_json("pinned_lyrics", &j);
        }
        true
    }

    pub fn reset_artist_penalties(&self) {
        self.set_state_json("artist_penalties", "{}");
    }

    /// Returns the active time-slot honoring the Settings `time_mode` override.
    pub fn active_time_bucket(&self) -> String {
        let mode = self.get_string("time_mode", "auto");
        match mode.as_str() {
            "morning" | "afternoon" | "evening" | "night" => mode,
            "gym" => "afternoon".to_string(),
            "focus" => "evening".to_string(),
            _ => current_time_bucket(),
        }
    }

    pub fn get_playlists(&self) -> Vec<Playlist> {
        self.get_state_json("playlists")
            .and_then(|s| serde_json::from_str::<Vec<Playlist>>(&s).ok())
            .unwrap_or_default()
    }

    fn save_playlists(&self, list: &[Playlist]) {
        if let Ok(j) = serde_json::to_string(list) {
            self.set_state_json("playlists", &j);
        }
    }

    pub fn create_playlist(&self, name: &str) -> bool {
        let clean = name.trim();
        if clean.is_empty() {
            return false;
        }
        let mut list = self.get_playlists();
        if list.iter().any(|p| p.name.eq_ignore_ascii_case(clean)) {
            return false;
        }
        list.push(Playlist {
            name: clean.to_string(),
            track_ids: Vec::new(),
            created_at: now_ts(),
        });
        self.save_playlists(&list);
        true
    }

    pub fn delete_playlist(&self, name: &str) -> bool {
        let mut list = self.get_playlists();
        let before = list.len();
        list.retain(|p| !p.name.eq_ignore_ascii_case(name));
        if list.len() < before {
            self.save_playlists(&list);
            true
        } else {
            false
        }
    }

    pub fn add_to_playlist(&self, name: &str, track_id: &str) -> bool {
        let mut list = self.get_playlists();
        if let Some(pl) = list.iter_mut().find(|p| p.name.eq_ignore_ascii_case(name)) {
            if !pl.track_ids.iter().any(|id| id == track_id) {
                pl.track_ids.push(track_id.to_string());
                self.save_playlists(&list);
            }
            return true;
        }
        false
    }

    pub fn remove_from_playlist(&self, name: &str, track_id: &str) -> bool {
        let mut list = self.get_playlists();
        if let Some(pl) = list.iter_mut().find(|p| p.name.eq_ignore_ascii_case(name)) {
            let before = pl.track_ids.len();
            pl.track_ids.retain(|id| id != track_id);
            if pl.track_ids.len() < before {
                self.save_playlists(&list);
                return true;
            }
        }
        false
    }

    pub fn get_playlist_tracks(&self, name: &str) -> Vec<Track> {
        let list = self.get_playlists();
        let Some(pl) = list.iter().find(|p| p.name.eq_ignore_ascii_case(name)) else {
            return Vec::new();
        };
        pl.track_ids
            .iter()
            .filter_map(|id| self.get_track(id))
            .collect()
    }

    pub fn save_session_state(&self, st: &SessionState) {
        if let Ok(j) = serde_json::to_string(st) {
            self.set_state_json("session_state", &j);
        }
    }

    pub fn load_session_state(&self) -> Option<SessionState> {
        self.get_state_json("session_state")
            .and_then(|s| serde_json::from_str::<SessionState>(&s).ok())
    }

    pub fn clear_session_state(&self) {
        self.set_state_json("session_state", "null");
    }

    /// Builds a 3-layer listening preference profile:
    /// (core_top, middle_rotation, outer_occasional)
    pub fn get_three_layer_profile(&self) -> (Vec<String>, Vec<String>, Vec<String>) {
        let mut tracks = self.get_regular_tracks(120);
        if tracks.is_empty() {
            return (Vec::new(), Vec::new(), Vec::new());
        }
        tracks.sort_by(|a, b| {
            let sa = (a.play_count as f64) * 2.0 + if a.is_liked { 6.0 } else { 0.0 } - (a.skip_count as f64) * 2.5;
            let sb = (b.play_count as f64) * 2.0 + if b.is_liked { 6.0 } else { 0.0 } - (b.skip_count as f64) * 2.5;
            sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
        });
        let total = tracks.len();
        let top_cut = (total / 4).max(3).min(total);
        let mid_cut = ((total * 3) / 4).max(top_cut).min(total);
        let fmt_t = |t: &Track| format!("{} - {} ({}p/{}s)", t.title, t.artist, t.play_count, t.skip_count);
        let top: Vec<String> = tracks[..top_cut].iter().take(8).map(fmt_t).collect();
        let mid: Vec<String> = tracks[top_cut..mid_cut].iter().take(8).map(fmt_t).collect();
        let outer: Vec<String> = tracks[mid_cut..].iter().take(8).map(fmt_t).collect();
        (top, mid, outer)
    }

    pub fn get_time_slot_artists(&self, bucket: &str, limit: usize) -> Vec<String> {
        let moments = self.recent_moments(200);
        let mut counts: HashMap<String, f64> = HashMap::new();
        for m in moments {
            let h = (((m.created_at as i64) + 19_800) / 3600).rem_euclid(24);
            let mb = match h {
                5..=11 => "morning",
                12..=16 => "afternoon",
                17..=21 => "evening",
                _ => "night",
            };
            if mb != bucket {
                continue;
            }
            let w = match m.event_type.as_str() {
                "seek_back" | "replay" => 2.5,
                "complete" => 2.0,
                "manual_play" => 1.2,
                "skip_early" => -1.8,
                _ => 0.3,
            };
            if let Some(t) = self.get_track(&m.track_id) {
                let a = t.artist.replace(" - Topic", "").trim().to_string();
                if !a.is_empty() {
                    *counts.entry(a).or_insert(0.0) += w;
                }
            }
        }
        let mut v: Vec<(String, f64)> = counts.into_iter().filter(|(_, s)| *s > 0.2).collect();
        v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        v.into_iter().take(limit).map(|(a, _)| a).collect()
    }
}
