<div align="center">

<img src="assets/banner.svg" alt="NOIR — YouTube Music client for the terminal" width="100%">

<br>

**A YouTube Music client that lives in your terminal — no account, no ads, no telemetry.**

<p>
  <img alt="Platform" src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D6?logo=windows&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024%20edition-B7410E?logo=rust&logoColor=white">
  <img alt="Telemetry" src="https://img.shields.io/badge/telemetry-none-16b981">
  <img alt="Ads" src="https://img.shields.io/badge/ads-none-a855f7">
  <img alt="License" src="https://img.shields.io/badge/license-GPLv3-3b82f6">
</p>

**[Download](#-download--install)** · **[Why a terminal](#-why-a-terminal-in-2026)** · **[Features](#-features)** · **[Shortcuts](#-keyboard-shortcuts)** · **[Settings](#-settings-decoded)** · **[How the brain works](#-how-jaadu-brain-works)** · **[FAQ](#-faq--troubleshooting)**

</div>

---

> **Spotify knows your taste — and sells it.**
> NOIR learns your taste and keeps it in **one `taste.db` file sitting next to the exe.** Your music streams from YouTube Music; your listening history never leaves your PC.

NOIR is an **open-source terminal client for YouTube Music on Windows** — the same idea as **Metrolist, Echo Music or Limusic** on other platforms, except it draws real album art inside your terminal with **Sixel / Kitty / half-block** graphics. Audio is resolved by `yt-dlp`, streamed through `mpv`, and lyrics come from `lrclib.net`. What stays **local** is your taste: one `taste.db` file next to the exe that powers the **Jaadu Brain** queue engine. No account, no login, no ads, no tracking.

It is one small `.exe`. No installer, no service, no background daemon, no registry spam.

---

## 📸 A look inside

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/home.png" alt="NOIR Home dashboard"><br>
      <sub><b>Home</b> — live now-playing banner, a “Because you replayed” shelf, and a For You grid of real covers with like / downloaded badges.</sub>
    </td>
    <td width="50%" valign="top">
      <img src="assets/player.png" alt="NOIR player screen"><br>
      <sub><b>Player</b> — square cover art, synced lyrics that highlight the current line, a waveform seekbar, and volume pushed to 150%.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/focus.png" alt="NOIR focus mode with queue"><br>
      <sub><b>Focus</b> — a borderless lyrics sanctuary with the queue alongside. <code>Shift+↑/↓</code> reorders, <code>x</code> removes, time-of-day sits in the corner.</sub>
    </td>
    <td width="50%" valign="top">
      <img src="assets/brain.png" alt="NOIR Jaadu Brain tab"><br>
      <sub><b>Brain</b> — time bucket, live mood, BPM target, and every artist’s score, plays and skip rate. This is the whole algorithm, in the open.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/library.png" alt="NOIR library and playlists"><br>
      <sub><b>Library</b> — Jaadu Mix, Liked, Offline, Spotify import, and playlists with per-track durations and a Play All / Delete bar.</sub>
    </td>
    <td width="50%" valign="top">
      <br><br>
      <b>Not a mockup.</b><br>
      Every pixel above is a real screenshot from a running <code>noir.exe</code> — real album art, real synced lyrics, real durations fetched live from YouTube Music.<br><br>
      No design files, no Figma, no staged data.
    </td>
  </tr>
</table>

---

## ⚡ Why NOIR exists

| | Typical streaming app | **NOIR** |
|---|---|---|
| Where it runs | A GUI window, or a tab inside a browser | **Your terminal — the one you already have open** |
| Interface | mouse, menus, animations | **keyboard-first: one key per action, mouse optional** |
| Album art | a normal cover widget | **real album art drawn in the terminal (Sixel / Kitty / half-blocks)** |
| RAM | ≈300–600 MB — most of it a bundled Chromium | **one native Rust binary; `mpv` is the only other process, and only while it plays** |
| Install size | a few hundred MB (Electron / webview) | **one small `.exe` — no browser engine to ship** |
| Your listening history | Their server | **`taste.db` on your disk** |
| Recommendations | Optimised for ad revenue | **Optimised for your skip pattern** |
| Needs an account | Yes | **Never** |
| Works offline | Only with paid downloads | **Downloaded songs play offline; streaming needs a connection** |
| Can you read the algorithm | No | **Yes — it's ~1,000 lines of `brain.rs`** |

<sub>RAM figures are the usual range for Chromium-based players, because they ship a browser engine. NOIR ships none: it is a single Rust binary talking to `mpv` over a JSON IPC pipe.</sub>

---

## 🖥 Why a terminal, in 2026?

Because a music player does not need a browser.

- **No browser engine.** No Electron, no Chromium, no WebView2. The whole UI is text cells, so the binary stays small and starts instantly instead of warming up a renderer for a second and a half.
- **Still real album art.** NOIR draws actual covers with **Sixel**, **Kitty graphics**, or **half-blocks**, auto-detected at startup — square art, dominant-colour accents, the lot.
- **Keyboard-first, not keyboard-only.** `Space` play/pause, `←`/`→` seek, `j` new mix, `z` focus mode. Everything is one keystroke; the mouse is there when you want it.
- **It looks like *your* terminal.** NOIR borrows your font, your colours and your background instead of shipping its own theme.
- **Zero alt-tabbing.** It sits in the window you already work in, next to your editor and your shell.
- **Honest footprint.** No background daemon, no auto-updater, no telemetry endpoint, no registry keys. Close it and nothing is left running.

---

## 📥 Download & Install

### Option A — Prebuilt release (recommended)

1. Go to the **[Releases](../../releases/latest)** page.
2. Download the latest **`NOIR-vX.X.zip`** and extract it anywhere — `C:\Users\<you>\Music\NOIR` works great.
3. Double-click **`noir.exe`**.

> **First launch:** NOIR checks for three tools it needs — **`mpv`, `yt-dlp`, `ffmpeg`** — and auto-installs any that are missing using `winget`. This happens **once**. Every launch after that opens straight into the player.
>
> If Windows shows **"Windows protected your PC"** → click **More info → Run anyway**. The exe is not code-signed (that costs money and would be a subscription), so SmartScreen warns on every unsigned app. Source is right here — you can build it yourself with Option B.

**Requirements:** Windows 10/11 (x64) · an internet connection (playback streams from YouTube Music) · [Windows Terminal](https://aka.ms/terminal) strongly recommended for crisp, square album art. Songs in `downloads/` play offline — everything else needs the network.

### Option B — Build from source

```bat
:: prerequisites: Rust toolchain + winget
git clone https://github.com/Ayushxxy/Noir-Pc.git
cd Noir-Pc
run.bat
```

`run.bat` is a smart launcher, not just a build script. It:

- installs missing `Rust` / `mpv` / `yt-dlp` / `ffmpeg` via `winget`,
- SHA-256-hashes `src\*.rs` + `Cargo.toml` and **only rebuilds when the source actually changed**,
- builds `target\release\noir.exe` and copies it next to the script,
- creates an `ayu-noir` command shim so you can launch it from any terminal,
- silently keeps `yt-dlp` up to date in the background,
- **never touches your `taste.db` or `downloads/`** — your library survives every update.

---

## 🎛 Features

### Playback that doesn't fight you
- **Three screens** — `Home` dashboard → `Player` → `Focus` (a borderless, distraction-free lyrics sanctuary). `Tab` cycles, `Esc` steps back.
- **Queue with real control** — reorder with `Shift+↑/↓`, remove a track with `x` (or **swipe it right** with the mouse), jump to any row, auto-prefetch of the next stream, and a full repeat/shuffle engine (`s`, `R`).
- **Sleep timer** — 15 / 30 / 60 min, pauses playback instead of killing it.
- **Speed presets** — `Normal`, `Slowed + Reverb (0.85x)`, `Sped Up (1.15x)`.
- **Volume up to 150%** — press and hold `+` when the track is just too quiet.
- **Media keys** — Play/Pause, Next, Prev from your keyboard's hardware buttons.
- **Zero orphans** — closing NOIR always kills its `mpv` child, even on Ctrl+C.

### Album art inside a terminal
- Real covers rendered with **Sixel**, **Kitty graphics**, or **half-blocks** — auto-detected at startup.
- Square centre-crop, plus a **dominant colour extraction** that feeds the UI accent, so the whole interface shifts with the current cover.
- Cached thumbnails for the discovery grid, loaded off-thread so scrolling never stutters.

### Jaadu Brain — the part that actually listens
- **3-layer taste profile:** `Core Top` (obsessions) / `Middle Rotation` (comfort) / `Outer Occasional` (rare gems).
- **Time-of-day awareness** — IST clock buckets so 2 AM doesn't get the same playlist as 2 PM.
- **Skip fatigue & artist penalties** — skip a track early too often and it quietly leaves your rotation. Skip an artist twice and they're benched for the session.
- **Exponential decay** — a half-life weighted score, so last year's favourites fade instead of haunting you forever.
- **Banned tracks** — ban something permanently and the curator will never surface it again (not even through Gemini).
- **Transparent by design** — press `b` and read exactly which artists scored what, and why.

### Jaadu Mix — your queue, generated
- Press `j` (or `r`) to rebuild the queue from your profile, current time, and mood.
- **Vibe chips:** `✦ Jaddu`, `Late Night`, `Punjabi Bass`, `Sufi / Dard`, `Hype`, `↺ Throwback`.
- Mix size is yours to set (default 12 songs), and you can ask for **more** without restarting the track.

### Gemini Hybrid (optional, off by default)
- Paste a free Gemini API key → Jaadu Mix becomes **tool-calling**, not just prompt-guessing. The model can actually `search_candidates`, run an `analyze_audio_pcm` fingerprint (BPM / energy / bass), and read `get_lyrics_snippet` before choosing.
- **Leak-proof:** the key is sent only in the `x-goog-api-key` header, never in a URL.
- **Hallucination-proof:** it can only return `track_id`s discovered from real searches in that session. Made-up songs are silently dropped.
- **Bounded:** max 3 tool round-trips and 6 PCM analyses per mix, so it can't burn your quota.
- **4-model fallback ladder:** `gemini-4-hydrogen` → `gemini-3.8-flash` → `gemini-3.5-flash-lite` → `gemini-3.1-flash-lite`, with fast retry on `429`/timeout.
- **No key? No problem.** NOIR runs 100% on local math. Gemini is a garnish, never a dependency.

### Library, playlists, offline
- **Tabs:** For You · Playlists · Liked · Offline · Brain · Settings · Search.
- **Spotify import** — paste a public Spotify playlist URL; NOIR reads the embed page and matches every track on YouTube Music into a local playlist.
- **Download all** — batch-download an entire playlist with live progress, then play it in **Offline-Only mode** with no network at all.
- **Right-click menus** everywhere — rename, delete (with confirmation), download, ban, add-to-playlist.

### Built to look good doing it
- **A Home dashboard that says something** — now-playing hero, a **"Because you replayed"** shelf built from your actual replay behaviour, and a For You grid of real covers with like / downloaded badges.
- Mouse support: click to play, **drag the seek bar**, hover for a time preview, scroll any list, click Settings rows.
- Breathing accent colours, animated equaliser bars, spinners, and a hero banner on Home.
- Lyrics: synced **LRC** fetched from `lrclib.net`, auto-scroll, and **pin a lyric line** so it becomes a memory on your Home dashboard.

---

## ⌨ Keyboard Shortcuts

> Verified against `handle_key()` in `src/main.rs` — this is the real map, not an approximation.

### Global

| Key | Action |
|:---:|---|
| `/` | Search songs and artists |
| `Space` | Play / Pause |
| `←` / `→` | Seek back / forward 15s (`←` replays if near the start) |
| `n` / `p` | Next / Previous track |
| `↑` / `↓` | Scroll the focused list |
| `Enter` | Play the selected row (or pin a lyric, or jump in queue) |
| `Tab` | Cycle screens: `Home` → `Player` → `Focus` |
| `Esc` | Close popup, otherwise step back a screen |
| `q` | Quit |

### Audio & queue

| Key | Action |
|:---:|---|
| `+` / `=` | Volume up 5% (ceiling 150%) |
| `-` | Volume down 5% |
| `M` | Mute / unmute (remembers your previous level) |
| `v` | Volume popup — `↑`/`↓`/`+`/`-` to slide, `m` to mute, `Esc` to close |
| `s` | Shuffle on / off |
| `R` | Repeat: `Off` → `All` → `One` |
| `x` or `Del` | Remove the highlighted track from the queue |
| `Shift`+`↑` / `↓` | Reorder the queue (won't move a track above the one playing) |
| `j` or `r` | Regenerate the Jaadu Mix |
| `t` | Swap the side panel: `Lyrics` ↔ `Queue` |
| `z` | Focus mode (borderless lyrics sanctuary) |

### Library

| Key | Action |
|:---:|---|
| `l` | Like / unlike the current track |
| `d` | Download the current track for offline play |
| `b` | Open the Brain tab |
| `m` | Open the track context menu (ban, playlist, download…) |

### Mouse

| Gesture | Action |
|---|---|
| Left click | Select / play a row, switch tabs, toggle a setting |
| Right click | Playlist or track context menu |
| Drag seek bar | Scrub through the track |
| Drag a queue row → right | Swipe-to-remove that track from the queue |
| Scroll wheel | Scroll any list, adjust the focused panel |
| Click album / chips | Open a mix, pick a vibe |

---

## ⚙ Settings decoded

Press the **Settings** tab and click any row (or scroll with `↑`/`↓`).

| Setting | What it actually does |
|---|---|
| **Cross-Vibe Shuffle** | `ON` = 60% discovery from outside your comfort zone. `OFF` = a straight 50/50 taste mix. |
| **Time Mode** | Auto / manual time-of-day bucket that drives the mood weighting. |
| **Auto Download** | Saves each played track to `downloads/` automatically. |
| **Artist Spacing** | How many songs must pass before the same artist can appear again. |
| **Beat Analyzer (ffmpeg)** | Real BPM / energy / bass fingerprinting. `~240 KB` RAM per analysis, **zero disk**. |
| **Offline-Only Mode** | Plays *only* from `downloads/`. No network requests at all. |
| **Smooth Crossfade (3s)** | Fades between tracks instead of hard cuts. |
| **Speed / Reverb Preset** | Normal · Slowed + Reverb · Sped Up. |
| **Session Mood Override** | Force a mood instead of letting the brain infer one. |
| **Jaadu Mix Size** | How many tracks each generated mix contains. |
| **Banned Songs** | View and unban anything you've blocked. |
| **Clear Skip Fatigue** | Forgive recent early skips. |
| **Reset Artist Penalties** | Un-bench every artist you skipped out of. |
| **Gemini API Key (Mix)** | Add / clear the optional Gemini key. |

---

## 🧠 How Jaadu Brain works

No magic, no cloud — just maths over a local SQLite file.

```
every play → moments row (track, from_ms, to_ms, lyric slice, time bucket)
                 │
                 ├─ played > 60%  → positive weight on the artist + track tags
                 └─ skipped early → skip_count up, artist penalty up, track cooled down
                 │
        exponential decay ─→ score = Σ weight · 0.5^(age / half-life)
                 │
        ┌────────┴────────┬──────────────┐
   Core Top        Middle Rotation   Outer Occasional
   (obsessions)    (comfort zone)    (rare, high-novelty)
                 │
        time bucket + mood + banned list + artist spacing
                 │
            Jaadu Mix  ──── (optional) ────→  Gemini tool-calling layer
```

Two things matter here:

1. **Everything is auditable.** Press `b` — you'll see artist scores, play counts, skip rates, your current time bucket, and the mood/script the lyric analyser guessed.
2. **Nothing leaves your machine.** The only outbound calls NOIR ever makes are: YouTube Music search, `lrclib.net` for lyrics, album-art images, and — *only if you added a key* — the Gemini API.

> **Displayed on the Brain tab:** average BPM, energy, bass, top mood, top script, and the number of tracked songs and recent moments.

---

## 🔑 Optional: Gemini setup

1. Get a free key from **[Google AI Studio](https://aistudio.google.com/apikey)**.
2. In NOIR: **Settings → Gemini API Key (Mix)** → paste → `Enter`.
3. Regenerate a mix with `j`. The status line reports which model answered.

> ⚠️ **Honest disclosure:** the key is stored **in plain text inside `taste.db`** on your disk — the same file that holds your playlists. It is never uploaded anywhere except to Google's API. If you share your `taste.db` for any reason, remove the key first. No key = full local-math mode, which is the default.

---

## 📂 Your files, your data

Everything NOIR writes stays in the folder where `noir.exe` lives.

| Path | What it is | Safe to delete? |
|---|---|---|
| `taste.db` | Playlists, likes, play history, moments, settings, optional Gemini key | ⚠️ This *is* your taste. Back it up. |
| `downloads/` | Offline audio pulled by `yt-dlp` | Yes (you just lose offline songs) |
| `.noir_cache/` | Temporary cover/thumbnail cache — **recreated on start, deleted on exit** | Yes, always |
| `.noir_build.hash` | SHA-256 of your sources, so `run.bat` knows when to rebuild | Yes (triggers one rebuild) |
| `mpv.log` | `mpv` diagnostics, only when something goes wrong | Yes |

**Moving to a new PC?** Copy `noir.exe`, `taste.db`, and `downloads/`. That's it — your entire music world travels in two items.

---

## 🩺 FAQ & Troubleshooting

<details>
<summary><b>Album art looks stretched, or it's made of blocky squares</b></summary>

Your terminal can't do Sixel/Kitty graphics, so NOIR fell back to half-blocks. Install **[Windows Terminal](https://aka.ms/terminal)** and run NOIR inside it — covers become square and sharp. Font should be something like Cascadia Mono or JetBrains Mono.
</details>

<details>
<summary><b>"No audio" / a track loads but nothing plays</b></summary>

`mpv` is missing or blocked.
```bat
where mpv
winget install shinchiro.mpv -e
```
If `where mpv` finds it but you still hear nothing, check Windows **Sound → Volume mixer** — `mpv.exe` sometimes starts muted the first time.
</details>

<details>
<summary><b>Search returns nothing, or "Stream failed"</b></summary>

YouTube changed something. `yt-dlp` is out of date 99% of the time:
```bat
yt-dlp -U
```
If you're on the release build, NOIR also runs this silently in the background on each launch via `run.bat`. VPNs and some ISPs also block YouTube Music — try toggling yours.
</details>

<details>
<summary><b>First run does nothing / winget errors</b></summary>

NOIR's first-run setup needs `winget` (App Installer) and an internet connection. Update **App Installer** from the Microsoft Store, then relaunch. You can always install the three tools manually:
```bat
winget install shinchiro.mpv -e
winget install yt-dlp.yt-dlp -e
winget install Gyan.FFmpeg -e
```
</details>

<details>
<summary><b>Antivirus / SmartScreen flags `noir.exe`</b></summary>

Expected for any unsigned, freshly-compiled Rust binary that talks to the network and spawns child processes. The exe is not code-signed. Verify it yourself: build from source with `run.bat`, or check the release's build artifact against this repo.
</details>

<details>
<summary><b>Gemini key saved, but Jaadu Mix still feels local</b></summary>

Check the status line during a mix — it names the model it's using (`Gemini (gemini-4-hydrogen) curating…`). If every model 404s/429s, NOIR silently falls back to local math. Free-tier keys hit rate limits fast; wait a minute or regenerate.
</details>

<details>
<summary><b>Will it run on Linux / macOS / WSL?</b></summary>

The Rust core is mostly portable and the code has non-Windows stubs, but NOIR is **built and tested for Windows 10/11 only**. `run.bat`, `winget` bootstrap, media-key polling, and mpv process cleanup are all Windows-specific. A proper port is on the roadmap, not shipped.
</details>

<details>
<summary><b>Does it work offline?</b></summary>

Yes — for anything in `downloads/`. Turn on **Offline-Only Mode** and NOIR makes zero network calls. Without downloads, it needs a connection (it streams, it doesn't host).
</details>

---

## 🛠 Build from source (manual)

```bat
cargo build --release
:: binary: target\release\noir.exe
```

Stack: `ratatui` + `crossterm` (TUI) · `ratatui-image` + `image` (graphics) · `rusqlite` (bundled SQLite) · `reqwest` (rustls) · `serde_json`. Audio is delegated to `mpv` over a named-pipe JSON IPC; extraction and downloads to `yt-dlp` + `ffmpeg`.

```
src/main.rs    app state, event loop, keyboard + mouse, background worker messages
src/ui.rs      every screen, widget, and colour
src/media.rs   YouTube Music search, stream resolve, lyrics, covers, mpv IPC, Spotify import, Gemini
src/brain.rs   Jaadu Brain: normalisation, scoring, decay, curation
src/db.rs      SQLite schema + queries (tracks, moments, taste_state)
```

---

## 🗺 Roadmap

- [x] Local taste engine with decay, skip fatigue, artist penalties
- [x] Jaadu Mix + 6 vibe chips
- [x] Optional Gemini tool-calling curator with anti-hallucination guardrails
- [x] Offline downloads, Spotify import, batch download
- [x] Synced lyrics, lyric pinning, Focus mode
- [ ] Linux / macOS builds
- [ ] Last.fm / ListenBrainz scrobble export
- [ ] Config file for power users
- [ ] Signed Windows release

---

## ⚖️ Disclaimer

NOIR is a **personal YouTube Music client**, not a music catalogue. It does not host, re-upload, or distribute any audio — it asks `yt-dlp`/`mpv` to resolve and stream media, exactly like VLC or the `yt-dlp` CLI. Downloaded files are for your own offline listening. **You are responsible for complying with the terms of service of any source you use and with your local copyright law.** This project ships no content and is not affiliated with YouTube, Google, Spotify, or `mpv`.

---

## 🙏 Credits

**NOIR follows the idea of these excellent open-source YouTube Music clients — credit where it's due:**

- **[Metrolist](https://github.com/MetrolistGroup/Metrolist)** — Material Design YouTube Music client for Android (GPL-3.0).
- **[Echo Music](https://github.com/EchoMusicApp/Echo-Music)** — ad-free Android YouTube Music client with synced lyrics (GPL-3.0).
- **[Limusic](https://github.com/SimoHypers/limusic)** — native desktop YouTube Music client in Rust + Tauri + libmpv (GPL-3.0).

NOIR is an independent Windows-terminal take on the same idea: a YouTube Music client with your own taste engine, no ads and no account. It shares no code with the projects above and is not affiliated with any of them.

Rust community, `ratatui`, `crossterm`, `ratatui-image`, `rusqlite`, `image`, `reqwest`, and three excellent tools that do the heavy lifting: **[mpv](https://mpv.io)**, **[yt-dlp](https://github.com/yt-dlp/yt-dlp)**, **[ffmpeg](https://ffmpeg.org)**. Lyrics by **[lrclib.net](https://lrclib.net)**.

---

## 📄 License

**NOIR is free software, released under the [GNU General Public License v3.0](LICENSE).**

Copyright © 2026 Ayush (Ayushxxy).

You may use, study, share, and modify NOIR however you like. If you distribute it — including a compiled `noir.exe` — the GPL asks three things of you:

1. **Ship the source** (or a written offer to get it). The full, buildable source of this version must travel with your binary.
2. **Keep it free** — forks and redistributions stay under GPLv3. You can't close this code and resell it as proprietary.
3. **Keep the notices** — don't strip the copyright lines or the license text.

Using NOIR yourself, or modifying it for your own machine, has **no obligations at all**. Full legal text: [LICENSE](LICENSE) · [gnu.org/licenses/gpl-3.0](https://www.gnu.org/licenses/gpl-3.0.html)

<div align="center">
<br>
<sub>Built for people who'd rather have a terminal than a feed.</sub>
</div>
