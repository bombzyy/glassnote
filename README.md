# Glassnote v2.0 (Rust Edition)

A free, **GPL-3.0** Rust music player built for exact **NetherFlow** visual/optical parity plus native Rust innovations — powered by **Rust** (`glassnote-core` + `glassnote-server` + **Tauri v2**), streaming directly from **YouTube** (zero-setup pure-Rust **Innertube** `VISIONOS` / `ANDROID_VR`, with `yt-dlp` and Piped fallbacks), **Audius (320 kbps)**, and **Apple iTunes Search API**, with **AMLL TTML DB + NetEase YRC + LRCLIB (Lyricsfile YAML / LRC)** word-synced lyrics.

> **Attribution:** Based on NetherFlow by Volodya.rua — https://github.com/volodya-rua/NetherFlow (see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE)). Glassnote uses its own name and icon.

## What's New in v2.0

- **Zero-`yt-dlp` Pure-Rust YouTube Playback (`youtube.rs`)**: Direct Innertube `visitor_id` + `VISIONOS` (`101`) + `ANDROID_VR` (`28`) stream resolver (Opus `251` / AAC `140`), returning `loudness_db`, auto-level normalization, background next-3-track `/api/prefetch`, and automatic 403 cache invalidation.
- **AMLL TTML DB + NetEase YRC Word-by-Word Lyrics (`lyrics.rs`)**: Hand-made open AMLL TTML DB first (word-density validated, 1 MB cap), then NetEase YRC exact per-word timing, then LRCLIB Lyricsfile YAML / LRC / plain.
- **Exact Vertical Home Stage & Liquid Glass Optics (`styles.css`)**: Vertical flex column (`#folders` optional horizontal `112px` strip, left-aligned monumental `.deck` with cursor 3D tilt parallax, italic-serif underline `.cta` with sliding arrow, `#recent` horizontal `112px` album tiles row), multi-layer `--g-edge` bevels, prismatic `--g-fringe`, rotating conic directional rim light (`--la`), luminous **pearl Play core** (switching to grooved vinyl with cover art), zero film grain in Glass mode, and spring-easing anchored popovers.
- **Full-Viewport `#viz` Beat Ring & Edge Glows (`viz.js`)**: All **8 Beat Ring styles** (`Wave`, `Silk`, `Aura`, `Petals`, `Liquid`, `Nova`, `Vortex`, `Flame`), all **11 Edge Glow styles** (`Wave`, `Bars`, `Neon`, `Glow`, `Frame`, `Dots`, `Aurora`, `Spikes`, `Ripple`, `Rim`, `Trace`), plus optional **Stereo Oscilloscope** ribbon.
- **Upgraded 36 GLSL Shaders + Quality Scaler (`shaders.js`)**: Distinct procedural geometry per shader including 3D raymarched Gyroid, Apollonian gasket, Newton fractal, Voronoi Crystal, Deep Field warp stars, Glass Caustics with beat ripples, and `Low / Medium / High / Ultra` resolution scaling.
- **27 Lyric Animations + Particle FX + Extreme Cut Mode (`lyrics.js`)**: Particle bursts for `Shatter`, `Fireworks`, and `Swarm`, refined 3D transforms (`Cylinder`, `Globe`, `Helix`, `DNA`, `Tornado`, `Knot`, `Möbius`, `Orbit`, `Atom`, `Tunnel`, `Cube`), and **Extreme Lyrics Cuts** (`Slam`, `Echo`, `Marker`, `VHS`, `Typewriter`, `Decode`, `Chrome`, `Neon`, `Split-flap`, `Strobe`, `Highlighter`, `Ripple` + kick flash).
- **Refined 12 Timelines (`timeline.js`)**: Glass-tube `Liquid` meniscus + moving bubbles, `Chapters` section bars, glowing `Fuse` spark, crisp 2x DPR playhead.
- **DJ Crossfade, Loudness Normalization, Quality Badge & Playlists (`app.js` / `audio-dsp.js`)**: Dual `<audio>` deck A/B crossfade (`0–12s`), live codec/bitrate/dB readout, URL paste link import (`/api/resolve-link`), persisted recent searches, time-of-day Explore mixes, playlist drag-and-drop reorder / search-inside / rename / track removal, and **`Ctrl+K` Command Palette**.
- **Separate Native Always-On-Top Dynamic Island (`island.html` + `src-tauri/`)**: Independent frameless transparent Island window synced over Tauri events (`Ctrl+Alt+I`), keeping the main window intact behind it.

## Running Locally

```bash
# Native Tauri v2 PC Desktop App
cargo install tauri-cli --version "^2"
cargo tauri dev

# Standalone Rust Server (no WebKit libs needed)
cargo run -p glassnote-server
```
