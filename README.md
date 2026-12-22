# Glassnote v3.0 (Rust Edition)

A free, **GPL-3.0-only** Rust desktop music player built by adapting the **exact NetherFlow frontend** (UI, CSS, 36 GLSL shaders, 27 lyric animations, Extreme cuts, 60 moods, 32 bundled offline fonts, 1,597 Fluent Emojis, 7 skins, 12 timelines, 8 Beat Rings, 11 Edge Glows, EQ, Sing, Drive, Story, Explore, Charts, Podcasts, Radio, Playlists, and Dynamic Island) onto a **100% pure-Rust backend** (`glassnote-core` + `glassnote-server` + **Tauri v2**).

> **Attribution:** Based on NetherFlow by Volodya.rua — https://github.com/volodya-rua/NetherFlow (see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE)). Glassnote uses its own name and icon, has no Electron/Node.js runtime, and disables NetherFlow's private relay and install counter.

## Architecture (`v3.0.0`)

- **Pure-Rust Backend (`crates/glassnote-core` + `crates/glassnote-server`)**:
  - Implements **all 19 exact upstream API endpoints** in Rust (zero Node.js, zero `yt-dlp` required):
    - `/api/yt`, `/api/ytm` (YouTube + YouTube Music Songs filter & typo correction)
    - `/api/audius` (Audius 320 kbps)
    - `/api/suggest`, `/api/radio`, `/api/song`
    - `/api/explore`, `/api/charts`, `/api/mood`, `/api/album`
    - `/api/playlist` (YouTube / YTM / Spotify / Apple Music playlist & album importer)
    - `/api/toppods`, `/api/feed`, `/api/media` (Apple podcasts + SSRF-safe RSS/audio proxy)
    - `/api/words` (**AMLL TTML DB → NetEase YRC → Kugou KRC** zlib-decompressed word-by-word lyrics)
    - `/api/videolyrics` (YouTube Music `ANDROID_MUSIC` synced video lyrics)
    - `/api/fs/audio`, `/api/fs/media` (Range-supporting Innertube proxy with **on-disk 256 KB instant-start head cache** & automatic retry/forget on 403/5xx), `/api/fs/ahead`, `DELETE /api/fs/kept`, `/api/fs/cast`
  - **Single-File Embedded Assets (`build.rs` + `embedded_ui.rs`)**: All 204 offline OFL/Apache fonts, all 1,597 Fluent Emojis, all third-party licenses, `index.html`, `island.html`, `legal.html`, `glassnote-bridge.js`, and Glassnote's logo are embedded directly into the Rust binary with `COOP: same-origin` / `COEP: credentialless` headers.
- **Native Tauri v2 Desktop Shell (`src-tauri/`)**:
  - Frameless translucent Windows **Mica / Acrylic** vibrancy loading `main` and the separate always-on-top **`island`** window from the same-origin embedded loopback Rust server.
  - Note: Redline 3D race pack (`race/`, 30 MB) is omitted (`lite: true`) to keep the desktop installer compact and fast.

## Downloads
See [GitHub Releases](https://github.com/bombzyy/glassnote/releases/latest) for `Glassnote_3.0.0_x64-setup.exe`, `glassnote-desktop.exe`, and `glassnote-server.exe`.
