use crate::brain::BrainSnapshot;
use crate::db::{current_clock_ist, MomentRow, PinnedLyric, Playlist, Track};
use crate::media::LrcLine;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use ratatui::Frame;
use ratatui_image::protocol::StatefulProtocol;
use ratatui_image::StatefulImage;
use std::collections::{HashMap, HashSet};

pub const BG: Color = Color::Rgb(0, 0, 0);
pub const PANEL: Color = Color::Rgb(12, 12, 15);
pub const ACTIVE_ROW: Color = Color::Rgb(22, 18, 32);
pub const BORDER: Color = Color::Rgb(39, 39, 42);
pub const TEXT: Color = Color::Rgb(244, 244, 245);
pub const MUTED: Color = Color::Rgb(138, 138, 148);
pub const CYAN: Color = Color::Rgb(34, 211, 238);
pub const VIOLET: Color = Color::Rgb(168, 85, 247);
pub const ROSE: Color = Color::Rgb(244, 114, 182);
pub const EMERALD: Color = Color::Rgb(16, 185, 129);

pub const VIBE_CHIPS: [&str; 6] = [
    "✦ Jaddu",
    "Late Night",
    "Punjabi Bass",
    "Sufi / Dard",
    "Hype",
    "↺ Throwback",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenMode {
    Home,
    Player,
    Focus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeTab {
    ForYou,
    Playlists,
    Liked,
    Offline,
    Brain,
    Settings,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

pub const SLEEP_OPTS: [&str; 4] = ["Sleep 15m", "Sleep 30m", "Sleep 60m", "Sleep Off"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideMode {
    Lyrics,
    Queue,
}

#[derive(Default, Debug, Clone)]
pub struct UiHitMap {
    pub nav_home: Rect,
    pub nav_playlists: Rect,
    pub nav_liked: Rect,
    pub nav_offline: Rect,
    pub nav_brain: Rect,
    pub nav_settings: Rect,
    pub search_box: Rect,
    pub hero_area: Rect,
    pub hero_play: Rect,
    pub hero_dismiss: Rect,
    pub vibe_chips: Vec<(Rect, usize)>,
    pub recent_cards: Vec<(Rect, usize)>,
    pub replay_cards: Vec<(Rect, usize)>,
    pub grid_cards: Vec<(Rect, usize)>,
    pub brain_actions: Vec<Rect>,
    pub lyric_rows: Vec<(Rect, usize)>,
    pub list_area: Rect,
    pub list_row_height: u16,
    pub side_tab_lyrics: Rect,
    pub side_tab_queue: Rect,
    pub btn_prev: Rect,
    pub btn_back: Rect,
    pub btn_play: Rect,
    pub btn_fwd: Rect,
    pub btn_next: Rect,
    pub btn_like: Rect,
    pub btn_jaddu: Rect,
    pub btn_shuffle: Rect,
    pub btn_repeat: Rect,
    pub btn_vol: Rect,
    pub btn_download: Rect,
    pub btn_expand: Rect,
    pub btn_focus: Rect,
    pub seek_bar: Rect,
    pub ctx_rows: Vec<Rect>,
    pub jaddu_menu_rows: Vec<Rect>,
    pub sleep_menu_rows: Vec<Rect>,
    pub pl_jaadu_mix: Rect,
    pub pl_new: Rect,
    pub pl_import_sp: Rect,
    pub pl_rows: Vec<(Rect, String)>,
    pub pl_del_btn: Rect,
    pub pl_play_btn: Rect,
    pub pl_save_mix_btn: Rect,
    pub pl_clear_mix_btn: Rect,
    pub pl_more_mix_btn: Rect,
    pub pl_ctx_rows: Vec<Rect>,
    pub pl_modal_rows: Vec<(Rect, String)>,
    pub banned_unban_rows: Vec<(Rect, String)>,
    pub settings_rows: Vec<(Rect, usize)>,
}

pub struct RenderState<'a> {
    pub screen: ScreenMode,
    pub home_tab: HomeTab,
    pub side_mode: SideMode,
    pub accent: (u8, u8, u8),
    pub search_input: &'a str,
    pub search_focused: bool,
    pub search_results: &'a [Track],
    pub recents: &'a [Track],
    pub replayed: &'a [Track],
    pub regulars: &'a [Track],
    pub liked: &'a [Track],
    pub offline: &'a [Track],
    pub queue: &'a [Track],
    pub current: Option<&'a Track>,
    pub lrc: &'a [LrcLine],
    pub pinned_lyrics: &'a [PinnedLyric],
    pub brain_snap: &'a BrainSnapshot,
    pub recent_moments: &'a [MomentRow],
    pub paused: bool,
    pub pos_s: f64,
    pub dur_s: f64,
    pub volume: i64,
    pub session_plays: u64,
    pub queue_building: bool,
    pub jaddu_active: bool,
    pub active_vibe: &'a str,
    pub status_msg: &'a str,
    pub tick: u64,
    pub home_scroll: usize,
    pub queue_scroll: usize,
    pub queue_pos: usize,
    pub cross_vibe: bool,
    pub time_mode: &'a str,
    pub auto_download: bool,
    pub beat_analyzer: bool,
    pub artist_spacing: i64,
    pub ctx_open: bool,
    pub ctx_pos: (u16, u16),
    pub ctx_track: Option<&'a Track>,
    pub jaddu_menu_open: bool,
    pub jaddu_menu_pos: (u16, u16),
    pub hero_dismissed: bool,
    pub repeat_mode: RepeatMode,
    pub shuffle: bool,
    pub muted: bool,
    pub sleep_label: &'a str,
    pub protected_ids: &'a HashSet<String>,
    pub playlists: &'a [Playlist],
    pub selected_playlist: Option<&'a str>,
    pub playlist_tracks: &'a [Track],
    pub pl_modal_open: bool,
    pub pl_modal_creating: bool,
    pub pl_name_input: &'a str,
    pub sp_modal_open: bool,
    pub sp_url_input: &'a str,
    pub speed_preset: u8,
    pub session_mood: &'a str,
    pub offline_mode: bool,
    pub deep_audio_match: bool,
    pub crossfade_enabled: bool,
    pub jaadu_mix_progress: Option<(usize, usize, &'a str)>,
    pub hover_seek_s: Option<f64>,
    pub searching: bool,
    pub vol_popup_open: bool,
    pub lib_subtab: u8,
    pub jaadu_mix_msg: Option<&'a str>,
    pub gemini_key_set: bool,
    pub key_modal_open: bool,
    pub key_input: &'a str,
    pub lib_scroll: usize,
    pub settings_scroll: usize,
    pub jaadu_mix_size: i64,
    pub banned_tracks: &'a [Track],
    pub banned_modal_open: bool,
    pub pl_ctx_open: bool,
    pub pl_ctx_pos: (u16, u16),
    pub pl_ctx_name: &'a str,
    pub pl_confirm_del: Option<&'a str>,
    pub pl_modal_title: &'a str,
    pub dl_batch_status: Option<&'a str>,
    pub cover_proto: &'a mut Option<StatefulProtocol>,
    pub thumb_cache: &'a mut HashMap<String, StatefulProtocol>,
    pub visible_thumb_ids: &'a mut Vec<String>,
    pub hit: &'a mut UiHitMap,
}

fn spinner(tick: u64) -> &'static str {
    const FRAMES: [&str; 8] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧"];
    FRAMES[(tick as usize) % FRAMES.len()]
}

fn eq_bars(tick: u64, paused: bool) -> &'static str {
    if paused {
        return "▁▁▁";
    }
    const EQ: [&str; 6] = ["▁▄█", "▄█▂", "█▂▆", "▂▆▄", "▆▄█", "▄▂▅"];
    EQ[(tick as usize) % EQ.len()]
}

fn accent_col(rgb: (u8, u8, u8)) -> Color {
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

/// Subtle OLED breathing aura around the cover-art dominant accent color.
fn breathing_accent(rgb: (u8, u8, u8), tick: u64, paused: bool) -> Color {
    let mult = if paused {
        0.72
    } else {
        0.72 + 0.28 * ((tick as f64 * 0.14).sin() * 0.5 + 0.5)
    };
    Color::Rgb(
        ((rgb.0 as f64 * mult).clamp(40.0, 255.0)) as u8,
        ((rgb.1 as f64 * mult).clamp(40.0, 255.0)) as u8,
        ((rgb.2 as f64 * mult).clamp(40.0, 255.0)) as u8,
    )
}

fn wave_color(ratio: f64, accent: (u8, u8, u8)) -> Color {
    let stops = [
        (accent.0 as f64, accent.1 as f64, accent.2 as f64),
        (99.0, 102.0, 241.0),
        (168.0, 85.0, 247.0),
        (244.0, 114.0, 182.0),
    ];
    let p = ratio.clamp(0.0, 1.0) * (stops.len() - 1) as f64;
    let i = p.floor() as usize;
    let j = (i + 1).min(stops.len() - 1);
    let f = p - i as f64;
    Color::Rgb(
        (stops[i].0 + (stops[j].0 - stops[i].0) * f) as u8,
        (stops[i].1 + (stops[j].1 - stops[i].1) * f) as u8,
        (stops[i].2 + (stops[j].2 - stops[i].2) * f) as u8,
    )
}

fn swatch_color(seed: &str) -> Color {
    let mut h: u64 = 5381;
    for b in seed.bytes() {
        h = h.wrapping_mul(33).wrapping_add(b as u64);
    }
    let palette = [EMERALD, VIOLET, CYAN, ROSE, Color::Rgb(245, 158, 11)];
    palette[(h as usize) % palette.len()]
}

fn fmt_time(sec: f64) -> String {
    let s = sec.max(0.0) as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn trunc(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else if max_chars > 1 {
        let mut out: String = s.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    } else {
        String::new()
    }
}

fn render_waveform(
    f: &mut Frame<'_>,
    area: Rect,
    pos_s: f64,
    dur_s: f64,
    tick: u64,
    paused: bool,
    accent: (u8, u8, u8),
) {
    let w = area.width as usize;
    if w == 0 {
        return;
    }
    let prog = if dur_s > 0.0 {
        (pos_s / dur_s).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let head = (prog * w as f64) as usize;
    let blocks = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let mut spans = Vec::with_capacity(w);
    for i in 0..w {
        if i <= head && prog > 0.0 {
            let phase = if paused { 0.0 } else { tick as f64 * 0.35 };
            let amp = ((i as f64 * 0.42 + phase).sin() * 0.5 + 0.5) * 0.85 + 0.15;
            let bi = ((amp * (blocks.len() - 1) as f64).round() as usize).min(blocks.len() - 1);
            let col = wave_color(i as f64 / w.max(1) as f64, accent);
            spans.push(Span::styled(blocks[bi].to_string(), Style::default().fg(col)));
        } else {
            spans.push(Span::styled("─", Style::default().fg(BORDER)));
        }
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_save_btn(f: &mut Frame<'_>, area: Rect, current: Option<&Track>) {
    let is_off = current.map(|t| t.is_offline()).unwrap_or(false);
    let (label, style) = if is_off {
        (" ✓ Offline ", Style::default().fg(BG).bg(EMERALD).add_modifier(Modifier::BOLD))
    } else {
        (" ↓ Download ", Style::default().fg(TEXT).bg(BORDER).add_modifier(Modifier::BOLD))
    };
    f.render_widget(Paragraph::new(label).alignment(Alignment::Center).style(style), area);
}

pub fn render(f: &mut Frame<'_>, st: &mut RenderState<'_>) {
    *st.hit = UiHitMap::default();
    st.visible_thumb_ids.clear();
    let area = f.area();
    f.render_widget(Block::default().style(Style::default().bg(BG)), area);

    match st.screen {
        ScreenMode::Home => render_home(f, area, st),
        ScreenMode::Player => render_player(f, area, st),
        ScreenMode::Focus => render_focus(f, area, st),
    }

    if st.ctx_open {
        render_ctx_menu(f, area, st);
    }
    if st.jaddu_menu_open {
        render_jaddu_menu(f, area, st);
    }
    if st.vol_popup_open {
        let acc = accent_col(st.accent);
        let pw = 22u16;
        let ph = 5u16;
        let vx = st.hit.btn_vol.x.saturating_sub(pw.saturating_sub(st.hit.btn_vol.width)).max(area.x + 1);
        let vy = st.hit.btn_vol.y.saturating_sub(ph + 1).max(area.y + 1);
        let vrect = Rect::new(vx, vy, pw, ph);
        f.render_widget(Clear, vrect);
        let vblk = Block::default()
            .title(" VOL (scroll) ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(acc))
            .style(Style::default().bg(PANEL));
        let vi = vblk.inner(vrect);
        f.render_widget(vblk, vrect);
        let eff = if st.muted { 0 } else { st.volume.clamp(0, 150) };
        let bar_w = vi.width.saturating_sub(2) as usize;
        let filled = ((eff as usize) * bar_w) / 150;
        let bar: String = (0..bar_w).map(|k| if k < filled { '█' } else { '░' }).collect();
        let lbl = if eff == 0 { "MUTED (0%)".to_string() } else { format!("{eff}% / 150%") };
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(lbl, Style::default().fg(if eff == 0 { ROSE } else { TEXT }).add_modifier(Modifier::BOLD))).alignment(Alignment::Center),
                Line::from(Span::styled(bar, Style::default().fg(if eff == 0 { MUTED } else { acc }))).alignment(Alignment::Center),
                Line::from(Span::styled("↑/↓ · m=Mute · Esc", Style::default().fg(MUTED))).alignment(Alignment::Center),
            ]),
            vi,
        );
    }
    if st.pl_modal_open {
        render_playlist_modal(f, area, st);
    }
    if st.key_modal_open {
        let w = 52u16.min(area.width.saturating_sub(4));
        let h = 7u16;
        let x = area.x + area.width.saturating_sub(w) / 2;
        let y = area.y + area.height.saturating_sub(h) / 2;
        let r = Rect::new(x, y, w, h);
        f.render_widget(Clear, r);
        let blk = Block::default()
            .title(" Gemini API Key (Enter save · Esc cancel) ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(accent_col(st.accent)))
            .style(Style::default().bg(PANEL));
        let inner = blk.inner(r);
        f.render_widget(blk, r);
        let masked: String = if st.key_input.is_empty() {
            "Paste key from aistudio.google.com…".to_string()
        } else {
            let vis = st.key_input.len().saturating_sub(6);
            format!("{}{}", "•".repeat(vis.min(28)), &st.key_input[vis..])
        };
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(masked, Style::default().fg(TEXT))),
                Line::from(Span::styled("Ladder: gemini-4-hydrogen → 3.5-flash-lite → 3.8-flash", Style::default().fg(MUTED))),
            ]),
            inner,
        );
    }
    if st.sp_modal_open {
        render_spotify_modal(f, area, st);
    }
    if st.banned_modal_open {
        let w = 64u16.min(area.width.saturating_sub(4));
        let h = 18u16.min(area.height.saturating_sub(4));
        let x = area.x + area.width.saturating_sub(w) / 2;
        let y = area.y + area.height.saturating_sub(h) / 2;
        let r = Rect::new(x, y, w, h);
        f.render_widget(Clear, r);
        let blk = Block::default()
            .title(format!(" Banned Songs ({}) · click Unban or Esc ", st.banned_tracks.len()))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(ROSE))
            .style(Style::default().bg(PANEL));
        let inner = blk.inner(r);
        f.render_widget(blk, r);
        if st.banned_tracks.is_empty() {
            f.render_widget(
                Paragraph::new(" No banned tracks right now.").style(Style::default().fg(MUTED)),
                Rect::new(inner.x + 1, inner.y + 1, inner.width.saturating_sub(2), 1),
            );
        } else {
            for (i, t) in st.banned_tracks.iter().enumerate() {
                let ry = inner.y + i as u16;
                if ry >= inner.y + inner.height {
                    break;
                }
                let btn_w = 9u16;
                let txt_w = inner.width.saturating_sub(btn_w + 2);
                let label = trunc(&format!(" {} · {}", t.title, t.artist), txt_w as usize);
                f.render_widget(
                    Paragraph::new(label).style(Style::default().fg(TEXT)),
                    Rect::new(inner.x, ry, txt_w, 1),
                );
                let br = Rect::new(inner.x + inner.width.saturating_sub(btn_w), ry, btn_w, 1);
                st.hit.banned_unban_rows.push((br, t.track_id.clone()));
                f.render_widget(
                    Paragraph::new(" Unban ")
                        .alignment(Alignment::Center)
                        .style(Style::default().fg(BG).bg(EMERALD).add_modifier(Modifier::BOLD)),
                    br,
                );
            }
        }
    }
    if st.pl_ctx_open {
        let w = 24u16;
        let h = 5u16;
        let x = st.pl_ctx_pos.0.min(area.width.saturating_sub(w + 1));
        let y = st.pl_ctx_pos.1.min(area.height.saturating_sub(h + 1));
        let r = Rect::new(x, y, w, h);
        f.render_widget(Clear, r);
        let blk = Block::default()
            .title(trunc(&format!(" {} ", st.pl_ctx_name), (w.saturating_sub(4)) as usize))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(accent_col(st.accent)))
            .style(Style::default().bg(PANEL));
        let inner = blk.inner(r);
        f.render_widget(blk, r);
        let opts = [" Rename Playlist ", " Delete Playlist ", " Download All "];
        for (i, label) in opts.iter().enumerate() {
            let rr = Rect::new(inner.x, inner.y + i as u16, inner.width, 1);
            st.hit.pl_ctx_rows.push(rr);
            let fg = if i == 1 { ROSE } else if i == 2 { EMERALD } else { TEXT };
            f.render_widget(Paragraph::new(*label).style(Style::default().fg(fg)), rr);
        }
    }
    if let Some(dname) = st.pl_confirm_del {
        let w = 48u16.min(area.width.saturating_sub(4));
        let h = 5u16;
        let x = area.x + area.width.saturating_sub(w) / 2;
        let y = area.y + area.height.saturating_sub(h) / 2;
        let r = Rect::new(x, y, w, h);
        f.render_widget(Clear, r);
        let blk = Block::default()
            .title(" Confirm Delete ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(ROSE))
            .style(Style::default().bg(PANEL));
        let inner = blk.inner(r);
        f.render_widget(blk, r);
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(format!(" Delete '{dname}'?"), Style::default().fg(TEXT).add_modifier(Modifier::BOLD))),
                Line::from(Span::styled(" Enter = Delete  ·  Esc = Cancel", Style::default().fg(MUTED))),
            ]),
            inner,
        );
    }
}

fn render_home(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let acc = accent_col(st.accent);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // header + search + listening clock
            Constraint::Length(1), // nav tabs
            Constraint::Min(10),   // hero + vibe chips + recent/replayed + grid
            Constraint::Length(5), // persistent bottom mini player
        ])
        .split(area);

    // Header + search + Listening Clock
    let top = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(11), Constraint::Min(18), Constraint::Length(30)])
        .split(chunks[0]);

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("◆ ", Style::default().fg(breathing_accent(st.accent, st.tick, st.paused))),
            Span::styled("NOIR", Style::default().fg(TEXT).add_modifier(Modifier::BOLD)),
        ])),
        Rect::new(top[0].x + 1, top[0].y + 1, top[0].width.saturating_sub(1), 1),
    );

    let search_border = if st.search_focused { acc } else { BORDER };
    let search_txt = if st.search_input.is_empty() && !st.search_focused {
        " Search songs, artists…  (press / or click)"
    } else {
        st.search_input
    };
    let search_style = if st.search_input.is_empty() && !st.search_focused {
        Style::default().fg(MUTED)
    } else {
        Style::default().fg(TEXT)
    };
    st.hit.search_box = top[1];
    f.render_widget(
        Paragraph::new(search_txt).style(search_style).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(search_border))
                .style(Style::default().bg(PANEL)),
        ),
        top[1],
    );

    let bucket = match st.brain_snap.time_bucket.as_str() {
        "morning" => "Morning",
        "afternoon" => "Afternoon",
        "evening" => "Evening",
        _ => "Night",
    };
    let clock_txt = format!("{} · {} Session ", current_clock_ist(), bucket);
    let sess_txt = format!("{} played · {} ", st.session_plays, if st.jaddu_active { "✦ Jaddu" } else { "Queue" });
    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(clock_txt, Style::default().fg(acc).add_modifier(Modifier::BOLD))),
            Line::from(Span::styled(sess_txt, Style::default().fg(MUTED))),
        ])
        .alignment(Alignment::Right)
        .block(
            Block::default()
                .borders(Borders::TOP | Borders::BOTTOM | Borders::RIGHT)
                .border_style(Style::default().fg(BORDER))
                .style(Style::default().bg(PANEL)),
        ),
        top[2],
    );

    // Nav tabs: Home | Liked | Offline | Brain | Settings
    let nav_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(8),
            Constraint::Length(11),
            Constraint::Length(9),
            Constraint::Length(11),
            Constraint::Min(10),
        ])
        .split(chunks[1]);
    let tab_style = |active: bool| {
        if active {
            Style::default().fg(BG).bg(TEXT).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(MUTED).bg(BG)
        }
    };
    st.hit.nav_home = nav_cols[0];
    st.hit.nav_playlists = nav_cols[1];
    st.hit.nav_liked = Rect::default();
    st.hit.nav_offline = Rect::default();
    st.hit.nav_brain = nav_cols[2];
    st.hit.nav_settings = nav_cols[3];
    f.render_widget(Paragraph::new(" Home ").alignment(Alignment::Center).style(tab_style(st.home_tab == HomeTab::ForYou)), nav_cols[0]);
    f.render_widget(Paragraph::new(" Library ").alignment(Alignment::Center).style(tab_style(matches!(st.home_tab, HomeTab::Playlists | HomeTab::Liked | HomeTab::Offline))), nav_cols[1]);
    f.render_widget(Paragraph::new(" Brain ").alignment(Alignment::Center).style(tab_style(st.home_tab == HomeTab::Brain)), nav_cols[2]);
    f.render_widget(Paragraph::new(" Settings ").alignment(Alignment::Center).style(tab_style(st.home_tab == HomeTab::Settings)), nav_cols[3]);

    let mut tags: Vec<String> = Vec::new();
    if st.offline_mode { tags.push("Offline".into()); }
    if !st.session_mood.is_empty() && st.session_mood != "Auto" { tags.push(st.session_mood.to_string()); }
    if !st.sleep_label.is_empty() { tags.push(st.sleep_label.to_string()); }
    let status = if st.queue_building {
        format!("{} Syncing… ", spinner(st.tick))
    } else if !tags.is_empty() {
        format!("{} ", tags.join(" · "))
    } else {
        String::new()
    };
    f.render_widget(
        Paragraph::new(status)
            .alignment(Alignment::Right)
            .style(Style::default().fg(if st.queue_building { acc } else { MUTED })),
        nav_cols[4],
    );

    // Main stage
    st.hit.list_area = chunks[2];
    match st.home_tab {
        HomeTab::Settings => render_settings(f, chunks[2], st),
        HomeTab::Brain => render_brain(f, chunks[2], st),
        HomeTab::Playlists => render_playlists(f, chunks[2], st),
        HomeTab::ForYou => {
            let cur_id = st.current.map(|t| t.track_id.as_str()).unwrap_or("").to_string();
            let show_hero = chunks[2].height >= 20 && !st.hero_dismissed;
            if show_hero {
                let has_replay = !st.replayed.is_empty();
                let strip_h = if has_replay { 4 } else { 4 };
                let parts = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([
                        Constraint::Length(5),       // Clean Hero Banner (no duplicate waveform)
                        Constraint::Length(strip_h), // RECENT (4) or REPLAYED strip
                        Constraint::Min(8),          // 4-col Sixel album grid
                    ])
                    .split(chunks[2]);
                render_hero_banner(f, parts[0], st);
                if has_replay && (st.tick / 40) % 2 == 1 {
                    render_compact_strip(
                        f,
                        parts[1],
                        " BECAUSE YOU REPLAYED ",
                        st.replayed,
                        &cur_id,
                        st.accent,
                        &mut st.hit.replay_cards,
                    );
                } else if !st.recents.is_empty() {
                    render_compact_strip(
                        f,
                        parts[1],
                        " RECENT ",
                        st.recents,
                        &cur_id,
                        st.accent,
                        &mut st.hit.recent_cards,
                    );
                } else if has_replay {
                    render_compact_strip(
                        f,
                        parts[1],
                        " BECAUSE YOU REPLAYED ",
                        st.replayed,
                        &cur_id,
                        st.accent,
                        &mut st.hit.replay_cards,
                    );
                }
                render_album_grid(
                    f,
                    parts[2],
                    " FOR YOU ",
                    st.regulars,
                    &cur_id,
                    st.accent,
                    st.tick,
                    st.paused,
                    st.home_scroll,
                    st.thumb_cache,
                    st.visible_thumb_ids,
                    &mut st.hit.grid_cards,
                );
            } else {
                render_album_grid(
                    f,
                    chunks[2],
                    " FOR YOU ",
                    st.regulars,
                    &cur_id,
                    st.accent,
                    st.tick,
                    st.paused,
                    st.home_scroll,
                    st.thumb_cache,
                    st.visible_thumb_ids,
                    &mut st.hit.grid_cards,
                );
            }
        }
        HomeTab::Liked | HomeTab::Offline | HomeTab::Search => {
            let (title, tracks): (&str, &[Track]) = match st.home_tab {
                HomeTab::Liked => (" LIKED SONGS ", st.liked),
                HomeTab::Offline => (" OFFLINE ", st.offline),
                HomeTab::Search => (" SEARCH RESULTS ", st.search_results),
                _ => ("", &[]),
            };
            let cur_id = st.current.map(|t| t.track_id.as_str()).unwrap_or("").to_string();
            render_album_grid(
                f,
                chunks[2],
                title,
                tracks,
                &cur_id,
                st.accent,
                st.tick,
                st.paused,
                st.home_scroll,
                st.thumb_cache,
                st.visible_thumb_ids,
                &mut st.hit.grid_cards,
            );
        }
    }

    render_mini_player(f, chunks[3], st);
}

fn render_hero_banner(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let bcol = breathing_accent(st.accent, st.tick, st.paused);
    let acc = accent_col(st.accent);
    st.hit.hero_area = area;
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(bcol))
        .style(Style::default().bg(PANEL));
    let inner = blk.inner(area);
    f.render_widget(blk, area);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(10), // mini Sixel cover
            Constraint::Min(20),    // info + pinned lyric + waveform
            Constraint::Length(24), // Resume + Jaddu buttons
        ])
        .split(inner);

    let hero_track = st.current.or_else(|| st.recents.first());
    if let Some(proto) = st.cover_proto.as_mut().filter(|_| st.current.is_some()) {
        f.render_stateful_widget(StatefulImage::new(), cols[0], proto);
    } else if let Some(ht) = hero_track {
        if let Some(tp) = st.thumb_cache.get_mut(&ht.track_id) {
            f.render_stateful_widget(StatefulImage::new(), cols[0], tp);
        } else {
            f.render_widget(
                Paragraph::new("\n◆")
                    .alignment(Alignment::Center)
                    .style(Style::default().fg(acc)),
                cols[0],
            );
        }
    } else {
        f.render_widget(
            Paragraph::new("\n◆")
                .alignment(Alignment::Center)
                .style(Style::default().fg(acc)),
            cols[0],
        );
    }

    let info = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(cols[1]);

    let max_c = cols[1].width.saturating_sub(2) as usize;
    let mood_tag = {
        let m = st.brain_snap.top_mood.to_uppercase();
        if st.brain_snap.avg_bpm > 10.0 {
            format!("{} · {:.0} BPM", m, st.brain_snap.avg_bpm)
        } else {
            m
        }
    };
    let head = if st.current.is_some() {
        format!(" {} NOW PLAYING · {} ", eq_bars(st.tick, st.paused), mood_tag)
    } else {
        format!(" JUMP BACK IN · {} ", mood_tag)
    };
    f.render_widget(Paragraph::new(head).style(Style::default().fg(acc)), info[0]);

    if let Some(t) = hero_track {
        f.render_widget(
            Paragraph::new(trunc(&format!(" {}  —  {}", t.title, t.artist), max_c))
                .style(Style::default().fg(TEXT).add_modifier(Modifier::BOLD)),
            info[1],
        );
    } else {
        f.render_widget(
            Paragraph::new(" Search a song or click a vibe chip below")
                .style(Style::default().fg(MUTED)),
            info[1],
        );
    }

    // Rotating pinned favorite lyric line (personal diary touch!)
    if !st.pinned_lyrics.is_empty() {
        let idx = ((st.tick / 32) as usize) % st.pinned_lyrics.len();
        let pin = &st.pinned_lyrics[idx];
        let q = trunc(&format!(" “{}”  — {}", pin.text, pin.title), max_c);
        f.render_widget(Paragraph::new(q).style(Style::default().fg(MUTED)), info[2]);
    } else {
        let hint = if st.current.is_some() {
            " Tip: Click any line in Lyrics tab to pin it here"
        } else {
            " Pure OLED · Zero ads · Local taste memory"
        };
        f.render_widget(Paragraph::new(trunc(hint, max_c)).style(Style::default().fg(MUTED)), info[2]);
    }

    // Small top EQ bar only — no duplicate seekbar animation on Hero Banner

    // Right action buttons: [ Play/Resume ] and [ × Dismiss ] (clean, no Jaddu here)
    let btns = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1), Constraint::Length(1), Constraint::Min(0)])
        .split(cols[2]);
    let r_lbl = if st.current.is_some() {
        if st.paused { "  ▶ Resume  " } else { "  ❚❚ Pause  " }
    } else {
        "  ▶ Play  "
    };
    st.hit.hero_play = Rect::new(btns[0].x + 1, btns[0].y, btns[0].width.saturating_sub(2), 1);
    st.hit.hero_dismiss = Rect::new(btns[2].x + 1, btns[2].y, btns[2].width.saturating_sub(2), 1);
    f.render_widget(
        Paragraph::new(r_lbl)
            .alignment(Alignment::Center)
            .style(Style::default().fg(BG).bg(TEXT).add_modifier(Modifier::BOLD)),
        st.hit.hero_play,
    );
    f.render_widget(
        Paragraph::new("  × Dismiss  ")
            .alignment(Alignment::Center)
            .style(Style::default().fg(MUTED).bg(BG)),
        st.hit.hero_dismiss,
    );
}

#[allow(dead_code)]
fn render_vibe_chips(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let acc = accent_col(st.accent);
    let mut x = area.x + 1;
    for (i, label) in VIBE_CHIPS.iter().enumerate() {
        let w = (label.chars().count() as u16) + 2;
        if x + w > area.x + area.width {
            break;
        }
        let rect = Rect::new(x, area.y, w, 1);
        let active = st.active_vibe == *label || (i == 0 && st.jaddu_active && st.active_vibe.is_empty());
        let style = if active {
            Style::default().fg(BG).bg(acc).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(if i == 0 { acc } else { TEXT }).bg(PANEL)
        };
        f.render_widget(Paragraph::new(format!(" {label} ")).style(style), rect);
        st.hit.vibe_chips.push((rect, i));
        x += w + 1;
    }
}

fn render_compact_strip(
    f: &mut Frame<'_>,
    area: Rect,
    title: &str,
    tracks: &[Track],
    cur_id: &str,
    accent: (u8, u8, u8),
    out_cards: &mut Vec<(Rect, usize)>,
) {
    let acc = accent_col(accent);
    let blk = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(BG));
    let inner = blk.inner(area);
    f.render_widget(blk, area);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
        ])
        .split(inner);

    for (i, cell) in cols.iter().enumerate() {
        let Some(t) = tracks.get(i) else {
            continue;
        };
        out_cards.push((*cell, i));
        let is_cur = !cur_id.is_empty() && t.track_id == cur_id;
        let bg = if is_cur { ACTIVE_ROW } else { PANEL };
        let dot_col = if is_cur { acc } else { swatch_color(&t.track_id) };
        let max_c = cell.width.saturating_sub(4) as usize;
        let lines = vec![
            Line::from(vec![
                Span::styled("● ", Style::default().fg(dot_col)),
                Span::styled(
                    trunc(&t.title, max_c),
                    Style::default()
                        .fg(if is_cur { acc } else { TEXT })
                        .add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(Span::styled(
                format!("  {}", trunc(&t.artist, max_c)),
                Style::default().fg(MUTED),
            )),
        ];
        let pad = Rect::new(cell.x, cell.y, cell.width.saturating_sub(1), cell.height);
        f.render_widget(Paragraph::new(lines).style(Style::default().bg(bg)), pad);
    }
}

fn render_settings(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let acc = accent_col(st.accent);
    st.hit.list_area = area;
    st.hit.list_row_height = 2;
    let blk = Block::default()
        .title(" SETTINGS · click or scroll (↑/↓) ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(BG));
    let inner = blk.inner(area);
    f.render_widget(blk, area);
    let spacing_txt = format!("{} songs", st.artist_spacing);
    let mix_sz_txt = format!("{} songs", st.jaadu_mix_size);
    let banned_txt = format!("{} tracks (click to view/unban)", st.banned_tracks.len());
    let speed_lbl = match st.speed_preset {
        1 => "Slowed + Reverb (0.85x)",
        2 => "Sped Up (1.15x)",
        _ => "Normal (1.0x)",
    };
    let mood_lbl = if st.session_mood.is_empty() { "Auto" } else { st.session_mood };
    let gem_lbl = if st.gemini_key_set { "Connected (tool-calling + ladder)" } else { "Not set (click to add)" };
    let items: [(&str, &str); 14] = [
        ("Cross-Vibe Shuffle", if st.cross_vibe { "ON (60% Discovery)" } else { "OFF (50/50 Mix)" }),
        ("Time Mode", st.time_mode),
        ("Auto Download", if st.auto_download { "ON" } else { "OFF" }),
        ("Artist Spacing", &spacing_txt),
        ("Beat Analyzer (ffmpeg)", if st.beat_analyzer { "ON (~240 KB RAM, 0 disk)" } else { "OFF" }),
        ("Offline-Only Mode", if st.offline_mode { "ON (Local downloads/ only)" } else { "OFF" }),
        ("Smooth Crossfade (3s)", if st.crossfade_enabled { "ON" } else { "OFF" }),
        ("Speed / Reverb Preset", speed_lbl),
        ("Session Mood Override", mood_lbl),
        ("Jaadu Mix Size", &mix_sz_txt),
        ("Banned Songs", &banned_txt),
        ("Clear Skip Fatigue", "Reset now"),
        ("Reset Artist Penalties", "Forgive skipped artists"),
        ("Gemini API Key (Mix)", gem_lbl),
    ];
    let vis_rows = (inner.height.saturating_sub(1) / 2) as usize;
    let max_scroll = items.len().saturating_sub(vis_rows.max(1));
    let scroll = st.settings_scroll.min(max_scroll);
    for (vi, (k, v)) in items.iter().skip(scroll).enumerate() {
        let y = inner.y + (vi as u16 * 2) + 1;
        if y >= inner.y + inner.height {
            break;
        }
        let rr = Rect::new(inner.x, y, inner.width.saturating_sub(1), 1);
        st.hit.settings_rows.push((rr, scroll + vi));
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("  {k:<24}"), Style::default().fg(TEXT).add_modifier(Modifier::BOLD)),
                Span::styled((*v).to_string(), Style::default().fg(acc)),
            ])),
            rr,
        );
    }
    if max_scroll > 0 && inner.height > 2 {
        let bar_h = inner.height.saturating_sub(1);
        let thumb_y = inner.y + 1 + ((scroll as f64 / max_scroll as f64) * bar_h.saturating_sub(1) as f64).round() as u16;
        let sx = inner.x + inner.width.saturating_sub(1);
        for ry in (inner.y + 1)..(inner.y + inner.height) {
            let ch = if ry == thumb_y { "█" } else { "│" };
            let col = if ry == thumb_y { acc } else { BORDER };
            f.render_widget(Paragraph::new(ch).style(Style::default().fg(col)), Rect::new(sx, ry, 1, 1));
        }
    }
}

fn render_brain(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let acc = accent_col(st.accent);
    let snap = st.brain_snap;
    let blk = Block::default()
        .title(" JADDU BRAIN · live 25-min mood & taste memory ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(acc))
        .style(Style::default().bg(BG));
    let inner = blk.inner(area);
    f.render_widget(blk, area);

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(6),
            Constraint::Length(3),
        ])
        .split(inner);

    let kpis = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
        ])
        .split(sections[0]);

    let bpm_txt = if snap.avg_bpm > 10.0 {
        format!("{:.0} BPM", snap.avg_bpm)
    } else {
        "learning…".to_string()
    };
    let beat_sub = if snap.avg_bpm > 10.0 {
        format!("E:{:.0}%  B:{:.0}%", snap.avg_energy * 100.0, snap.avg_bass * 100.0)
    } else {
        "ffmpeg beat pipe".to_string()
    };
    let cards = [
        ("TIME BUCKET", snap.time_bucket.to_uppercase(), format!("{} tracked songs", snap.tracked_songs)),
        ("LIVE MOOD", snap.top_mood.to_uppercase(), format!("Script: {}", snap.top_script)),
        ("BEAT TARGET", bpm_txt, beat_sub),
        ("FOOTPRINTS", format!("{} events", snap.recent_moments_count), "25m half-life decay".to_string()),
    ];
    for (i, (label, val, sub)) in cards.iter().enumerate() {
        let cb = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER))
            .style(Style::default().bg(PANEL));
        let ci = cb.inner(kpis[i]);
        f.render_widget(cb, kpis[i]);
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(format!(" {label}"), Style::default().fg(MUTED))),
                Line::from(Span::styled(format!(" {val}"), Style::default().fg(acc).add_modifier(Modifier::BOLD))),
                Line::from(Span::styled(format!(" {sub}"), Style::default().fg(TEXT))),
            ]),
            ci,
        );
    }

    let mid = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(sections[1]);

    let art_blk = Block::default()
        .title(" TOP LEARNED ARTISTS ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(PANEL));
    let ai = art_blk.inner(mid[0]);
    f.render_widget(art_blk, mid[0]);

    let mut alines = Vec::new();
    alines.push(Line::from(Span::styled(
        "  ARTIST                     SCORE   PLAYS  SKIP%",
        Style::default().fg(MUTED),
    )));
    if snap.top_artists.is_empty() {
        alines.push(Line::from(Span::styled(
            "  Play & skip songs so Jaddu learns your taste…",
            Style::default().fg(MUTED),
        )));
    } else {
        let max_rows = ai.height.saturating_sub(1) as usize;
        for a in snap.top_artists.iter().take(max_rows) {
            let name = trunc(&a.artist, 25);
            let sc_col = if a.score >= 0.0 { EMERALD } else { ROSE };
            alines.push(Line::from(vec![
                Span::styled(format!("  {name:<26}"), Style::default().fg(TEXT)),
                Span::styled(format!("{:>6.1}", a.score), Style::default().fg(sc_col).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{:>7}", a.plays), Style::default().fg(TEXT)),
                Span::styled(format!("{:>6.0}%", a.skip_rate), Style::default().fg(if a.skip_rate > 40.0 { ROSE } else { MUTED })),
            ]));
        }
    }
    f.render_widget(Paragraph::new(alines), ai);

    let mom_blk = Block::default()
        .title(" RECENT FOOTPRINTS ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(PANEL));
    let mi = mom_blk.inner(mid[1]);
    f.render_widget(mom_blk, mid[1]);
    let mut mlines = Vec::new();
    if st.recent_moments.is_empty() {
        mlines.push(Line::from(Span::styled("  No footprints yet", Style::default().fg(MUTED))));
    } else {
        let max_rows = mi.height as usize;
        for m in st.recent_moments.iter().take(max_rows) {
            let ev_col = match m.event_type.as_str() {
                "seek_back" | "replay" => acc,
                "complete" => EMERALD,
                "skip_early" => ROSE,
                _ => MUTED,
            };
            let tid = trunc(m.track_id.trim_start_matches("yt:"), 11);
            mlines.push(Line::from(vec![
                Span::styled(format!("  {:<12}", m.event_type), Style::default().fg(ev_col)),
                Span::styled(format!("{:<12}", tid), Style::default().fg(TEXT)),
                Span::styled(m.time_bucket.clone(), Style::default().fg(MUTED)),
            ]));
        }
    }
    f.render_widget(Paragraph::new(mlines), mi);

    let btns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Ratio(1, 3),
            Constraint::Ratio(1, 3),
            Constraint::Ratio(1, 3),
        ])
        .split(sections[2]);
    let beat_lbl = if st.beat_analyzer {
        " Beat Analyzer: ON "
    } else {
        " Beat Analyzer: OFF "
    };
    let action_defs = [
        (beat_lbl, if st.beat_analyzer { acc } else { MUTED }),
        (" Clear Skip Fatigue ", TEXT),
        (" Reset Artist Penalties ", ROSE),
    ];
    for (i, (label, col)) in action_defs.iter().enumerate() {
        let b = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(BORDER))
            .style(Style::default().bg(PANEL));
        let bi = b.inner(btns[i]);
        f.render_widget(b, btns[i]);
        f.render_widget(
            Paragraph::new(*label)
                .alignment(Alignment::Center)
                .style(Style::default().fg(*col).add_modifier(Modifier::BOLD)),
            bi,
        );
        st.hit.brain_actions.push(btns[i]);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_album_grid(
    f: &mut Frame<'_>,
    area: Rect,
    title: &str,
    tracks: &[Track],
    cur_id: &str,
    accent: (u8, u8, u8),
    tick: u64,
    paused: bool,
    scroll_rows: usize,
    thumb_cache: &mut HashMap<String, StatefulProtocol>,
    visible_thumb_ids: &mut Vec<String>,
    grid_cards: &mut Vec<(Rect, usize)>,
) {
    let acc = accent_col(accent);
    let bcol = breathing_accent(accent, tick, paused);
    let blk = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(BG));
    let inner = blk.inner(area);
    f.render_widget(blk, area);

    if tracks.is_empty() {
        f.render_widget(
            Paragraph::new("  Nothing here yet — press / to search a song")
                .style(Style::default().fg(MUTED)),
            Rect::new(inner.x, inner.y + 1, inner.width, 1),
        );
        return;
    }

    let cols_per_row: usize = 4;
    let card_h: u16 = if inner.height >= 20 { 10 } else { 8 };
    let vis_rows = (inner.height / card_h).max(1) as usize;
    let col_constraints = [
        Constraint::Percentage(25),
        Constraint::Percentage(25),
        Constraint::Percentage(25),
        Constraint::Percentage(25),
    ];

    for r in 0..vis_rows {
        let y = inner.y + (r as u16 * card_h);
        if y + card_h > inner.y + inner.height {
            break;
        }
        let row_rect = Rect::new(inner.x, y, inner.width, card_h);
        let row_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(col_constraints)
            .split(row_rect);

        for (c, cell) in row_cols.iter().enumerate() {
            let idx = (scroll_rows + r) * cols_per_row + c;
            let Some(t) = tracks.get(idx) else {
                continue;
            };
            visible_thumb_ids.push(t.track_id.clone());
            grid_cards.push((*cell, idx));

            let is_cur = !cur_id.is_empty() && t.track_id == cur_id;
            let card = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(if is_cur { bcol } else { BORDER }))
                .style(Style::default().bg(if is_cur { ACTIVE_ROW } else { PANEL }));
            let ci = card.inner(*cell);
            f.render_widget(card, *cell);

            let parts = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Min(3),
                    Constraint::Length(1),
                    Constraint::Length(1),
                ])
                .split(ci);

            if let Some(proto) = thumb_cache.get_mut(&t.track_id) {
                f.render_stateful_widget(StatefulImage::new(), parts[0], proto);
            } else {
                let sw = swatch_color(&t.track_id);
                let initials: String = t
                    .title
                    .split_whitespace()
                    .take(2)
                    .filter_map(|w| w.chars().next())
                    .collect::<String>()
                    .to_uppercase();
                f.render_widget(
                    Paragraph::new(format!("\n{initials}"))
                        .alignment(Alignment::Center)
                        .style(Style::default().fg(sw).add_modifier(Modifier::BOLD)),
                    parts[0],
                );
            }

            let max_c = parts[1].width as usize;
            let mut badges = String::new();
            if is_cur {
                badges.push(' ');
                badges.push_str(eq_bars(tick, paused));
            }
            if t.is_liked {
                badges.push_str(" ♥");
            }
            if t.is_offline() {
                badges.push_str(" ↓");
            }
            f.render_widget(
                Paragraph::new(trunc(&format!("{}{}", t.title, badges), max_c))
                    .style(Style::default().fg(if is_cur { acc } else { TEXT }).add_modifier(Modifier::BOLD)),
                parts[1],
            );
            f.render_widget(
                Paragraph::new(trunc(&t.artist, max_c))
                    .style(Style::default().fg(MUTED)),
                parts[2],
            );
        }
    }
}

fn render_mini_player(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let acc = accent_col(st.accent);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(PANEL));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(inner);

    let top = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(18), Constraint::Length(36)])
        .split(rows[0]);

    st.hit.btn_expand = top[0];
    let label = match st.current {
        Some(t) => format!(
            "  {} {}  ·  {}",
            eq_bars(st.tick, st.paused),
            trunc(&t.title, 32),
            trunc(&t.artist, 18)
        ),
        None => "  NOIR — click a card or press / to search".to_string(),
    };
    f.render_widget(
        Paragraph::new(label).style(Style::default().fg(TEXT).add_modifier(Modifier::BOLD)),
        top[0],
    );

    let b = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(4),
            Constraint::Length(5),
            Constraint::Length(4),
            Constraint::Length(4),
            Constraint::Length(4),
            Constraint::Length(13),
        ])
        .split(top[1]);
    st.hit.btn_back = b[0];
    st.hit.btn_play = b[1];
    st.hit.btn_fwd = b[2];
    st.hit.btn_next = b[3];
    st.hit.btn_like = b[4];
    st.hit.btn_download = b[5];

    let play_icon = if st.paused { "  ▶  " } else { " ❚❚  " };
    let like_col = if st.current.map(|t| t.is_liked).unwrap_or(false) { ROSE } else { MUTED };
    f.render_widget(Paragraph::new(" ↺ ").style(Style::default().fg(TEXT)), b[0]);
    f.render_widget(Paragraph::new(play_icon).style(Style::default().fg(BG).bg(TEXT).add_modifier(Modifier::BOLD)), b[1]);
    f.render_widget(Paragraph::new(" ↻ ").style(Style::default().fg(TEXT)), b[2]);
    f.render_widget(Paragraph::new(" ►|").style(Style::default().fg(TEXT)), b[3]);
    f.render_widget(Paragraph::new(" ♥ ").style(Style::default().fg(like_col)), b[4]);
    render_save_btn(f, b[5], st.current);

    let bot = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(6),
            Constraint::Min(10),
            Constraint::Length(6),
        ])
        .split(rows[1]);
    f.render_widget(Paragraph::new(format!(" {}", fmt_time(st.pos_s))).style(Style::default().fg(acc)), bot[0]);
    st.hit.seek_bar = Rect::new(bot[1].x, bot[1].y, bot[1].width, 2);
    render_waveform(f, bot[1], st.pos_s, st.dur_s, st.tick, st.paused, st.accent);
    f.render_widget(
        Paragraph::new(format!("{} ", fmt_time(st.dur_s)))
            .alignment(Alignment::Right)
            .style(Style::default().fg(MUTED)),
        bot[2],
    );
}


fn render_tui_home_dashboard(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>, cur_id: &str) {
    let acc = accent_col(st.accent);
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(44), Constraint::Percentage(56)])
        .split(area);

    // LEFT: Time-Slot Pulse + 01..06 Recent Ledger
    let lrows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(5), Constraint::Min(6)])
        .split(cols[0]);

    let pulse_blk = Block::default()
        .title(" SESSION PULSE ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(BG));
    let pi = pulse_blk.inner(lrows[0]);
    f.render_widget(pulse_blk, lrows[0]);
    let slot_lbl = match st.brain_snap.time_bucket.as_str() {
        "morning" => "☀ Morning",
        "afternoon" => "☼ Afternoon",
        "evening" => "◐ Evening",
        _ => "☾ Night",
    };
    let bpm_txt = if st.brain_snap.avg_bpm > 0.0 {
        format!("{:.0} BPM", st.brain_snap.avg_bpm)
    } else {
        "learning".to_string()
    };
    let mood_txt = if st.brain_snap.top_mood.is_empty() || st.brain_snap.top_mood == "neutral" {
        "mixed".to_string()
    } else {
        st.brain_snap.top_mood.clone()
    };
    f.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled(format!(" {slot_lbl:<14}"), Style::default().fg(acc).add_modifier(Modifier::BOLD)),
                Span::styled(crate::db::current_clock_ist(), Style::default().fg(MUTED)),
            ]),
            Line::from(vec![
                Span::styled(" Mood: ", Style::default().fg(MUTED)),
                Span::styled(format!("{mood_txt:<10}"), Style::default().fg(TEXT).add_modifier(Modifier::BOLD)),
                Span::styled(format!("Tempo: {bpm_txt}"), Style::default().fg(MUTED)),
            ]),
            Line::from(Span::styled(
                format!(" {} tracks played this session", st.session_plays),
                Style::default().fg(MUTED),
            )),
        ]),
        pi,
    );

    let rec_blk = Block::default()
        .title(" RECENT LEDGER ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(BG));
    let ri = rec_blk.inner(lrows[1]);
    f.render_widget(rec_blk, lrows[1]);
    st.hit.recent_cards.clear();
    let rec_src = if !st.recents.is_empty() { st.recents } else { st.replayed };
    for (i, t) in rec_src.iter().take((ri.height / 2) as usize).enumerate() {
        let ry = ri.y + (i as u16 * 2);
        let row_rect = Rect::new(ri.x, ry, ri.width, 2);
        st.hit.recent_cards.push((row_rect, i));
        let active = t.track_id == cur_id;
        let max_c = ri.width.saturating_sub(12) as usize;
        let idx_col = if active { acc } else { MUTED };
        f.render_widget(
            Paragraph::new(vec![
                Line::from(vec![
                    Span::styled(format!(" {:02} ", i + 1), Style::default().fg(idx_col)),
                    Span::styled(
                        trunc(&t.title, max_c),
                        Style::default().fg(if active { acc } else { TEXT }).add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(Span::styled(format!("    {}", trunc(&t.artist, max_c)), Style::default().fg(MUTED))),
            ]),
            row_rect,
        );
    }

    // RIGHT: TUI Directory Grid (2 columns, tabular durations, zero clutter)
    let p_blk = Block::default()
        .title(" DISCOVER & ROTATION ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(BG));
    let di = p_blk.inner(cols[1]);
    f.render_widget(p_blk, cols[1]);
    st.hit.grid_cards.clear();
    let per_col = (di.height / 2).max(1) as usize;
    let dcols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(di);
    for (idx, t) in st.regulars.iter().skip(st.home_scroll).take(per_col * 2).enumerate() {
        let col_i = if idx < per_col { 0 } else { 1 };
        let row_i = idx % per_col;
        let r = Rect::new(dcols[col_i].x, dcols[col_i].y + (row_i as u16 * 2), dcols[col_i].width, 2);
        st.hit.grid_cards.push((r, st.home_scroll + idx));
        let active = t.track_id == cur_id;
        let max_c = r.width.saturating_sub(9) as usize;
        let dur_s = (t.duration_ms / 1000) as f64;
        let bar = if active { "▍" } else { " " };
        f.render_widget(
            Paragraph::new(vec![
                Line::from(vec![
                    Span::styled(bar, Style::default().fg(acc)),
                    Span::styled(
                        format!(" {}", trunc(&t.title, max_c)),
                        Style::default().fg(if active { acc } else { TEXT }).add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(vec![
                    Span::styled(format!("  {}", trunc(&t.artist, max_c.saturating_sub(6))), Style::default().fg(MUTED)),
                    Span::styled(format!(" {}", fmt_time(dur_s)), Style::default().fg(BORDER)),
                ]),
            ]),
            r,
        );
    }
}

fn render_player(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let acc = accent_col(st.accent);
    let bcol = breathing_accent(st.accent, st.tick, st.paused);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(14),
            Constraint::Length(3),
        ])
        .split(area);

    let top = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(11), Constraint::Length(11), Constraint::Min(10)])
        .split(chunks[0]);
    st.hit.nav_home = top[0];
    st.hit.btn_focus = top[1];
    f.render_widget(
        Paragraph::new(" ‹ Home ").alignment(Alignment::Center).style(Style::default().fg(TEXT).bg(PANEL).add_modifier(Modifier::BOLD)),
        top[0],
    );
    f.render_widget(
        Paragraph::new(" Focus z ").alignment(Alignment::Center).style(Style::default().fg(MUTED).bg(BG)),
        top[1],
    );
    let slot_icon = match st.brain_snap.time_bucket.as_str() {
        "morning" => "☀ Morning",
        "afternoon" => "☼ Afternoon",
        "evening" => "◐ Evening",
        _ => "☾ Night",
    };
    let mut tags: Vec<String> = vec![format!("{} · {}", slot_icon, crate::db::current_clock_ist())];
    if st.offline_mode { tags.push("Offline".into()); }
    if !st.session_mood.is_empty() && st.session_mood != "Auto" { tags.push(st.session_mood.to_string()); }
    if st.speed_preset == 1 { tags.push("0.85x".into()); } else if st.speed_preset == 2 { tags.push("1.15x".into()); }
    if !st.sleep_label.is_empty() { tags.push(st.sleep_label.to_string()); }
    let status = if st.queue_building {
        format!("{} Syncing queue… ", spinner(st.tick))
    } else {
        format!("{} ", tags.join(" · "))
    };
    f.render_widget(
        Paragraph::new(status)
            .alignment(Alignment::Right)
            .style(Style::default().fg(if st.queue_building || st.jaddu_active { acc } else { MUTED })),
        top[2],
    );

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(42), Constraint::Min(30)])
        .split(chunks[1]);

    let card = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(bcol))
        .style(Style::default().bg(PANEL));
    let ci = card.inner(body[0]);
    f.render_widget(card, body[0]);

    let art_h = ci.height.saturating_sub(8).clamp(10, 20);
    let top_pad = ci.height.saturating_sub(art_h + 7) / 2;
    let left_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(top_pad),
            Constraint::Length(art_h),
            Constraint::Length(1),
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(ci);

    if let Some(proto) = st.cover_proto.as_mut() {
        let img_rect = Rect::new(
            left_rows[1].x + 2,
            left_rows[1].y,
            left_rows[1].width.saturating_sub(4),
            left_rows[1].height,
        );
        f.render_stateful_widget(StatefulImage::new(), img_rect, proto);
    } else {
        f.render_widget(
            Paragraph::new("\n\n◆\nNOIR")
                .alignment(Alignment::Center)
                .style(Style::default().fg(acc))
                .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(BORDER))),
            left_rows[1],
        );
    }

    if let Some(t) = st.current {
        let max_c = left_rows[3].width.saturating_sub(2) as usize;
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    trunc(&t.title, max_c),
                    Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    trunc(&t.artist, max_c),
                    Style::default().fg(MUTED),
                )),
            ])
            .alignment(Alignment::Center),
            left_rows[3],
        );
    }

    let tc = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Ratio(1, 5),
            Constraint::Ratio(1, 5),
            Constraint::Ratio(1, 5),
            Constraint::Ratio(1, 5),
            Constraint::Ratio(1, 5),
        ])
        .split(left_rows[5]);
    st.hit.btn_prev = tc[0];
    st.hit.btn_back = tc[1];
    st.hit.btn_play = tc[2];
    st.hit.btn_fwd = tc[3];
    st.hit.btn_next = tc[4];
    let p_txt = if st.paused { "  ▶  " } else { " ❚❚  " };
    f.render_widget(Paragraph::new(" |◄ ").alignment(Alignment::Center).style(Style::default().fg(TEXT)), tc[0]);
    f.render_widget(Paragraph::new(" ↺ ").alignment(Alignment::Center).style(Style::default().fg(TEXT)), tc[1]);
    f.render_widget(Paragraph::new(p_txt).alignment(Alignment::Center).style(Style::default().fg(BG).bg(TEXT).add_modifier(Modifier::BOLD)), tc[2]);
    f.render_widget(Paragraph::new(" ↻ ").alignment(Alignment::Center).style(Style::default().fg(TEXT)), tc[3]);
    f.render_widget(Paragraph::new(" ►| ").alignment(Alignment::Center).style(Style::default().fg(TEXT)), tc[4]);

    let sub = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(5),
            Constraint::Min(10),
            Constraint::Length(4),
            Constraint::Length(4),
            Constraint::Length(9),
        ])
        .split(left_rows[7]);
    st.hit.btn_like = sub[0];
    st.hit.btn_jaddu = sub[1];
    st.hit.btn_shuffle = sub[2];
    st.hit.btn_repeat = sub[3];
    st.hit.btn_vol = sub[4];
    let like_col = if st.current.map(|t| t.is_liked).unwrap_or(false) { ROSE } else { MUTED };
    f.render_widget(Paragraph::new("♥").alignment(Alignment::Center).style(Style::default().fg(like_col)), sub[0]);
    if st.queue_building {
        f.render_widget(
            Paragraph::new(format!(" {}… ", spinner(st.tick)))
                .alignment(Alignment::Center)
                .style(Style::default().fg(BG).bg(acc).add_modifier(Modifier::BOLD)),
            sub[1],
        );
    } else if st.jaddu_active {
        f.render_widget(
            Paragraph::new(" ✦ Jaddu ")
                .alignment(Alignment::Center)
                .style(Style::default().fg(BG).bg(acc).add_modifier(Modifier::BOLD)),
            sub[1],
        );
    } else {
        f.render_widget(
            Paragraph::new(" ✦ Jaddu ")
                .alignment(Alignment::Center)
                .style(Style::default().fg(acc)),
            sub[1],
        );
    }
    f.render_widget(
        Paragraph::new("⇄")
            .alignment(Alignment::Center)
            .style(Style::default().fg(if st.shuffle { acc } else { MUTED })),
        sub[2],
    );
    let rep_sym = match st.repeat_mode {
        RepeatMode::Off => "↻",
        RepeatMode::All => "↻",
        RepeatMode::One => "↻1",
    };
    f.render_widget(
        Paragraph::new(rep_sym)
            .alignment(Alignment::Center)
            .style(Style::default().fg(if st.repeat_mode != RepeatMode::Off { acc } else { MUTED })),
        sub[3],
    );
    let vol_txt = if st.muted { "Mute".to_string() } else { format!("{}%", st.volume) };
    f.render_widget(
        Paragraph::new(vol_txt)
            .alignment(Alignment::Center)
            .style(Style::default().fg(if st.muted { ROSE } else { MUTED })),
        sub[4],
    );

    let right_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(8)])
        .split(body[1]);
    let tabs = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(10), Constraint::Length(10), Constraint::Min(10)])
        .split(right_rows[0]);
    st.hit.side_tab_lyrics = tabs[0];
    st.hit.side_tab_queue = tabs[1];
    let l_style = if st.side_mode == SideMode::Lyrics {
        Style::default().fg(BG).bg(TEXT).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(MUTED).bg(PANEL)
    };
    let q_style = if st.side_mode == SideMode::Queue {
        Style::default().fg(BG).bg(TEXT).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(MUTED).bg(PANEL)
    };
    f.render_widget(Paragraph::new("  Lyrics  ").style(l_style), tabs[0]);
    f.render_widget(Paragraph::new("  Queue   ").style(q_style), tabs[1]);
    let right_hint = if st.side_mode == SideMode::Lyrics {
        "click / Enter pin/unpin · t queue · m menu "
    } else {
        "Shift+↑/↓ reorder · x remove "
    };
    f.render_widget(
        Paragraph::new(right_hint)
            .alignment(Alignment::Right)
            .style(Style::default().fg(MUTED)),
        tabs[2],
    );

    st.hit.list_area = right_rows[1];
    st.hit.list_row_height = 3;
    match st.side_mode {
        SideMode::Queue => render_clean_queue(
            f,
            right_rows[1],
            st.queue,
            st.queue_pos,
            st.queue_scroll,
            st.queue_building,
            st.jaddu_active,
            st.protected_ids,
            st.accent,
            st.tick,
        ),
        SideMode::Lyrics => {
            let blk = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(BORDER))
                .style(Style::default().bg(BG));
            let li = blk.inner(right_rows[1]);
            f.render_widget(blk, right_rows[1]);

            let cur_ms = (st.pos_s * 1000.0) as i64;
            let active_idx = st.lrc.iter().rposition(|l| l.ms <= cur_ms).unwrap_or(0);
            if st.lrc.is_empty() {
                f.render_widget(
                    Paragraph::new("No synced lyrics — press t for Queue")
                        .wrap(Wrap { trim: true })
                        .style(Style::default().fg(MUTED)),
                    li,
                );
            } else {
                let start = active_idx.saturating_sub(5);
                let max_rows = li.height as usize;
                let cur_tid = st.current.map(|t| t.track_id.as_str()).unwrap_or("");
                for (row_offset, (i, l)) in st
                    .lrc
                    .iter()
                    .enumerate()
                    .skip(start)
                    .take(max_rows)
                    .enumerate()
                {
                    let rr = Rect::new(li.x, li.y + row_offset as u16, li.width, 1);
                    st.hit.lyric_rows.push((rr, i));
                    let is_pinned = st
                        .pinned_lyrics
                        .iter()
                        .any(|p| p.track_id == cur_tid && p.text == l.text);
                    let marker = if is_pinned {
                        "• "
                    } else if i == active_idx {
                        "▸ "
                    } else {
                        "  "
                    };
                    let style = if i == active_idx {
                        Style::default().fg(acc).add_modifier(Modifier::BOLD)
                    } else if is_pinned {
                        Style::default().fg(TEXT)
                    } else {
                        Style::default().fg(MUTED)
                    };
                    f.render_widget(
                        Paragraph::new(trunc(&format!("{marker}{}", l.text), rr.width as usize))
                            .style(style),
                        rr,
                    );
                }
            }
        }
    }

    let seek_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(PANEL));
    let si = seek_block.inner(chunks[2]);
    f.render_widget(seek_block, chunks[2]);
    let srow = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(6),
            Constraint::Min(10),
            Constraint::Length(6),
            Constraint::Length(13),
        ])
        .split(si);
    f.render_widget(
        Paragraph::new(format!(" {}", fmt_time(st.pos_s))).style(Style::default().fg(acc)),
        srow[0],
    );
    st.hit.seek_bar = Rect::new(srow[1].x, chunks[2].y, srow[1].width, chunks[2].height);
    render_waveform(f, srow[1], st.pos_s, st.dur_s, st.tick, st.paused, st.accent);
    let (r_txt, r_col) = if let Some(hs) = st.hover_seek_s {
        (format!("▸{} ", fmt_time(hs)), acc)
    } else {
        (format!("{} ", fmt_time(st.dur_s)), MUTED)
    };
    f.render_widget(
        Paragraph::new(r_txt)
            .alignment(Alignment::Right)
            .style(Style::default().fg(r_col)),
        srow[2],
    );
    st.hit.btn_download = Rect::new(srow[3].x, chunks[2].y, srow[3].width + 1, chunks[2].height);
    render_save_btn(f, srow[3], st.current);
}

fn render_focus(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let acc = accent_col(st.accent);
    f.render_widget(Block::default().style(Style::default().bg(BG)), area);

    let pad_h = area.height.saturating_sub(2).min(26);
    let pad_w = area.width.saturating_sub(4).min(96);
    let ox = area.x + area.width.saturating_sub(pad_w) / 2;
    let oy = area.y + area.height.saturating_sub(pad_h) / 2;
    let canvas = Rect::new(ox, oy, pad_w, pad_h);

    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(10),
            Constraint::Length(1),
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(canvas);

    let slot_txt = match st.brain_snap.time_bucket.as_str() {
        "morning" => "☀ Morning",
        "afternoon" => "☼ Afternoon",
        "evening" => "◐ Evening",
        _ => "☾ Night",
    };
    f.render_widget(
        Paragraph::new(format!("{slot_txt} · press z to exit"))
            .alignment(Alignment::Right)
            .style(Style::default().fg(BORDER)),
        v[0],
    );

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(v[1]);

    if let Some(proto) = st.cover_proto.as_mut() {
        let cw = (cols[0].height * 2).min(cols[0].width.saturating_sub(2));
        let ch = (cw / 2).min(cols[0].height);
        let img_rect = Rect::new(
            cols[0].x + cols[0].width.saturating_sub(cw) / 2,
            cols[0].y + cols[0].height.saturating_sub(ch) / 2,
            cw,
            ch,
        );
        f.render_stateful_widget(StatefulImage::new(), img_rect, proto);
    }

    let r_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),
            Constraint::Length(3),
            Constraint::Length(5),
            Constraint::Min(1),
        ])
        .split(cols[1]);

    if let Some(t) = st.current {
        let max_c = r_rows[1].width.saturating_sub(2) as usize;
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    trunc(&t.title, max_c),
                    Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(trunc(&t.artist, max_c), Style::default().fg(MUTED))),
            ]),
            r_rows[1],
        );
    }

    let pos_ms = (st.pos_s * 1000.0) as i64;
    if !st.lrc.is_empty() {
        let cur_idx = st.lrc.iter().rposition(|l| l.ms <= pos_ms).unwrap_or(0);
        let max_c = r_rows[2].width.saturating_sub(2) as usize;
        let prev_l = if cur_idx > 0 { st.lrc[cur_idx - 1].text.as_str() } else { "" };
        let act_l = st.lrc.get(cur_idx).map(|l| l.text.as_str()).unwrap_or("");
        let next_l = st.lrc.get(cur_idx + 1).map(|l| l.text.as_str()).unwrap_or("");
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(trunc(prev_l, max_c), Style::default().fg(BORDER))),
                Line::from(Span::styled(
                    trunc(act_l, max_c),
                    Style::default().fg(acc).add_modifier(Modifier::BOLD | Modifier::ITALIC),
                )),
                Line::from(Span::styled(trunc(next_l, max_c), Style::default().fg(MUTED))),
            ]),
            r_rows[2],
        );
    }

    st.hit.seek_bar = v[3];
    render_waveform(f, v[3], st.pos_s, st.dur_s, st.tick, st.paused, st.accent);

    let tm = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(v[4]);
    let pos_lbl = if let Some(hs) = st.hover_seek_s {
        format!("{} ▸{}", fmt_time(st.pos_s), fmt_time(hs))
    } else {
        fmt_time(st.pos_s)
    };
    f.render_widget(Paragraph::new(pos_lbl).style(Style::default().fg(acc)), tm[0]);
    f.render_widget(Paragraph::new(fmt_time(st.dur_s)).alignment(Alignment::Right).style(Style::default().fg(MUTED)), tm[1]);

    let tc = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Ratio(1, 5),
            Constraint::Ratio(1, 5),
            Constraint::Ratio(1, 5),
            Constraint::Ratio(1, 5),
            Constraint::Ratio(1, 5),
        ])
        .split(v[5]);
    st.hit.btn_prev = tc[0];
    st.hit.btn_play = tc[1];
    st.hit.btn_next = tc[2];
    st.hit.btn_jaddu = tc[3];
    st.hit.btn_vol = tc[4];
    let p_txt = if st.paused { " ▶ " } else { " ❚❚ " };
    f.render_widget(Paragraph::new(" |◄ ").alignment(Alignment::Center).style(Style::default().fg(TEXT)), tc[0]);
    f.render_widget(Paragraph::new(p_txt).alignment(Alignment::Center).style(Style::default().fg(BG).bg(TEXT).add_modifier(Modifier::BOLD)), tc[1]);
    f.render_widget(Paragraph::new(" ►| ").alignment(Alignment::Center).style(Style::default().fg(TEXT)), tc[2]);
    let j_lbl = if st.queue_building { format!("{}…", spinner(st.tick)) } else { "✦ Jaddu".to_string() };
    f.render_widget(Paragraph::new(j_lbl).alignment(Alignment::Center).style(Style::default().fg(acc)), tc[3]);
    let v_lbl = if st.muted { "Mute".to_string() } else { format!("{}%", st.volume) };
    f.render_widget(Paragraph::new(v_lbl).alignment(Alignment::Center).style(Style::default().fg(MUTED)), tc[4]);
}

#[allow(clippy::too_many_arguments)]
fn render_clean_queue(
    f: &mut Frame<'_>,
    area: Rect,
    queue: &[Track],
    queue_pos: usize,
    scroll: usize,
    building: bool,
    jaddu_active: bool,
    protected_ids: &HashSet<String>,
    accent: (u8, u8, u8),
    tick: u64,
) {
    let acc = accent_col(accent);
    let title = if building {
        format!(" UP NEXT · {} syncing… ", spinner(tick))
    } else {
        format!(" UP NEXT ({}) ", queue.len())
    };
    let blk = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if jaddu_active { acc } else { BORDER }))
        .style(Style::default().bg(BG));
    let inner = blk.inner(area);
    f.render_widget(blk, area);

    if queue.is_empty() {
        let msg = if building {
            format!("  {} Building Jaddu queue from your 25-min mood…", spinner(tick))
        } else {
            "  Queue is empty — click ✦ Jaddu (or press j) to fill".to_string()
        };
        f.render_widget(
            Paragraph::new(msg).style(Style::default().fg(if building { acc } else { MUTED })),
            Rect::new(inner.x, inner.y + 1, inner.width, 1),
        );
        return;
    }

    let row_h: u16 = 3;
    let visible = (inner.height / row_h).max(1) as usize;
    for (idx, t) in queue.iter().skip(scroll).take(visible).enumerate() {
        let abs_idx = scroll + idx;
        let y = inner.y + (idx as u16 * row_h);
        if y + 2 > inner.y + inner.height {
            break;
        }
        let is_cur = abs_idx == queue_pos;
        let is_played = abs_idx < queue_pos;
        let bg = if is_cur { ACTIVE_ROW } else { BG };
        let row_rect = Rect::new(inner.x, y, inner.width, 2);
        f.render_widget(Block::default().style(Style::default().bg(bg)), row_rect);

        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Length(1),
                Constraint::Min(10),
                Constraint::Length(8),
            ])
            .split(row_rect);

        let max_c = cols[1].width as usize;
        let (bar, bar_col, title_col) = if is_cur {
            ("▸ ", acc, acc)
        } else if is_played {
            ("✓ ", BORDER, MUTED)
        } else {
            ("▎ ", swatch_color(&t.track_id), TEXT)
        };
        let title_style = if is_played {
            Style::default().fg(title_col)
        } else {
            Style::default().fg(title_col).add_modifier(Modifier::BOLD)
        };
        let lines = vec![
            Line::from(vec![
                Span::styled(bar, Style::default().fg(bar_col)),
                Span::styled(trunc(&t.title, max_c.saturating_sub(2)), title_style),
            ]),
            Line::from(vec![
                Span::styled("  ", Style::default()),
                Span::styled(
                    trunc(&t.artist, max_c.saturating_sub(2)),
                    Style::default().fg(MUTED),
                ),
            ]),
        ];
        f.render_widget(Paragraph::new(lines).style(Style::default().bg(bg)), cols[1]);

        let is_locked = protected_ids.contains(&t.track_id) || t.is_liked;
        let dur = if t.duration_ms > 0 {
            if is_locked && !is_played {
                format!("◆ {}", fmt_time(t.duration_ms as f64 / 1000.0))
            } else {
                fmt_time(t.duration_ms as f64 / 1000.0)
            }
        } else if is_locked && !is_played {
            "◆".to_string()
        } else {
            String::new()
        };
        f.render_widget(
            Paragraph::new(dur)
                .alignment(Alignment::Right)
                .style(Style::default().fg(MUTED).bg(bg)),
            Rect::new(cols[2].x, cols[2].y, cols[2].width.saturating_sub(1), 1),
        );
    }
}

fn render_ctx_menu(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let acc = accent_col(st.accent);
    let opts = [
        "Play Now",
        "Play Next",
        "Add to Queue",
        "Add to Playlist",
        "Lock / Unlock",
        "Remove from Queue",
        "Ban Track",
    ];
    let w = 23u16;
    let h = opts.len() as u16 + 2;
    let x = st.ctx_pos.0.min(area.width.saturating_sub(w + 1));
    let y = st.ctx_pos.1.min(area.height.saturating_sub(h + 1));
    let rect = Rect::new(x, y, w, h);
    f.render_widget(Clear, rect);

    let title = st
        .ctx_track
        .map(|t| trunc(&t.title, 19))
        .unwrap_or_else(|| "Track".to_string());

    let block = Block::default()
        .title(format!(" {title} "))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(acc))
        .style(Style::default().bg(PANEL));
    let inner = block.inner(rect);
    f.render_widget(block, rect);

    for (i, label) in opts.iter().enumerate() {
        let row = Rect::new(inner.x, inner.y + i as u16, inner.width, 1);
        st.hit.ctx_rows.push(row);
        let style = if *label == "Ban Track" {
            Style::default().fg(ROSE)
        } else if *label == "Remove from Queue" || *label == "Start Jaddu" {
            Style::default().fg(acc)
        } else {
            Style::default().fg(TEXT)
        };
        f.render_widget(Paragraph::new(format!(" {label}")).style(style), row);
    }
}

fn render_jaddu_menu(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let acc = accent_col(st.accent);
    let w = 22u16;
    let h = (VIBE_CHIPS.len() + SLEEP_OPTS.len() + 1) as u16 + 2;
    let x = st.jaddu_menu_pos.0.min(area.width.saturating_sub(w + 1));
    let y = st.jaddu_menu_pos.1.min(area.height.saturating_sub(h + 1));
    let rect = Rect::new(x, y, w, h);
    f.render_widget(Clear, rect);

    let block = Block::default()
        .title(" ✦ Jaddu ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(acc))
        .style(Style::default().bg(PANEL));
    let inner = block.inner(rect);
    f.render_widget(block, rect);

    for (i, label) in VIBE_CHIPS.iter().enumerate() {
        let row = Rect::new(inner.x, inner.y + i as u16, inner.width, 1);
        st.hit.jaddu_menu_rows.push(row);
        let active = st.active_vibe == *label || (i == 0 && st.jaddu_active && st.active_vibe.is_empty());
        let style = if active {
            Style::default().fg(BG).bg(acc).add_modifier(Modifier::BOLD)
        } else if i == 0 {
            Style::default().fg(acc).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(TEXT)
        };
        f.render_widget(Paragraph::new(format!(" {label}")).style(style), row);
    }

    let sep_y = inner.y + VIBE_CHIPS.len() as u16;
    f.render_widget(
        Paragraph::new(" ──────────────────").style(Style::default().fg(BORDER)),
        Rect::new(inner.x, sep_y, inner.width, 1),
    );
    for (i, sl) in SLEEP_OPTS.iter().enumerate() {
        let row = Rect::new(inner.x, sep_y + 1 + i as u16, inner.width, 1);
        st.hit.sleep_menu_rows.push(row);
        f.render_widget(Paragraph::new(format!(" {sl}")).style(Style::default().fg(MUTED)), row);
    }
}

fn render_playlists(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let acc = accent_col(st.accent);
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(30), Constraint::Min(28)])
        .split(area);

    let lblk = Block::default()
        .title(" LIBRARY ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(PANEL));
    let li = lblk.inner(cols[0]);
    f.render_widget(lblk, cols[0]);

    let mix_rect = Rect::new(li.x, li.y, li.width, 4);
    st.hit.pl_jaadu_mix = mix_rect;
    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(" ✦ Jaadu Mix", Style::default().fg(acc).add_modifier(Modifier::BOLD))),
            Line::from(Span::styled(" Overall taste blend", Style::default().fg(MUTED))),
        ])
        .block(Block::default().borders(Borders::ALL).border_style(Style::default().fg(acc))),
        mix_rect,
    );

    let liked_rect = Rect::new(li.x, li.y + 5, li.width, 1);
    st.hit.nav_liked = liked_rect;
    let liked_active = st.lib_subtab == 1;
    let liked_style = if liked_active {
        Style::default().fg(BG).bg(ROSE).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(ROSE)
    };
    f.render_widget(
        Paragraph::new(trunc(&format!(" ♥ Liked Songs ({})", st.liked.len()), liked_rect.width as usize))
            .style(liked_style),
        liked_rect,
    );

    let off_rect = Rect::new(li.x, li.y + 6, li.width, 1);
    st.hit.nav_offline = off_rect;
    let off_active = st.lib_subtab == 2;
    let off_style = if off_active {
        Style::default().fg(BG).bg(EMERALD).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(EMERALD)
    };
    f.render_widget(
        Paragraph::new(trunc(&format!(" ↓ Offline ({})", st.offline.len()), off_rect.width as usize))
            .style(off_style),
        off_rect,
    );

    let new_rect = Rect::new(li.x, li.y + 8, li.width, 1);
    st.hit.pl_new = new_rect;
    f.render_widget(
        Paragraph::new(" + New Playlist ")
            .style(Style::default().fg(BG).bg(TEXT).add_modifier(Modifier::BOLD))
            .alignment(Alignment::Center),
        new_rect,
    );

    let sp_rect = Rect::new(li.x, li.y + 9, li.width, 1);
    st.hit.pl_import_sp = sp_rect;
    f.render_widget(
        Paragraph::new(" ↓ Import Spotify ")
            .style(Style::default().fg(EMERALD))
            .alignment(Alignment::Center),
        sp_rect,
    );

    for (i, pl) in st.playlists.iter().enumerate() {
        let ry = li.y + 11 + i as u16;
        if ry >= li.y + li.height {
            break;
        }
        let rr = Rect::new(li.x, ry, li.width, 1);
        let active = st.lib_subtab == 0 && st.selected_playlist == Some(pl.name.as_str());
        st.hit.pl_rows.push((rr, pl.name.clone()));
        let style = if active {
            Style::default().fg(acc).bg(ACTIVE_ROW).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(TEXT)
        };
        f.render_widget(
            Paragraph::new(trunc(&format!("  {} ({})", pl.name, pl.track_ids.len()), rr.width as usize))
                .style(style),
            rr,
        );
    }

    let sel_title = match st.lib_subtab {
        1 => format!(" ♥ LIKED SONGS ({}) ", st.liked.len()),
        2 => format!(" ↓ OFFLINE SAVED ({}) ", st.offline.len()),
        _ => st
            .selected_playlist
            .map(|n| format!(" {} ({}) ", n, st.playlist_tracks.len()))
            .unwrap_or_else(|| " SELECT A MIX ".to_string()),
    };
    let rblk = Block::default()
        .title(sel_title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDER))
        .style(Style::default().bg(BG));
    let ri = rblk.inner(cols[1]);
    f.render_widget(rblk, cols[1]);
    st.hit.list_area = cols[1];
    st.hit.list_row_height = 2;
    st.hit.pl_del_btn = Rect::default();
    st.hit.pl_play_btn = Rect::default();

    let display_name: Option<&str> = match st.lib_subtab {
        1 => Some("Liked Songs"),
        2 => Some("Offline Saved"),
        _ => st.selected_playlist,
    };
    st.hit.pl_save_mix_btn = Rect::default();
    st.hit.pl_clear_mix_btn = Rect::default();
    st.hit.pl_more_mix_btn = Rect::default();
    if let Some(name) = display_name {
        let pb = Rect::new(ri.x, ri.y, 12, 1);
        st.hit.pl_play_btn = pb;
        f.render_widget(
            Paragraph::new(" ▶ Play All ")
                .alignment(Alignment::Center)
                .style(Style::default().fg(BG).bg(acc).add_modifier(Modifier::BOLD)),
            pb,
        );
        if st.lib_subtab == 0 && name != "Jaadu Mix" {
            let db = Rect::new(ri.x + 14, ri.y, 10, 1);
            st.hit.pl_del_btn = db;
            f.render_widget(Paragraph::new(" Delete ").alignment(Alignment::Center).style(Style::default().fg(ROSE)), db);
        } else if st.lib_subtab == 0 && name == "Jaadu Mix" && !st.playlist_tracks.is_empty() {
            let mut bx = ri.x + 14;
            if bx + 15 <= ri.x + ri.width {
                let sb = Rect::new(bx, ri.y, 15, 1);
                st.hit.pl_save_mix_btn = sb;
                f.render_widget(
                    Paragraph::new(" Save Playlist ")
                        .alignment(Alignment::Center)
                        .style(Style::default().fg(BG).bg(EMERALD).add_modifier(Modifier::BOLD)),
                    sb,
                );
                bx += 17;
            }
            if bx + 9 <= ri.x + ri.width {
                let cb = Rect::new(bx, ri.y, 9, 1);
                st.hit.pl_clear_mix_btn = cb;
                f.render_widget(
                    Paragraph::new(" Clear ")
                        .alignment(Alignment::Center)
                        .style(Style::default().fg(ROSE).bg(PANEL)),
                    cb,
                );
                bx += 11;
            }
            if bx + 10 <= ri.x + ri.width {
                let mb = Rect::new(bx, ri.y, 10, 1);
                st.hit.pl_more_mix_btn = mb;
                f.render_widget(
                    Paragraph::new(" +5 More ")
                        .alignment(Alignment::Center)
                        .style(Style::default().fg(acc).bg(PANEL).add_modifier(Modifier::BOLD)),
                    mb,
                );
            }
        }
        if let Some(dl_txt) = st.dl_batch_status {
            if ri.width > 42 {
                let dw = dl_txt.len().min(22) as u16;
                f.render_widget(
                    Paragraph::new(dl_txt).style(Style::default().fg(EMERALD)),
                    Rect::new(ri.x + ri.width.saturating_sub(dw), ri.y, dw, 1),
                );
            }
        }

        let row_h: u16 = 2;
        let list_top = ri.y + 2;
        let list_h = ri.height.saturating_sub(2);
        let vis_rows = (list_h / row_h) as usize;
        let max_scroll = st.playlist_tracks.len().saturating_sub(vis_rows.max(1));
        let scroll = st.lib_scroll.min(max_scroll);

        for (vi, t) in st.playlist_tracks.iter().skip(scroll).enumerate() {
            let ry = list_top + (vi as u16 * row_h);
            if ry + 1 >= ri.y + ri.height {
                break;
            }
            let num = format!("{:02}", scroll + vi + 1);
            let num_w = 4u16;
            f.render_widget(
                Paragraph::new(format!(" {num}"))
                    .style(Style::default().fg(MUTED)),
                Rect::new(ri.x, ry, num_w, 1),
            );
            let thumb_w = 4u16;
            let tr = Rect::new(ri.x + num_w + 1, ry, thumb_w, 2);
            st.visible_thumb_ids.push(t.track_id.clone());
            if let Some(proto) = st.thumb_cache.get_mut(&t.track_id) {
                f.render_stateful_widget(StatefulImage::new(), tr, proto);
            } else {
                f.render_widget(
                    Paragraph::new(" ♪ ").style(Style::default().fg(MUTED).bg(PANEL)).alignment(Alignment::Center),
                    tr,
                );
            }
            let dur_s = fmt_time((t.duration_ms.max(0) as f64) / 1000.0);
            let off_dot = if t.is_offline() { "● " } else { "" };
            let right_meta = format!("{off_dot}{dur_s}");
            let meta_w = right_meta.chars().count() as u16 + 2;
            let tx = ri.x + num_w + thumb_w + 3;
            let tw = ri.width.saturating_sub(num_w + thumb_w + 4 + meta_w + 1);
            let max_c = tw as usize;
            f.render_widget(
                Paragraph::new(vec![
                    Line::from(Span::styled(
                        trunc(&t.title, max_c),
                        Style::default().fg(TEXT).add_modifier(Modifier::BOLD),
                    )),
                    Line::from(Span::styled(
                        trunc(&t.artist, max_c),
                        Style::default().fg(MUTED),
                    )),
                ]),
                Rect::new(tx, ry, tw, 2),
            );
            f.render_widget(
                Paragraph::new(right_meta)
                    .alignment(Alignment::Right)
                    .style(Style::default().fg(if t.is_offline() { EMERALD } else { MUTED })),
                Rect::new(ri.x + ri.width.saturating_sub(meta_w + 1), ry, meta_w, 1),
            );
        }
        if max_scroll > 0 && list_h > 1 {
            let thumb_y = list_top + ((scroll as f64 / max_scroll as f64) * list_h.saturating_sub(1) as f64).round() as u16;
            let sx = ri.x + ri.width.saturating_sub(1);
            for sy in list_top..(ri.y + ri.height) {
                let ch = if sy == thumb_y { "█" } else { "│" };
                let col = if sy == thumb_y { acc } else { BORDER };
                f.render_widget(Paragraph::new(ch).style(Style::default().fg(col)), Rect::new(sx, sy, 1, 1));
            }
        }
        if let Some((done, total, scanning_title)) = st.jaadu_mix_progress {
            let bar_w = ri.width.saturating_sub(24).clamp(8, 28) as usize;
            let filled = if total > 0 { (done * bar_w) / total } else { 0 };
            let bar: String = (0..bar_w).map(|k| if k < filled { '█' } else { '░' }).collect();
            let line = format!(" {} ✦ Jaadu Mix  [{bar}] {done}/{total}", spinner(st.tick));
            f.render_widget(
                Paragraph::new(line).style(Style::default().fg(acc).add_modifier(Modifier::BOLD)),
                Rect::new(ri.x, ri.y + 2, ri.width, 1),
            );
            let sub = format!("   Analyzing: {}", trunc(scanning_title, ri.width.saturating_sub(16) as usize));
            f.render_widget(
                Paragraph::new(sub).style(Style::default().fg(MUTED)),
                Rect::new(ri.x, ri.y + 3, ri.width, 1),
            );
        } else if let Some(msg) = st.jaadu_mix_msg {
            f.render_widget(
                Paragraph::new(format!("  {msg}")).style(Style::default().fg(acc).add_modifier(Modifier::ITALIC)),
                Rect::new(ri.x, ri.y + 3, ri.width, 2),
            );
        } else if st.playlist_tracks.is_empty() {
            let empty_msg = match st.lib_subtab {
                1 => " No liked songs yet — press l on any track.",
                2 => " No offline downloads yet — press d to save.",
                _ => " Right-click any song → Add to Playlist",
            };
            f.render_widget(
                Paragraph::new(empty_msg).style(Style::default().fg(MUTED)),
                Rect::new(ri.x, ri.y + 3, ri.width, 1),
            );
        }
    } else {
        f.render_widget(
            Paragraph::new(" Click ✦ Jaadu Mix for your overall taste blend, or create a playlist.")
                .style(Style::default().fg(MUTED)),
            Rect::new(ri.x, ri.y + 1, ri.width, 1),
        );
    }
}

fn render_playlist_modal(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let acc = accent_col(st.accent);
    let w = 36u16.min(area.width.saturating_sub(4));
    let body_rows = if st.pl_modal_creating { 3 } else { st.playlists.len().max(1) + 2 };
    let h = (body_rows as u16 + 3).min(area.height.saturating_sub(4));
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let rect = Rect::new(x, y, w, h);
    f.render_widget(Clear, rect);

    let title = if st.pl_modal_creating { " New Playlist " } else { " Add to Playlist " };
    let blk = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(acc))
        .style(Style::default().bg(PANEL));
    let inner = blk.inner(rect);
    f.render_widget(blk, rect);

    if st.pl_modal_creating {
        f.render_widget(Paragraph::new(" Name:").style(Style::default().fg(MUTED)), Rect::new(inner.x, inner.y, inner.width, 1));
        f.render_widget(
            Paragraph::new(format!(" {}_", st.pl_name_input))
                .style(Style::default().fg(TEXT).bg(BG)),
            Rect::new(inner.x, inner.y + 1, inner.width, 1),
        );
        f.render_widget(
            Paragraph::new(" Enter save · Esc cancel").style(Style::default().fg(MUTED)),
            Rect::new(inner.x, inner.y + 2, inner.width, 1),
        );
    } else {
        let mut y_off = 0u16;
        for pl in st.playlists {
            if y_off + 2 >= inner.height {
                break;
            }
            let rr = Rect::new(inner.x, inner.y + y_off, inner.width, 1);
            st.hit.pl_modal_rows.push((rr, pl.name.clone()));
            f.render_widget(Paragraph::new(format!("  {} ({})", pl.name, pl.track_ids.len())).style(Style::default().fg(TEXT)), rr);
            y_off += 1;
        }
        let nr = Rect::new(inner.x, inner.y + y_off, inner.width, 1);
        st.hit.pl_modal_rows.push((nr, "__NEW__".to_string()));
        f.render_widget(Paragraph::new("  + Create New Playlist").style(Style::default().fg(acc).add_modifier(Modifier::BOLD)), nr);
    }
}

fn render_spotify_modal(f: &mut Frame<'_>, area: Rect, st: &mut RenderState<'_>) {
    let w = 48u16.min(area.width.saturating_sub(4));
    let h = 6u16;
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    let rect = Rect::new(x, y, w, h);
    f.render_widget(Clear, rect);

    let blk = Block::default()
        .title(" ↓ Import Spotify Playlist ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(EMERALD))
        .style(Style::default().bg(PANEL));
    let inner = blk.inner(rect);
    f.render_widget(blk, rect);

    f.render_widget(
        Paragraph::new(" Paste public Spotify playlist URL:").style(Style::default().fg(MUTED)),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );
    let max_u = inner.width.saturating_sub(3) as usize;
    let shown = if st.sp_url_input.chars().count() > max_u {
        let skip = st.sp_url_input.chars().count() - max_u;
        st.sp_url_input.chars().skip(skip).collect::<String>()
    } else {
        st.sp_url_input.to_string()
    };
    f.render_widget(
        Paragraph::new(format!(" {shown}_")).style(Style::default().fg(TEXT).bg(BG)),
        Rect::new(inner.x, inner.y + 1, inner.width, 1),
    );
    f.render_widget(
        Paragraph::new(" Enter import · Esc cancel").style(Style::default().fg(MUTED)),
        Rect::new(inner.x, inner.y + 3, inner.width, 1),
    );
}
