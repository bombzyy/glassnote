# Glassnote v1.0 (Rust Edition)

A free, **GPL-3.0** Rust music player recreating the full **NetherFlow** cinematic interface, visual/audio depth, and UX — powered natively by **Rust** (`glassnote-core` + `glassnote-server` + **Tauri v2**), streaming directly from **Audius (320 kbps)**, **YouTube (`yt-dlp` / Piped)**, and **Apple iTunes Search API**, with **LRCLIB / Lyricsfile / TTML** word-synced lyrics.

> **Attribution:** Based on NetherFlow by Volodya.rua — https://github.com/volodya-rua/NetherFlow (see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE)). Glassnote uses its own name and icon.

## Full Feature Parity

- **Exact 3-Row Cinema Frame (No Sidebar)**
  - Frameless header: `← Home`, Brand (`About / Credits`), **`Mood Ember ▾`** pill (`M` cycles all 60 moods), Search (`/`), Library & Explore (`L`), Settings (`S`), Equalizer (`E`), Dynamic Island (`Ctrl+Alt+I`), Fullscreen (`F`).
  - Idle Home Deck: Quick collection folders, monumental **`TURN SILENCE` / *`into song`*** editorial poster hero, `Search any song ⟶` CTA, `Now playing` return chip, and Recently Played strip.
  - **Spinning Vinyl Cover Stage** ↔ **Full-Viewport Lyrics Stage** (toggle by clicking the dock cover thumbnail!).
  - Bottom Dock: Full-width **12-style animated canvas scrubber** (`Spectrum`, `Aurora`, `Prism`, `Constellation`, `Fuse`, `Skyline`, `Liquid`, `Chapters`, `Vinyl`, `Pulse`, `Ribbon`, `Ruler`) + **A–B Loop repeat bar**, **92px spinning circular badge Play button** with pulsing album-art core, `−10s`, `Prev`, `Next`, `+10s`, `Shuffle`, `Repeat (off/all/1)`, `Like`, **Sing/Karaoke mic** (`#singBar` live Voice slider), `Queue (Q)`, `More (…)`, inline **`− sync 0.00 +`** (`[`/`]`), and `0–200%` Volume/Boost slider.
- **60 Color Moods** (`Ember`, `Acid`, `Ultra`, `Glacier`, `Venom`, `Bone`, `Midnight Drive`, ... `Velvet`)
- **36 Procedural WebGL GLSL Shaders + Glass Caustics + Gradient + Cover** (`Smoke`, `Aurora`, `Liquid`, `Lava`, `Rings`, `Nebula`, `Prism`, `Silk`, `Mesh`, `Fireflies`, `Black Hole`, `Tunnel`, `Storm`, `Kaleido`, `Gyroid`, `Mandala`, `Fractal`, `Julia`, `Crystal`, `Cosmos`, `Galaxy`, `Plasma`, `Ribbons`, `Synapse`, `Halo`, `Bloom`, `Hyperbolic`, `Apollonian`, `Newton`, `Coral`, `Mandelbrot`, `Vortex`, `Deep Field`, `Ridges`, `Rosette`, `Moiré`)
- **27 Kinetic Lyrics Animations** (`Classic`, `Tower`, `Lens`, `Pop`, `Drift`, `Wall`, `Fisheye`, `Fisheye Emoji`, `Emoji Stack`, `Wave`, `Spiral`, `Shatter`, `Fireworks`, `Swarm`, `Black Hole`, `Cylinder`, `Globe`, `Helix`, `DNA`, `Tornado`, `Knot`, `Möbius`, `Ribbon`, `Orbit`, `Atom`, `Tunnel`, `Cube`) + emoji matching + vertical `#map` song sections rail!
- **32 Font Pairs** (`Poster`, `Vogue`, `Neon`, `Arcade`, `Vinyl`, `Glitch`, `Graffiti`, `Cyber`, `Wide`, `Stencil`, `Bubble`, `Melt`, `Gothic`, `Voxel`, `Hype`, `Glaze`, `Foil`, `Groove`, `Epic`, `Disco`, `Deco`, `Haunt`, `Rodeo`, `Waltz`, `Brush`, `Bounce`, `Varsity`, `Marquee`, `Gummy`, `Boom`, `Letter`, `Laser`)
- **7 App Skins**: `Default`, `Glass` (refractive glass + caustics), `Ink Paper`, `Obsidian`, `Neon City`, `Velvet`, `Tactical`
- **Interactive Draggable 10-Point SVG Bezier Curve Equalizer** + 10 presets + **Boost (`100%–300%`)** + **Sing / Karaoke Vocal Cut** + **360° Space** (`Off`/`Around`/`Wide`/`Hall`/`Orbit`) + **Clarity**, **Night Mode**, **Crossfeed**
- **Full-Glass Search Dialog** with live autocomplete suggestions (`/api/suggest`), **Top Result card beside first 4 songs**, and source filters (`All`, `Audius 320k`, `YouTube`)
- **Full-Glass Library & Explore Dialog** (`Explore`, `Liked`, `History`, `Playlists`, `Stats`), **Autoplay & Song Radio (`/api/radio`)**, **Drive Mode**, **Shareable Story Card PNG generator**, and **Dynamic Island** (`ui/island.html` + `Ctrl+Alt+I`).

## Running Locally

```bash
# Native Tauri v2 PC Desktop App
cargo install tauri-cli --version "^2"
cargo tauri dev

# Standalone Rust Server (no WebKit libs needed)
cargo run -p glassnote-server
```

Install `yt-dlp` on `PATH` for reliable direct YouTube audio playback.
