use crate::db::{now_ts, AudioFingerprint, TasteDb, Track};
use crate::media::{search_yt, ytmusic_radio};
use std::collections::{HashMap, HashSet};

pub struct Jaddu;

#[derive(Debug, Clone, Default)]
pub struct ArtistStat {
    pub artist: String,
    pub score: f64,
    pub plays: i64,
    pub skips: i64,
    pub skip_rate: f64,
}

#[derive(Debug, Clone, Default)]
pub struct BrainSnapshot {
    pub time_bucket: String,
    pub avg_bpm: f64,
    pub avg_energy: f64,
    pub avg_bass: f64,
    pub top_mood: String,
    pub top_script: String,
    pub top_artists: Vec<ArtistStat>,
    pub tracked_songs: usize,
    pub recent_moments_count: usize,
}

pub fn normalize_title(raw: &str) -> String {
    let mut s = raw.to_lowercase();
    for sep in ['|', '•', '—', '–', '#'] {
        if let Some(pos) = s.find(sep) {
            let head = s[..pos].trim();
            if head.len() >= 3 {
                s = head.to_string();
            }
        }
    }
    let mut clean = String::with_capacity(s.len());
    let mut depth = 0i32;
    for ch in s.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            c if depth == 0 && (c.is_alphanumeric() || c.is_whitespace()) => clean.push(c),
            _ => {}
        }
    }
    clean.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn clean_display_title(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for sep in ['|', '#'] {
        if let Some(pos) = s.find(sep) {
            let head = s[..pos].trim();
            if head.len() >= 3 {
                s = head.to_string();
            }
        }
    }
    let lower = s.to_lowercase();
    for noise in [
        "(official audio)",
        "(official video)",
        "(official music video)",
        "(lyrical video)",
        "(new video)",
        "(full song)",
        "(full video)",
        "(audio)",
    ] {
        if let Some(idx) = lower.find(noise) {
            let end = idx + noise.len();
            if idx < s.len() && end <= s.len() {
                s = format!("{}{}", &s[..idx], &s[end..]).trim().to_string();
            }
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn primary_artist_key(artist: &str) -> String {
    artist
        .replace("- Topic", "")
        .split([',', '&', '•', '|'])
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase()
}

fn is_spam_upload(t: &Track) -> bool {
    let tl = t.title.to_lowercase();
    let bad_terms = [
        "concert hall",
        "dsp edition",
        "reel remix",
        "#reels",
        "#shorts",
        "#instagram",
        "whatsapp status",
        "status video",
        "8d audio",
        "full album",
        "nonstop",
        "jukebox",
        "1 hour",
        "30 min",
        "ringtone",
        "karaoke",
        "reaction",
        "podcast",
    ];
    if bad_terms.iter().any(|b| tl.contains(b)) {
        return true;
    }
    if t.duration_ms > 0 && (t.duration_ms < 50_000 || t.duration_ms > 12 * 60_000) {
        return true;
    }
    false
}

/// Exponential decay weight: `half_life_min = 25.0` for live mood, `20160.0` (14 days) for core taste.
fn decay_weight(age_secs: f64, half_life_min: f64) -> f64 {
    let mins = (age_secs / 60.0).max(0.0);
    let lambda = std::f64::consts::LN_2 / half_life_min.max(1.0);
    (-lambda * mins).exp()
}

impl Jaddu {
    fn load_map(db: &TasteDb, key: &str) -> HashMap<String, f64> {
        db.get_state_json(key)
            .and_then(|s| serde_json::from_str::<HashMap<String, f64>>(&s).ok())
            .unwrap_or_default()
    }

    pub fn add_fatigue(db: &TasteDb, track_id: &str, amount: f64) {
        let mut map = Self::load_map(db, "fatigue_map");
        *map.entry(track_id.to_string()).or_insert(0.0) += amount;
        if let Some(v) = map.get_mut(track_id) {
            *v = v.min(12.0);
        }
        if let Ok(j) = serde_json::to_string(&map) {
            db.set_state_json("fatigue_map", &j);
        }
    }

    pub fn add_artist_penalty(db: &TasteDb, artist: &str, amount: f64) {
        let ak = primary_artist_key(artist);
        if ak.is_empty() {
            return;
        }
        let mut map = Self::load_map(db, "artist_penalties");
        let v = map.entry(ak).or_insert(0.0);
        *v = (*v + amount).min(10.0);
        if let Ok(j) = serde_json::to_string(&map) {
            db.set_state_json("artist_penalties", &j);
        }
    }

    pub fn boost_replay(db: &TasteDb, track_id: &str, amount: f64) {
        let mut map = Self::load_map(db, "fatigue_map");
        if let Some(entry) = map.get_mut(track_id) {
            *entry = (*entry - amount).max(0.0);
            if let Ok(j) = serde_json::to_string(&map) {
                db.set_state_json("fatigue_map", &j);
            }
        }
    }

    /// Records a per-time-slot skip block: 1st skip = 24h block, 2nd+ skip = 72h block (even for liked songs).
    pub fn add_slot_skip(db: &TasteDb, track_id: &str) {
        let bucket = db.active_time_bucket();
        let key = format!("{bucket}::{track_id}");
        let mut map: HashMap<String, (u32, f64)> = db
            .get_state_json("slot_skip_cooldown")
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let now = now_ts();
        let (prev_count, _) = map.get(&key).copied().unwrap_or((0, 0.0));
        let count = prev_count.saturating_add(1);
        let block_secs = if count >= 2 { 72.0 * 3600.0 } else { 24.0 * 3600.0 };
        map.insert(key, (count, now + block_secs));
        map.retain(|_, &mut (_, exp)| exp > now);
        if let Ok(j) = serde_json::to_string(&map) {
            db.set_state_json("slot_skip_cooldown", &j);
        }
    }

    pub fn clear_slot_skip(db: &TasteDb, track_id: &str) {
        let bucket = db.active_time_bucket();
        let key = format!("{bucket}::{track_id}");
        let mut map: HashMap<String, (u32, f64)> = db
            .get_state_json("slot_skip_cooldown")
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if map.remove(&key).is_some() {
            if let Ok(j) = serde_json::to_string(&map) {
                db.set_state_json("slot_skip_cooldown", &j);
            }
        }
    }

    pub fn load_slot_skips(db: &TasteDb, bucket: &str) -> HashSet<String> {
        let now = now_ts();
        let prefix = format!("{bucket}::");
        let map: HashMap<String, (u32, f64)> = db
            .get_state_json("slot_skip_cooldown")
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        map.into_iter()
            .filter_map(|(k, (_, exp))| {
                if exp > now && k.starts_with(&prefix) {
                    Some(k[prefix.len()..].to_string())
                } else {
                    None
                }
            })
            .collect()
    }

    /// Adaptive max track duration per time-slot based on completed/liked history (4m..12m, default 8m).
    pub fn slot_duration_cap_ms(db: &TasteDb, bucket: &str) -> i64 {
        let tracks = db.get_regular_tracks(200);
        let tmap: HashMap<String, i64> = tracks
            .into_iter()
            .filter(|t| t.duration_ms > 45_000 && t.duration_ms < 20 * 60_000)
            .map(|t| (t.track_id, t.duration_ms))
            .collect();
        let moments = db.recent_moments(250);
        let mut sum: i64 = 0;
        let mut cnt: i64 = 0;
        for m in moments {
            if m.event_type != "complete" && m.event_type != "replay" && m.event_type != "seek_back" {
                continue;
            }
            let mh = (((m.created_at as i64) + 19_800) / 3600).rem_euclid(24);
            let mb = match mh {
                5..=11 => "morning",
                12..=16 => "afternoon",
                17..=21 => "evening",
                _ => "night",
            };
            if mb == bucket {
                if let Some(&dur) = tmap.get(&m.track_id) {
                    sum += dur;
                    cnt += 1;
                }
            }
        }
        if cnt < 3 {
            return 8 * 60_000;
        }
        let avg = sum / cnt;
        ((avg as f64) * 1.45).round().clamp(240_000.0, 720_000.0) as i64
    }

    /// Compute a live snapshot of what Jaddu currently knows (drives BOTH ranking & `Brain` tab!).
    pub fn compute_snapshot(db: &TasteDb, active: Option<&Track>) -> BrainSnapshot {
        let now = now_ts();
        let active_bucket = db.active_time_bucket();
        let tracks = db.get_regular_tracks(250);
        let moments = db.recent_moments(180);
        let penalties = Self::load_map(db, "artist_penalties");

        let mut tmap: HashMap<String, &Track> = HashMap::new();
        for t in &tracks {
            tmap.insert(t.track_id.clone(), t);
        }

        // Aggregate 25-min mood vector + lyric script/mood weights
        let mut bpm_num = 0.0;
        let mut eng_num = 0.0;
        let mut bass_num = 0.0;
        let mut beat_w = 0.0;
        let mut mood_w: HashMap<String, f64> = HashMap::new();
        let mut script_w: HashMap<String, f64> = HashMap::new();

        let mut add_fp = |fp: &AudioFingerprint, w: f64| {
            if w <= 0.02 {
                return;
            }
            if fp.has_beat() {
                bpm_num += fp.bpm * w;
                eng_num += fp.energy * w;
                bass_num += fp.bass * w;
                beat_w += w;
            }
            if !fp.mood.is_empty() && fp.mood != "neutral" {
                *mood_w.entry(fp.mood.clone()).or_insert(0.0) += w;
            }
            if !fp.script.is_empty() {
                *script_w.entry(fp.script.clone()).or_insert(0.0) += w;
            }
        };

        // Currently playing song gets highest immediate weight!
        if let Some(cur) = active {
            let fp = cur.fingerprint();
            add_fp(&fp, 3.0);
        }

        // Live 25-minute mood events weighted toward the ACTIVE time-slot (4 independent profiles)
        let mut artist_score: HashMap<String, (String, f64, i64, i64)> = HashMap::new();
        let mut artist_mood_prior: HashMap<String, HashMap<String, f64>> = HashMap::new();
        for t in &tracks {
            let fp = t.fingerprint();
            let ak = primary_artist_key(&t.artist);
            if !ak.is_empty() && !fp.mood.is_empty() && fp.mood != "neutral" {
                *artist_mood_prior.entry(ak).or_default().entry(fp.mood).or_insert(0.0) += 1.0;
            }
        }
        for m in &moments {
            let age = now - m.created_at;
            let short_w = decay_weight(age, 25.0);
            let long_w = decay_weight(age, 20_160.0);
            let mh = (((m.created_at as i64) + 19_800) / 3600).rem_euclid(24);
            let m_bucket = match mh {
                5..=11 => "morning",
                12..=16 => "afternoon",
                17..=21 => "evening",
                _ => "night",
            };
            let slot_boost = if m_bucket == active_bucket { 1.0 } else { 0.10 };
            let ev_mult = match m.event_type.as_str() {
                "seek_back" | "replay" => 2.8,
                "complete" => 2.0,
                "manual_play" => 1.5,
                "skip_early" => -2.2,
                "queue_remove" => -1.6,
                _ => 0.4,
            };
            if let Some(t) = tmap.get(&m.track_id) {
                let mut fp = t.fingerprint();
                let ak = primary_artist_key(&t.artist);
                // Layer 3: Artist-prior inheritance when lyrics/mood are missing
                if (fp.mood.is_empty() || fp.mood == "neutral") && !ak.is_empty() {
                    if let Some(mm) = artist_mood_prior.get(&ak) {
                        if let Some((best_m, _)) = mm.iter().max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)) {
                            fp.mood = best_m.clone();
                        }
                    }
                }
                if ev_mult > 0.0 {
                    add_fp(&fp, (short_w * 2.5 + long_w * 0.4) * ev_mult * slot_boost);
                }
                if !ak.is_empty() {
                    let entry = artist_score
                        .entry(ak.clone())
                        .or_insert_with(|| (t.artist.replace(" - Topic", "").trim().to_string(), 0.0, 0, 0));
                    entry.1 += (short_w * 2.0 + long_w * 0.8) * ev_mult * slot_boost;
                    if m.event_type == "skip_early" {
                        entry.3 += 1;
                    } else if ev_mult > 0.0 {
                        entry.2 += 1;
                    }
                }
            }
        }

        // Blend baseline track stats (14-day decay)
        for t in &tracks {
            let ak = primary_artist_key(&t.artist);
            if ak.is_empty() {
                continue;
            }
            let age = if t.last_played_at > 0.0 { now - t.last_played_at } else { 86_400.0 * 7.0 };
            let lw = decay_weight(age, 20_160.0);
            let base = (if t.is_liked { 4.0 } else { 0.0 }) + (t.play_count as f64 * 0.8) - (t.skip_count as f64 * 1.1);
            let pen = penalties.get(&ak).copied().unwrap_or(0.0);
            let entry = artist_score
                .entry(ak)
                .or_insert_with(|| (t.artist.replace(" - Topic", "").trim().to_string(), 0.0, 0, 0));
            entry.1 += base * lw - pen;
            entry.2 += t.play_count;
            entry.3 += t.skip_count;
        }

        let mut top_artists: Vec<ArtistStat> = artist_score
            .into_values()
            .map(|(artist, score, plays, skips)| {
                let total = (plays + skips).max(1) as f64;
                ArtistStat {
                    artist,
                    score,
                    plays,
                    skips,
                    skip_rate: (skips as f64 / total) * 100.0,
                }
            })
            .collect();
        top_artists.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        top_artists.truncate(10);

        let top_mood = mood_w
            .into_iter()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(k, _)| k)
            .unwrap_or_else(|| "neutral".to_string());
        let top_script = script_w
            .into_iter()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(k, _)| k)
            .unwrap_or_else(|| "mixed".to_string());

        BrainSnapshot {
            time_bucket: active_bucket,
            avg_bpm: if beat_w > 0.0 { bpm_num / beat_w } else { 0.0 },
            avg_energy: if beat_w > 0.0 { eng_num / beat_w } else { 0.0 },
            avg_bass: if beat_w > 0.0 { bass_num / beat_w } else { 0.0 },
            top_mood,
            top_script,
            top_artists,
            tracked_songs: tracks.len(),
            recent_moments_count: moments.len(),
        }
    }

    fn dedupe_and_space(candidates: Vec<(f64, Track)>, size: usize, artist_spacing: usize) -> Vec<Track> {
        let mut sorted = candidates;
        sorted.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        let mut result: Vec<Track> = Vec::with_capacity(size);
        let mut last_artist_pos: HashMap<String, usize> = HashMap::new();
        let mut deferred = Vec::new();
        for (_, t) in sorted {
            if result.len() >= size {
                break;
            }
            let akey = primary_artist_key(&t.artist);
            let spaced = match last_artist_pos.get(&akey) {
                Some(&prev) if !akey.is_empty() => result.len().saturating_sub(prev) >= artist_spacing,
                _ => true,
            };
            if spaced {
                if !akey.is_empty() {
                    last_artist_pos.insert(akey, result.len());
                }
                result.push(t);
            } else {
                deferred.push(t);
            }
        }
        for t in deferred {
            if result.len() >= size {
                break;
            }
            result.push(t);
        }
        result
    }

    /// Normal Queue (Search / Home song play): clean, spam-free queue matching that 1 active song.
    pub fn build_normal_queue(
        db: &TasteDb,
        seed: &Track,
        size: usize,
        exclude_ids: &HashSet<String>,
    ) -> Vec<Track> {
        let banned: HashSet<String> = db.get_banned_tracks().into_iter().collect();
        let artist_spacing = db.get_i64("artist_spacing", 2).max(1) as usize;
        let fatigue = Self::load_map(db, "fatigue_map");
        let seed_norm = normalize_title(&clean_display_title(&seed.title));

        let mut seen_ids = exclude_ids.clone();
        seen_ids.insert(seed.track_id.clone());
        let mut seen_titles = HashSet::new();
        if !seed_norm.is_empty() {
            seen_titles.insert(seed_norm);
        }

        let mut pool = Vec::new();
        let yt_id = seed.yt_id();
        if !yt_id.is_empty() {
            for (rank, mut t) in ytmusic_radio(&yt_id, size + 8).into_iter().enumerate() {
                if seen_ids.contains(&t.track_id) || banned.contains(&t.track_id) || is_spam_upload(&t) {
                    continue;
                }
                let ct = clean_display_title(&t.title);
                let nt = normalize_title(&ct);
                if nt.len() < 2 || seen_titles.contains(&nt) {
                    continue;
                }
                seen_ids.insert(t.track_id.clone());
                seen_titles.insert(nt);
                t.title = ct;
                t.artist = t.artist.replace(" - Topic", "").trim().to_string();
                t.match_label = "Queue".to_string();
                let fat = fatigue.get(&t.track_id).copied().unwrap_or(0.0);
                pool.push(((size + 8 - rank) as f64 - fat, t));
            }
        }
        Self::dedupe_and_space(pool, size, artist_spacing)
    }

    /// Personal `✦ Jaddu` Engine: live 25-minute mood + 14-day taste + lyrics/beat + Markov transitions
    /// + anti-repeat freshness + 80/20 centered exploration!
    pub fn build_jaddu_queue(
        db: &TasteDb,
        seed: &Track,
        size: usize,
        exclude_ids: &HashSet<String>,
    ) -> Vec<Track> {
        let now = now_ts();
        let active_bucket = db.active_time_bucket();
        let banned: HashSet<String> = db.get_banned_tracks().into_iter().collect();
        let slot_skipped: HashSet<String> = Self::load_slot_skips(db, &active_bucket);
        let dur_cap_ms = Self::slot_duration_cap_ms(db, &active_bucket);
        let offline_only = db.get_bool("offline_mode", false);
        let session_mood = db.get_string("session_mood_override", "");
        let artist_spacing = db.get_i64("artist_spacing", 2).max(1) as usize;
        let fatigue = Self::load_map(db, "fatigue_map");
        let penalties = Self::load_map(db, "artist_penalties");
        let transitions = db.get_transitions();
        let snap = Self::compute_snapshot(db, Some(seed));

        let mut db_map: HashMap<String, Track> = HashMap::new();
        for r in db.get_regular_tracks(250) {
            db_map.insert(r.track_id.clone(), r);
        }
        let mut artist_aff: HashMap<String, f64> = HashMap::new();
        for a in &snap.top_artists {
            artist_aff.insert(primary_artist_key(&a.artist), a.score);
        }

        let seed_norm = normalize_title(&clean_display_title(&seed.title));
        let mut seen_ids = exclude_ids.clone();
        seen_ids.insert(seed.track_id.clone());
        let mut seen_titles = HashSet::new();
        if !seed_norm.is_empty() {
            seen_titles.insert(seed_norm);
        }

        // Build MULTI-SEED candidate pool from live 25-min mood & top liked artists!
        let mut queries: Vec<(String, &'static str)> = Vec::new();
        for a in snap.top_artists.iter().filter(|a| a.score > 0.5).take(3) {
            let name = a.artist.replace("- Topic", "").trim().to_string();
            if !name.is_empty() {
                queries.push((format!("{name} underrated songs"), "Jaddu"));
            }
        }
        if !session_mood.is_empty() && session_mood != "Auto" {
            queries.insert(0, (format!("{} songs official audio", session_mood.to_lowercase()), "Mood"));
        } else if snap.top_mood != "neutral" {
            let lang = if snap.top_script == "punjabi" || snap.top_script == "hindi" {
                snap.top_script.as_str()
            } else {
                "hindi"
            };
            queries.push((format!("{lang} {} songs official audio", snap.top_mood), "Mood"));
        }
        if snap.time_bucket == "night" {
            queries.push(("late night soulful hindi punjabi songs".to_string(), "Vibe"));
        }

        let mut candidates: Vec<(f64, Track)> = Vec::new();
        let mut push_track = |mut t: Track, label: &str| {
            if seen_ids.contains(&t.track_id) || banned.contains(&t.track_id) || slot_skipped.contains(&t.track_id) || is_spam_upload(&t) {
                return;
            }
            if t.duration_ms > dur_cap_ms {
                return;
            }
            let ct = clean_display_title(&t.title);
            let nt = normalize_title(&ct);
            if nt.len() < 2 || seen_titles.contains(&nt) {
                return;
            }
            seen_ids.insert(t.track_id.clone());
            seen_titles.insert(nt);
            t.title = ct;
            t.artist = t.artist.replace(" - Topic", "").trim().to_string();

            let ak = primary_artist_key(&t.artist);
            let mut score = 2.0;

            // Artist learned affinity (25-min + 14-day)
            if let Some(&aff) = artist_aff.get(&ak) {
                score += (aff * 0.45).clamp(-4.0, 5.0);
            }
            // Artist negative skip penalty
            if let Some(&pen) = penalties.get(&ak) {
                score -= pen * 0.9;
            }
            // Markov transition bonus (Song A -> Song B)
            let mkey = format!("{}->{}", seed.track_id, t.track_id);
            if let Some(&tw) = transitions.get(&mkey) {
                score += (tw * 1.4).min(4.0);
            }
            // Track history + anti-repeat cooldown
            if let Some(rec) = db_map.get(&t.track_id) {
                let age_h = (now - rec.last_played_at) / 3600.0;
                if rec.last_played_at > 0.0 && age_h < 3.0 {
                    score -= 3.5; // Anti-repeat freshness penalty!
                } else if rec.is_liked {
                    score += 1.6;
                }
                score -= rec.skip_count as f64 * 1.2;
            } else {
                // Fresh discovery boost (20% exploration around user taste!)
                score += 1.1;
            }
            // Fatigue penalty
            score -= fatigue.get(&t.track_id).copied().unwrap_or(0.0);

            t.match_label = label.to_string();
            candidates.push((score, t));
        };

        if offline_only {
            for t in db.get_offline_tracks() {
                push_track(t, "Offline");
            }
        } else {
            // Pull seed's YT Music Radio as one source (filtered & re-ranked by Jaddu!)
            if !seed.yt_id().is_empty() {
                for t in ytmusic_radio(&seed.yt_id(), 14) {
                    push_track(t, "Jaddu");
                }
            }
            // Pull multi-seed taste & mood candidates
            for (q, lbl) in queries {
                for t in search_yt(&q, 10) {
                    push_track(t, lbl);
                }
            }
        }

        // 75/25 Bounded Same-Mood Mix (zero cross-mood wildcards!)
        let cross_vibe = db.get_bool("cross_vibe_shuffle", false);
        let mut comfort: Vec<(f64, Track)> = Vec::new();
        let mut discovery: Vec<(f64, Track)> = Vec::new();
        for (sc, tr) in candidates {
            if db_map.contains_key(&tr.track_id) || artist_aff.contains_key(&primary_artist_key(&tr.artist)) {
                comfort.push((sc, tr));
            } else {
                discovery.push((sc, tr));
            }
        }
        let disc_target = if cross_vibe { (size * 60) / 100 } else { (size * 50) / 100 };
        let comf_target = size.saturating_sub(disc_target);
        let mut picked = Self::dedupe_and_space(comfort, comf_target, artist_spacing);
        let disc_picked = Self::dedupe_and_space(discovery, disc_target, artist_spacing);
        let mut out: Vec<Track> = Vec::with_capacity(size);
        let mut di = 0;
        for (_i, t) in picked.drain(..).enumerate() {
            out.push(t);
            // Interleave 1 same-soul discovery track roughly every 3 comfort tracks
            if di < disc_picked.len() {
                out.push(disc_picked[di].clone());
                di += 1;
            }
        }
        while di < disc_picked.len() && out.len() < size {
            out.push(disc_picked[di].clone());
            di += 1;
        }
        out.truncate(size);
        out
    }

    /// Dedicated `Jaadu Mix` playlist: overall multi-day taste blend (favorites + same-soul fresh gems).
    pub fn build_jaadu_mix(db: &TasteDb, size: usize) -> Vec<Track> {
        Self::build_jaadu_mix_deep(db, size, false, |_, _, _| {})
    }

    /// Deep `✦ Jaadu Mix`: builds Liked vs Skipped beat centroids (`bpm`, `energy`, `bass`)
    /// from `taste.db` and (when `deep_audio_match` is on) scans up to 18 unseen candidates via
    /// the existing zero-disk `analyze_beat_mid()` mono PCM analyser, reporting live progress.
    pub fn build_jaadu_mix_deep<F>(
        db: &TasteDb,
        size: usize,
        deep_audio_match: bool,
        mut on_progress: F,
    ) -> Vec<Track>
    where
        F: FnMut(usize, usize, &str),
    {
        let bucket = db.active_time_bucket();
        let banned: HashSet<String> = db.get_banned_tracks().into_iter().collect();
        let slot_skipped = Self::load_slot_skips(db, &bucket);
        let dur_cap_ms = Self::slot_duration_cap_ms(db, &bucket);
        let offline_only = db.get_bool("offline_mode", false);
        let artist_spacing = db.get_i64("artist_spacing", 2).max(1) as usize;
        let regulars = db.get_regular_tracks(60);
        let liked = db.get_liked_tracks();
        let replayed = db.get_replayed_tracks(12);
        let slot_artists = db.get_time_slot_artists(&bucket, 4);
        // Require at least 4 distinct played/liked tracks before generating a personalized mix
        let known_count = regulars.iter().filter(|t| t.play_count > 0 || t.is_liked).count() + liked.len();
        if known_count < 4 {
            return Vec::new();
        }
        let snap = Self::compute_snapshot(db, None);

        let mut pos_sum = [0.0f64; 3];
        let mut pos_n = 0.0f64;
        let mut neg_sum = [0.0f64; 3];
        let mut neg_n = 0.0f64;
        for t in liked.iter().chain(replayed.iter()).chain(regulars.iter()) {
            let fp = t.fingerprint();
            if !fp.has_beat() {
                continue;
            }
            let vec = [(fp.bpm / 180.0).clamp(0.0, 1.0), fp.energy.clamp(0.0, 1.0), fp.bass.clamp(0.0, 1.0)];
            if t.is_liked || t.play_count >= 2 {
                for k in 0..3 { pos_sum[k] += vec[k]; }
                pos_n += 1.0;
            } else if t.skip_count >= 2 {
                for k in 0..3 { neg_sum[k] += vec[k]; }
                neg_n += 1.0;
            }
        }
        let pos_c = if pos_n > 0.0 { Some([pos_sum[0]/pos_n, pos_sum[1]/pos_n, pos_sum[2]/pos_n]) } else { None };
        let neg_c = if neg_n > 0.0 { Some([neg_sum[0]/neg_n, neg_sum[1]/neg_n, neg_sum[2]/neg_n]) } else { None };

        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut seen_titles: HashSet<String> = HashSet::new();
        let mut comfort: Vec<(f64, Track)> = Vec::new();
        let mut seed_ids: Vec<String> = Vec::new();

        let source_iter: Vec<Track> = if offline_only {
            db.get_offline_tracks()
        } else {
            liked.into_iter().chain(replayed.into_iter()).chain(regulars.into_iter()).collect()
        };
        for (rank, mut t) in source_iter.into_iter().enumerate() {
            if banned.contains(&t.track_id) || slot_skipped.contains(&t.track_id) || seen_ids.contains(&t.track_id) || is_spam_upload(&t) {
                continue;
            }
            if t.duration_ms > dur_cap_ms {
                continue;
            }
            let ct = clean_display_title(&t.title);
            let nt = normalize_title(&ct);
            if nt.len() < 2 || seen_titles.contains(&nt) {
                continue;
            }
            seen_ids.insert(t.track_id.clone());
            seen_titles.insert(nt);
            if seed_ids.len() < 3 && !t.yt_id().is_empty() {
                seed_ids.push(t.yt_id());
            }
            t.title = ct;
            t.artist = t.artist.replace(" - Topic", "").trim().to_string();
            let ak = primary_artist_key(&t.artist);
            let mut score = (t.play_count as f64 * 1.1) + if t.is_liked { 6.0 } else { 0.0 } - (t.skip_count as f64 * 1.4) - (rank as f64 * 0.08);
            if slot_artists.iter().any(|sa| primary_artist_key(sa) == ak) {
                score += 2.5;
            }
            t.match_label = "Jaadu Mix".to_string();
            comfort.push((score, t));
        }

        let mut raw_disc: Vec<Track> = Vec::new();
        let gemini_key = db.get_string("gemini_api_key", "");
        let time_mode_cfg = db.get_string("time_mode", "auto");
        let target_mix = db.get_i64("jaadu_mix_size", 12).clamp(6, 30) as usize;
        if !offline_only && !gemini_key.trim().is_empty() {
            on_progress(0, target_mix, "Building user moments & reaction profile…");
            let loved_list: Vec<String> = comfort.iter().take(6).map(|(_, t)| format!("{} - {}", t.title, t.artist)).collect();
            let skipped_list: Vec<String> = db.get_regular_tracks(60).into_iter().filter(|t| t.skip_count >= 1).take(8).map(|t| format!("{} - {}", t.title, t.artist)).collect();
            let banned_titles: Vec<String> = banned.iter().filter_map(|id| db.get_track(id).map(|t| format!("{} - {}", t.title, t.artist))).take(20).collect();
            let (layer_core, layer_mid, layer_outer) = db.get_three_layer_profile();
            let moment_summary: Vec<String> = db.recent_moments(20).into_iter().map(|m| {
                let name = db.get_track(&m.track_id).map(|t| t.title).unwrap_or_else(|| "track".into());
                format!("{name}: {} ({}s->{}s, {})", m.event_type, m.from_ms / 1000, m.to_ms / 1000, m.time_bucket)
            }).collect();
            let pinned_summary: Vec<String> = db.get_pinned_lyrics().into_iter().take(6).map(|p| format!("\"{}\"", p.text)).collect();
            let last_outcomes: Vec<String> = db.get_last_jaadu_mix_outcomes(15).into_iter().map(|(_, ti, ar, o)| format!("{ti} - {ar} => {o}")).collect();
            let bpm_s = if snap.avg_bpm > 0.0 { format!("{:.0}", snap.avg_bpm) } else { "unknown".into() };
            let tool_prompt = format!(
                "You are NOIR's precision music curator. Pick up to {target_mix} verified tracks tailored to the user's exact HIGH-ZONE moments.\nActive time-slot: {bucket} (mode: {time_mode_cfg}, clock: {}).\nMood: {}, Script/language: {}, Target BPM: {bpm_s}, Target energy: {:.2}.\nUser LOVES / replays: [{}].\nUser's recent MOMENTS (replays = high zone, skip_early = reject): [{}].\nPinned lyrics user deeply loves: [{}].\nLAST JAADU MIX outcomes (learn from hits vs flops): [{}].\nUser SKIPPED / rejected: [{}].\nBANNED FOREVER (NEVER suggest): [{}].\n3-LAYER ZONES: CORE=[{}]; MID=[{}]; OUTER_NON_CORE=[{}]. ANTI-MAINSTREAM: NEVER pick generic top-chart hits even when history is sparse. Workflow: 1) Call search_candidates to find real tracks (NO generic top-5 overplayed hits; max 1 track per artist). 2) For NEW songs especially, call analyze_audio_pcm on borderline picks to verify BPM/energy/bass matches the user's high zone, and call get_lyrics_snippet to capture lyrical vibe. 3) Return ONLY a JSON array of the winning verified track_id strings from search_candidates.",
                crate::db::current_clock_ist(),
                snap.top_mood,
                snap.top_script,
                snap.avg_energy,
                loved_list.join("; "),
                moment_summary.join("; "),
                pinned_summary.join("; "),
                last_outcomes.join("; "),
                skipped_list.join("; "),
                banned_titles.join("; "),
                layer_core.join("; "),
                layer_mid.join("; "),
                layer_outer.join("; ")
            );
            let mut disc_artists: HashSet<String> = HashSet::new();
            let curated = crate::media::gemini_curate_tracks(&gemini_key, &tool_prompt, &banned, target_mix, &mut on_progress);
            for mut t in curated {
                if banned.contains(&t.track_id) || slot_skipped.contains(&t.track_id) || seen_ids.contains(&t.track_id) || is_spam_upload(&t) {
                    continue;
                }
                if t.duration_ms > dur_cap_ms {
                    continue;
                }
                let ct = clean_display_title(&t.title);
                let nt = normalize_title(&ct);
                let ak = primary_artist_key(&t.artist);
                if nt.len() < 2 || seen_titles.contains(&nt) || disc_artists.contains(&ak) {
                    continue;
                }
                seen_ids.insert(t.track_id.clone());
                seen_titles.insert(nt);
                disc_artists.insert(ak);
                t.title = ct;
                t.artist = t.artist.replace(" - Topic", "").trim().to_string();
                t.match_label = "Gemini".to_string();
                raw_disc.push(t);
            }
            if raw_disc.is_empty() {
                let recs = crate::media::gemini_recommend_tracks(&gemini_key, &tool_prompt);
                let rtot = recs.len().max(1);
                for (ri, (rt, ra)) in recs.into_iter().enumerate() {
                    on_progress(ri + 1, rtot, &format!("{rt} · {ra}"));
                    if let Some(mut t) = search_yt(&format!("{rt} {ra} official audio"), 1).into_iter().next() {
                        if banned.contains(&t.track_id) || slot_skipped.contains(&t.track_id) || seen_ids.contains(&t.track_id) || is_spam_upload(&t) {
                            continue;
                        }
                        if t.duration_ms > dur_cap_ms {
                            continue;
                        }
                        let ct = clean_display_title(&t.title);
                        let nt = normalize_title(&ct);
                        let ak = primary_artist_key(&t.artist);
                        if nt.len() < 2 || seen_titles.contains(&nt) || disc_artists.contains(&ak) {
                            continue;
                        }
                        seen_ids.insert(t.track_id.clone());
                        seen_titles.insert(nt);
                        disc_artists.insert(ak);
                        t.title = ct;
                        t.artist = t.artist.replace(" - Topic", "").trim().to_string();
                        t.match_label = "Gemini".to_string();
                        raw_disc.push(t);
                    }
                }
            }
        }
        if !offline_only && raw_disc.is_empty() {
            for yid in seed_ids {
                for mut t in ytmusic_radio(&yid, 10) {
                    if banned.contains(&t.track_id) || slot_skipped.contains(&t.track_id) || seen_ids.contains(&t.track_id) || is_spam_upload(&t) {
                        continue;
                    }
                    if t.duration_ms > dur_cap_ms {
                        continue;
                    }
                    let ct = clean_display_title(&t.title);
                    let nt = normalize_title(&ct);
                    if nt.len() < 2 || seen_titles.contains(&nt) {
                        continue;
                    }
                    seen_ids.insert(t.track_id.clone());
                    seen_titles.insert(nt);
                    t.title = ct;
                    t.artist = t.artist.replace(" - Topic", "").trim().to_string();
                    t.match_label = "Match".to_string();
                    raw_disc.push(t);
                    if raw_disc.len() >= 18 {
                        break;
                    }
                }
                if raw_disc.len() >= 18 {
                    break;
                }
            }
        }

        let mut discovery: Vec<(f64, Track)> = Vec::new();
        let total = raw_disc.len();
        for (i, mut t) in raw_disc.into_iter().enumerate() {
            let mut score = (total.saturating_sub(i)) as f64 * 0.25;
            if deep_audio_match && pos_c.is_some() && t.match_label != "Gemini" {
                on_progress(i + 1, total, &t.title);
                if let Some(stream_url) = crate::media::resolve_stream_url(&t) {
                    if let Some(fp) = crate::media::analyze_beat_mid(&stream_url, t.duration_ms, t.fingerprint()) {
                        let v = [(fp.bpm / 180.0).clamp(0.0, 1.0), fp.energy.clamp(0.0, 1.0), fp.bass.clamp(0.0, 1.0)];
                        let sim_fn = |c: [f64; 3]| -> f64 {
                            let d2 = (v[0]-c[0]).powi(2) + (v[1]-c[1]).powi(2) + (v[2]-c[2]).powi(2);
                            1.0 - d2.sqrt().min(1.0)
                        };
                        let pos_sim = pos_c.map(sim_fn).unwrap_or(0.5);
                        let neg_sim = neg_c.map(sim_fn).unwrap_or(0.0);
                        // Reject tracks closer to Skipped centroid than Liked centroid!
                        if neg_c.is_some() && neg_sim > pos_sim + 0.08 {
                            continue;
                        }
                        score += pos_sim * 6.0 - neg_sim * 4.5;
                        t.match_label = "Audio".to_string();
                    }
                }
            }
            // Boost tracks whose script/mood aligns with the active time-slot snapshot
            let tfp = t.fingerprint();
            if !snap.top_mood.is_empty() && snap.top_mood != "neutral" && tfp.mood == snap.top_mood {
                score += 2.2;
            }
            if !snap.top_script.is_empty() && tfp.script == snap.top_script {
                score += 1.4;
            }
            discovery.push((score, t));
        }

        let comf_n = (size * 50) / 100;
        let disc_n = size.saturating_sub(comf_n);
        let mut c_out = Self::dedupe_and_space(comfort, comf_n, artist_spacing);
        let d_out = Self::dedupe_and_space(discovery, disc_n, artist_spacing);
        let mut out: Vec<Track> = Vec::with_capacity(size);
        let mut di = 0;
        for t in c_out.drain(..) {
            out.push(t);
            if di < d_out.len() {
                out.push(d_out[di].clone());
                di += 1;
            }
        }
        while di < d_out.len() && out.len() < size {
            out.push(d_out[di].clone());
            di += 1;
        }
        out.truncate(size);
        out
    }

    /// Surgical replacement pool after 2 consecutive rapid skips: avoids the bad artist pattern
    /// while staying strictly inside the user's active mood/time-slot.
    pub fn build_surgical_replacements(
        db: &TasteDb,
        seed: &Track,
        avoid_artists: &HashSet<String>,
        size: usize,
        exclude_ids: &HashSet<String>,
    ) -> Vec<Track> {
        let raw = Self::build_jaddu_queue(db, seed, size + 10, exclude_ids);
        let filtered: Vec<Track> = raw
            .iter()
            .filter(|t| !avoid_artists.contains(&primary_artist_key(&t.artist)))
            .cloned()
            .take(size)
            .collect();
        if filtered.len() >= 2 {
            filtered
        } else {
            raw.into_iter().take(size).collect()
        }
    }

    /// Vibe-chip tuned Jaddu queue (`Late Night`, `Punjabi Bass`, `Sufi / Dard`, `Hype`).
    pub fn build_vibe_queue(
        db: &TasteDb,
        vibe: &str,
        size: usize,
        exclude_ids: &HashSet<String>,
    ) -> Vec<Track> {
        let banned: HashSet<String> = db.get_banned_tracks().into_iter().collect();
        let artist_spacing = db.get_i64("artist_spacing", 2).max(1) as usize;
        let fatigue = Self::load_map(db, "fatigue_map");
        let queries: Vec<&str> = match vibe {
            "Late Night" => vec![
                "late night soulful hindi punjabi songs",
                "chill midnight vibe desi official audio",
            ],
            "Punjabi Bass" => vec![
                "punjabi bass boosted hip hop official audio",
                "new punjabi trap gangsta songs",
            ],
            "Sufi / Dard" => vec![
                "sufi qawwali sad ghazal official audio",
                "hindi dard soulful songs late night",
            ],
            "Hype" => vec![
                "punjabi desi hip hop hype workout songs",
                "high energy desi rap official audio",
            ],
            _ => vec!["underrated hindi punjabi songs official audio"],
        };

        let mut seen_ids = exclude_ids.clone();
        let mut seen_titles = HashSet::new();
        let mut pool: Vec<(f64, Track)> = Vec::new();

        for q in queries {
            for (rank, mut t) in search_yt(q, 12).into_iter().enumerate() {
                if seen_ids.contains(&t.track_id) || banned.contains(&t.track_id) || is_spam_upload(&t) {
                    continue;
                }
                let ct = clean_display_title(&t.title);
                let nt = normalize_title(&ct);
                if nt.len() < 2 || seen_titles.contains(&nt) {
                    continue;
                }
                seen_ids.insert(t.track_id.clone());
                seen_titles.insert(nt);
                t.title = ct;
                t.artist = t.artist.replace(" - Topic", "").trim().to_string();
                t.match_label = vibe.to_string();
                let fat = fatigue.get(&t.track_id).copied().unwrap_or(0.0);
                pool.push(((16 - rank.min(15)) as f64 - fat, t));
            }
        }
        Self::dedupe_and_space(pool, size, artist_spacing)
    }

    /// Cold-start Home feed for fresh users: 16 clean tracks (4 rows x 4) matching active time-of-day.
    pub fn build_cold_start_home(bucket: &str) -> Vec<Track> {
        let queries: [&str; 2] = match bucket {
            "morning" => ["peaceful morning hindi songs official audio", "fresh punjabi acoustic songs"],
            "afternoon" => ["trending hindi punjabi songs official audio", "feel good desi songs"],
            "evening" => ["evening drive punjabi hindi songs", "chill indie hindi songs official audio"],
            _ => ["late night soulful hindi punjabi songs", "slowed lo-fi sad hindi official audio"],
        };
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for q in queries {
            for mut t in search_yt(q, 10) {
                if out.len() >= 16 {
                    return out;
                }
                if is_spam_upload(&t) || seen.contains(&t.track_id) {
                    continue;
                }
                let ct = clean_display_title(&t.title);
                let nt = normalize_title(&ct);
                if nt.len() < 2 || seen.contains(&nt) {
                    continue;
                }
                seen.insert(t.track_id.clone());
                seen.insert(nt);
                t.title = ct;
                t.artist = t.artist.replace(" - Topic", "").trim().to_string();
                out.push(t);
            }
        }
        out
    }
}
