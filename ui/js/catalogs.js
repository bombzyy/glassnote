// Glassnote visual catalogs (moods, 32 font pairs, 36 shader backgrounds, 27 lyric animations, 12 timeline styles).
// Based on NetherFlow design catalog by Volodya.rua (https://github.com/volodya-rua/NetherFlow) — GPL-3.0.

export const MOODS = [
  {
    "name": "Ember",
    "bg": "#0b0503",
    "a": "#ff4a1c",
    "b": "#ffb21e",
    "ink": "#f6ede4",
    "fx": [
      1.0,
      1.0,
      1.0,
      1.0
    ]
  },
  {
    "name": "Acid",
    "bg": "#040603",
    "a": "#d4ff1a",
    "b": "#18ff9c",
    "ink": "#eef4e2",
    "fx": [
      1.3,
      1.4,
      1.7,
      1.4
    ]
  },
  {
    "name": "Ultra",
    "bg": "#07040f",
    "a": "#a066ff",
    "b": "#ff3fb4",
    "ink": "#f1ebff",
    "fx": [
      1.0,
      1.1,
      1.0,
      1.2
    ]
  },
  {
    "name": "Glacier",
    "bg": "#02060b",
    "a": "#5ce9ff",
    "b": "#3557ff",
    "ink": "#e8f5ff",
    "fx": [
      0.7,
      0.8,
      0.6,
      0.8
    ]
  },
  {
    "name": "Venom",
    "bg": "#090306",
    "a": "#ff2357",
    "b": "#7a1fff",
    "ink": "#fbe9ef",
    "fx": [
      1.2,
      1.3,
      1.2,
      1.5
    ]
  },
  {
    "name": "Bone",
    "bg": "#0a0908",
    "a": "#efe6d2",
    "b": "#9c8a6a",
    "ink": "#f2efe8",
    "fx": [
      0.8,
      0.7,
      0.5,
      0.5
    ]
  },
  {
    "name": "Midnight Drive",
    "bg": "#03040c",
    "a": "#ff5ea8",
    "b": "#2b7bff",
    "ink": "#eef0ff",
    "fx": [
      1.1,
      1.0,
      1.3,
      1.2
    ]
  },
  {
    "name": "Jade",
    "bg": "#020806",
    "a": "#00e6a0",
    "b": "#0b6e4f",
    "ink": "#e6fff6",
    "fx": [
      0.9,
      0.9,
      0.8,
      1.0
    ]
  },
  {
    "name": "Solar",
    "bg": "#0a0700",
    "a": "#ffd23f",
    "b": "#ff7b00",
    "ink": "#fff7e0",
    "fx": [
      1.0,
      1.2,
      1.1,
      1.3
    ]
  },
  {
    "name": "Rose Quartz",
    "bg": "#0b0507",
    "a": "#ffa3c4",
    "b": "#b56cff",
    "ink": "#fff0f5",
    "fx": [
      0.8,
      0.9,
      0.7,
      0.9
    ]
  },
  {
    "name": "Blood Moon",
    "bg": "#070101",
    "a": "#ff1a1a",
    "b": "#5a0000",
    "ink": "#f7e6e6",
    "fx": [
      1.4,
      1.5,
      0.9,
      1.6
    ]
  },
  {
    "name": "Deep Sea",
    "bg": "#010509",
    "a": "#19c3ff",
    "b": "#00ffd0",
    "ink": "#e3f8ff",
    "fx": [
      0.6,
      1.2,
      0.5,
      1.0
    ]
  },
  {
    "name": "Vapor",
    "bg": "#06040a",
    "a": "#7df9ff",
    "b": "#ff71ce",
    "ink": "#f5edff",
    "fx": [
      1.0,
      1.0,
      1.0,
      1.1
    ]
  },
  {
    "name": "Rust",
    "bg": "#0a0603",
    "a": "#d8692f",
    "b": "#6b8f71",
    "ink": "#f3eadf",
    "fx": [
      1.1,
      0.9,
      0.7,
      0.8
    ]
  },
  {
    "name": "Lime Noir",
    "bg": "#050505",
    "a": "#b6ff00",
    "b": "#ffffff",
    "ink": "#f4f4f4",
    "fx": [
      1.5,
      0.6,
      1.4,
      0.7
    ]
  },
  {
    "name": "Mono",
    "bg": "#070707",
    "a": "#ffffff",
    "b": "#6e6e6e",
    "ink": "#f2f2f2",
    "fx": [
      0.9,
      1.0,
      0.8,
      1.0
    ]
  },
  {
    "name": "Aurora",
    "bg": "#020610",
    "a": "#4dff9a",
    "b": "#9b5cff",
    "ink": "#eaf6ff",
    "fx": [
      0.7,
      1.6,
      0.7,
      1.3
    ]
  },
  {
    "name": "Candy",
    "bg": "#0a0409",
    "a": "#ff4fd8",
    "b": "#ffe14f",
    "ink": "#fff0fb",
    "fx": [
      1.2,
      1.2,
      1.5,
      1.2
    ]
  },
  {
    "name": "Neon Tokyo",
    "bg": "#05030c",
    "a": "#ff2fd6",
    "b": "#00e5ff",
    "ink": "#f6ecff",
    "fx": [
      1.1,
      1.2,
      1.4,
      1.4
    ]
  },
  {
    "name": "Sakura",
    "bg": "#0c0608",
    "a": "#ffb7d5",
    "b": "#ff6f91",
    "ink": "#fff2f7",
    "fx": [
      0.8,
      0.9,
      0.6,
      0.9
    ]
  },
  {
    "name": "Inferno",
    "bg": "#0b0200",
    "a": "#ff3d00",
    "b": "#ffcc00",
    "ink": "#fff1e6",
    "fx": [
      1.3,
      1.5,
      1.5,
      1.6
    ]
  },
  {
    "name": "Toxic",
    "bg": "#030803",
    "a": "#39ff14",
    "b": "#c6ff00",
    "ink": "#effff0",
    "fx": [
      1.2,
      1.3,
      1.2,
      1.3
    ]
  },
  {
    "name": "Arctic",
    "bg": "#03070b",
    "a": "#bfefff",
    "b": "#6ab7ff",
    "ink": "#f0faff",
    "fx": [
      0.7,
      0.7,
      0.5,
      0.7
    ]
  },
  {
    "name": "Royal",
    "bg": "#06040d",
    "a": "#7b5cff",
    "b": "#ffd166",
    "ink": "#f3efff",
    "fx": [
      0.9,
      1.0,
      0.8,
      1.1
    ]
  },
  {
    "name": "Peach",
    "bg": "#0b0605",
    "a": "#ffab76",
    "b": "#ff6b6b",
    "ink": "#fff3ec",
    "fx": [
      0.9,
      0.9,
      0.8,
      0.9
    ]
  },
  {
    "name": "Matrix",
    "bg": "#000500",
    "a": "#00ff66",
    "b": "#008f39",
    "ink": "#e6ffee",
    "fx": [
      1.0,
      0.8,
      1.3,
      1.1
    ]
  },
  {
    "name": "Copper",
    "bg": "#090504",
    "a": "#e08e45",
    "b": "#b3541e",
    "ink": "#f8ece2",
    "fx": [
      1.0,
      0.9,
      0.7,
      0.9
    ]
  },
  {
    "name": "Twilight",
    "bg": "#04040c",
    "a": "#f7797d",
    "b": "#6c5ce7",
    "ink": "#f2efff",
    "fx": [
      0.8,
      1.1,
      0.7,
      1.0
    ]
  },
  {
    "name": "Gold Rush",
    "bg": "#080600",
    "a": "#ffd700",
    "b": "#c08b00",
    "ink": "#fffbe6",
    "fx": [
      1.0,
      1.1,
      0.9,
      1.4
    ]
  },
  {
    "name": "Electric Blue",
    "bg": "#01030b",
    "a": "#2f6bff",
    "b": "#00d4ff",
    "ink": "#eaf2ff",
    "fx": [
      1.2,
      1.2,
      1.3,
      1.3
    ]
  },
  {
    "name": "Supernova",
    "bg": "#070308",
    "a": "#ffe39a",
    "b": "#ff3d7f",
    "ink": "#fff4ec",
    "fx": [
      1.2,
      1.3,
      1.2,
      1.5
    ]
  },
  {
    "name": "Oil Slick",
    "bg": "#030507",
    "a": "#14e3c5",
    "b": "#b54dff",
    "ink": "#eafffb",
    "fx": [
      1.0,
      1.5,
      0.9,
      1.2
    ]
  },
  {
    "name": "Hologram",
    "bg": "#06060d",
    "a": "#c4b5ff",
    "b": "#8affd6",
    "ink": "#f4f2ff",
    "fx": [
      0.9,
      1.2,
      0.8,
      1.1
    ]
  },
  {
    "name": "Cyberpunk",
    "bg": "#08070a",
    "a": "#fcee0a",
    "b": "#00e8ff",
    "ink": "#fbfbe8",
    "fx": [
      1.3,
      1.1,
      1.5,
      1.4
    ]
  },
  {
    "name": "Eclipse",
    "bg": "#020203",
    "a": "#ffe1a1",
    "b": "#3d5cff",
    "ink": "#f7f3ea",
    "fx": [
      0.8,
      0.8,
      0.6,
      1.3
    ]
  },
  {
    "name": "Magma",
    "bg": "#0a0302",
    "a": "#ff5a1f",
    "b": "#ff1f8e",
    "ink": "#fff0ea",
    "fx": [
      1.3,
      1.4,
      1.3,
      1.5
    ]
  },
  {
    "name": "Tropic",
    "bg": "#03080a",
    "a": "#ff8a5c",
    "b": "#2ec4b6",
    "ink": "#fff4ee",
    "fx": [
      1.0,
      1.1,
      1.0,
      1.1
    ]
  },
  {
    "name": "Matcha",
    "bg": "#050805",
    "a": "#b5e07a",
    "b": "#f2a7c3",
    "ink": "#f6fbef",
    "fx": [
      0.8,
      0.9,
      0.6,
      0.9
    ]
  },
  {
    "name": "Anaglyph",
    "bg": "#050506",
    "a": "#ff1f4b",
    "b": "#00f0ff",
    "ink": "#f5f5f7",
    "fx": [
      1.2,
      1.0,
      1.3,
      1.3
    ]
  },
  {
    "name": "Fire & Ice",
    "bg": "#04050a",
    "a": "#ff6a1f",
    "b": "#2ab8ff",
    "ink": "#f2f6ff",
    "fx": [
      1.1,
      1.3,
      1.1,
      1.3
    ]
  },
  {
    "name": "Rose Gold",
    "bg": "#0b0607",
    "a": "#f7b3a7",
    "b": "#d9a35b",
    "ink": "#fff3ef",
    "fx": [
      0.9,
      0.9,
      0.7,
      1.0
    ]
  },
  {
    "name": "Opal",
    "bg": "#050709",
    "a": "#9ff7ec",
    "b": "#ffc4a3",
    "ink": "#f6fffd",
    "fx": [
      0.8,
      1.1,
      0.7,
      1.0
    ]
  },
  {
    "name": "Crimson Noir",
    "bg": "#050404",
    "a": "#ff2a2a",
    "b": "#f2f2f2",
    "ink": "#f5f1f1",
    "fx": [
      1.2,
      0.8,
      1.0,
      1.2
    ]
  },
  {
    "name": "Amethyst",
    "bg": "#06030b",
    "a": "#b36bff",
    "b": "#5c2bd6",
    "ink": "#f4ecff",
    "fx": [
      0.9,
      1.2,
      0.8,
      1.2
    ]
  },
  {
    "name": "Moonlight",
    "bg": "#03040a",
    "a": "#dfe7ff",
    "b": "#7d8cff",
    "ink": "#f2f5ff",
    "fx": [
      0.7,
      0.8,
      0.5,
      0.9
    ]
  },
  {
    "name": "Rave",
    "bg": "#050309",
    "a": "#c6ff00",
    "b": "#8c1eff",
    "ink": "#f7ffe6",
    "fx": [
      1.4,
      1.4,
      1.6,
      1.5
    ]
  },
  {
    "name": "Lagoon",
    "bg": "#020809",
    "a": "#1fe0d0",
    "b": "#ff7a59",
    "ink": "#e9fffd",
    "fx": [
      0.9,
      1.1,
      0.8,
      1.1
    ]
  },
  {
    "name": "Sunset Strip",
    "bg": "#0a0408",
    "a": "#ff9a3c",
    "b": "#c2185b",
    "ink": "#fff1e8",
    "fx": [
      1.0,
      1.1,
      0.9,
      1.2
    ]
  },
  {
    "name": "Lavender Haze",
    "bg": "#07050b",
    "a": "#cdb4ff",
    "b": "#ff9ecd",
    "ink": "#f8f3ff",
    "fx": [
      0.8,
      1.0,
      0.6,
      0.9
    ]
  },
  {
    "name": "Emerald City",
    "bg": "#010805",
    "a": "#00d47e",
    "b": "#e9c46a",
    "ink": "#ecfff6",
    "fx": [
      1.0,
      1.0,
      0.9,
      1.2
    ]
  },
  {
    "name": "Cobalt",
    "bg": "#01040b",
    "a": "#3d7bff",
    "b": "#e6ecff",
    "ink": "#eef3ff",
    "fx": [
      1.1,
      0.9,
      1.0,
      1.1
    ]
  },
  {
    "name": "Ruby",
    "bg": "#0a0205",
    "a": "#e0115f",
    "b": "#ff8fab",
    "ink": "#ffeef3",
    "fx": [
      1.1,
      1.2,
      1.0,
      1.3
    ]
  },
  {
    "name": "Citrus",
    "bg": "#080700",
    "a": "#fff23a",
    "b": "#ff8a00",
    "ink": "#fffbe3",
    "fx": [
      1.2,
      1.1,
      1.3,
      1.2
    ]
  },
  {
    "name": "Mint Chip",
    "bg": "#040706",
    "a": "#98ffcc",
    "b": "#7b4a2a",
    "ink": "#f0fff7",
    "fx": [
      0.8,
      0.9,
      0.7,
      0.9
    ]
  },
  {
    "name": "Thunderstorm",
    "bg": "#030407",
    "a": "#ffe14d",
    "b": "#5b6bff",
    "ink": "#f3f4ff",
    "fx": [
      1.3,
      1.4,
      1.4,
      1.5
    ]
  },
  {
    "name": "Desert Night",
    "bg": "#0a0604",
    "a": "#e9b872",
    "b": "#c1440e",
    "ink": "#fbf1e4",
    "fx": [
      0.9,
      0.8,
      0.6,
      0.9
    ]
  },
  {
    "name": "Nebula Pink",
    "bg": "#07030a",
    "a": "#ff4fa3",
    "b": "#3dd6ff",
    "ink": "#fff0f8",
    "fx": [
      1.0,
      1.3,
      0.9,
      1.3
    ]
  },
  {
    "name": "Plasma Core",
    "bg": "#03020a",
    "a": "#ff00e5",
    "b": "#00b3ff",
    "ink": "#fbeeff",
    "fx": [
      1.3,
      1.5,
      1.4,
      1.6
    ]
  },
  {
    "name": "Autumn",
    "bg": "#090402",
    "a": "#ff8c1a",
    "b": "#a4161a",
    "ink": "#fff2e5",
    "fx": [
      1.0,
      1.0,
      0.8,
      1.0
    ]
  },
  {
    "name": "Velvet",
    "bg": "#080206",
    "a": "#b5179e",
    "b": "#f72585",
    "ink": "#ffeefa",
    "fx": [
      0.9,
      1.1,
      0.8,
      1.2
    ]
  }
];

export const FONT_PAIRS = [
  {
    "name": "Poster",
    "poster": "'Anton'",
    "serif": "'Instrument Serif'",
    "lh": 1.05,
    "glow": false
  },
  {
    "name": "Vogue",
    "poster": "'Abril Fatface'",
    "serif": "'Playfair Display'",
    "lh": 1.08,
    "glow": false
  },
  {
    "name": "Neon",
    "poster": "'Tilt Neon'",
    "serif": "'Yellowtail'",
    "lh": 1.08,
    "glow": true
  },
  {
    "name": "Arcade",
    "poster": "'Press Start 2P'",
    "serif": "'VT323'",
    "lh": 1.3,
    "glow": false
  },
  {
    "name": "Vinyl",
    "poster": "'Rubik Vinyl'",
    "serif": "'DM Serif Display'",
    "lh": 1.06,
    "glow": false
  },
  {
    "name": "Glitch",
    "poster": "'Rubik Glitch'",
    "serif": "'Space Mono'",
    "lh": 1.06,
    "glow": false
  },
  {
    "name": "Graffiti",
    "poster": "'Sedgwick Ave Display'",
    "serif": "'Permanent Marker'",
    "lh": 1.1,
    "glow": false
  },
  {
    "name": "Cyber",
    "poster": "'Orbitron'",
    "serif": "'Chakra Petch'",
    "lh": 1.12,
    "glow": false
  },
  {
    "name": "Wide",
    "poster": "'Unbounded'",
    "serif": "'Cormorant Garamond'",
    "lh": 1.1,
    "glow": false
  },
  {
    "name": "Stencil",
    "poster": "'Black Ops One'",
    "serif": "'Special Elite'",
    "lh": 1.06,
    "glow": false
  },
  {
    "name": "Bubble",
    "poster": "'Bagel Fat One'",
    "serif": "'Pacifico'",
    "lh": 1.08,
    "glow": false
  },
  {
    "name": "Melt",
    "poster": "'Climate Crisis'",
    "serif": "'Libre Bodoni'",
    "lh": 1.06,
    "glow": false
  },
  {
    "name": "Gothic",
    "poster": "'Pirata One'",
    "serif": "'IM Fell English'",
    "lh": 1.04,
    "glow": false
  },
  {
    "name": "Voxel",
    "poster": "'Nabla'",
    "serif": "'Instrument Serif'",
    "lh": 1.12,
    "glow": false
  },
  {
    "name": "Hype",
    "poster": "'Bungee Spice'",
    "serif": "'Shrikhand'",
    "lh": 1.06,
    "glow": false
  },
  {
    "name": "Glaze",
    "poster": "'Kalnia Glaze'",
    "serif": "'Libre Bodoni'",
    "lh": 1.06,
    "glow": false
  },
  {
    "name": "Foil",
    "poster": "'Foldit'",
    "serif": "'Chakra Petch'",
    "lh": 1.04,
    "glow": false
  },
  {
    "name": "Groove",
    "poster": "'Fraunces'",
    "serif": "'Fraunces'",
    "lh": 1.04,
    "glow": false
  },
  {
    "name": "Epic",
    "poster": "'Cinzel'",
    "serif": "'Cormorant Garamond'",
    "lh": 1.04,
    "glow": false
  },
  {
    "name": "Disco",
    "poster": "'Monoton'",
    "serif": "'Pacifico'",
    "lh": 1.06,
    "glow": true
  },
  {
    "name": "Deco",
    "poster": "'Limelight'",
    "serif": "'Poiret One'",
    "lh": 1.06,
    "glow": false
  },
  {
    "name": "Haunt",
    "poster": "'Nosifer'",
    "serif": "'IM Fell English'",
    "lh": 1.16,
    "glow": false
  },
  {
    "name": "Rodeo",
    "poster": "'Sancreek'",
    "serif": "'Yellowtail'",
    "lh": 1.06,
    "glow": false
  },
  {
    "name": "Waltz",
    "poster": "'Corinthia'",
    "serif": "'Cormorant Garamond'",
    "lh": 1.16,
    "glow": false
  },
  {
    "name": "Brush",
    "poster": "'Kaushan Script'",
    "serif": "'Kaushan Script'",
    "lh": 1.1,
    "glow": false
  },
  {
    "name": "Bounce",
    "poster": "'Shantell Sans'",
    "serif": "'Shantell Sans'",
    "lh": 1.1,
    "glow": false
  },
  {
    "name": "Varsity",
    "poster": "'Anybody'",
    "serif": "'Anybody'",
    "lh": 1.02,
    "glow": false
  },
  {
    "name": "Marquee",
    "poster": "'Doto'",
    "serif": "'Space Mono'",
    "lh": 1.1,
    "glow": true
  },
  {
    "name": "Gummy",
    "poster": "'Sour Gummy'",
    "serif": "'Sour Gummy'",
    "lh": 1.06,
    "glow": false
  },
  {
    "name": "Boom",
    "poster": "'Bangers'",
    "serif": "'Permanent Marker'",
    "lh": 1.04,
    "glow": false
  },
  {
    "name": "Letter",
    "poster": "'Special Elite'",
    "serif": "'Xanh Mono'",
    "lh": 1.1,
    "glow": false
  },
  {
    "name": "Laser",
    "poster": "'Tilt Prism'",
    "serif": "'Space Mono'",
    "lh": 1.08,
    "glow": true
  }
];

export const SHADER_THEMES = [
  "Smoke", "Aurora", "Liquid", "Lava", "Rings", "Nebula", "Prism", "Silk",
  "Mesh", "Fireflies", "Black Hole", "Tunnel", "Storm", "Kaleido", "Gyroid", "Mandala",
  "Fractal", "Julia", "Crystal", "Cosmos", "Galaxy", "Plasma", "Ribbons", "Synapse",
  "Halo", "Bloom", "Hyperbolic", "Apollonian", "Newton", "Coral", "Mandelbrot", "Vortex",
  "Deep Field", "Ridges", "Rosette", "Moiré", "Gradient", "Cover"
];

export const APP_SKINS = [
  { id: "default", name: "Default", desc: "Pure mood & shader stage" },
  { id: "glass", name: "Glass", desc: "Clear refractive glass with rippling light caustics" },
  { id: "paper", name: "Ink Paper", desc: "Warm notebook sheet with crisp dark ink" },
  { id: "obsidian", name: "Obsidian", desc: "Deep studio black with restrained highlights" },
  { id: "cyber", name: "Neon City", desc: "High-contrast nocturnal horizon glow" },
  { id: "crimson", name: "Velvet", desc: "Cinema crimson dusk atmosphere" },
  { id: "tactical", name: "Tactical", desc: "HUD grid ticks and sharp telemetry typography" }
];

export const LYRIC_ANIMATIONS = [
  { id: "classic", name: "Classic", group: "Clear" },
  { id: "tower", name: "Tower", group: "Clear" },
  { id: "lens", name: "Lens", group: "Clear" },
  { id: "pop", name: "Pop", group: "Clear" },
  { id: "drift", name: "Drift", group: "Clear" },
  { id: "wall", name: "Wall", group: "Clear" },
  { id: "fisheye", name: "Fisheye", group: "Clear" },
  { id: "fisheye-emoji", name: "Fisheye Emoji", group: "Clear" },
  { id: "emoji-stack", name: "Emoji Stack", group: "Clear" },
  { id: "wave", name: "Wave", group: "Motion" },
  { id: "spiral", name: "Spiral", group: "Motion" },
  { id: "shatter", name: "Shatter", group: "Motion" },
  { id: "fireworks", name: "Fireworks", group: "Motion" },
  { id: "swarm", name: "Swarm", group: "Motion" },
  { id: "blackhole", name: "Black Hole", group: "Motion" },
  { id: "cylinder", name: "Cylinder", group: "3D" },
  { id: "globe", name: "Globe", group: "3D" },
  { id: "helix", name: "Helix", group: "3D" },
  { id: "dna", name: "DNA", group: "3D" },
  { id: "tornado", name: "Tornado", group: "3D" },
  { id: "knot", name: "Knot", group: "3D" },
  { id: "mobius", name: "Möbius", group: "3D" },
  { id: "ribbon", name: "Ribbon", group: "Motion" },
  { id: "orbit", name: "Orbit", group: "3D" },
  { id: "atom", name: "Atom", group: "3D" },
  { id: "tunnel", name: "Tunnel", group: "3D" },
  { id: "cube", name: "Cube", group: "3D" }
];

export const TIMELINE_STYLES = [
  "Spectrum", "Aurora", "Prism", "Constellation", "Fuse", "Skyline",
  "Liquid", "Chapters", "Vinyl", "Pulse", "Ribbon", "Ruler"
];

export const EQ_BANDS = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

export const EQ_PRESETS = {
  Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  "Bass Boost": [6, 5.5, 4, 1.5, 0, 0, 0.5, 1, 1.5, 1.5],
  "Deep Sub": [8, 6.5, 3, 0, -1, 0, 0.5, 1, 1.5, 1],
  "Vocal Air": [-2, -1.5, -1, 0, 2.5, 4, 3.5, 2.5, 2, 1.5],
  Electronic: [5, 4.5, 2, 0, -1, 1, 2.5, 3.5, 4.5, 3.5],
  "Hip-Hop": [6, 5, 2.5, 0.5, -1, 0, 1.5, 2, 2.5, 2],
  "Late Night": [3.5, 2.5, 1, -0.5, 0, 0.5, 1, -1.5, -2.5, -3],
  Acoustic: [2, 1.5, 1, 0, 1, 1.5, 2.5, 3, 2, 1.5],
  Rock: [4, 3, 1.5, -0.5, -1, 0.5, 2.5, 3.5, 3, 2.5],
  Club: [7, 5, 3, 0.5, -1, 0.5, 2, 3, 3.5, 2]
};

export const EMOJI_WORDS = {
  fire: "🔥", flame: "🔥", burn: "🔥", hot: "🔥",
  moon: "🌙", night: "🌌", star: "⭐", stars: "✨", sky: "☁️",
  love: "❤️", heart: "💖", dil: "❤️", kiss: "💋",
  rain: "🌧️", storm: "⛈️", thunder: "⚡", lightning: "⚡",
  sun: "☀️", light: "✨", shine: "✨", gold: "✨",
  ocean: "🌊", wave: "🌊", water: "💧", tears: "💧", cry: "😢",
  time: "⏳", clock: "⏰", crown: "👑", king: "👑", queen: "👑",
  music: "🎵", song: "🎶", dance: "💃", party: "🎉",
  eyes: "👀", fly: "🦋", wings: "🕊️", dream: "💭", ghost: "👻",
  cold: "❄️", ice: "🧊", diamond: "💎", money: "💸", car: "🏎️"
};
