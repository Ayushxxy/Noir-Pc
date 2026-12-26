mod brain;
mod db;
mod media;
mod ui;

use brain::{BrainSnapshot, Jaddu};
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton,
    MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use db::{now_ts, AudioFingerprint, MomentRow, PinnedLyric, Playlist, SessionState, TasteDb, Track};
use image::DynamicImage;
use media::{
    analyze_beat_ffmpeg, analyze_lyrics, download_track_real_name, extract_dominant_accent,
    fetch_lyrics, fetch_spotify_playlist, fetch_square_cover, poll_media_key, resolve_stream_url, search_yt, CacheGuard,
    LrcLine, MediaKey, MpvPlayer,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Rect;
use ratatui::Terminal;
use ratatui_image::picker::Picker;
use ratatui_image::protocol::StatefulProtocol;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};
use ui::{HomeTab, RenderState, RepeatMode, ScreenMode, SideMode, UiHitMap, VIBE_CHIPS};

enum BgMsg {
    SearchDone(Vec<Track>),
    StreamReady { track: Track, url: String, play_id: u64 },
    PrefetchReady { track_id: String, url: String },
    StreamFailed { play_id: u64, title: String },
    CoverReady { track_id: String, img: DynamicImage, accent: (u8, u8, u8) },
    ThumbReady { track_id: String, img: DynamicImage },
    ThumbFailed { track_id: String },
    LyricsReady { track_id: String, lines: Vec<LrcLine>, plain: String },
    BeatReady { track_id: String, fp: AudioFingerprint },
    QueueReady { tracks: Vec<Track>, force: bool, is_jaddu: bool, label: String },
    DownloadDone { track_id: String, path: Option<String>, title: String },
    JaaduMixReady(Vec<Track>),
    JaaduMixMoreReady(Vec<Track>),
    JaaduMixProgress { done: usize, total: usize, title: String },
    BatchDlProgress { done: usize, total: usize, finished: bool },
    SurgicalReady { tracks: Vec<Track>, avoid: HashSet<String> },
    ColdStartReady(Vec<Track>),
    SpotifyImportBatch { name: String, tracks: Vec<Track>, done: usize, total: usize, finished: bool },
}

fn contains(r: Rect, x: u16, y: u16) -> bool {
    x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
}

struct App {
    base_dir: PathBuf,
    cache_dir: PathBuf,
    downloads_dir: PathBuf,
    db: TasteDb,
    player: MpvPlayer,
    picker: Picker,
    cover_proto: Option<StatefulProtocol>,
    thumb_cache: HashMap<String, StatefulProtocol>,
    thumb_inflight: HashSet<String>,
    thumb_failed_at: HashMap<String, Instant>,
    visible_thumb_ids: Vec<String>,
    prefetched_urls: HashMap<String, (String, Instant)>,
    prefetch_inflight: HashSet<String>,
    tx: Sender<BgMsg>,
    rx: Receiver<BgMsg>,

    screen: ScreenMode,
    home_tab: HomeTab,
    side_mode: SideMode,
    accent: (u8, u8, u8),
    search_input: String,
    search_focused: bool,
    search_results: Vec<Track>,
    recents: Vec<Track>,
    replayed: Vec<Track>,
    regulars: Vec<Track>,
    liked: Vec<Track>,
    offline: Vec<Track>,
    queue: Vec<Track>,
    history: Vec<Track>,
    lrc: Vec<LrcLine>,
    pinned_lyrics: Vec<PinnedLyric>,
    brain_snap: BrainSnapshot,
    recent_moments: Vec<MomentRow>,
    volume: i64,
    session_plays: u64,
    queue_building: bool,
    jaddu_active: bool,
    active_vibe: String,
    status_msg: String,
    tick: u64,
    home_scroll: usize,
    queue_scroll: usize,
    queue_pos: usize,
    play_seq: u64,
    retry_fresh_done: bool,
    ctx_open: bool,
    ctx_pos: (u16, u16),
    ctx_track: Option<Track>,
    jaddu_menu_open: bool,
    jaddu_menu_pos: (u16, u16),
    hero_dismissed: bool,
    repeat_mode: RepeatMode,
    shuffle: bool,
    muted: bool,
    pre_mute_vol: i64,
    sleep_until: Option<Instant>,
    protected_ids: HashSet<String>,
    consecutive_early_skips: u8,
    consecutive_failures: u8,
    last_skipped_artists: HashSet<String>,
    playlists: Vec<Playlist>,
    selected_playlist: Option<String>,
    playlist_tracks: Vec<Track>,
    pl_modal_open: bool,
    pl_modal_creating: bool,
    pl_name_input: String,
    pl_modal_track: Option<Track>,
    sp_modal_open: bool,
    sp_url_input: String,
    cold_start_tracks: Vec<Track>,
    queue_building_since: Option<Instant>,
    last_session_save: Instant,
    drag_start: Option<(u16, u16, usize)>,
    speed_preset: u8,
    jaadu_mix_progress: Option<(usize, usize, String)>,
    hover_seek_s: Option<f64>,
    last_cf_vol: i64,
    searching: bool,
    vol_popup_open: bool,
    lib_subtab: u8,
    jaadu_mix_msg: Option<String>,
    key_modal_open: bool,
    key_input: String,
    vol_synced_for_seq: u64,
    lib_scroll: usize,
    settings_scroll: usize,
    banned_tracks: Vec<Track>,
    banned_modal_open: bool,
    pl_ctx_open: bool,
    pl_ctx_pos: (u16, u16),
    pl_ctx_name: String,
    pl_confirm_del: Option<String>,
    pl_modal_title: String,
    pl_modal_mode: u8,
    pl_modal_old_name: String,
    dl_batch_status: Option<String>,
    jaadu_mix_ids: HashSet<String>,
    hit: UiHitMap,
    should_quit: bool,
}

impl App {
    fn new(picker: Picker, cache_dir: PathBuf) -> io::Result<Self> {
        let base_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|x| x.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        let db_path = base_dir.join("taste.db");
        let downloads_dir = base_dir.join("downloads");
        let db = TasteDb::open(&db_path)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, format!("taste.db error: {e}")))?;
        let volume = db.get_i64("volume", 100).clamp(0, 150);
        let (tx, rx) = mpsc::channel();

        let mut app = Self {
            base_dir,
            cache_dir,
            downloads_dir,
            db,
            player: MpvPlayer::new(),
            picker,
            cover_proto: None,
            thumb_cache: HashMap::new(),
            thumb_inflight: HashSet::new(),
            thumb_failed_at: HashMap::new(),
            visible_thumb_ids: Vec::new(),
            prefetched_urls: HashMap::new(),
            prefetch_inflight: HashSet::new(),
            tx,
            rx,
            screen: ScreenMode::Home,
            home_tab: HomeTab::ForYou,
            side_mode: SideMode::Queue,
            accent: (34, 211, 238),
            search_input: String::new(),
            search_focused: false,
            search_results: Vec::new(),
            recents: Vec::new(),
            replayed: Vec::new(),
            regulars: Vec::new(),
            liked: Vec::new(),
            offline: Vec::new(),
            queue: Vec::new(),
            history: Vec::new(),
            lrc: Vec::new(),
            pinned_lyrics: Vec::new(),
            brain_snap: BrainSnapshot::default(),
            recent_moments: Vec::new(),
            volume,
            session_plays: 0,
            queue_building: false,
            jaddu_active: false,
            active_vibe: String::new(),
            status_msg: "Ready".to_string(),
            tick: 0,
            home_scroll: 0,
            queue_scroll: 0,
            queue_pos: 0,
            play_seq: 0,
            retry_fresh_done: false,
            ctx_open: false,
            ctx_pos: (0, 0),
            ctx_track: None,
            jaddu_menu_open: false,
            jaddu_menu_pos: (0, 0),
            hero_dismissed: false,
            repeat_mode: RepeatMode::Off,
            shuffle: false,
            muted: false,
            pre_mute_vol: volume,
            sleep_until: None,
            protected_ids: HashSet::new(),
            consecutive_early_skips: 0,
            consecutive_failures: 0,
            last_skipped_artists: HashSet::new(),
            playlists: Vec::new(),
            selected_playlist: None,
            playlist_tracks: Vec::new(),
            pl_modal_open: false,
            pl_modal_creating: false,
            pl_name_input: String::new(),
            pl_modal_track: None,
            sp_modal_open: false,
            sp_url_input: String::new(),
            cold_start_tracks: Vec::new(),
            queue_building_since: None,
            last_session_save: Instant::now(),
            drag_start: None,
            speed_preset: 0,
            jaadu_mix_progress: None,
            hover_seek_s: None,
            last_cf_vol: volume,
            searching: false,
            vol_popup_open: false,
            lib_subtab: 0,
            jaadu_mix_msg: None,
            key_modal_open: false,
            key_input: String::new(),
            vol_synced_for_seq: 0,
            lib_scroll: 0,
            settings_scroll: 0,
            banned_tracks: Vec::new(),
            banned_modal_open: false,
            pl_ctx_open: false,
            pl_ctx_pos: (0, 0),
            pl_ctx_name: String::new(),
            pl_confirm_del: None,
            pl_modal_title: String::new(),
            pl_modal_mode: 0,
            pl_modal_old_name: String::new(),
            dl_batch_status: None,
            jaadu_mix_ids: HashSet::new(),
            hit: UiHitMap::default(),
            should_quit: false,
        };
        app.reload_library();
        app.reload_banned_tracks();
        app.restore_session();
        if app.regulars.is_empty() {
            let bucket = app.db.active_time_bucket();
            let tx_cs = app.tx.clone();
            app.status_msg = "Loading starter songs…".to_string();
            thread::spawn(move || {
                let tracks = Jaddu::build_cold_start_home(&bucket);
                let _ = tx_cs.send(BgMsg::ColdStartReady(tracks));
            });
        }
        Ok(app)
    }

    fn reload_library(&mut self) {
        self.recents = self.db.recent_tracks(4);
        self.replayed = self.db.get_replayed_tracks(4);
        self.regulars = self.db.get_regular_tracks(16);
        if self.regulars.is_empty() && !self.cold_start_tracks.is_empty() {
            self.regulars = self.cold_start_tracks.clone();
        }
        self.liked = self.db.get_liked_tracks();
        self.offline = self.db.get_offline_tracks();
        self.pinned_lyrics = self.db.get_pinned_lyrics();
        self.playlists = self.db.get_playlists();
        if let Some(ref sel) = self.selected_playlist {
            if sel != "Jaadu Mix" {
                self.playlist_tracks = self.db.get_playlist_tracks(sel);
            }
        }
        self.refresh_brain();
    }

    fn save_session(&mut self) {
        self.last_session_save = Instant::now();
        let Some(cur) = self.player.current_track.as_ref() else {
            return;
        };
        let st = SessionState {
            track_id: cur.track_id.clone(),
            pos_s: self.player.pos_s,
            queue_ids: self.queue.iter().map(|t| t.track_id.clone()).collect(),
            protected_ids: self.protected_ids.iter().cloned().collect(),
            queue_pos: self.queue_pos,
            jaddu_active: self.jaddu_active,
            active_vibe: self.active_vibe.clone(),
            saved_at: now_ts(),
        };
        self.db.save_session_state(&st);
    }

    fn restore_session(&mut self) {
        let Some(st) = self.db.load_session_state() else {
            return;
        };
        let restored_q: Vec<Track> = st
            .queue_ids
            .iter()
            .filter_map(|id| self.db.get_track(id))
            .collect();
        if !restored_q.is_empty() {
            self.queue = restored_q;
            self.queue_pos = st.queue_pos.min(self.queue.len().saturating_sub(1));
            self.queue_scroll = self.queue_pos.saturating_sub(1);
        }
        self.protected_ids = st.protected_ids.into_iter().collect();
        self.jaddu_active = st.jaddu_active;
        self.active_vibe = st.active_vibe;
        if let Some(cur) = self.db.get_track(&st.track_id) {
            self.player.dur_s = cur.duration_ms as f64 / 1000.0;
            self.player.pos_s = st.pos_s.max(0.0);
            self.player.paused = true;
            self.player.current_track = Some(cur.clone());
            self.status_msg = format!("Resume {}", cur.title);
        }
    }

    fn sleep_label(&self) -> String {
        if let Some(until) = self.sleep_until {
            let now = Instant::now();
            if until > now {
                let mins = (until - now).as_secs().div_ceil(60);
                return format!("Sleep {mins}m");
            }
        }
        String::new()
    }

    fn toggle_mute(&mut self) {
        if self.muted {
            self.muted = false;
            self.volume = self.pre_mute_vol.clamp(5, 150);
            self.last_cf_vol = self.volume;
            self.player.set_volume(self.volume);
        } else {
            self.pre_mute_vol = self.volume.max(5);
            self.muted = true;
            self.last_cf_vol = 0;
            self.player.set_volume(0);
        }
    }

    fn open_jaadu_mix(&mut self) {
        self.selected_playlist = Some("Jaadu Mix".to_string());
        self.playlist_tracks.clear();
        self.jaadu_mix_msg = None;
        let deep = self.db.get_bool("deep_audio_match", true);
        if deep {
            self.jaadu_mix_progress = Some((0, 18, "Gathering candidates…".to_string()));
        } else {
            self.jaadu_mix_progress = None;
        }
        let tx = self.tx.clone();
        let db_path = self.base_dir.join("taste.db");
        thread::spawn(move || {
            let tracks = TasteDb::open(&db_path)
                .map(|db| {
                    Jaddu::build_jaadu_mix_deep(&db, 20, deep, |done, total, title| {
                        let _ = tx.send(BgMsg::JaaduMixProgress {
                            done,
                            total,
                            title: title.to_string(),
                        });
                    })
                })
                .unwrap_or_default();
            let _ = tx.send(BgMsg::JaaduMixReady(tracks));
        });
    }

    fn reload_banned_tracks(&mut self) {
        self.banned_tracks = self
            .db
            .get_banned_tracks()
            .into_iter()
            .map(|id| {
                self.db.get_track(&id).unwrap_or(Track {
                    track_id: id.clone(),
                    title: id,
                    artist: "Banned track".into(),
                    source_url: String::new(),
                    stream_url: String::new(),
                    duration_ms: 0,
                    play_count: 0,
                    skip_count: 0,
                    last_played_at: 0.0,
                    cooldown_until: 0.0,
                    lrc_json: "[]".into(),
                    plain_lyrics: String::new(),
                    tags_json: "[]".into(),
                    audio_fp_json: "{}".into(),
                    is_liked: false,
                    local_path: String::new(),
                    thumb_url: String::new(),
                    match_label: String::new(),
                })
            })
            .collect();
    }

    fn start_batch_download(&mut self, tracks: Vec<Track>, label: String) {
        let todo: Vec<Track> = tracks.into_iter().filter(|t| !t.is_offline()).collect();
        if todo.is_empty() {
            self.status_msg = format!("{label}: already offline");
            return;
        }
        let total = todo.len();
        self.dl_batch_status = Some(format!("Downloading 0/{total}…"));
        let tx = self.tx.clone();
        let dl_dir = self.base_dir.join("downloads");
        let db_path = self.base_dir.join("taste.db");
        thread::spawn(move || {
            for (i, t) in todo.into_iter().enumerate() {
                let saved = download_track_real_name(&t, &dl_dir);
                if let Some(ref p) = saved {
                    if let Ok(db) = TasteDb::open(&db_path) {
                        let _ = db.set_local_path(&t.track_id, &p.to_string_lossy());
                    }
                }
                let _ = tx.send(BgMsg::BatchDlProgress {
                    done: i + 1,
                    total,
                    finished: i + 1 == total,
                });
            }
        });
    }

    fn add_more_jaadu_mix(&mut self) {
        self.jaadu_mix_msg = None;
        self.status_msg = "Adding +5 fresh tracks to Jaadu Mix…".into();
        let tx = self.tx.clone();
        let db_path = self.base_dir.join("taste.db");
        let existing_ids: HashSet<String> = self.playlist_tracks.iter().map(|t| t.track_id.clone()).collect();
        thread::spawn(move || {
            let mut added = Vec::new();
            if let Ok(db) = TasteDb::open(&db_path) {
                let mut prog = |done: usize, total: usize, title: &str| {
                    let _ = tx.send(BgMsg::JaaduMixProgress {
                        done,
                        total,
                        title: title.to_string(),
                    });
                };
                let candidates = Jaddu::build_jaadu_mix_deep(&db, 10, true, &mut prog);
                for t in candidates {
                    if !existing_ids.contains(&t.track_id) {
                        added.push(t);
                        if added.len() >= 5 {
                            break;
                        }
                    }
                }
            }
            let _ = tx.send(BgMsg::JaaduMixMoreReady(added));
        });
    }

    fn log_queue_remove(&mut self, t: &Track) {
        self.db.log_moment(&t.track_id, "queue_remove", 0, t.duration_ms);
        Jaddu::add_fatigue(&self.db, &t.track_id, 1.8);
        Jaddu::add_artist_penalty(&self.db, &t.artist, 0.8);
        self.refresh_brain();
    }

    fn start_spotify_import(&mut self, url: String) {
        self.status_msg = "Importing Spotify playlist…".to_string();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let (name, pairs) = fetch_spotify_playlist(&url);
            if pairs.is_empty() {
                let _ = tx.send(BgMsg::SpotifyImportBatch {
                    name,
                    tracks: Vec::new(),
                    done: 0,
                    total: 0,
                    finished: true,
                });
                return;
            }
            let total = pairs.len();
            let mut batch = Vec::new();
            let mut done = 0usize;
            for (title, artist) in pairs {
                let q = if artist.is_empty() { title } else { format!("{title} {artist}") };
                if let Some(t) = search_yt(&q, 1).into_iter().next() {
                    batch.push(t);
                }
                done += 1;
                if batch.len() >= 5 {
                    let _ = tx.send(BgMsg::SpotifyImportBatch {
                        name: name.clone(),
                        tracks: std::mem::take(&mut batch),
                        done,
                        total,
                        finished: done == total,
                    });
                }
            }
            let _ = tx.send(BgMsg::SpotifyImportBatch {
                name,
                tracks: batch,
                done,
                total,
                finished: true,
            });
        });
    }

    fn toggle_play_pause(&mut self) {
        if let Some(cur) = self.player.current_track.clone() {
            if !self.player.is_alive() {
                self.play_track(cur, true);
                return;
            }
        }
        self.player.toggle_pause();
    }

    fn refresh_brain(&mut self) {
        self.brain_snap = Jaddu::compute_snapshot(&self.db, self.player.current_track.as_ref());
        self.recent_moments = self.db.recent_moments(12);
    }

    fn find_track_by_id(&self, tid: &str) -> Option<Track> {
        self.regulars
            .iter()
            .chain(self.recents.iter())
            .chain(self.replayed.iter())
            .chain(self.liked.iter())
            .chain(self.offline.iter())
            .chain(self.search_results.iter())
            .chain(self.queue.iter())
            .find(|t| t.track_id == tid)
            .cloned()
            .or_else(|| self.db.get_track(tid))
    }

    /// Zero-bloat Next-Song Prefetch: keeps `queue[queue_pos + 1]` stream URL hot in RAM with 12-min TTL.
    fn prefetch_next(&mut self) {
        let Some(nxt) = self.queue.get(self.queue_pos + 1).cloned() else {
            return;
        };
        if let Some((_, ts)) = self.prefetched_urls.get(&nxt.track_id) {
            if ts.elapsed() < Duration::from_secs(720) {
                return;
            }
            self.prefetched_urls.remove(&nxt.track_id);
        }
        if self.prefetch_inflight.contains(&nxt.track_id) {
            return;
        }
        self.prefetched_urls
            .retain(|_, (_, ts)| ts.elapsed() < Duration::from_secs(720));
        if self.prefetched_urls.len() > 8 {
            self.prefetched_urls.clear();
        }
        self.prefetch_inflight.insert(nxt.track_id.clone());
        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Some(url) = resolve_stream_url(&nxt) {
                let _ = tx.send(BgMsg::PrefetchReady {
                    track_id: nxt.track_id,
                    url,
                });
            }
        });
    }

    fn queue_visible_thumbs(&mut self) {
        if self.thumb_cache.len() > 40 {
            self.thumb_cache.clear();
        }
        let ids = self.visible_thumb_ids.clone();
        let now = Instant::now();
        for tid in ids {
            if self.thumb_cache.contains_key(&tid) || self.thumb_inflight.contains(&tid) {
                continue;
            }
            if let Some(failed_t) = self.thumb_failed_at.get(&tid) {
                if now.duration_since(*failed_t) < Duration::from_secs(30) {
                    continue;
                }
            }
            if self.thumb_inflight.len() >= 6 {
                break;
            }
            if let Some(t) = self.find_track_by_id(&tid) {
                self.thumb_inflight.insert(tid.clone());
                let tx = self.tx.clone();
                let cache = self.cache_dir.clone();
                thread::spawn(move || {
                    match fetch_square_cover(&t, &cache) {
                        Some(img) => {
                            let small = img.thumbnail(240, 240);
                            let _ = tx.send(BgMsg::ThumbReady {
                                track_id: tid,
                                img: small,
                            });
                        }
                        None => {
                            let _ = tx.send(BgMsg::ThumbFailed { track_id: tid });
                        }
                    }
                });
            }
        }
    }

    fn trigger_search(&mut self) {
        let q = self.search_input.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.home_tab = HomeTab::Search;
        self.home_scroll = 0;
        self.status_msg = format!("Searching \"{q}\"…");
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = search_yt(&q, 20);
            let _ = tx.send(BgMsg::SearchDone(res));
        });
    }

    fn current_dur_s(&self) -> f64 {
        if self.player.dur_s > 0.0 {
            self.player.dur_s
        } else {
            self.player
                .current_track
                .as_ref()
                .map(|t| t.duration_ms as f64 / 1000.0)
                .unwrap_or(0.0)
        }
    }

    fn seek_back_replay(&mut self, seconds: f64) {
        let from_ms = (self.player.pos_s * 1000.0) as i64;
        self.player.seek_rel(-seconds.abs());
        let to_ms = (self.player.pos_s * 1000.0) as i64;
        if let Some(cur) = self.player.current_track.clone() {
            if from_ms > 5_000 {
                self.db.log_moment(&cur.track_id, "seek_back", from_ms, to_ms);
                Jaddu::boost_replay(&self.db, &cur.track_id, 1.0);
                self.replayed = self.db.get_replayed_tracks(4);
                self.status_msg = "Replayed moment ♥".to_string();
                self.refresh_brain();
            }
        }
    }

    fn maybe_analyze_beat(&self, track: &Track, url: &str) {
        if self.db.get_bool("beat_analyzer", true) {
            let fp = track.fingerprint();
            if !fp.has_beat() {
                let tx_b = self.tx.clone();
                let tid = track.track_id.clone();
                let src = url.to_string();
                thread::spawn(move || {
                    if let Some(new_fp) = analyze_beat_ffmpeg(&src, fp) {
                        let _ = tx_b.send(BgMsg::BeatReady {
                            track_id: tid,
                            fp: new_fp,
                        });
                    }
                });
            }
        }
    }

    fn play_track(&mut self, track: Track, from_queue: bool) {
        let prev_pos = self.player.pos_s;
        let prev_dur = self.current_dur_s();
        // Instant cut: capture whether previous track actually played BEFORE stop() resets it!
        let prev_started = self.player.playback_started;
        self.last_cf_vol = if self.muted { 0 } else { self.volume };
        self.vol_synced_for_seq = 0;
        self.player.stop();
        if let Some(cur) = self.player.current_track.clone() {
            if cur.track_id != track.track_id {
                if prev_started {
                    self.db.record_transition(&cur.track_id, &track.track_id);
                }
                if prev_started && prev_pos < 20.0 && prev_dur > 45.0 {
                    let _ = self.db.mark_skipped(&cur.track_id);
                    self.db.log_moment(
                        &cur.track_id,
                        "skip_early",
                        (prev_pos * 1000.0) as i64,
                        (prev_dur * 1000.0) as i64,
                    );
                    if self.jaadu_mix_ids.contains(&cur.track_id) {
                        self.db.record_jaadu_mix_outcome(&cur.track_id, &cur.title, &cur.artist, &format!("skip_early@{}s", prev_pos as i64));
                    }
                    Jaddu::add_fatigue(&self.db, &cur.track_id, 1.5);
                    Jaddu::add_slot_skip(&self.db, &cur.track_id);
                    Jaddu::add_artist_penalty(&self.db, &cur.artist, 1.2);
                    let ak = cur.artist.replace(" - Topic", "").split([',', '&', '•', '|']).next().unwrap_or("").trim().to_lowercase();
                    if !ak.is_empty() {
                        self.last_skipped_artists.insert(ak);
                    }
                    self.consecutive_early_skips = self.consecutive_early_skips.saturating_add(1);
                    if self.consecutive_early_skips >= 2 {
                        self.consecutive_early_skips = 0;
                        let avoid = self.last_skipped_artists.clone();
                        self.last_skipped_artists.clear();
                        let tx_sw = self.tx.clone();
                        let db_path = self.base_dir.join("taste.db");
                        // Use a positive seed (liked/completed track), never the just-skipped song!
                        let seed_sw = self.db.get_liked_tracks().into_iter().next().unwrap_or_else(|| cur.clone());
                        let excl: HashSet<String> = self.queue.iter().map(|q| q.track_id.clone()).collect();
                        thread::spawn(move || {
                            let tracks = TasteDb::open(&db_path)
                                .map(|db| Jaddu::build_surgical_replacements(&db, &seed_sw, &avoid, 6, &excl))
                                .unwrap_or_default();
                            let _ = tx_sw.send(BgMsg::SurgicalReady { tracks, avoid });
                        });
                    }
                } else if prev_pos >= 25.0 {
                    if self.jaadu_mix_ids.contains(&cur.track_id) {
                        let tag = if prev_dur > 0.0 && prev_pos / prev_dur >= 0.75 { "completed" } else { "liked_partial" };
                        self.db.record_jaadu_mix_outcome(&cur.track_id, &cur.title, &cur.artist, tag);
                    }
                    self.consecutive_early_skips = 0;
                    self.last_skipped_artists.clear();
                }
                self.history.push(cur);
                if self.history.len() > 25 {
                    self.history.remove(0);
                }
            }
        }

        // Keep played songs in Queue above the current song (scroll up to inspect or replay).
        let chosen = if from_queue {
            if let Some(idx) = self.queue.iter().position(|q| q.track_id == track.track_id) {
                self.queue_pos = idx;
                self.queue_scroll = idx.saturating_sub(1);
                self.queue[idx].clone()
            } else {
                self.queue.push(track.clone());
                let idx = self.queue.len() - 1;
                self.queue_pos = idx;
                self.queue_scroll = idx.saturating_sub(1);
                track
            }
        } else {
            if self.screen == ScreenMode::Home {
                self.screen = ScreenMode::Player;
            }
            self.queue = vec![track.clone()];
            self.queue_pos = 0;
            self.queue_scroll = 0;
            track
        };

        let _ = self.db.upsert_track(&chosen);
        let _ = self.db.mark_played(&chosen.track_id);
        let full = self.db.get_track(&chosen.track_id).unwrap_or(chosen);
        self.session_plays = self.session_plays.saturating_add(1);

        if !from_queue {
            self.db.log_moment(&full.track_id, "manual_play", 0, full.duration_ms);
        }

        self.play_seq = self.play_seq.wrapping_add(1);
        let play_id = self.play_seq;
        self.retry_fresh_done = false;
        self.player.current_track = Some(full.clone());
        self.player.pos_s = 0.0;
        self.player.dur_s = full.duration_ms as f64 / 1000.0;
        self.player.playback_started = false;
        self.lrc.clear();
        self.cover_proto = None;

        // Instant playback if next song was prefetched within 12-minute TTL!
        let fresh_cached = self
            .prefetched_urls
            .remove(&full.track_id)
            .and_then(|(u, ts)| {
                if ts.elapsed() < Duration::from_secs(720) {
                    Some(u)
                } else {
                    None
                }
            });
        if let Some(cached_url) = fresh_cached {
            let ok = self.player.load(&cached_url, self.volume);
            if ok {
                self.status_msg = format!("Playing {}", full.title);
                self.maybe_analyze_beat(&full, &cached_url);
            } else {
                // One fallback fresh resolve if prefetched URL expired
                let tx_s = self.tx.clone();
                let t_s = full.clone();
                self.status_msg = format!("Refreshing {}", full.title);
                thread::spawn(move || match resolve_stream_url(&t_s) {
                    Some(url) => {
                        let _ = tx_s.send(BgMsg::StreamReady {
                            track: t_s,
                            url,
                            play_id,
                        });
                    }
                    None => {
                        let _ = tx_s.send(BgMsg::StreamFailed {
                            play_id,
                            title: t_s.title,
                        });
                    }
                });
            }
        } else {
            self.status_msg = format!("Loading {}", full.title);
            let tx_s = self.tx.clone();
            let t_s = full.clone();
            thread::spawn(move || match resolve_stream_url(&t_s) {
                Some(url) => {
                    let _ = tx_s.send(BgMsg::StreamReady {
                        track: t_s,
                        url,
                        play_id,
                    });
                }
                None => {
                    let _ = tx_s.send(BgMsg::StreamFailed {
                        play_id,
                        title: t_s.title,
                    });
                }
            });
        }

        let tx_c = self.tx.clone();
        let t_c = full.clone();
        let cache = self.cache_dir.clone();
        thread::spawn(move || {
            if let Some(img) = fetch_square_cover(&t_c, &cache) {
                let accent = extract_dominant_accent(&img);
                let _ = tx_c.send(BgMsg::CoverReady {
                    track_id: t_c.track_id,
                    img,
                    accent,
                });
            }
        });

        let tx_l = self.tx.clone();
        let t_l = full.clone();
        thread::spawn(move || {
            let (lines, plain) = fetch_lyrics(&t_l);
            let _ = tx_l.send(BgMsg::LyricsReady {
                track_id: t_l.track_id,
                lines,
                plain,
            });
        });

        let remaining_upcoming = self.queue.len().saturating_sub(self.queue_pos + 1);
        if !from_queue {
            self.active_vibe.clear();
            self.start_queue_refill(full.clone(), true, false);
        } else if remaining_upcoming < 4 {
            self.start_queue_refill(full.clone(), false, self.jaddu_active);
        } else {
            self.prefetch_next();
        }
        self.reload_library();
        self.save_session();
    }

    fn start_queue_refill(&mut self, seed: Track, force: bool, is_jaddu: bool) {
        if self.queue_building {
            return;
        }
        self.queue_building = true;
        self.queue_building_since = Some(Instant::now());
        self.side_mode = SideMode::Queue;
        self.status_msg = if is_jaddu {
            format!("✦ Jaddu tuning for {}…", seed.title)
        } else {
            format!("Queue loading for {}…", seed.title)
        };
        let tx = self.tx.clone();
        let db_path = self.base_dir.join("taste.db");
        let mut excl: HashSet<String> = HashSet::new();
        excl.insert(seed.track_id.clone());
        if !force {
            for q in &self.queue {
                excl.insert(q.track_id.clone());
            }
        }
        let label = if is_jaddu { "✦ Jaddu" } else { "Queue" }.to_string();
        thread::spawn(move || {
            let tracks = match TasteDb::open(&db_path) {
                Ok(db) if is_jaddu => Jaddu::build_jaddu_queue(&db, &seed, 16, &excl),
                Ok(db) => Jaddu::build_normal_queue(&db, &seed, 16, &excl),
                Err(_) => Vec::new(),
            };
            let _ = tx.send(BgMsg::QueueReady {
                tracks,
                force,
                is_jaddu,
                label,
            });
        });
    }

    fn start_vibe_session(&mut self, vibe_idx: usize) {
        let Some(&vibe_label) = VIBE_CHIPS.get(vibe_idx) else {
            return;
        };
        if vibe_idx == 0 {
            // ✦ Jaddu chip
            self.active_vibe = vibe_label.to_string();
            let seed = self
                .player
                .current_track
                .clone()
                .or_else(|| self.recents.first().cloned())
                .or_else(|| self.regulars.first().cloned());
            if let Some(s) = seed {
                self.start_queue_refill(s, true, true);
            }
            return;
        }
        if vibe_label == "↺ Throwback" {
            let tb = self.db.get_throwback_tracks(16);
            if let Some(first) = tb.first().cloned() {
                self.active_vibe = vibe_label.to_string();
                self.jaddu_active = true;
                self.queue = tb;
                self.queue_pos = 0;
                self.queue_scroll = 0;
                self.play_track(first, true);
                self.screen = ScreenMode::Player;
                self.status_msg = "↺ Throwback ready".to_string();
            } else {
                self.status_msg = "No throwback tracks yet".to_string();
            }
            return;
        }
        // Tuned vibe search chip (`Late Night`, `Punjabi Bass`, `Sufi / Dard`, `Hype`)
        if self.queue_building {
            return;
        }
        self.queue_building = true;
        self.queue_building_since = Some(Instant::now());
        self.active_vibe = vibe_label.to_string();
        self.status_msg = format!("Loading {vibe_label}…");
        let tx = self.tx.clone();
        let db_path = self.base_dir.join("taste.db");
        let vibe_s = vibe_label.to_string();
        let mut excl = HashSet::new();
        if let Some(cur) = &self.player.current_track {
            excl.insert(cur.track_id.clone());
        }
        thread::spawn(move || {
            let tracks = match TasteDb::open(&db_path) {
                Ok(db) => Jaddu::build_vibe_queue(&db, &vibe_s, 16, &excl),
                Err(_) => Vec::new(),
            };
            let _ = tx.send(BgMsg::QueueReady {
                tracks,
                force: true,
                is_jaddu: true,
                label: vibe_s,
            });
        });
    }

    fn next_track(&mut self) {
        if self.repeat_mode == RepeatMode::One {
            self.player.seek_abs(0.0);
            return;
        }
        let upcoming = self.queue.len().saturating_sub(self.queue_pos + 1);
        if upcoming > 0 {
            let next_idx = if self.shuffle && upcoming > 1 {
                let offset = ((now_ts() as usize) % upcoming) + 1;
                (self.queue_pos + offset).min(self.queue.len() - 1)
            } else {
                self.queue_pos + 1
            };
            let nxt = self.queue[next_idx].clone();
            self.play_track(nxt, true);
        } else if self.repeat_mode == RepeatMode::All && !self.queue.is_empty() {
            let first = self.queue[0].clone();
            self.play_track(first, true);
        } else if let Some(cur) = self.player.current_track.clone() {
            self.start_queue_refill(cur, true, self.jaddu_active);
        }
    }

    fn prev_track(&mut self) {
        if self.queue_pos > 0 {
            let prev = self.queue[self.queue_pos - 1].clone();
            self.play_track(prev, true);
        } else if let Some(prev) = self.history.pop() {
            self.play_track(prev, true);
        } else {
            self.player.seek_abs(0.0);
        }
    }

    fn toggle_like_current(&mut self) {
        if let Some(cur) = self.player.current_track.as_mut() {
            if let Ok(liked) = self.db.toggle_like(&cur.track_id) {
                cur.is_liked = liked;
                self.status_msg = if liked { "Liked ♥".into() } else { "Unliked".into() };
                let auto_dl = self.db.get_bool("auto_download", true);
                let not_saved = !cur.is_offline();
                self.reload_library();
                if liked && auto_dl && not_saved {
                    self.download_current();
                }
            }
        }
    }

    fn pin_lyric_idx(&mut self, idx: usize) {
        let (Some(cur), Some(line)) = (self.player.current_track.clone(), self.lrc.get(idx).cloned()) else {
            return;
        };
        let pinned = self.db.toggle_pin_lyric(&cur.track_id, &cur.title, &line.text);
        self.pinned_lyrics = self.db.get_pinned_lyrics();
        self.status_msg = if pinned {
            "Pinned line ★".to_string()
        } else {
            "Unpinned line".to_string()
        };
    }

    fn download_current(&mut self) {
        let Some(cur) = self.player.current_track.clone() else {
            return;
        };
        self.status_msg = format!("Saving {}…", cur.title);
        let tx = self.tx.clone();
        let dl_dir = self.downloads_dir.clone();
        thread::spawn(move || {
            let p = download_track_real_name(&cur, &dl_dir)
                .map(|pb| pb.to_string_lossy().to_string());
            let _ = tx.send(BgMsg::DownloadDone {
                track_id: cur.track_id,
                path: p,
                title: cur.title,
            });
        });
    }

    fn process_bg(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                BgMsg::SearchDone(res) => {
                    self.searching = false;
                    self.search_results = res;
                    self.status_msg = format!("{} songs found", self.search_results.len());
                }
                BgMsg::PrefetchReady { track_id, url } => {
                    self.prefetch_inflight.remove(&track_id);
                    self.prefetched_urls.insert(track_id, (url, Instant::now()));
                }
                BgMsg::StreamReady { track, url, play_id } => {
                    if play_id == self.play_seq {
                        let ok = self.player.load(&url, self.volume);
                        if ok {
                            self.status_msg = format!("Playing {}", track.title);
                            self.maybe_analyze_beat(&track, &url);
                        } else {
                            self.status_msg = "mpv IPC busy — press n or Space".to_string();
                        }
                    }
                }
                BgMsg::StreamFailed { play_id, title } => {
                    if play_id == self.play_seq {
                        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
                        if self.consecutive_failures >= 2 {
                            // Circuit breaker: STOP infinite skip loop!
                            self.player.paused = true;
                            self.player.stop();
                            self.status_msg = "Stream failed (check net/yt-dlp) · press Space to retry".to_string();
                        } else {
                            self.status_msg = format!("Unavailable: {title} · trying next");
                            if self.queue_pos + 1 < self.queue.len() {
                                self.next_track();
                            } else {
                                self.player.paused = true;
                            }
                        }
                    }
                }
                BgMsg::CoverReady { track_id, img, accent } => {
                    if self
                        .player
                        .current_track
                        .as_ref()
                        .map(|t| t.track_id.as_str())
                        == Some(track_id.as_str())
                    {
                        self.accent = accent;
                        self.cover_proto = Some(self.picker.new_resize_protocol(img));
                    }
                }
                BgMsg::ThumbReady { track_id, img } => {
                    self.thumb_inflight.remove(&track_id);
                    self.thumb_failed_at.remove(&track_id);
                    self.thumb_cache
                        .insert(track_id, self.picker.new_resize_protocol(img));
                }
                BgMsg::ThumbFailed { track_id } => {
                    self.thumb_inflight.remove(&track_id);
                    self.thumb_failed_at.insert(track_id, Instant::now());
                }
                BgMsg::LyricsReady {
                    track_id,
                    lines,
                    plain,
                } => {
                    if self
                        .player
                        .current_track
                        .as_ref()
                        .map(|t| t.track_id.as_str())
                        == Some(track_id.as_str())
                    {
                        if let Ok(j) = serde_json::to_string(&lines) {
                            let _ = self.db.set_lrc(&track_id, &j, &plain);
                        }
                        if let Some(cur) = self.player.current_track.as_mut() {
                            let (script, mood, wpm) =
                                analyze_lyrics(&lines, &plain, cur.duration_ms, &cur.title);
                            let mut fp = cur.fingerprint();
                            fp.script = script;
                            fp.mood = mood;
                            fp.wpm = wpm;
                            let _ = self.db.set_audio_fp(&track_id, &fp);
                            if let Ok(fpj) = serde_json::to_string(&fp) {
                                cur.audio_fp_json = fpj;
                            }
                        }
                        self.lrc = lines;
                        self.refresh_brain();
                    }
                }
                BgMsg::BeatReady { track_id, fp } => {
                    let _ = self.db.set_audio_fp(&track_id, &fp);
                    if let Some(cur) = self.player.current_track.as_mut() {
                        if cur.track_id == track_id {
                            if let Ok(fpj) = serde_json::to_string(&fp) {
                                cur.audio_fp_json = fpj;
                            }
                        }
                    }
                    self.refresh_brain();
                }
                BgMsg::QueueReady {
                    tracks,
                    force,
                    is_jaddu,
                    label,
                } => {
                    self.queue_building = false;
                    self.queue_building_since = None;
                    self.jaddu_active = is_jaddu;
                    if !tracks.is_empty() {
                        if force {
                            if let Some(cur) = self.player.current_track.clone() {
                                let mut q = vec![cur];
                                q.extend(tracks);
                                self.queue = q;
                            } else {
                                self.queue = tracks;
                            }
                            self.queue_pos = 0;
                            self.queue_scroll = 0;
                        } else {
                            self.queue.extend(tracks);
                        }
                        let upcoming = self.queue.len().saturating_sub(self.queue_pos + 1);
                        self.status_msg = format!("{label} ready ({upcoming} up next)");
                        self.prefetch_next();
                    } else {
                        self.status_msg = format!("No {label} matches found");
                    }
                }
                BgMsg::DownloadDone {
                    track_id,
                    path,
                    title,
                } => {
                    if let Some(p) = path {
                        let _ = self.db.set_local_path(&track_id, &p);
                        if let Some(cur) = self.player.current_track.as_mut() {
                            if cur.track_id == track_id {
                                cur.local_path = p;
                            }
                        }
                        self.status_msg = format!("Saved {title}");
                        self.reload_library();
                    } else {
                        self.status_msg = format!("Save failed: {title}");
                    }
                }
                BgMsg::JaaduMixProgress { done, total, title } => {
                    self.jaadu_mix_progress = Some((done, total, title));
                }
                BgMsg::BatchDlProgress { done, total, finished } => {
                if finished {
                    self.dl_batch_status = None;
                    self.offline = self.db.get_offline_tracks();
                    if self.lib_subtab == 2 {
                        self.playlist_tracks = self.offline.clone();
                    }
                    self.status_msg = format!("Downloaded {done}/{total} tracks offline!");
                } else {
                    self.dl_batch_status = Some(format!("Downloading {done}/{total}…"));
                }
            }
            BgMsg::JaaduMixMoreReady(more) => {
                self.jaadu_mix_progress = None;
                let added_n = more.len();
                for t in more {
                    self.jaadu_mix_ids.insert(t.track_id.clone());
                    self.playlist_tracks.push(t);
                }
                self.status_msg = format!("Added +{added_n} fresh tracks to ✦ Jaadu Mix");
            }
            BgMsg::JaaduMixReady(tracks) => {
                self.jaadu_mix_ids = tracks.iter().map(|t| t.track_id.clone()).collect();
                self.lib_scroll = 0;
                    self.jaadu_mix_progress = None;
                    if tracks.is_empty() {
                        self.jaadu_mix_msg = Some("Thode aur gaane to sun le bhai… abhi mere paas tere taste ka kuch khaas data nahi hai.".to_string());
                    } else {
                        self.jaadu_mix_msg = None;
                    }
                    self.playlist_tracks = tracks;
                }
                BgMsg::SurgicalReady { tracks, avoid } => {
                    let mut rep_iter = tracks.into_iter();
                    let mut swapped = 0usize;
                    // Pass 1: swap any unprotected upcoming tracks from avoided artists
                    for idx in (self.queue_pos + 1)..self.queue.len() {
                        let t = &self.queue[idx];
                        if t.is_liked || self.protected_ids.contains(&t.track_id) {
                            continue;
                        }
                        let ak = t.artist.replace(" - Topic", "").split([',', '&', '•', '|']).next().unwrap_or("").trim().to_lowercase();
                        if avoid.contains(&ak) {
                            if let Some(rep) = rep_iter.next() {
                                self.queue[idx] = rep;
                                swapped += 1;
                            }
                        }
                    }
                    // Pass 2: if no matching artists remained, swap up to 4 upcoming unprotected tracks
                    if swapped == 0 {
                        for idx in (self.queue_pos + 1)..self.queue.len() {
                            if swapped >= 4 { break; }
                            let t = &self.queue[idx];
                            if t.is_liked || self.protected_ids.contains(&t.track_id) {
                                continue;
                            }
                            if let Some(rep) = rep_iter.next() {
                                self.queue[idx] = rep;
                                swapped += 1;
                            }
                        }
                    }
                    if swapped > 0 {
                        self.prefetch_next();
                        self.save_session();
                    }
                }
                BgMsg::ColdStartReady(tracks) => {
                    if !tracks.is_empty() {
                        self.cold_start_tracks = tracks;
                        if self.db.get_regular_tracks(1).is_empty() {
                            self.regulars = self.cold_start_tracks.clone();
                        }
                        self.status_msg = "Ready · 16 picks for now".to_string();
                    }
                }
                BgMsg::SpotifyImportBatch { name, tracks, done, total, finished } => {
                    if total == 0 {
                        self.status_msg = "Spotify import failed (check public URL)".to_string();
                    } else {
                        let pl_name = if name.is_empty() { "Spotify Mix".to_string() } else { name };
                        let _ = self.db.create_playlist(&pl_name);
                        for t in &tracks {
                            let _ = self.db.upsert_track(t);
                            let _ = self.db.add_to_playlist(&pl_name, &t.track_id);
                        }
                        if !tracks.is_empty() {
                            self.selected_playlist = Some(pl_name.clone());
                            self.reload_library();
                        }
                        self.status_msg = if finished {
                            format!("Imported {pl_name} ({total} tracks)")
                        } else {
                            format!("Importing {pl_name} ({done}/{total})…")
                        };
                    }
                }
            }
        }
    }

    fn current_home_list(&self) -> &[Track] {
        match self.home_tab {
            HomeTab::ForYou => &self.regulars,
            HomeTab::Liked => &self.liked,
            HomeTab::Offline => &self.offline,
            HomeTab::Search => &self.search_results,
            HomeTab::Brain | HomeTab::Settings | HomeTab::Playlists => &[],
        }
    }

    fn handle_ctx_action(&mut self, idx: usize) {
        let Some(t) = self.ctx_track.take() else {
            self.ctx_open = false;
            return;
        };
        self.ctx_open = false;
        match idx {
            0 => self.play_track(
                t,
                self.screen == ScreenMode::Player && self.side_mode == SideMode::Queue,
            ),
            1 => {
                let ins = (self.queue_pos + 1).min(self.queue.len());
                self.protected_ids.insert(t.track_id.clone());
                self.queue.insert(ins, t);
                self.prefetch_next();
                self.save_session();
                self.status_msg = "Added to Play Next ◆".into();
            }
            2 => {
                self.protected_ids.insert(t.track_id.clone());
                self.queue.push(t);
                self.prefetch_next();
                self.save_session();
                self.status_msg = "Added to Queue ◆".into();
            }
            3 => {
                self.pl_modal_track = Some(t);
                self.pl_modal_creating = false;
                self.pl_modal_open = true;
            }
            4 => {
                if self.protected_ids.contains(&t.track_id) {
                    self.protected_ids.remove(&t.track_id);
                    self.status_msg = format!("Unlocked: {}", t.title);
                } else {
                    self.protected_ids.insert(t.track_id.clone());
                    self.status_msg = format!("Locked ◆ {}", t.title);
                }
                self.save_session();
            }
            5 => {
                if let Some(pos) = self.queue.iter().position(|q| q.track_id == t.track_id) {
                    let rem = self.queue.remove(pos);
                    self.log_queue_remove(&rem);
                    if pos < self.queue_pos {
                        self.queue_pos = self.queue_pos.saturating_sub(1);
                    } else if self.queue_pos >= self.queue.len() && !self.queue.is_empty() {
                        self.queue_pos = self.queue.len() - 1;
                    }
                    self.queue_scroll = self.queue_scroll.min(self.queue.len().saturating_sub(1));
                    self.status_msg = format!("Removed from Queue: {}", t.title);
                    self.prefetch_next();
                    self.save_session();
                } else {
                    self.status_msg = "Song not in Queue".into();
                }
            }
            6 => {
                self.db.ban_track(&t.track_id);
                if let Some(pos) = self.queue.iter().position(|q| q.track_id == t.track_id) {
                    self.queue.remove(pos);
                    if pos < self.queue_pos {
                        self.queue_pos = self.queue_pos.saturating_sub(1);
                    } else if self.queue_pos >= self.queue.len() && !self.queue.is_empty() {
                        self.queue_pos = self.queue.len() - 1;
                    }
                    self.queue_scroll = self.queue_scroll.min(self.queue.len().saturating_sub(1));
                }
                self.status_msg = format!("Banned track: {}", t.title);
            }
            _ => {}
        }
    }

    fn handle_brain_action(&mut self, idx: usize) {
        match idx {
            0 => {
                let cur = self.db.get_bool("beat_analyzer", true);
                self.db.set_bool("beat_analyzer", !cur);
                self.status_msg = if !cur {
                    "Beat Analyzer ON (~240 KB RAM)".into()
                } else {
                    "Beat Analyzer OFF".into()
                };
            }
            1 => {
                self.db.clear_fatigue();
                self.status_msg = "Skip fatigue cleared".into();
                self.refresh_brain();
            }
            2 => {
                self.db.reset_artist_penalties();
                self.status_msg = "Artist penalties reset".into();
                self.refresh_brain();
            }
            _ => {}
        }
    }

    fn handle_setting_click(&mut self, row: usize) {
        match row {
            0 => {
                let cur = self.db.get_bool("cross_vibe_shuffle", false);
                self.db.set_bool("cross_vibe_shuffle", !cur);
                self.status_msg = if !cur { "Mode: Blend".into() } else { "Mode: Pure Match".into() };
            }
            1 => {
                let modes = ["auto", "night", "morning", "gym", "focus"];
                let cur = self.db.get_string("time_mode", "auto");
                let idx = modes.iter().position(|m| *m == cur).unwrap_or(0);
                let next = modes[(idx + 1) % modes.len()];
                self.db.set_string("time_mode", next);
                self.status_msg = format!("Time mode: {next}");
            }
            2 => {
                let cur = self.db.get_bool("auto_download", true);
                self.db.set_bool("auto_download", !cur);
            }
            3 => {
                let cur = self.db.get_i64("artist_spacing", 2);
                let next = if cur >= 5 { 1 } else { cur + 1 };
                self.db.set_i64("artist_spacing", next);
            }
            4 => {
                let cur = self.db.get_bool("beat_analyzer", true);
                self.db.set_bool("beat_analyzer", !cur);
                self.status_msg = if !cur { "Beat Analyzer ON".into() } else { "Beat Analyzer OFF".into() };
            }
            5 => {
                let cur = self.db.get_bool("offline_mode", false);
                self.db.set_bool("offline_mode", !cur);
            }
            6 => {
                let cur = self.db.get_bool("crossfade_enabled", true);
                self.db.set_bool("crossfade_enabled", !cur);
            }
            7 => {
                self.speed_preset = (self.speed_preset + 1) % 3;
                self.player.set_speed_preset(self.speed_preset);
            }
            8 => {
                let moods = ["Auto", "Chill", "Hype", "Focus", "Sad"];
                let cur = self.db.get_string("session_mood_override", "Auto");
                let idx = moods.iter().position(|m| *m == cur).unwrap_or(0);
                self.db.set_string("session_mood_override", moods[(idx + 1) % moods.len()]);
            }
            9 => {
                let sizes = [12i64, 18, 24, 30];
                let cur = self.db.get_i64("jaadu_mix_size", 12);
                let idx = sizes.iter().position(|s| *s == cur).unwrap_or(0);
                let next = sizes[(idx + 1) % sizes.len()];
                self.db.set_i64("jaadu_mix_size", next);
                self.status_msg = format!("Jaadu Mix Size: {next} songs");
            }
            10 => {
                self.reload_banned_tracks();
                self.banned_modal_open = true;
            }
            11 => {
                self.db.clear_fatigue();
                self.db.set_state_json("slot_skip_cooldown", "{}");
                self.refresh_brain();
            }
            12 => {
                self.db.reset_artist_penalties();
                self.refresh_brain();
            }
            13 => {
                self.key_input = self.db.get_string("gemini_api_key", "");
                self.key_modal_open = true;
            }
            _ => {}
        }
    }

    fn row_idx_from_y(&self, y: u16) -> usize {
        let rh = self.hit.list_row_height.max(1) as usize;
        let rel_y = y.saturating_sub(self.hit.list_area.y + 1) as usize;
        rel_y / rh
    }

    fn handle_key(&mut self, code: KeyCode) {
        if let Some(dname) = self.pl_confirm_del.clone() {
            match code {
                KeyCode::Enter => {
                    let _ = self.db.delete_playlist(&dname);
                    if self.selected_playlist.as_deref() == Some(dname.as_str()) {
                        self.selected_playlist = None;
                        self.playlist_tracks.clear();
                    }
                    self.pl_confirm_del = None;
                    self.status_msg = format!("Deleted {dname}");
                    self.reload_library();
                }
                KeyCode::Esc => {
                    self.pl_confirm_del = None;
                }
                _ => {}
            }
            return;
        }
        if self.banned_modal_open {
            if matches!(code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q')) {
                self.banned_modal_open = false;
            }
            return;
        }
        if self.key_modal_open {
            match code {
                KeyCode::Esc => {
                    self.key_modal_open = false;
                    self.key_input.clear();
                }
                KeyCode::Enter => {
                    let k = self.key_input.trim().to_string();
                    self.db.set_string("gemini_api_key", &k);
                    self.key_modal_open = false;
                    self.key_input.clear();
                    self.status_msg = if k.is_empty() {
                        "Gemini API key cleared (local math mode)".into()
                    } else {
                        "Gemini API key saved (4-model ladder ready)".into()
                    };
                }
                KeyCode::Backspace => {
                    self.key_input.pop();
                }
                KeyCode::Char(c) if c.is_ascii() && !c.is_control() => {
                    self.key_input.push(c);
                }
                _ => {}
            }
            return;
        }
        if self.vol_popup_open {
            match code {
                KeyCode::Up | KeyCode::Right | KeyCode::Char('+') | KeyCode::Char('=') => {
                    self.muted = false;
                    self.volume = (self.volume + 5).clamp(0, 150);
                    self.last_cf_vol = self.volume;
                    self.player.set_volume(self.volume);
                }
                KeyCode::Down | KeyCode::Left | KeyCode::Char('-') => {
                    self.volume = (self.volume - 5).clamp(0, 150);
                    self.muted = self.volume == 0;
                    self.last_cf_vol = if self.muted { 0 } else { self.volume };
                    self.player.set_volume(self.last_cf_vol);
                }
                KeyCode::Char('m') | KeyCode::Char('M') => {
                    self.toggle_mute();
                }
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('v') | KeyCode::Char('V') => {
                    self.vol_popup_open = false;
                }
                _ => {}
            }
            return;
        }
        if self.sp_modal_open {
            match code {
                KeyCode::Esc => {
                    self.sp_modal_open = false;
                    self.sp_url_input.clear();
                }
                KeyCode::Enter => {
                    let u = self.sp_url_input.trim().to_string();
                    self.sp_modal_open = false;
                    self.sp_url_input.clear();
                    if !u.is_empty() {
                        self.start_spotify_import(u);
                    }
                }
                KeyCode::Backspace => {
                    self.sp_url_input.pop();
                }
                KeyCode::Char(c) => self.sp_url_input.push(c),
                _ => {}
            }
            return;
        }
        if self.pl_modal_open && self.pl_modal_creating {
            match code {
                KeyCode::Esc => {
                    self.pl_modal_creating = false;
                    self.pl_modal_open = false;
                    self.pl_name_input.clear();
                }
                KeyCode::Enter => {
                    let name = self.pl_name_input.trim().to_string();
                    let mode = self.pl_modal_mode;
                    let old_name = self.pl_modal_old_name.clone();
                    if !name.is_empty() {
                        if mode == 1 {
                            for tr in &self.playlist_tracks {
                                let _ = self.db.upsert_track(tr);
                            }
                            let ids: Vec<String> = self.playlist_tracks.iter().map(|t| t.track_id.clone()).collect();
                            if self.db.create_playlist_with_tracks(&name, &ids) {
                                self.selected_playlist = Some(name.clone());
                                self.lib_subtab = 0;
                                self.reload_library();
                                self.status_msg = format!("Saved blend as '{name}'");
                            }
                        } else if mode == 2 {
                            if self.db.rename_playlist(&old_name, &name) {
                                if self.selected_playlist.as_deref() == Some(old_name.as_str()) {
                                    self.selected_playlist = Some(name.clone());
                                }
                                self.reload_library();
                                self.status_msg = format!("Renamed to '{name}'");
                            }
                        } else {
                            let _ = self.db.create_playlist(&name);
                            if let Some(tr) = self.pl_modal_track.take() {
                                let _ = self.db.upsert_track(&tr);
                                let _ = self.db.add_to_playlist(&name, &tr.track_id);
                                self.status_msg = format!("Added to {name}");
                            } else {
                                self.status_msg = format!("Created {name}");
                            }
                            self.selected_playlist = Some(name);
                            self.reload_library();
                        }
                    }
                    self.pl_name_input.clear();
                    self.pl_modal_title.clear();
                    self.pl_modal_old_name.clear();
                    self.pl_modal_mode = 0;
                    self.pl_modal_creating = false;
                    self.pl_modal_open = false;
                }
                KeyCode::Backspace => {
                    self.pl_name_input.pop();
                }
                KeyCode::Char(c) => self.pl_name_input.push(c),
                _ => {}
            }
            return;
        }
        if self.search_focused {
            match code {
                KeyCode::Esc => self.search_focused = false,
                KeyCode::Enter => {
                    self.search_focused = false;
                    self.trigger_search();
                }
                KeyCode::Backspace => {
                    self.search_input.pop();
                }
                KeyCode::Char(c) => self.search_input.push(c),
                _ => {}
            }
            return;
        }
        match code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Esc => {
                let had_overlay = self.ctx_open
                    || self.jaddu_menu_open
                    || self.pl_modal_open
                    || self.pl_modal_creating
                    || self.sp_modal_open
                    || self.key_modal_open
                    || self.vol_popup_open
                    || self.pl_ctx_open;
                self.ctx_open = false;
                self.jaddu_menu_open = false;
                self.pl_modal_open = false;
                self.pl_modal_creating = false;
                self.sp_modal_open = false;
                self.key_modal_open = false;
                self.vol_popup_open = false;
                self.pl_ctx_open = false;
                if !had_overlay {
                    self.screen = match self.screen {
                        ScreenMode::Focus => ScreenMode::Player,
                        ScreenMode::Player => ScreenMode::Home,
                        ScreenMode::Home => ScreenMode::Home,
                    };
                }
            }
            KeyCode::Char('v') | KeyCode::Char('V') => {
                self.vol_popup_open = !self.vol_popup_open;
            }
            KeyCode::Char('/') => {
                self.screen = ScreenMode::Home;
                self.search_focused = true;
            }
            KeyCode::Char(' ') => self.toggle_play_pause(),
            KeyCode::Right => self.player.seek_rel(15.0),
            KeyCode::Left => self.seek_back_replay(15.0),
            KeyCode::Up => {
                if self.screen == ScreenMode::Player && self.side_mode == SideMode::Queue {
                    self.queue_scroll = self.queue_scroll.saturating_sub(1);
                } else if self.screen == ScreenMode::Home && self.home_tab == HomeTab::Playlists {
                    self.lib_scroll = self.lib_scroll.saturating_sub(1);
                } else if self.screen == ScreenMode::Home && self.home_tab == HomeTab::Settings {
                    self.settings_scroll = self.settings_scroll.saturating_sub(1);
                } else {
                    self.home_scroll = self.home_scroll.saturating_sub(1);
                }
            }
            KeyCode::Down => {
                if self.screen == ScreenMode::Player && self.side_mode == SideMode::Queue {
                    if self.queue_scroll + 1 < self.queue.len() {
                        self.queue_scroll += 1;
                    }
                } else if self.screen == ScreenMode::Home && self.home_tab == HomeTab::Playlists {
                    if self.lib_scroll + 1 < self.playlist_tracks.len() {
                        self.lib_scroll += 1;
                    }
                } else if self.screen == ScreenMode::Home && self.home_tab == HomeTab::Settings {
                    if self.settings_scroll < 12 {
                        self.settings_scroll += 1;
                    }
                } else {
                    let max_rows = (self.current_home_list().len() + 3) / 4;
                    if self.home_scroll + 1 < max_rows {
                        self.home_scroll += 1;
                    }
                }
            }
            KeyCode::Enter => {
                if self.screen == ScreenMode::Player && self.side_mode == SideMode::Queue {
                    if let Some(t) = self.queue.get(self.queue_scroll).cloned() {
                        self.play_track(t, true);
                    }
                } else if self.screen == ScreenMode::Player && self.side_mode == SideMode::Lyrics {
                    let cur_ms = (self.player.pos_s * 1000.0) as i64;
                    if let Some(idx) = self.lrc.iter().rposition(|l| l.ms <= cur_ms) {
                        self.pin_lyric_idx(idx);
                    }
                } else if self.screen == ScreenMode::Home {
                    let idx = self.home_scroll * 4;
                    if let Some(t) = self.current_home_list().get(idx).cloned() {
                        self.play_track(t, false);
                    }
                }
            }
            KeyCode::Char('n') => self.next_track(),
            KeyCode::Char('p') => self.prev_track(),
            KeyCode::Char('l') => self.toggle_like_current(),
            KeyCode::Char('s') => {
                self.shuffle = !self.shuffle;
                self.status_msg = if self.shuffle { "Shuffle ON".into() } else { "Shuffle OFF".into() };
            }
            KeyCode::Char('R') => {
                self.repeat_mode = match self.repeat_mode {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                };
                self.status_msg = match self.repeat_mode {
                    RepeatMode::Off => "Repeat OFF".into(),
                    RepeatMode::All => "Repeat ALL".into(),
                    RepeatMode::One => "Repeat ONE".into(),
                };
            }
            KeyCode::Char('M') => self.toggle_mute(),
            KeyCode::Char('d') => self.download_current(),
            KeyCode::Char('b') => {
                self.screen = ScreenMode::Home;
                self.home_tab = HomeTab::Brain;
                self.refresh_brain();
            }
            KeyCode::Char('z') => {
                self.screen = match self.screen {
                    ScreenMode::Focus => ScreenMode::Player,
                    _ => ScreenMode::Focus,
                };
            }
            KeyCode::Char('t') => {
                self.side_mode = match self.side_mode {
                    SideMode::Lyrics => SideMode::Queue,
                    SideMode::Queue => SideMode::Lyrics,
                };
            }
            KeyCode::Tab => {
                self.screen = match self.screen {
                    ScreenMode::Home => ScreenMode::Player,
                    ScreenMode::Player => ScreenMode::Focus,
                    ScreenMode::Focus => ScreenMode::Home,
                };
            }
            KeyCode::Char('j') | KeyCode::Char('r') => {
                if let Some(cur) = self.player.current_track.clone() {
                    self.start_queue_refill(cur, true, true);
                }
            }
            KeyCode::Char('x') | KeyCode::Delete => {
                if self.screen == ScreenMode::Player
                    && self.side_mode == SideMode::Queue
                    && self.queue_scroll < self.queue.len()
                {
                    let idx = self.queue_scroll;
                    let rem = self.queue.remove(idx);
                    self.log_queue_remove(&rem);
                    if idx < self.queue_pos {
                        self.queue_pos = self.queue_pos.saturating_sub(1);
                    } else if self.queue_pos >= self.queue.len() && !self.queue.is_empty() {
                        self.queue_pos = self.queue.len() - 1;
                    }
                    self.queue_scroll = self.queue_scroll.min(self.queue.len().saturating_sub(1));
                    self.status_msg = format!("Removed {}", rem.title);
                    self.prefetch_next();
                }
            }
            KeyCode::Char('+') | KeyCode::Char('=') => {
                self.volume = (self.volume + 5).min(150);
                self.db.set_i64("volume", self.volume);
                self.player.set_volume(self.volume);
            }
            KeyCode::Char('-') => {
                self.volume = (self.volume - 5).max(0);
                self.db.set_i64("volume", self.volume);
                self.player.set_volume(self.volume);
            }
            KeyCode::Char('m') => {
                if let Some(t) = self.player.current_track.clone() {
                    self.ctx_track = Some(t);
                    self.ctx_pos = (16, 6);
                    self.ctx_open = true;
                }
            }
            _ => {}
        }
    }

    fn handle_mouse(&mut self, kind: MouseEventKind, x: u16, y: u16) {
        if let MouseEventKind::ScrollUp = kind {
            if self.screen == ScreenMode::Player && self.side_mode == SideMode::Queue {
                self.queue_scroll = self.queue_scroll.saturating_sub(1);
            } else if self.screen == ScreenMode::Home && self.home_tab == HomeTab::Playlists {
                self.lib_scroll = self.lib_scroll.saturating_sub(1);
            } else if self.screen == ScreenMode::Home && self.home_tab == HomeTab::Settings {
                self.settings_scroll = self.settings_scroll.saturating_sub(1);
            } else {
                self.home_scroll = self.home_scroll.saturating_sub(1);
            }
            return;
        }
        if let MouseEventKind::ScrollDown = kind {
            if self.screen == ScreenMode::Player && self.side_mode == SideMode::Queue {
                if self.queue_scroll + 1 < self.queue.len() {
                    self.queue_scroll += 1;
                }
            } else if self.screen == ScreenMode::Home && self.home_tab == HomeTab::Playlists {
                if self.lib_scroll + 1 < self.playlist_tracks.len() {
                    self.lib_scroll += 1;
                }
            } else if self.screen == ScreenMode::Home && self.home_tab == HomeTab::Settings {
                if self.settings_scroll < 12 {
                    self.settings_scroll += 1;
                }
            } else {
                let max_rows = (self.current_home_list().len() + 3) / 4;
                if self.home_scroll + 1 < max_rows {
                    self.home_scroll += 1;
                }
            }
            return;
        }

        if let MouseEventKind::Drag(MouseButton::Left) = kind {
            if self.drag_start.is_none()
                && self.screen == ScreenMode::Player
                && self.side_mode == SideMode::Queue
                && contains(self.hit.list_area, x, y)
            {
                let idx = self.queue_scroll + self.row_idx_from_y(y);
                if idx < self.queue.len() {
                    self.drag_start = Some((x, y, idx));
                }
            }
            return;
        }
        if let MouseEventKind::Up(MouseButton::Left) = kind {
            if let Some((sx, _sy, idx)) = self.drag_start.take() {
                if x > sx + 8 && idx < self.queue.len() {
                    let rem = self.queue.remove(idx);
                    self.log_queue_remove(&rem);
                    if idx < self.queue_pos {
                        self.queue_pos = self.queue_pos.saturating_sub(1);
                    } else if self.queue_pos >= self.queue.len() && !self.queue.is_empty() {
                        self.queue_pos = self.queue.len() - 1;
                    }
                    self.queue_scroll = self.queue_scroll.min(self.queue.len().saturating_sub(1));
                    self.status_msg = format!("Removed {}", rem.title);
                    self.prefetch_next();
                    return;
                }
            }
        }

        if let MouseEventKind::Down(MouseButton::Right) = kind {
            if self.screen == ScreenMode::Home && self.home_tab == HomeTab::Playlists {
                for (r, name) in self.hit.pl_rows.clone() {
                    if contains(r, x, y) {
                        self.pl_ctx_open = true;
                        self.pl_ctx_pos = (x, y);
                        self.pl_ctx_name = name;
                        return;
                    }
                }
            }
            if self.screen == ScreenMode::Player && contains(self.hit.btn_jaddu, x, y) {
                self.jaddu_menu_open = true;
                self.jaddu_menu_pos = (x, y);
                self.ctx_open = false;
                return;
            }
            if self.screen == ScreenMode::Player && self.side_mode == SideMode::Queue && contains(self.hit.list_area, x, y) {
                let row = self.row_idx_from_y(y);
                if let Some(t) = self.queue.get(self.queue_scroll + row).cloned() {
                    self.ctx_track = Some(t);
                    self.ctx_pos = (x, y);
                    self.ctx_open = true;
                }
            } else if self.screen == ScreenMode::Home {
                for (r, idx) in self.hit.recent_cards.clone() {
                    if contains(r, x, y) {
                        if let Some(t) = self.recents.get(idx).cloned() {
                            self.ctx_track = Some(t);
                            self.ctx_pos = (x, y);
                            self.ctx_open = true;
                        }
                        return;
                    }
                }
                for (r, idx) in self.hit.replay_cards.clone() {
                    if contains(r, x, y) {
                        if let Some(t) = self.replayed.get(idx).cloned() {
                            self.ctx_track = Some(t);
                            self.ctx_pos = (x, y);
                            self.ctx_open = true;
                        }
                        return;
                    }
                }
                for (r, idx) in self.hit.grid_cards.clone() {
                    if contains(r, x, y) {
                        if let Some(t) = self.current_home_list().get(idx).cloned() {
                            self.ctx_track = Some(t);
                            self.ctx_pos = (x, y);
                            self.ctx_open = true;
                        }
                        break;
                    }
                }
            }
            return;
        }

        if !matches!(kind, MouseEventKind::Down(MouseButton::Left)) {
            return;
        }

        if self.banned_modal_open {
            for (r, tid) in self.hit.banned_unban_rows.clone() {
                if contains(r, x, y) {
                    self.db.unban_track(&tid);
                    self.reload_banned_tracks();
                    self.status_msg = "Unbanned track".into();
                    return;
                }
            }
            self.banned_modal_open = false;
            return;
        }
        if self.pl_ctx_open {
            for (i, r) in self.hit.pl_ctx_rows.clone().into_iter().enumerate() {
                if contains(r, x, y) {
                    let pname = self.pl_ctx_name.clone();
                    self.pl_ctx_open = false;
                    match i {
                        0 => {
                            self.pl_modal_mode = 2;
                            self.pl_modal_old_name = pname.clone();
                            self.pl_modal_title = " Rename Playlist (Enter save · Esc cancel) ".into();
                            self.pl_name_input = pname;
                            self.pl_modal_creating = true;
                            self.pl_modal_open = true;
                        }
                        1 => {
                            self.pl_confirm_del = Some(pname);
                        }
                        2 => {
                            let tracks = self.db.get_playlist_tracks(&pname);
                            self.start_batch_download(tracks, pname);
                        }
                        _ => {}
                    }
                    return;
                }
            }
            self.pl_ctx_open = false;
            return;
        }
        if self.pl_modal_open {
            for (r, name) in self.hit.pl_modal_rows.clone() {
                if contains(r, x, y) {
                    if name == "__NEW__" {
                        self.pl_modal_creating = true;
                        self.pl_name_input.clear();
                    } else {
                        if let Some(tr) = self.pl_modal_track.take() {
                            let _ = self.db.upsert_track(&tr);
                            let _ = self.db.add_to_playlist(&name, &tr.track_id);
                            self.status_msg = format!("Added to {name}");
                            self.reload_library();
                        }
                        self.pl_modal_open = false;
                    }
                    return;
                }
            }
            self.pl_modal_open = false;
            self.pl_modal_creating = false;
            return;
        }

        if self.jaddu_menu_open {
            for (i, r) in self.hit.jaddu_menu_rows.clone().into_iter().enumerate() {
                if contains(r, x, y) {
                    self.jaddu_menu_open = false;
                    self.start_vibe_session(i);
                    return;
                }
            }
            for (i, r) in self.hit.sleep_menu_rows.clone().into_iter().enumerate() {
                if contains(r, x, y) {
                    self.jaddu_menu_open = false;
                    self.sleep_until = match i {
                        0 => Some(Instant::now() + Duration::from_secs(15 * 60)),
                        1 => Some(Instant::now() + Duration::from_secs(30 * 60)),
                        2 => Some(Instant::now() + Duration::from_secs(60 * 60)),
                        _ => None,
                    };
                    self.status_msg = match i {
                        0 => "Sleep in 15m".into(),
                        1 => "Sleep in 30m".into(),
                        2 => "Sleep in 60m".into(),
                        _ => "Sleep timer off".into(),
                    };
                    return;
                }
            }
            self.jaddu_menu_open = false;
            return;
        }

        if self.ctx_open {
            for (i, r) in self.hit.ctx_rows.clone().into_iter().enumerate() {
                if contains(r, x, y) {
                    self.handle_ctx_action(i);
                    return;
                }
            }
            self.ctx_open = false;
            return;
        }

        if contains(self.hit.nav_home, x, y) {
            self.screen = ScreenMode::Home;
            self.home_tab = HomeTab::ForYou;
            self.home_scroll = 0;
            return;
        }
        if contains(self.hit.nav_playlists, x, y) {
            self.screen = ScreenMode::Home;
            self.home_tab = HomeTab::Playlists;
            self.reload_library();
            return;
        }
        if contains(self.hit.nav_liked, x, y) {
            self.screen = ScreenMode::Home;
            self.home_tab = HomeTab::Playlists;
            self.lib_subtab = 1;
            self.selected_playlist = None;
            self.playlist_tracks = self.liked.clone();
            self.lib_scroll = 0;
            self.jaadu_mix_msg = None;
            self.home_scroll = 0;
            return;
        }
        if contains(self.hit.nav_offline, x, y) {
            self.screen = ScreenMode::Home;
            self.home_tab = HomeTab::Playlists;
            self.lib_subtab = 2;
            self.selected_playlist = None;
            self.playlist_tracks = self.offline.clone();
            self.lib_scroll = 0;
            self.jaadu_mix_msg = None;
            self.home_scroll = 0;
            return;
        }
        if contains(self.hit.nav_brain, x, y) {
            self.screen = ScreenMode::Home;
            self.home_tab = HomeTab::Brain;
            self.refresh_brain();
            return;
        }
        if contains(self.hit.nav_settings, x, y) {
            self.screen = ScreenMode::Home;
            self.home_tab = HomeTab::Settings;
            self.settings_scroll = 0;
            return;
        }
        if contains(self.hit.search_box, x, y) {
            self.search_focused = true;
            return;
        }
        self.search_focused = false;

        if contains(self.hit.hero_play, x, y) {
            if self.player.current_track.is_some() {
                self.toggle_play_pause();
            } else if let Some(t) = self.recents.first().cloned().or_else(|| self.regulars.first().cloned()) {
                self.play_track(t, false);
            }
            return;
        }
        if contains(self.hit.hero_dismiss, x, y) {
            self.hero_dismissed = true;
            return;
        }
        for (r, idx) in self.hit.vibe_chips.clone() {
            if contains(r, x, y) {
                self.start_vibe_session(idx);
                return;
            }
        }

        if contains(self.hit.btn_expand, x, y) {
            self.screen = ScreenMode::Player;
            return;
        }
        if contains(self.hit.btn_focus, x, y) {
            self.screen = match self.screen {
                ScreenMode::Focus => ScreenMode::Player,
                _ => ScreenMode::Focus,
            };
            return;
        }
        if contains(self.hit.side_tab_lyrics, x, y) {
            self.side_mode = SideMode::Lyrics;
            return;
        }
        if contains(self.hit.side_tab_queue, x, y) {
            self.side_mode = SideMode::Queue;
            return;
        }
        if contains(self.hit.btn_prev, x, y) {
            self.prev_track();
            return;
        }
        if contains(self.hit.btn_back, x, y) {
            self.seek_back_replay(15.0);
            return;
        }
        if contains(self.hit.btn_play, x, y) {
            self.toggle_play_pause();
            return;
        }
        if contains(self.hit.btn_fwd, x, y) {
            self.player.seek_rel(15.0);
            return;
        }
        if contains(self.hit.btn_next, x, y) {
            self.next_track();
            return;
        }
        if contains(self.hit.btn_like, x, y) {
            self.toggle_like_current();
            return;
        }
        if contains(self.hit.btn_jaddu, x, y) {
            if let Some(cur) = self.player.current_track.clone() {
                self.start_queue_refill(cur, true, true);
            }
            return;
        }
        if contains(self.hit.btn_shuffle, x, y) {
            self.shuffle = !self.shuffle;
            self.status_msg = if self.shuffle { "Shuffle ON".into() } else { "Shuffle OFF".into() };
            return;
        }
        if contains(self.hit.btn_repeat, x, y) {
            self.repeat_mode = match self.repeat_mode {
                RepeatMode::Off => RepeatMode::All,
                RepeatMode::All => RepeatMode::One,
                RepeatMode::One => RepeatMode::Off,
            };
            return;
        }
        if contains(self.hit.btn_vol, x, y) {
            self.vol_popup_open = !self.vol_popup_open;
            return;
        }
        if contains(self.hit.btn_download, x, y) {
            self.download_current();
            return;
        }
        if self.screen == ScreenMode::Home && self.home_tab == HomeTab::Playlists {
            if contains(self.hit.pl_jaadu_mix, x, y) {
                self.lib_subtab = 0;
                self.open_jaadu_mix();
                return;
            }
            if contains(self.hit.pl_new, x, y) {
                self.pl_modal_track = None;
                self.pl_modal_creating = true;
                self.pl_name_input.clear();
                self.pl_modal_open = true;
                return;
            }
            if contains(self.hit.pl_import_sp, x, y) {
                self.sp_url_input.clear();
                self.sp_modal_open = true;
                return;
            }
            if contains(self.hit.pl_play_btn, x, y) && !self.playlist_tracks.is_empty() {
                let first = self.playlist_tracks[0].clone();
                self.queue = self.playlist_tracks.clone();
                self.queue_pos = 0;
                self.queue_scroll = 0;
                self.screen = ScreenMode::Player;
                self.play_track(first, true);
                return;
            }
            if contains(self.hit.pl_save_mix_btn, x, y) && !self.playlist_tracks.is_empty() {
                let slot = self.db.active_time_bucket();
                let mut cs = slot.chars();
                let cap_slot = match cs.next() {
                    Some(c) => format!("{}{}", c.to_uppercase(), cs.as_str()),
                    None => "Jaadu".into(),
                };
                self.pl_modal_mode = 1;
                self.pl_modal_title = " Save Blend as Playlist (Enter save · Esc cancel) ".into();
                self.pl_name_input = format!("{cap_slot} Jaadu");
                self.pl_modal_creating = true;
                self.pl_modal_open = true;
                return;
            }
            if contains(self.hit.pl_clear_mix_btn, x, y) {
                self.playlist_tracks.clear();
                self.jaadu_mix_ids.clear();
                self.lib_scroll = 0;
                self.jaadu_mix_msg = Some("Blend cleared — click ✦ Jaadu Mix to build a fresh one.".into());
                return;
            }
            if contains(self.hit.pl_more_mix_btn, x, y) {
                self.add_more_jaadu_mix();
                return;
            }
            if contains(self.hit.pl_del_btn, x, y) {
                if let Some(name) = self.selected_playlist.clone() {
                    if name != "Jaadu Mix" {
                        self.pl_confirm_del = Some(name);
                    }
                }
                return;
            }
            for (r, name) in self.hit.pl_rows.clone() {
                if contains(r, x, y) {
                    self.lib_subtab = 0;
                    self.lib_scroll = 0;
                    self.jaadu_mix_msg = None;
                    self.selected_playlist = Some(name.clone());
                    self.playlist_tracks = self.db.get_playlist_tracks(&name);
                    return;
                }
            }
            if contains(self.hit.list_area, x, y) && y >= self.hit.list_area.y + 3 {
                let idx = self.lib_scroll + (y - (self.hit.list_area.y + 3)) as usize / 2;
                if let Some(t) = self.playlist_tracks.get(idx).cloned() {
                    self.play_track(t, false);
                    return;
                }
            }
        }
        if contains(self.hit.seek_bar, x, y) {
            let dur = self.current_dur_s();
            if dur > 0.0 {
                let rel = (x.saturating_sub(self.hit.seek_bar.x)) as f64
                    / self.hit.seek_bar.width.max(1) as f64;
                self.player.seek_abs(rel * dur);
            }
            return;
        }

        if self.screen == ScreenMode::Player && self.side_mode == SideMode::Lyrics {
            for (r, idx) in self.hit.lyric_rows.clone() {
                if contains(r, x, y) {
                    self.pin_lyric_idx(idx);
                    return;
                }
            }
        }

        if self.screen == ScreenMode::Home && self.home_tab == HomeTab::Brain {
            for (i, r) in self.hit.brain_actions.clone().into_iter().enumerate() {
                if contains(r, x, y) {
                    self.handle_brain_action(i);
                    return;
                }
            }
        }

        if self.screen == ScreenMode::Home
            && !matches!(self.home_tab, HomeTab::Settings | HomeTab::Brain)
        {
            for (r, idx) in self.hit.recent_cards.clone() {
                if contains(r, x, y) {
                    if let Some(t) = self.recents.get(idx).cloned() {
                        self.play_track(t, false);
                    }
                    return;
                }
            }
            for (r, idx) in self.hit.replay_cards.clone() {
                if contains(r, x, y) {
                    if let Some(t) = self.replayed.get(idx).cloned() {
                        self.play_track(t, false);
                    }
                    return;
                }
            }
            for (r, idx) in self.hit.grid_cards.clone() {
                if contains(r, x, y) {
                    if let Some(t) = self.current_home_list().get(idx).cloned() {
                        self.play_track(t, false);
                    }
                    return;
                }
            }
        }

        if contains(self.hit.list_area, x, y) {
            if self.screen == ScreenMode::Home && self.home_tab == HomeTab::Settings {
                for (r, row) in self.hit.settings_rows.clone() {
                    if contains(r, x, y) {
                        self.handle_setting_click(row);
                        return;
                    }
                }
                return;
            } else if self.screen == ScreenMode::Player && self.side_mode == SideMode::Queue {
                let idx = self.queue_scroll + self.row_idx_from_y(y);
                if let Some(t) = self.queue.get(idx).cloned() {
                    self.play_track(t, true);
                }
            }
        }
    }
}

#[cfg(windows)]
mod win_close {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
    }

    unsafe extern "system" fn on_ctrl(_event: u32) -> i32 {
        crate::media::kill_orphan_mpv();
        0
    }

    pub fn install() {
        unsafe {
            let _ = SetConsoleCtrlHandler(Some(on_ctrl), 1);
        }
    }
}

#[cfg(not(windows))]
mod win_close {
    pub fn install() {}
}

#[cfg(target_os = "windows")]
fn ensure_windows_deps() {
    use std::process::Command;
    let base_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let deps = [
        ("mpv.exe", "mpv", "shinchiro.mpv"),
        ("yt-dlp.exe", "yt-dlp", "yt-dlp.yt-dlp"),
        ("ffmpeg.exe", "ffmpeg", "Gyan.FFmpeg"),
    ];
    for (exe_name, cmd_name, winget_id) in deps {
        if base_dir.join(exe_name).exists() {
            continue;
        }
        let in_path = Command::new("where")
            .arg(cmd_name)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if in_path {
            continue;
        }
        println!("[NOIR] First-run setup: installing {cmd_name} via winget...");
        let _ = Command::new("winget")
            .args([
                "install",
                winget_id,
                "-e",
                "--accept-source-agreements",
                "--accept-package-agreements",
            ])
            .status();
    }
}

fn main() -> io::Result<()> {
    #[cfg(target_os = "windows")]
    ensure_windows_deps();
    let base_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|x| x.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    win_close::install();
    let _cache_guard = CacheGuard::new(&base_dir);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks());
    let mut app = App::new(picker, _cache_guard.dir.clone())?;
    let mut last_poll = Instant::now();

    while !app.should_quit {
        app.process_bg();

        if let Some(mk) = poll_media_key() {
            match mk {
                MediaKey::PlayPause => app.toggle_play_pause(),
                MediaKey::Next => app.next_track(),
                MediaKey::Prev => app.prev_track(),
            }
        }

        if last_poll.elapsed() >= Duration::from_millis(400) {
            last_poll = Instant::now();
            app.tick = app.tick.wrapping_add(1);
            if app.queue_building
                && app
                    .queue_building_since
                    .map(|t| t.elapsed() > Duration::from_secs(25))
                    .unwrap_or(false)
            {
                app.queue_building = false;
                app.queue_building_since = None;
                app.status_msg = "Queue timeout — ready".to_string();
            }
            if let Some(until) = app.sleep_until {
                if Instant::now() >= until {
                    app.sleep_until = None;
                    if !app.player.paused {
                        app.toggle_play_pause();
                    }
                    app.status_msg = "Sleep timer paused playback".to_string();
                }
            }
            if !app.player.paused && app.last_session_save.elapsed() >= Duration::from_secs(15) {
                app.save_session();
            }
            if app.player.current_track.is_some() && !app.player.paused {
                let (pos_s, dur_s, finished) = app.player.poll_position();
                if pos_s > 1.0 {
                    app.consecutive_failures = 0;
                }
                if finished {
                    if let Some(cur) = app.player.current_track.clone() {
                        app.db.log_moment(
                            &cur.track_id,
                            "complete",
                            (pos_s * 1000.0) as i64,
                            (dur_s * 1000.0) as i64,
                        );
                    }
                    app.next_track();
                } else if !app.player.paused
                    && !app.retry_fresh_done
                    && app
                        .player
                        .load_started_at
                        .map(|t| t.elapsed() > Duration::from_millis(2600))
                        .unwrap_or(false)
                    && pos_s < 0.3
                    && app.player.is_idle()
                {
                    // Auto-refresh once if mpv hit a stale/403 URL right after load
                    if let Some(cur) = app.player.current_track.clone() {
                        app.retry_fresh_done = true;
                        let play_id = app.play_seq;
                        let tx_s = app.tx.clone();
                        app.status_msg = format!("Refreshing {}", cur.title);
                        thread::spawn(move || match resolve_stream_url(&cur) {
                            Some(url) => {
                                let _ = tx_s.send(BgMsg::StreamReady {
                                    track: cur,
                                    url,
                                    play_id,
                                });
                            }
                            None => {
                                let _ = tx_s.send(BgMsg::StreamFailed {
                                    play_id,
                                    title: cur.title,
                                });
                            }
                        });
                    }
                } else if pos_s > 4.0 {
                    // Keep next track pre-resolved & hot in RAM while current song plays!
                    app.prefetch_next();
                }
            }
        }

        let cross_vibe = app.db.get_bool("cross_vibe_shuffle", false);
        let time_mode = app.db.get_string("time_mode", "auto");
        let auto_download = app.db.get_bool("auto_download", true);
        let beat_analyzer = app.db.get_bool("beat_analyzer", true);
        let artist_spacing = app.db.get_i64("artist_spacing", 2);
        let session_mood_val = app.db.get_string("session_mood_override", "Auto");
        let offline_mode_val = app.db.get_bool("offline_mode", false);
        let deep_audio_match_val = app.db.get_bool("deep_audio_match", true);
        let crossfade_enabled_val = app.db.get_bool("crossfade_enabled", true);
        let dur_s = app.current_dur_s();
        if !app.player.paused && app.player.is_alive() {
            if app.player.pos_s > 0.4 && app.vol_synced_for_seq != app.play_seq {
                let sync_vol = if app.muted { 0 } else { app.volume };
                app.last_cf_vol = sync_vol;
                app.player.set_volume(sync_vol);
                app.vol_synced_for_seq = app.play_seq;
            }
            if !app.muted {
                let target_vol = if crossfade_enabled_val && dur_s > 30.0 {
                    let rem = dur_s - app.player.pos_s;
                    if rem > 0.0 && rem < 3.0 {
                        ((app.volume as f64) * (rem / 3.0).clamp(0.10, 1.0)).round() as i64
                    } else if app.player.pos_s >= 0.0 && app.player.pos_s < 1.0 {
                        ((app.volume as f64) * (0.45 + 0.55 * app.player.pos_s)).round() as i64
                    } else {
                        app.volume
                    }
                } else {
                    app.volume
                };
                if (target_vol - app.last_cf_vol).abs() >= 2 {
                    app.last_cf_vol = target_vol;
                    app.player.set_volume_fast(target_vol);
                }
            }
        }

        let sleep_label = app.sleep_label();
        terminal.draw(|f| {
            let mut st = RenderState {
                screen: app.screen,
                home_tab: app.home_tab,
                side_mode: app.side_mode,
                accent: app.accent,
                search_input: &app.search_input,
                search_focused: app.search_focused,
                search_results: &app.search_results,
                recents: &app.recents,
                replayed: &app.replayed,
                regulars: &app.regulars,
                liked: &app.liked,
                offline: &app.offline,
                queue: &app.queue,
                current: app.player.current_track.as_ref(),
                lrc: &app.lrc,
                pinned_lyrics: &app.pinned_lyrics,
                brain_snap: &app.brain_snap,
                recent_moments: &app.recent_moments,
                paused: app.player.paused,
                pos_s: app.player.pos_s,
                dur_s,
                volume: app.volume,
                session_plays: app.session_plays,
                queue_building: app.queue_building,
                jaddu_active: app.jaddu_active,
                active_vibe: &app.active_vibe,
                status_msg: &app.status_msg,
                tick: app.tick,
                home_scroll: app.home_scroll,
                queue_scroll: app.queue_scroll,
                queue_pos: app.queue_pos,
                cross_vibe,
                time_mode: &time_mode,
                auto_download,
                beat_analyzer,
                artist_spacing,
                ctx_open: app.ctx_open,
                ctx_pos: app.ctx_pos,
                ctx_track: app.ctx_track.as_ref(),
                jaddu_menu_open: app.jaddu_menu_open,
                jaddu_menu_pos: app.jaddu_menu_pos,
                hero_dismissed: app.hero_dismissed,
                repeat_mode: app.repeat_mode,
                shuffle: app.shuffle,
                muted: app.muted,
                sleep_label: &sleep_label,
                protected_ids: &app.protected_ids,
                playlists: &app.playlists,
                selected_playlist: app.selected_playlist.as_deref(),
                playlist_tracks: &app.playlist_tracks,
                pl_modal_open: app.pl_modal_open,
                pl_modal_creating: app.pl_modal_creating,
                pl_name_input: &app.pl_name_input,
                sp_modal_open: app.sp_modal_open,
                sp_url_input: &app.sp_url_input,
                speed_preset: app.speed_preset,
                session_mood: &session_mood_val,
                offline_mode: offline_mode_val,
                deep_audio_match: deep_audio_match_val,
                crossfade_enabled: crossfade_enabled_val,
                jaadu_mix_progress: app.jaadu_mix_progress.as_ref().map(|(d, t, s)| (*d, *t, s.as_str())),
                hover_seek_s: app.hover_seek_s,
                searching: app.searching,
                vol_popup_open: app.vol_popup_open,
                lib_subtab: app.lib_subtab,
                jaadu_mix_msg: app.jaadu_mix_msg.as_deref(),
                gemini_key_set: !app.db.get_string("gemini_api_key", "").trim().is_empty(),
                key_modal_open: app.key_modal_open,
                key_input: &app.key_input,
                lib_scroll: app.lib_scroll,
                settings_scroll: app.settings_scroll,
                jaadu_mix_size: app.db.get_i64("jaadu_mix_size", 12),
                banned_tracks: &app.banned_tracks,
                banned_modal_open: app.banned_modal_open,
                pl_ctx_open: app.pl_ctx_open,
                pl_ctx_pos: app.pl_ctx_pos,
                pl_ctx_name: &app.pl_ctx_name,
                pl_confirm_del: app.pl_confirm_del.as_deref(),
                pl_modal_title: &app.pl_modal_title,
                dl_batch_status: app.dl_batch_status.as_deref(),
                cover_proto: &mut app.cover_proto,
                thumb_cache: &mut app.thumb_cache,
                visible_thumb_ids: &mut app.visible_thumb_ids,
                hit: &mut app.hit,
            };
            ui::render(f, &mut st);
        })?;

        app.queue_visible_thumbs();

        if event::poll(Duration::from_millis(80))? {
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => {
                    if k.modifiers.contains(KeyModifiers::SHIFT)
                        && app.screen == ScreenMode::Player
                        && app.side_mode == SideMode::Queue
                    {
                        match k.code {
                            KeyCode::Up => {
                                if app.queue_scroll > app.queue_pos + 1 && app.queue_scroll < app.queue.len() {
                                    app.queue.swap(app.queue_scroll, app.queue_scroll - 1);
                                    app.queue_scroll -= 1;
                                    app.save_session();
                                }
                            }
                            KeyCode::Down => {
                                if app.queue_scroll > app.queue_pos && app.queue_scroll + 1 < app.queue.len() {
                                    app.queue.swap(app.queue_scroll, app.queue_scroll + 1);
                                    app.queue_scroll += 1;
                                    app.save_session();
                                }
                            }
                            _ => app.handle_key(k.code),
                        }
                    } else {
                        app.handle_key(k.code);
                    }
                }
                Event::Mouse(m) => {
                    if matches!(m.kind, MouseEventKind::Moved) {
                        let sb = app.hit.seek_bar;
                        let dur = app.current_dur_s();
                        if dur > 0.0 && sb.width > 0 && m.row >= sb.y && m.row < sb.y + sb.height && m.column >= sb.x && m.column < sb.x + sb.width {
                            let rel = (m.column.saturating_sub(sb.x)) as f64 / sb.width.max(1) as f64;
                            app.hover_seek_s = Some((rel * dur).clamp(0.0, dur));
                        } else {
                            app.hover_seek_s = None;
                        }
                    } else {
                        app.handle_mouse(m.kind, m.column, m.row);
                    }
                }
                _ => {}
            }
        }
    }

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    app.save_session();
    media::kill_orphan_mpv();
    terminal.show_cursor()?;
    Ok(())
}
