# Glassnote

<p align="center">
  <img src="ui/logo.png" alt="Glassnote logo" width="88" />
</p>

<p align="center">
  <strong>A fast, open-source Rust &amp; Tauri v2 desktop music player for Windows with YouTube, Audius 320 kbps, word-synced kinetic typography lyrics, WebGL glass shaders, and parametric EQ.</strong>
</p>

<p align="center">
  <a href="https://github.com/bombzyy/glassnote/releases/latest"><img src="https://img.shields.io/github/v/release/bombzyy/glassnote?style=flat-square&color=ff4a1c&label=release" alt="Latest Release" /></a>
  <a href="https://github.com/bombzyy/glassnote/releases"><img src="https://img.shields.io/github/downloads/bombzyy/glassnote/total?style=flat-square&color=ff4a1c&label=downloads" alt="Total Downloads" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011%20x64-1f1f1f?style=flat-square" alt="Windows x64" />
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri%20v2-1f1f1f?style=flat-square" alt="Rust + Tauri v2" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--only-1f1f1f?style=flat-square" alt="License GPL-3.0-only" /></a>
</p>

---

## Download for Windows

Get the latest Windows installer directly from **[GitHub Releases](https://github.com/bombzyy/glassnote/releases/latest)**:

- **`Glassnote_3.1.1_x64-setup.exe`** — single self-contained NSIS installer (no Node.js, Electron, or `yt-dlp` required).
- Built-in **verified in-app updater**: checks only `bombzyy/glassnote` GitHub Releases and downloads/launches `*-setup.exe` with live progress.

## Key Features

- **Direct Music Streaming (100% Pure Rust Backend)**
  - Stream from **YouTube**, **YouTube Music**, and **Audius (320 kbps)** with automatic client rotation (`VISIONOS` → `ANDROID_VR` → `IOS`), matching `User-Agent`, timeout-free keepalive streaming, 2 MB byte-range chunking, and a rolling 256 KB instant-start disk cache (up to 100 tracks).
  - Playlist & album import (YouTube, YouTube Music, Spotify, Apple Music), Radio, Explore, Charts, and Podcast RSS playback.
- **Word-Synced Kinetic Lyrics**
  - Pulls word-level timings from **AMLL TTML**, **NetEase YRC**, **Kugou KRC**, **YouTube Music video lyrics**, and **LRCLIB** fallback.
  - 27 lyric animations, Extreme music-video cuts, song structure map (`Intro` / `Verse` / `Chorus` / `Bridge`), live sync offset controls, and offline bundled typography (204 OFL/Apache font files + 1,597 Fluent Emojis).
- **Glass UI & Real-Time Audio**
  - 36 WebGL background shaders, 60 color moods (plus cover-matched Auto mood), 7 visual skins, draggable SVG parametric EQ, beat-reactive timelines, and a lazy always-on-top **Dynamic Island** mini-player when you switch apps.
- **Private by Design**
  - Zero accounts, zero ads, zero tracking, zero install-counter pings. Your library, playlists, history, and settings stay only on your computer. Download totals are tracked directly by GitHub Releases (badge above).

## Architecture

| Crate / Folder | Role |
| :--- | :--- |
| [`crates/glassnote-core`](crates/glassnote-core) | Pure-Rust audio engine, Innertube resolver, Audius/iTunes/lyrics clients, local library store, and verified `bombzyy/glassnote` setup updater |
| [`crates/glassnote-server`](crates/glassnote-server) | Embedded Axum loopback server with timeout-free HTTP Range streaming proxy, inline 256 KB head cache, and single-binary UI asset embedding |
| [`src-tauri`](src-tauri) | Lightweight Tauri v2 Windows shell with lazy Dynamic Island window, OS-focus IPC throttling, and verified NSIS update launcher |
| [`ui`](ui) | Bundled offline frontend, fonts, emojis, shaders, Glassnote Terms/Privacy/Licenses, and Tauri bridge |

## Build from Source

```bash
# Run unit tests (core + server)
cargo test --workspace

# Build native Windows NSIS installer (requires Rust stable + Tauri CLI v2)
cargo tauri build --target x86_64-pc-windows-msvc --bundles nsis
```

Automated Windows releases are built on GitHub Actions ([`.github/workflows/build-windows.yml`](.github/workflows/build-windows.yml)) whenever a `v*` tag is pushed, publishing only `Glassnote_*_x64-setup.exe`.

## License & Attribution

Glassnote is licensed under **GNU GPL v3.0 only** — see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE).

<sub>Includes UI/frontend modules adapted under GPL-3.0-only from <a href="https://github.com/volodya-rua/NetherFlow">NetherFlow by Volodya.rua</a>. Glassnote is an independent project with its own name, icon, Rust backend, privacy policy, and release infrastructure.</sub>
