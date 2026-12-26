use crate::db::{AudioFingerprint, Track};
use image::{imageops, DynamicImage, GenericImageView};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::collections::{HashMap, HashSet};
use std::thread;
use std::time::{Duration, Instant};

pub struct CacheGuard {
    pub dir: PathBuf,
}

impl CacheGuard {
    pub fn new(base: &Path) -> Self {
        let dir = base.join(".noir_cache");
        let _ = fs::create_dir_all(&dir);
        Self { dir }
    }
}

impl Drop for CacheGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LrcLine {
    pub ms: i64,
    pub text: String,
}

pub fn sanitize_filename(name: &str) -> String {
    let invalid = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
    let cleaned: String = name
        .chars()
        .map(|c| if invalid.contains(&c) || c.is_control() { ' ' } else { c })
        .collect();
    let trimmed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = trimmed.trim_matches('.').trim();
    if s.is_empty() {
        "NOIR Track".to_string()
    } else {
        s.chars().take(120).collect()
    }
}

fn upgrade_thumb(url: &str, yt_id: &str) -> String {
    let u = url.trim();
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
    if !yt_id.is_empty() {
        format!("https://i.ytimg.com/vi/{yt_id}/hqdefault.jpg")
    } else {
        String::new()
    }
}

fn parse_duration_text(txt: &str) -> i64 {
    let parts: Vec<&str> = txt.trim().split(':').collect();
    match parts.len() {
        2 => {
            let m = parts[0].parse::<i64>().unwrap_or(0);
            let s = parts[1].parse::<i64>().unwrap_or(0);
            (m * 60 + s) * 1000
        }
        3 => {
            let h = parts[0].parse::<i64>().unwrap_or(0);
            let m = parts[1].parse::<i64>().unwrap_or(0);
            let s = parts[2].parse::<i64>().unwrap_or(0);
            (h * 3600 + m * 60 + s) * 1000
        }
        _ => 0,
    }
}

fn innertube_client() -> Option<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36")
        .build()
        .ok()
}

fn ytmusic_context() -> Value {
    json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20240724.01.00",
            "hl": "en",
            "gl": "IN"
        }
    })
}

pub fn ytmusic_search_songs(query: &str, limit: usize) -> Vec<Track> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let Some(client) = innertube_client() else {
        return Vec::new();
    };
    let body = json!({
        "context": ytmusic_context(),
        "query": q,
        "params": "EgWKAQIIAWoKEAMQBBAJEAoQBQ%3D%3D"
    });
    let Ok(resp) = client
        .post("https://music.youtube.com/youtubei/v1/search?prettyPrint=false")
        .json(&body)
        .send()
    else {
        return Vec::new();
    };
    let Ok(v) = resp.json::<Value>() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let sections = v
        .pointer("/contents/tabbedSearchResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(|x| x.as_array());
    if let Some(secs) = sections {
        for sec in secs {
            let Some(items) = sec
                .pointer("/musicShelfRenderer/contents")
                .and_then(|x| x.as_array())
            else {
                continue;
            };
            for item in items {
                if out.len() >= limit {
                    return out;
                }
                let Some(r) = item.get("musicResponsiveListItemRenderer") else {
                    continue;
                };
                let vid = r
                    .pointer("/playlistItemData/videoId")
                    .or_else(|| r.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("");
                if vid.is_empty() {
                    continue;
                }
                let title = r
                    .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                if title.is_empty() {
                    continue;
                }
                let mut artist = String::new();
                let mut dur_ms = 0i64;
                if let Some(runs) = r
                    .pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text/runs")
                    .and_then(|x| x.as_array())
                {
                    if let Some(first) = runs.first().and_then(|x| x.get("text")).and_then(|x| x.as_str()) {
                        artist = first.to_string();
                    }
                    if let Some(last) = runs.last().and_then(|x| x.get("text")).and_then(|x| x.as_str()) {
                        if last.contains(':') {
                            dur_ms = parse_duration_text(last);
                        }
                    }
                }
                let raw_thumb = r
                    .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
                    .and_then(|x| x.as_array())
                    .and_then(|arr| arr.last())
                    .and_then(|x| x.get("url"))
                    .and_then(|x| x.as_str())
                    .unwrap_or("");
                out.push(Track {
                    track_id: format!("yt:{vid}"),
                    title,
                    artist,
                    source_url: format!("https://music.youtube.com/watch?v={vid}"),
                    duration_ms: dur_ms,
                    thumb_url: upgrade_thumb(raw_thumb, vid),
                    ..Default::default()
                });
            }
        }
    }
    out
}

pub fn ytmusic_radio(yt_id: &str, limit: usize) -> Vec<Track> {
    let vid = yt_id.trim();
    if vid.is_empty() {
        return Vec::new();
    }
    let Some(client) = innertube_client() else {
        return Vec::new();
    };
    let body = json!({
        "context": ytmusic_context(),
        "videoId": vid,
        "playlistId": format!("RDAMVM{vid}"),
        "isAudioOnly": true
    });
    let Ok(resp) = client
        .post("https://music.youtube.com/youtubei/v1/next?prettyPrint=false")
        .json(&body)
        .send()
    else {
        return Vec::new();
    };
    let Ok(v) = resp.json::<Value>() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let contents = v
        .pointer("/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs/0/tabRenderer/content/musicQueueRenderer/content/playlistPanelRenderer/contents")
        .and_then(|x| x.as_array());
    if let Some(items) = contents {
        for item in items {
            if out.len() >= limit {
                break;
            }
            let Some(p) = item.get("playlistPanelVideoRenderer") else {
                continue;
            };
            let id = p.get("videoId").and_then(|x| x.as_str()).unwrap_or("");
            if id.is_empty() || id == vid {
                continue;
            }
            let title = p
                .pointer("/title/runs/0/text")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            if title.is_empty() {
                continue;
            }
            let artist = p
                .pointer("/shortBylineText/runs/0/text")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let dur_txt = p
                .pointer("/lengthText/runs/0/text")
                .and_then(|x| x.as_str())
                .unwrap_or("");
            let raw_thumb = p
                .pointer("/thumbnail/thumbnails")
                .and_then(|x| x.as_array())
                .and_then(|arr| arr.last())
                .and_then(|x| x.get("url"))
                .and_then(|x| x.as_str())
                .unwrap_or("");
            out.push(Track {
                track_id: format!("yt:{id}"),
                title,
                artist,
                source_url: format!("https://music.youtube.com/watch?v={id}"),
                duration_ms: parse_duration_text(dur_txt),
                thumb_url: upgrade_thumb(raw_thumb, id),
                match_label: "Queue".to_string(),
                ..Default::default()
            });
        }
    }
    out
}


/// Resolves an external binary (`mpv`, `yt-dlp`, `ffmpeg`): checks the folder next to
/// `noir.exe` first for zero-install portable zips, then falls back to system PATH.
pub fn resolve_bin(name: &str) -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            #[cfg(windows)]
            let candidate = dir.join(format!("{name}.exe"));
            #[cfg(not(windows))]
            let candidate = dir.join(name);
            if candidate.exists() {
                return candidate.to_string_lossy().to_string();
            }
        }
    }
    name.to_string()
}

fn clean_lyric_title(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for sep in ['|', '#', '•'] {
        if let Some(pos) = s.find(sep) {
            let head = s[..pos].trim();
            if head.len() >= 2 {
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
        "(lyrics)",
        "(lyric video)",
        "(new video)",
        "(full song)",
        "(full video)",
        "(audio)",
        "[official video]",
        "[official audio]",
        "(4k)",
        "[4k]",
    ] {
        if let Some(idx) = lower.find(noise) {
            let end = idx + noise.len();
            if end <= s.len() {
                s = format!("{}{}", &s[..idx], &s[end..]).trim().to_string();
            }
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn search_yt(query: &str, limit: usize) -> Vec<Track> {
    let music = ytmusic_search_songs(query, limit);
    if !music.is_empty() {
        return music;
    }
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let spec = format!("ytsearch{limit}:{q}");
    let out = Command::new(resolve_bin("yt-dlp"))
        .args([
            "--dump-json",
            "--flat-playlist",
            "--no-warnings",
            "--skip-download",
            &spec,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();
    let Ok(output) = out else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut results = Vec::new();
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let Some(id) = v.get("id").and_then(|x| x.as_str()) else {
            continue;
        };
        let title = v
            .get("title")
            .and_then(|x| x.as_str())
            .unwrap_or("Unknown")
            .to_string();
        let artist = v
            .get("uploader")
            .or_else(|| v.get("channel"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let dur_s = v.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0);
        let raw_thumb = v
            .get("thumbnails")
            .and_then(|x| x.as_array())
            .and_then(|arr| arr.last())
            .and_then(|item| item.get("url"))
            .and_then(|u| u.as_str())
            .unwrap_or("");
        results.push(Track {
            track_id: format!("yt:{id}"),
            title,
            artist,
            source_url: format!("https://www.youtube.com/watch?v={id}"),
            duration_ms: (dur_s * 1000.0) as i64,
            thumb_url: upgrade_thumb(raw_thumb, id),
            ..Default::default()
        });
    }
    results
}

pub fn resolve_stream_url(track: &Track) -> Option<String> {
    if track.is_offline() {
        return Some(track.local_path.clone());
    }
    let yt = track.yt_id();
    let url = if !yt.is_empty() {
        format!("https://www.youtube.com/watch?v={yt}")
    } else if !track.source_url.is_empty() {
        track.source_url.clone()
    } else {
        return None;
    };

    let out = Command::new(resolve_bin("yt-dlp"))
        .args(["-f", "bestaudio/best", "-g", "--no-warnings", &url])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()?
        .trim()
        .to_string();
    if s.is_empty() { None } else { Some(s) }
}

pub fn download_track_real_name(track: &Track, downloads_dir: &Path) -> Option<PathBuf> {
    let _ = fs::create_dir_all(downloads_dir);
    let base_name = if track.artist.trim().is_empty() {
        sanitize_filename(&track.title)
    } else {
        sanitize_filename(&format!("{} - {}", track.title, track.artist))
    };
    let template = downloads_dir.join(format!("{base_name}.%(ext)s"));
    let yt = track.yt_id();
    let url = if !yt.is_empty() {
        format!("https://www.youtube.com/watch?v={yt}")
    } else if !track.source_url.is_empty() {
        track.source_url.clone()
    } else {
        return None;
    };

    let status = Command::new(resolve_bin("yt-dlp"))
        .args([
            "-f",
            "bestaudio[ext=m4a]/bestaudio/best",
            "-o",
            template.to_str()?,
            "--no-playlist",
            "--no-warnings",
            &url,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    for ext in ["m4a", "opus", "webm", "mp3"] {
        let candidate = downloads_dir.join(format!("{base_name}.{ext}"));
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

pub fn fetch_square_cover(track: &Track, cache_dir: &Path) -> Option<DynamicImage> {
    let url = upgrade_thumb(&track.thumb_url, &track.yt_id());
    if url.is_empty() {
        return None;
    }
    let yt = track.yt_id();
    let cache_key = if !yt.is_empty() {
        yt.clone()
    } else {
        sanitize_filename(&track.track_id)
    };
    let cached = cache_dir.join(format!("cover_{cache_key}.jpg"));
    let bytes = if cached.exists() {
        fs::read(&cached).ok()?
    } else {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(6))
            .build()
            .ok()?;
        let data = match client.get(&url).send().and_then(|r| r.error_for_status()) {
            Ok(r) => r.bytes().ok()?.to_vec(),
            Err(_) if !yt.is_empty() => {
                let fb = format!("https://i.ytimg.com/vi/{yt}/hqdefault.jpg");
                client.get(&fb).send().ok()?.bytes().ok()?.to_vec()
            }
            Err(_) => return None,
        };
        let _ = fs::write(&cached, &data);
        data
    };

    let img = image::load_from_memory(&bytes).ok()?;
    Some(crop_center_square(img))
}

fn crop_center_square(mut img: DynamicImage) -> DynamicImage {
    let (w, h) = img.dimensions();
    let side = w.min(h);
    if side == 0 {
        return img;
    }
    if w != h {
        let x = (w - side) / 2;
        let y = (h - side) / 2;
        img = imageops::crop(&mut img, x, y, side, side).to_image().into();
    }
    img
}

/// Extract a vibrant dominant accent color from cover art for dynamic OLED theme glow.
pub fn extract_dominant_accent(img: &DynamicImage) -> (u8, u8, u8) {
    let small = img.thumbnail(32, 32).to_rgb8();
    let mut r_sum = 0f64;
    let mut g_sum = 0f64;
    let mut b_sum = 0f64;
    let mut w_sum = 0f64;

    for p in small.pixels() {
        let (r, g, b) = (p[0] as f64, p[1] as f64, p[2] as f64);
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let sat = if max_c > 0.0 { (max_c - min_c) / max_c } else { 0.0 };
        let lum = (r + g + b) / (3.0 * 255.0);
        // Prefer saturated mid-bright colors so accent pops cleanly on #000000 OLED
        if lum > 0.15 && lum < 0.88 && sat > 0.22 {
            let wt = sat * 2.0 + 0.2;
            r_sum += r * wt;
            g_sum += g * wt;
            b_sum += b * wt;
            w_sum += wt;
        }
    }
    if w_sum > 1.0 {
        let r = (r_sum / w_sum).clamp(70.0, 245.0) as u8;
        let g = (g_sum / w_sum).clamp(70.0, 245.0) as u8;
        let b = (b_sum / w_sum).clamp(70.0, 245.0) as u8;
        (r, g, b)
    } else {
        (34, 211, 238) // fallback cyan
    }
}

pub fn fetch_lyrics(track: &Track) -> (Vec<LrcLine>, String) {
    let Some(client) = innertube_client() else {
        return (Vec::new(), String::new());
    };
    let clean_t = clean_lyric_title(&track.title);
    let clean_a = track.artist.replace(" - Topic", "").trim().to_string();
    let mut arr: Vec<Value> = client
        .get("https://lrclib.net/api/search")
        .query(&[
            ("track_name", clean_t.as_str()),
            ("artist_name", clean_a.as_str()),
        ])
        .send()
        .ok()
        .and_then(|r| r.json::<Vec<Value>>().ok())
        .unwrap_or_default();
    if arr.is_empty() && !clean_t.is_empty() {
        arr = client
            .get("https://lrclib.net/api/search")
            .query(&[("q", clean_t.as_str())])
            .send()
            .ok()
            .and_then(|r| r.json::<Vec<Value>>().ok())
            .unwrap_or_default();
    }

    let title_l = track.title.to_lowercase();
    let first_word = title_l.split(' ').next().unwrap_or("");
    for item in arr {
        let item_name = item
            .get("trackName")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_lowercase();
        let album = item
            .get("albumName")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_lowercase();
        if album.contains("frozen") && !title_l.contains("frozen") {
            continue;
        }
        if !first_word.is_empty() && !item_name.contains(first_word) {
            continue;
        }
        if let Some(synced) = item.get("syncedLyrics").and_then(|x| x.as_str()) {
            let parsed = parse_lrc(synced);
            if !parsed.is_empty() {
                let plain = item
                    .get("plainLyrics")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                return (parsed, plain);
            }
        }
        if let Some(plain) = item.get("plainLyrics").and_then(|x| x.as_str()) {
            if !plain.trim().is_empty() {
                return (Vec::new(), plain.to_string());
            }
        }
    }
    (Vec::new(), String::new())
}

pub fn parse_lrc(raw: &str) -> Vec<LrcLine> {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let l = line.trim();
        if !l.starts_with('[') {
            continue;
        }
        let Some(end) = l.find(']') else {
            continue;
        };
        let ts = &l[1..end];
        let text = l[end + 1..].trim().to_string();
        if text.is_empty() {
            continue;
        }
        let mut parts = ts.split(':');
        let (Some(m_s), Some(s_s)) = (parts.next(), parts.next()) else {
            continue;
        };
        let Ok(m) = m_s.parse::<f64>() else {
            continue;
        };
        let Ok(s) = s_s.parse::<f64>() else {
            continue;
        };
        lines.push(LrcLine {
            ms: ((m * 60.0 + s) * 1000.0) as i64,
            text,
        });
    }
    lines
}

/// Fast (< 1 ms) local lyric understanding: script/language + mood cluster + WPM density.
pub fn analyze_lyrics(lines: &[LrcLine], plain: &str, dur_ms: i64, title: &str) -> (String, String, f64) {
    let text = if !plain.trim().is_empty() {
        plain.to_string()
    } else if !lines.is_empty() {
        lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ")
    } else {
        title.to_string()
    };

    let mut dev = 0usize;
    let mut gur = 0usize;
    let mut lat = 0usize;
    for ch in text.chars() {
        let cp = ch as u32;
        if (0x0900..=0x097F).contains(&cp) {
            dev += 1;
        } else if (0x0A00..=0x0A7F).contains(&cp) {
            gur += 1;
        } else if ch.is_ascii_alphabetic() {
            lat += 1;
        }
    }
    let lower = text.to_lowercase();
    let script = if gur > 8 {
        "punjabi"
    } else if dev > 8 {
        "hindi"
    } else if ["ve ", "ni ", "yaar", "jatt", "gall", "sohniye", "kudi", "tere", "mera"].iter().any(|w| lower.contains(w)) {
        "punjabi"
    } else if ["dil", "pyaar", "ishq", "raat", "khuda", "zindagi", "meri", "tera", "aansu"].iter().any(|w| lower.contains(w)) {
        "hindi"
    } else if lat > 20 {
        "english"
    } else {
        "roman"
    }.to_string();

    let scores = [
        ("sufi", ["maula", "khuda", "rooh", "fakir", "dua", "rab", "allah", "qawwali", "sajda"].iter().filter(|w| lower.contains(**w)).count()),
        ("dard", ["judai", "tanha", "aansu", "bewafa", "dard", "gam", "alvida", "khoya", "rota", "jinaza", "toota", "sad", "hurt", "cry"].iter().filter(|w| lower.contains(**w)).count()),
        ("romance", ["ishq", "pyaar", "mohabbat", "jaan", "sohniye", "dil", "love", "heart", "nazar", "baahon"].iter().filter(|w| lower.contains(**w)).count()),
        ("hype", ["money", "drip", "flex", "bass", "hood", "car", "benz", "gang", "mafia", "boss", "goat", "party", "club", "shoot"].iter().filter(|w| lower.contains(**w)).count()),
        ("chill", ["raat", "sukoon", "chand", "khwab", "hawa", "slow", "night", "dream", "vibe", "shaam"].iter().filter(|w| lower.contains(**w)).count()),
    ];
    let mood = scores
        .iter()
        .max_by_key(|(_, c)| *c)
        .filter(|(_, c)| *c > 0)
        .map(|(m, _)| (*m).to_string())
        .unwrap_or_else(|| "neutral".to_string());

    let words = text.split_whitespace().count() as f64;
    let mins = if dur_ms > 10_000 { dur_ms as f64 / 60_000.0 } else { 3.0 };
    let wpm = (words / mins).clamp(0.0, 260.0);

    (script, mood, wpm)
}

/// Zero-bloat local beat DSP via `ffmpeg` stdout pipe (15s mono @ 8kHz = ~240 KB RAM, 0 bytes on disk!).
/// Silently returns `None` if `ffmpeg` is not installed.
pub fn analyze_beat_ffmpeg(source: &str, existing: AudioFingerprint) -> Option<AudioFingerprint> {
    analyze_beat_ffmpeg_at(source, 25, existing)
}

/// Samples a track's midpoint via the same zero-disk mono PCM analyser (~240 KB RAM).
pub fn analyze_beat_mid(source: &str, dur_ms: i64, existing: AudioFingerprint) -> Option<AudioFingerprint> {
    let mid_s = if dur_ms > 50_000 {
        ((dur_ms / 1000) / 2).saturating_sub(8).max(15) as u64
    } else {
        20
    };
    analyze_beat_ffmpeg_at(source, mid_s, existing)
}

pub fn analyze_beat_ffmpeg_at(source: &str, start_s: u64, existing: AudioFingerprint) -> Option<AudioFingerprint> {
    let start_str = start_s.to_string();
    let out = Command::new(resolve_bin("ffmpeg"))
        .args([
            "-v", "quiet",
            "-ss", &start_str,
            "-t", "15",
            "-i", source,
            "-ac", "1",
            "-ar", "8000",
            "-f", "s16le",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let bytes = out.stdout;
    if bytes.len() < 16_000 {
        return None;
    }

    let n = bytes.len() / 2;
    let mut samples = Vec::with_capacity(n);
    for chunk in bytes.chunks_exact(2) {
        let s = i16::from_le_bytes([chunk[0], chunk[1]]) as f64 / 32768.0;
        samples.push(s);
    }

    // 1) RMS energy
    let sum_sq: f64 = samples.iter().map(|s| s * s).sum();
    let rms = (sum_sq / n as f64).sqrt();
    let energy = (rms * 3.2).clamp(0.0, 1.0);

    // 2) Brightness (Zero-Crossing Rate)
    let mut zc = 0usize;
    for w in samples.windows(2) {
        if (w[0] >= 0.0 && w[1] < 0.0) || (w[0] < 0.0 && w[1] >= 0.0) {
            zc += 1;
        }
    }
    let brightness = (zc as f64 / n as f64 * 3.5).clamp(0.0, 1.0);

    // 3) Bass punch (1-pole low-pass energy ratio)
    let mut lp = 0.0f64;
    let mut bass_sq = 0.0f64;
    let alpha = 0.14;
    for &s in &samples {
        lp += alpha * (s - lp);
        bass_sq += lp * lp;
    }
    let bass = if sum_sq > 1e-6 {
        (bass_sq / sum_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // 4) BPM estimate via envelope onset autocorrelation (60..170 BPM)
    let hop = 200usize; // 25ms frame at 8 kHz -> 40 fps
    let mut env = Vec::with_capacity(n / hop);
    for chunk in samples.chunks_exact(hop) {
        let e: f64 = chunk.iter().map(|x| x.abs()).sum::<f64>() / hop as f64;
        env.push(e);
    }
    let mut onset = vec![0.0f64; env.len()];
    for i in 1..env.len() {
        onset[i] = (env[i] - env[i - 1]).max(0.0);
    }
    let mut best_lag = 20usize;
    let mut best_corr = -1.0f64;
    // 40 fps: lag 14 ≈ 171 BPM, lag 40 ≈ 60 BPM
    for lag in 14..=40 {
        if lag >= onset.len() {
            break;
        }
        let mut c = 0.0f64;
        for i in 0..(onset.len() - lag) {
            c += onset[i] * onset[i + lag];
        }
        if c > best_corr {
            best_corr = c;
            best_lag = lag;
        }
    }
    let bpm = (60.0 * 40.0 / best_lag as f64).clamp(60.0, 172.0);

    Some(AudioFingerprint {
        bpm,
        energy,
        bass,
        brightness,
        script: existing.script,
        mood: existing.mood,
        wpm: existing.wpm,
    })
}

/// Force-stop any orphaned mpv.exe processes when closing/restarting on Windows.
pub fn kill_orphan_mpv() {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", "mpv.exe", "/T"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

#[cfg(windows)]
pub enum MediaKey {
    PlayPause,
    Next,
    Prev,
}

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn GetAsyncKeyState(vkey: i32) -> i16;
}

#[cfg(windows)]
pub fn poll_media_key() -> Option<MediaKey> {
    unsafe {
        if (GetAsyncKeyState(0xB3) as u16) & 0x0001 != 0 {
            return Some(MediaKey::PlayPause);
        }
        if (GetAsyncKeyState(0xB0) as u16) & 0x0001 != 0 {
            return Some(MediaKey::Next);
        }
        if (GetAsyncKeyState(0xB1) as u16) & 0x0001 != 0 {
            return Some(MediaKey::Prev);
        }
    }
    None
}

#[cfg(not(windows))]
pub enum MediaKey {
    PlayPause,
    Next,
    Prev,
}

#[cfg(not(windows))]
pub fn poll_media_key() -> Option<MediaKey> {
    None
}

pub struct MpvPlayer {
    child: Option<Child>,
    ipc_path: String,
    pub current_track: Option<Track>,
    pub paused: bool,
    pub pos_s: f64,
    pub dur_s: f64,
    pub playback_started: bool,
    load_cooldown_until: Option<Instant>,
    pub load_started_at: Option<Instant>,
}

impl MpvPlayer {
    pub fn new() -> Self {
        let ipc_path = if cfg!(windows) {
            r"\\.\pipe\noir-mpv-ipc".to_string()
        } else {
            "/tmp/noir-mpv-ipc.sock".to_string()
        };
        Self {
            child: None,
            ipc_path,
            current_track: None,
            paused: false,
            pos_s: 0.0,
            dur_s: 0.0,
            playback_started: false,
            load_cooldown_until: None,
            load_started_at: None,
        }
    }

    fn spawn_mpv(&mut self, initial_url: Option<&str>, volume: i64) {
        self.stop();
        #[cfg(not(windows))]
        let _ = fs::remove_file(&self.ipc_path);

        let ipc_arg = format!("--input-ipc-server={}", self.ipc_path);
        let vol_arg = format!("--volume={}", volume.clamp(0, 150));
        let mut cmd = Command::new(resolve_bin("mpv"));
        cmd.args([
            "--idle=yes",
            "--no-video",
            "--no-terminal",
            "--really-quiet",
            "--force-window=no",
            "--load-scripts=no",
            "--ytdl=no",
            "--no-resume-playback",
            "--keep-open=no",
            "--cache=yes",
            "--cache-pause=no",
            "--demuxer-max-bytes=16MiB",
            "--demuxer-readahead-secs=20",
            "--network-timeout=10",
            &vol_arg,
            &ipc_arg,
        ]);
        if let Some(u) = initial_url {
            if !u.trim().is_empty() {
                cmd.arg(u);
            }
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        self.child = cmd.spawn().ok();
        std::thread::sleep(Duration::from_millis(320));
    }

    pub fn ensure_started(&mut self) {
        if let Some(ch) = self.child.as_mut() {
            if matches!(ch.try_wait(), Ok(None)) {
                return;
            }
        }
        self.spawn_mpv(None, 100);
    }

    /// Bulletproof IPC helper: skips async `{"event":...}` lines so Windows pipe never desyncs.
    pub fn is_alive(&self) -> bool {
        self.child.is_some()
    }

    fn send_cmd(&self, cmd: Value) -> Option<Value> {
        self.send_cmd_tries(cmd, 2)
    }

    fn send_cmd_fast(&self, cmd: Value) -> Option<Value> {
        self.send_cmd_tries(cmd, 1)
    }

    fn send_cmd_tries(&self, cmd: Value, max_tries: usize) -> Option<Value> {
        if !self.is_alive() {
            return None; // instant 0ms bail when mpv isn't running!
        }
        let mut obj = cmd;
        if let Some(m) = obj.as_object_mut() {
            m.entry("request_id").or_insert_with(|| json!(1));
        }
        let line = format!("{}\n", obj);

        for attempt in 0..max_tries {
            #[cfg(windows)]
            let res = {
                match OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(&self.ipc_path)
                {
                    Ok(mut f) => {
                        if f.write_all(line.as_bytes()).is_ok() && f.flush().is_ok() {
                            let mut reader = BufReader::new(f);
                            let mut matched = None;
                            for _ in 0..5 {
                                let mut resp = String::new();
                                if reader.read_line(&mut resp).is_err() || resp.is_empty() {
                                    break;
                                }
                                if let Ok(v) = serde_json::from_str::<Value>(&resp) {
                                    if v.get("event").is_some() {
                                        continue; // ignore async mpv events
                                    }
                                    if v.get("request_id").and_then(|x| x.as_u64()) == Some(1) && v.get("error").is_some() {
                                        matched = Some(v);
                                        break;
                                    }
                                }
                            }
                            matched
                        } else {
                            None
                        }
                    }
                    Err(_) => None,
                }
            };
            #[cfg(not(windows))]
            let res = {
                use std::os::unix::net::UnixStream;
                match UnixStream::connect(&self.ipc_path) {
                    Ok(mut stream) => {
                        stream.set_read_timeout(Some(Duration::from_millis(300))).ok();
                        if stream.write_all(line.as_bytes()).is_ok() && stream.flush().is_ok() {
                            let mut reader = BufReader::new(stream);
                            let mut matched = None;
                            for _ in 0..10 {
                                let mut resp = String::new();
                                if reader.read_line(&mut resp).is_err() || resp.is_empty() {
                                    break;
                                }
                                if let Ok(v) = serde_json::from_str::<Value>(&resp) {
                                    if v.get("event").is_some() {
                                        continue;
                                    }
                                    if v.get("error").is_some() {
                                        matched = Some(v);
                                        break;
                                    }
                                }
                            }
                            matched
                        } else {
                            None
                        }
                    }
                    Err(_) => None,
                }
            };
            if res.is_some() {
                return res;
            }
            if attempt + 1 < max_tries {
                std::thread::sleep(Duration::from_millis(15));
            }
        }
        None
    }

    fn cmd_ok(resp: &Option<Value>) -> bool {
        resp.as_ref()
            .and_then(|v| v.get("error"))
            .and_then(|e| e.as_str())
            .map(|s| s == "success")
            .unwrap_or(false)
    }

    /// Instant silence on skip/switch: stops mpv immediately before any yt-dlp resolve runs.
    pub fn stop(&mut self) {
        self.paused = false;
        self.pos_s = 0.0;
        self.dur_s = 0.0;
        self.playback_started = false;
        self.load_started_at = None;
        self.load_cooldown_until = Some(Instant::now() + Duration::from_millis(1200));

        let alive = self
            .child
            .as_mut()
            .map(|ch| matches!(ch.try_wait(), Ok(None)))
            .unwrap_or(false);
        if alive {
            let resp = self.send_cmd(json!({"command": ["stop"]}));
            if !Self::cmd_ok(&resp) {
                if let Some(mut ch) = self.child.take() {
                    let _ = ch.kill();
                    let _ = ch.wait();
                }
            }
        }
    }

    /// Root-cause fix: try IPC `loadfile` first; if pipe fails/busy/idle, respawn `mpv` directly with URL!
    pub fn load(&mut self, stream_url: &str, volume: i64) -> bool {
        self.paused = false;
        self.pos_s = 0.0;
        self.dur_s = 0.0;
        self.playback_started = false;
        self.load_started_at = Some(Instant::now());
        // 2.2s guard against stale eof-reached / idle-active while new HTTPS stream buffers
        self.load_cooldown_until = Some(Instant::now() + Duration::from_millis(2200));

        let alive = self
            .child
            .as_mut()
            .map(|ch| matches!(ch.try_wait(), Ok(None)))
            .unwrap_or(false);

        if alive {
            let resp = self.send_cmd(json!({"command": ["loadfile", stream_url, "replace"]}));
            if Self::cmd_ok(&resp) {
                std::thread::sleep(Duration::from_millis(120));
                let _ = self.send_cmd(json!({"command": ["set_property", "pause", false]}));
                let _ = self.set_volume(volume);
                let idle = self
                    .send_cmd(json!({"command": ["get_property", "idle-active"]}))
                    .and_then(|v| v.get("data").and_then(|x| x.as_bool()))
                    .unwrap_or(false);
                if !idle {
                    return true;
                }
            }
        }

        // Guaranteed fallback: respawn mpv with stream_url directly on CLI
        self.spawn_mpv(Some(stream_url), volume);
        self.child.is_some()
    }

    pub fn is_idle(&self) -> bool {
        self.send_cmd_fast(json!({"command": ["get_property", "idle-active"]}))
            .and_then(|v| v.get("data").and_then(|x| x.as_bool()))
            .unwrap_or(false)
    }

    pub fn toggle_pause(&mut self) {
        let next = !self.paused;
        let _ = self.send_cmd(json!({"command": ["set_property", "pause", next]}));
        self.paused = next;
    }

    pub fn seek_rel(&mut self, delta_s: f64) {
        let _ = self.send_cmd(json!({"command": ["seek", delta_s, "relative"]}));
        self.pos_s = (self.pos_s + delta_s).clamp(0.0, self.dur_s.max(0.0));
    }

    pub fn seek_abs(&mut self, pos_s: f64) {
        let target = pos_s.max(0.0);
        let _ = self.send_cmd(json!({"command": ["seek", target, "absolute"]}));
        self.pos_s = target;
    }

    pub fn set_volume(&self, vol: i64) {
        if !self.is_alive() {
            return;
        }
        let v = vol.clamp(0, 150);
        let _ = self.send_cmd_fast(json!({"command": ["set_property", "volume", v]}));
    }

    pub fn set_volume_fast(&self, vol: i64) {
        if !self.is_alive() {
            return;
        }
        let v = vol.clamp(0, 150);
        let _ = self.send_cmd_fast(json!({"command": ["set_property", "volume", v]}));
    }

    /// Speed & mood filter preset via mpv IPC (0 = Normal 1.0x, 1 = Slowed 0.85x + Reverb, 2 = Sped 1.15x).
    pub fn set_speed_preset(&self, mode: u8) {
        if !self.is_alive() {
            return;
        }
        let (speed, af) = match mode {
            1 => (0.85_f64, "aecho=0.8:0.88:55:0.35"),
            2 => (1.15_f64, ""),
            _ => (1.0_f64, ""),
        };
        let _ = self.send_cmd_fast(json!({"command": ["set_property", "speed", speed]}));
        let _ = self.send_cmd_fast(json!({"command": ["set_property", "af", af]}));
    }

    /// 3-layer reliable track-end detection with 2.2s load cooldown guard.
    pub fn poll_position(&mut self) -> (f64, f64, bool) {
        if let Some(until) = self.load_cooldown_until {
            if Instant::now() < until {
                if let Some(v) = self.send_cmd_fast(json!({"command": ["get_property", "time-pos"]})) {
                    if let Some(p) = v.get("data").and_then(|x| x.as_f64()) {
                        self.pos_s = p;
                        if p > 0.5 {
                            self.playback_started = true;
                        }
                    }
                }
                return (self.pos_s, self.dur_s, false);
            }
            self.load_cooldown_until = None;
        }

        if let Some(v) = self.send_cmd_fast(json!({"command": ["get_property", "time-pos"]})) {
            if let Some(p) = v.get("data").and_then(|x| x.as_f64()) {
                self.pos_s = p;
                if p > 0.8 {
                    self.playback_started = true;
                }
            }
        }
        if let Some(v) = self.send_cmd_fast(json!({"command": ["get_property", "duration"]})) {
            if let Some(d) = v.get("data").and_then(|x| x.as_f64()) {
                if d > 1.0 {
                    self.dur_s = d;
                }
            }
        }
        if self.dur_s <= 0.0 {
            if let Some(t) = &self.current_track {
                if t.duration_ms > 0 {
                    self.dur_s = t.duration_ms as f64 / 1000.0;
                }
            }
        }

        // Use zero-sleep fast polling; NEVER treat eof/idle as finished if playback never started!
        let eof = self
            .send_cmd_fast(json!({"command": ["get_property", "eof-reached"]}))
            .and_then(|v| v.get("data").and_then(|x| x.as_bool()))
            .unwrap_or(false);
        let idle = self
            .send_cmd_fast(json!({"command": ["get_property", "idle-active"]}))
            .and_then(|v| v.get("data").and_then(|x| x.as_bool()))
            .unwrap_or(false);
        let near_end =
            self.playback_started && self.dur_s > 15.0 && self.pos_s >= (self.dur_s - 0.8);

        let finished = self.playback_started && (eof || idle || near_end);
        if finished {
            self.playback_started = false;
        }
        (self.pos_s, self.dur_s, finished)
    }

    pub fn shutdown(&mut self) {
        if self.child.is_some() {
            let _ = self.send_cmd(json!({"command": ["quit"]}));
            if let Some(mut ch) = self.child.take() {
                let _ = ch.kill();
                let _ = ch.wait();
            }
        }
    }
}

impl Drop for MpvPlayer {
    fn drop(&mut self) {
        self.shutdown();
    }
}


/// Zero-API-key Spotify playlist importer via public `open.spotify.com/embed/playlist/<id>`.
/// Returns `(playlist_name, vec![(title, artist), ...])`.
pub fn fetch_spotify_playlist(url: &str) -> (String, Vec<(String, String)>) {
    let clean = url.trim();
    let Some(pos) = clean.find("/playlist/") else {
        return (String::new(), Vec::new());
    };
    let rest = &clean[pos + 10..];
    let pid: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    if pid.len() < 10 {
        return (String::new(), Vec::new());
    }
    let Some(client) = innertube_client() else {
        return (String::new(), Vec::new());
    };
    let embed_url = format!("https://open.spotify.com/embed/playlist/{pid}");
    let Ok(resp) = client.get(&embed_url).send() else {
        return (String::new(), Vec::new());
    };
    let Ok(html) = resp.text() else {
        return (String::new(), Vec::new());
    };
    let marker = "<script id=\"__NEXT_DATA__\" type=\"application/json\">";
    let Some(s_idx) = html.find(marker) else {
        return (String::new(), Vec::new());
    };
    let after = &html[s_idx + marker.len()..];
    let Some(e_idx) = after.find("</script>") else {
        return (String::new(), Vec::new());
    };
    let Ok(v) = serde_json::from_str::<Value>(&after[..e_idx]) else {
        return (String::new(), Vec::new());
    };
    let entity = &v["props"]["pageProps"]["state"]["data"]["entity"];
    let name = entity["name"]
        .as_str()
        .unwrap_or("Spotify Mix")
        .trim()
        .to_string();
    let mut tracks = Vec::new();
    if let Some(arr) = entity["trackList"].as_array() {
        for item in arr.iter().take(100) {
            let t = item["title"].as_str().unwrap_or("").trim();
            let a = item["subtitle"].as_str().unwrap_or("").trim();
            if !t.is_empty() {
                tracks.push((t.to_string(), a.to_string()));
            }
        }
    }
    (name, tracks)
}

/// Verified active Gemini API model fallback ladder (Dec 2026) — skips to next on timeout/429/error.
pub fn gemini_recommend_tracks(api_key: &str, prompt: &str) -> Vec<(String, String)> {
    let key = api_key.trim();
    if key.is_empty() {
        return Vec::new();
    }
    const LADDER: [&str; 4] = [
        "gemini-4-hydrogen",
        "gemini-3.5-flash-lite",
        "gemini-3.8-flash",
        "gemini-3.1-flash-lite",
    ];
    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
    {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };

    for model in LADDER {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
        );
        let body = json!({
            "contents": [{ "parts": [{ "text": prompt }] }],
            "generationConfig": {
                "temperature": 0.75,
                "maxOutputTokens": 900,
                "responseMimeType": "application/json"
            }
        });
        let mut resp_opt = None;
        for attempt in 0..2 {
            match client
                .post(&url)
                .header("x-goog-api-key", key)
                .json(&body)
                .send()
            {
                Ok(r) if r.status().is_success() => {
                    resp_opt = Some(r);
                    break;
                }
                Ok(r) if r.status().as_u16() == 429 && attempt == 0 => {
                    thread::sleep(Duration::from_millis(450));
                }
                Err(_) if attempt == 0 => {
                    thread::sleep(Duration::from_millis(250));
                }
                _ => break,
            }
        }
        let Some(resp) = resp_opt else { continue; };
        let v: Value = match resp.json() {
            Ok(x) => x,
            Err(_) => continue,
        };
        let txt = v
            .get("candidates")
            .and_then(|c| c.as_array())
            .and_then(|a| a.first())
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(|p| p.as_array())
            .and_then(|a| a.first())
            .and_then(|p| p.get("text"))
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .trim();
        if txt.is_empty() {
            continue;
        }
        let clean = txt
            .trim_start_matches("```json")
            .trim_start_matches("```")
            .trim_end_matches("```")
            .trim();
        let parsed: Value = match serde_json::from_str(clean) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let arr = parsed
            .as_array()
            .or_else(|| parsed.get("songs").and_then(|x| x.as_array()))
            .or_else(|| parsed.get("tracks").and_then(|x| x.as_array()));
        if let Some(items) = arr {
            let mut out = Vec::new();
            for item in items {
                let title = item.get("title").and_then(|x| x.as_str()).unwrap_or("").trim();
                let artist = item.get("artist").and_then(|x| x.as_str()).unwrap_or("").trim();
                if !title.is_empty() && !artist.is_empty() {
                    out.push((title.to_string(), artist.to_string()));
                }
            }
            if !out.is_empty() {
                return out;
            }
        }
    }
    Vec::new()
}

/// Leak-proof bounded tool-calling curator for Jaadu Mix.
/// - Sends API key ONLY in `x-goog-api-key` header (never in URL).
/// - 4-model active ladder with fast retry on 429/timeout.
/// - Max 3 tool round-trips, max 6 on-demand `analyze_audio_pcm` calls.
/// - Only returns verified `Track` IDs discovered during this session (no hallucinations).
pub fn gemini_curate_tracks(
    api_key: &str,
    system_prompt: &str,
    banned_ids: &HashSet<String>,
    target_count: usize,
    on_progress: &mut dyn FnMut(usize, usize, &str),
) -> Vec<Track> {
    let key = api_key.trim();
    if key.is_empty() {
        return Vec::new();
    }
    const LADDER: [&str; 4] = [
        "gemini-4-hydrogen",
        "gemini-3.5-flash-lite",
        "gemini-3.8-flash",
        "gemini-3.1-flash-lite",
    ];
    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
    {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };

    let tools_def = json!([{
        "functionDeclarations": [
            {
                "name": "search_candidates",
                "description": "Search real music tracks and return verified track_id, title, artist, duration_s.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "query": { "type": "STRING" },
                        "limit": { "type": "INTEGER" }
                    },
                    "required": ["query"]
                }
            },
            {
                "name": "analyze_audio_pcm",
                "description": "Run mono PCM audio fingerprint on a discovered track_id to check BPM, energy, and bass warmth for the user's high zone.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "track_id": { "type": "STRING" }
                    },
                    "required": ["track_id"]
                }
            },
            {
                "name": "get_lyrics_snippet",
                "description": "Fetch a short snippet of lyrics for a discovered track_id to verify lyrical mood and emotional fit.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "track_id": { "type": "STRING" }
                    },
                    "required": ["track_id"]
                }
            }
        ]
    }]);

    let mut discovered: HashMap<String, Track> = HashMap::new();
    let mut pcm_calls: usize = 0;
    const MAX_PCM_CALLS: usize = 6;

    for model in LADDER {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
        );
        let mut contents: Vec<Value> = vec![json!({
            "role": "user",
            "parts": [{ "text": system_prompt }]
        })];

        let mut model_ok = true;
        let mut final_text = String::new();

        for round in 0..3 {
            on_progress(round + 1, target_count.max(1), &format!("Gemini ({model}) curating…"));
            let body = json!({
                "contents": contents,
                "tools": tools_def,
                "generationConfig": {
                    "temperature": 0.65,
                    "maxOutputTokens": 1100
                }
            });

            let mut resp_opt = None;
            for attempt in 0..2 {
                match client
                    .post(&url)
                    .header("x-goog-api-key", key)
                    .json(&body)
                    .send()
                {
                    Ok(r) if r.status().is_success() => {
                        resp_opt = Some(r);
                        break;
                    }
                    Ok(r) if r.status().as_u16() == 429 && attempt == 0 => {
                        thread::sleep(Duration::from_millis(450));
                    }
                    Err(_) => {
                        break;
                    }
                    _ => break,
                }
            }
            let Some(resp) = resp_opt else {
                model_ok = false;
                break;
            };
            let v: Value = match resp.json() {
                Ok(x) => x,
                Err(_) => {
                    model_ok = false;
                    break;
                }
            };
            let parts = match v
                .get("candidates")
                .and_then(|c| c.as_array())
                .and_then(|a| a.first())
                .and_then(|c| c.get("content"))
                .and_then(|c| c.get("parts"))
                .and_then(|p| p.as_array())
            {
                Some(p) => p.clone(),
                None => {
                    model_ok = false;
                    break;
                }
            };

            let mut fn_responses: Vec<Value> = Vec::new();
            for p in &parts {
                if let Some(t) = p.get("text").and_then(|x| x.as_str()) {
                    if !t.trim().is_empty() {
                        final_text = t.trim().to_string();
                    }
                }
                if let Some(fc) = p.get("functionCall") {
                    let fname = fc.get("name").and_then(|x| x.as_str()).unwrap_or("");
                    let args = fc.get("args").cloned().unwrap_or(json!({}));
                    let result_val = match fname {
                        "search_candidates" => {
                            let q = args.get("query").and_then(|x| x.as_str()).unwrap_or("").trim();
                            let lim = args.get("limit").and_then(|x| x.as_i64()).unwrap_or(5).clamp(1, 8) as usize;
                            on_progress(discovered.len().min(target_count), target_count.max(1), &format!("Searching: {q}"));
                            let mut hits = ytmusic_search_songs(q, lim);
                            if hits.is_empty() {
                                hits = search_yt(&format!("{q} official audio"), lim);
                            }
                            let mut out = Vec::new();
                            for t in hits {
                                if banned_ids.contains(&t.track_id) {
                                    continue;
                                }
                                out.push(json!({
                                    "track_id": t.track_id,
                                    "title": t.title,
                                    "artist": t.artist,
                                    "duration_s": t.duration_ms / 1000
                                }));
                                discovered.insert(t.track_id.clone(), t);
                            }
                            json!({ "results": out })
                        }
                        "analyze_audio_pcm" => {
                            let tid = args.get("track_id").and_then(|x| x.as_str()).unwrap_or("");
                            if pcm_calls >= MAX_PCM_CALLS {
                                json!({ "error": "pcm_budget_reached" })
                            } else if let Some(t) = discovered.get(tid).cloned() {
                                pcm_calls += 1;
                                on_progress(pcm_calls, MAX_PCM_CALLS, &format!("PCM check: {}", t.title));
                                let src_url = if !t.local_path.is_empty() && Path::new(&t.local_path).exists() {
                                    Some(t.local_path.clone())
                                } else {
                                    resolve_stream_url(&t)
                                };
                                if let Some(u) = src_url {
                                    if let Some(fp) = analyze_beat_mid(&u, t.duration_ms, t.fingerprint()) {
                                        if let Some(mut_t) = discovered.get_mut(tid) {
                                            mut_t.audio_fp_json = serde_json::to_string(&fp).unwrap_or_default();
                                        }
                                        json!({
                                            "track_id": tid,
                                            "bpm": fp.bpm,
                                            "energy": fp.energy,
                                            "bass": fp.bass
                                        })
                                    } else {
                                        json!({ "error": "pcm_failed" })
                                    }
                                } else {
                                    json!({ "error": "stream_unavailable" })
                                }
                            } else {
                                json!({ "error": "unknown_track_id" })
                            }
                        }
                        "get_lyrics_snippet" => {
                            let tid = args.get("track_id").and_then(|x| x.as_str()).unwrap_or("");
                            if let Some(t) = discovered.get(tid).cloned() {
                                on_progress(discovered.len().min(target_count), target_count.max(1), &format!("Lyrics: {}", t.title));
                                let (lines, plain) = fetch_lyrics(&t);
                                let snippet = if !lines.is_empty() {
                                    lines.iter().take(8).map(|l| l.text.as_str()).collect::<Vec<_>>().join(" / ")
                                } else {
                                    plain.lines().take(8).collect::<Vec<_>>().join(" / ")
                                };
                                json!({ "track_id": tid, "lyrics": snippet })
                            } else {
                                json!({ "error": "unknown_track_id" })
                            }
                        }
                        _ => json!({ "error": "disallowed_tool" }),
                    };
                    fn_responses.push(json!({
                        "functionResponse": {
                            "name": fname,
                            "response": result_val
                        }
                    }));
                }
            }

            contents.push(json!({ "role": "model", "parts": parts }));
            if fn_responses.is_empty() {
                break;
            }
            contents.push(json!({ "role": "user", "parts": fn_responses }));
        }

        if !model_ok {
            continue;
        }

        // Extract verified track_ids from final JSON response (never allow hallucinated IDs)
        let mut chosen: Vec<Track> = Vec::new();
        let mut seen_out: HashSet<String> = HashSet::new();
        if let Some(start_idx) = final_text.find('[') {
            if let Some(end_idx) = final_text.rfind(']') {
                let slice = &final_text[start_idx..=end_idx];
                if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(slice) {
                    for item in arr {
                        let tid = item
                            .as_str()
                            .or_else(|| item.get("track_id").and_then(|x| x.as_str()))
                            .unwrap_or("");
                        if !tid.is_empty() && !banned_ids.contains(tid) && !seen_out.contains(tid) {
                            if let Some(t) = discovered.get(tid).cloned() {
                                seen_out.insert(tid.to_string());
                                chosen.push(t);
                            }
                        }
                    }
                }
            }
        }
        // If Gemini ran tools and discovered verified tracks without formatting final IDs cleanly,
        // still return verified discovered tracks from this session.
        if chosen.is_empty() && !discovered.is_empty() {
            chosen = discovered.values().filter(|t| !banned_ids.contains(&t.track_id)).cloned().take(target_count).collect();
        }
        if !chosen.is_empty() {
            chosen.truncate(target_count);
            return chosen;
        }
    }
    Vec::new()
}
