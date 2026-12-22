use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

/// Streaming origin for a track.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrackSource {
    YouTube,
    Audius,
    /// Typo-tolerant catalog match (iTunes metadata + HD artwork), resolved to Audius 320kbps or YouTube on play.
    Catalog,
}

impl TrackSource {
    pub fn as_str(&self) -> &'static str {
        match self {
            TrackSource::YouTube => "youtube",
            TrackSource::Audius => "audius",
            TrackSource::Catalog => "catalog",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "youtube" | "yt" => Some(TrackSource::YouTube),
            "audius" | "aud" => Some(TrackSource::Audius),
            "catalog" | "itunes" => Some(TrackSource::Catalog),
            _ => None,
        }
    }
}

impl fmt::Display for TrackSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Search filter controlling which upstream catalogs are queried.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceFilter {
    #[default]
    All,
    YouTube,
    Audius,
}

impl SourceFilter {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.unwrap_or("all").trim().to_ascii_lowercase().as_str() {
            "youtube" | "yt" => SourceFilter::YouTube,
            "audius" | "aud" => SourceFilter::Audius,
            _ => SourceFilter::All,
        }
    }
}

/// Unified track metadata across YouTube and Audius.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Track {
    /// Stable composite key formatted as "{source}:{id}".
    pub uid: String,
    /// Upstream platform identifier.
    pub id: String,
    pub source: TrackSource,
    pub title: String,
    pub artist: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist_handle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    /// Duration in seconds.
    #[serde(default)]
    pub duration_secs: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artwork_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mood: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play_count: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permalink: Option<String>,
}

impl Track {
    pub fn make_uid(source: TrackSource, id: &str) -> String {
        format!("{}:{}", source.as_str(), id)
    }
}

/// Upstream query diagnostic warning (e.g., yt-dlp missing while Audius succeeded).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceNotice {
    pub source: TrackSource,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub query: String,
    pub filter: SourceFilter,
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub notices: Vec<SourceNotice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrendingResponse {
    pub filter: SourceFilter,
    pub genre: Option<String>,
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub notices: Vec<SourceNotice>,
}

/// Resolved upstream direct audio stream descriptor.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedStream {
    pub source: TrackSource,
    pub track_id: String,
    pub direct_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bitrate_kbps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loudness_db: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_epoch_secs: Option<u64>,
}

/// Precision level of returned lyrics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricsSyncMode {
    WordSynced,
    LineSynced,
    Plain,
    Instrumental,
    NotFound,
}

/// Single word/token timing for progressive kinetic typography sweeps.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LyricWord {
    pub text: String,
    pub start_ms: u64,
    pub end_ms: u64,
    /// True when timing came from real word-sync data rather than interpolation.
    #[serde(default)]
    pub exact: bool,
}

/// Single lyric line (supports overlapping vocals via overlapping start_ms/end_ms).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LyricLine {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_ms: Option<u64>,
    #[serde(default)]
    pub words: Vec<LyricWord>,
    /// Optional duet/backing lane index when lines overlap temporally.
    #[serde(default)]
    pub lane: u8,
}

/// Complete lyrics payload returned to the typography engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsPayload {
    pub mode: LyricsSyncMode,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched_artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matched_duration_secs: Option<f64>,
    #[serde(default)]
    pub lines: Vec<LyricLine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plain_text: Option<String>,
    /// Indicates whether word timings were natively provided by Lyricsfile.
    #[serde(default)]
    pub has_exact_word_sync: bool,
    #[serde(default)]
    pub cached: bool,
}

/// User-created playlist persisted locally.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub tracks: Vec<Track>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

/// Typography, reactive shader, mood, timeline, theme, and DSP sound preferences saved with the library.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPreferences {
    /// Selected font pair name (32 pairs, e.g. "Poster", "Vogue", "Neon", "Vinyl", ...)
    #[serde(default = "default_typography_mode")]
    pub typography_mode: String,
    /// Selected lyric animation ID (27 animations, e.g. "tower", "classic", "spiral", "helix", ...)
    #[serde(default = "default_lyric_animation")]
    pub lyric_animation: String,
    /// Selected shader backdrop name (36 GLSL shaders + Gradient + Cover)
    #[serde(default = "default_shader")]
    pub background_shader: String,
    /// Selected app skin ("default" | "glass" | "paper" | "obsidian" | "cyber" | "crimson" | "tactical")
    #[serde(default = "default_theme")]
    pub theme_preset: String,
    /// Selected mood palette name (60 moods, e.g. "Ember", "Glacier", "Midnight Drive", ...)
    #[serde(default = "default_mood")]
    pub mood_name: String,
    /// Selected timeline visualizer style (12 styles, e.g. "Spectrum", "Aurora", "Prism", ...)
    #[serde(default = "default_timeline")]
    pub timeline_style: String,
    /// Blur strength in px (12..=80)
    #[serde(default = "default_glass_blur")]
    pub glass_blur_px: u32,
    /// Base lyric scale multiplier (0.75..=1.5)
    #[serde(default = "default_lyric_scale")]
    pub lyric_scale: f32,
    /// Windows/macOS vibrancy material ("mica" | "acrylic" | "vibrancy" | "liquid_glass")
    #[serde(default = "default_vibrancy")]
    pub vibrancy_mode: String,
    #[serde(default = "default_true")]
    pub interpolate_words: bool,
    #[serde(default = "default_true")]
    pub beat_edges: bool,
    #[serde(default)]
    pub auto_cover_colors: bool,
    #[serde(default = "default_true")]
    pub autoplay: bool,
    #[serde(default)]
    pub eq_enabled: bool,
    /// 10-band graphic EQ gains in dB (-12..=12)
    #[serde(default = "default_eq")]
    pub eq_gains: Vec<f32>,
    /// Output volume boost percentage (100..=300)
    #[serde(default = "default_boost")]
    pub boost_pct: u32,
    /// Vocal suppressor strength for Sing / Karaoke mode (0..=100)
    #[serde(default)]
    pub vocal_reduce_pct: u32,
    /// "off" | "around" | "wide" | "hall" | "orbit"
    #[serde(default = "default_spatial_mode")]
    pub spatial_mode: String,
    #[serde(default)]
    pub crossfeed: bool,
    #[serde(default)]
    pub clarity: bool,
    #[serde(default)]
    pub night_mode: bool,
    #[serde(default)]
    pub spatial_360: bool,
    /// Full-viewport #viz beat ring style ("Wave" | "Silk" | "Aura" | "Petals" | "Liquid" | "Nova" | "Vortex" | "Flame")
    #[serde(default = "default_beat_style")]
    pub beat_style: String,
    /// Screen-edge reactive glow style ("Wave" | "Bars" | "Mirror" | "Soft")
    #[serde(default = "default_edge_style")]
    pub edge_style: String,
    /// Shader render resolution scale ("Low" | "Medium" | "High" | "Ultra")
    #[serde(default = "default_shader_quality")]
    pub shader_quality: String,
    /// Dramatic cut-style Extreme lyrics mode
    #[serde(default)]
    pub extreme_lyrics: bool,
    /// Smooth DJ crossfade duration between tracks in seconds (0 = off, up to 12)
    #[serde(default)]
    pub crossfade_secs: u32,
    /// Auto-level tracks using YouTube loudnessDb metadata
    #[serde(default = "default_true")]
    pub normalize_volume: bool,
    /// Show top #folders horizontal strip on the Home stage
    #[serde(default)]
    pub show_home_folders: bool,
    /// Recently searched queries persisted locally
    #[serde(default)]
    pub recent_searches: Vec<String>,
    /// Show dual-channel stereo oscilloscope ribbon overlay
    #[serde(default)]
    pub oscilloscope: bool,
}

fn default_typography_mode() -> String {
    "Poster".to_string()
}

fn default_lyric_animation() -> String {
    "tower".to_string()
}

fn default_shader() -> String {
    "Smoke".to_string()
}

fn default_theme() -> String {
    "glass".to_string()
}

fn default_mood() -> String {
    "Ember".to_string()
}

fn default_timeline() -> String {
    "Spectrum".to_string()
}

fn default_spatial_mode() -> String {
    "off".to_string()
}

fn default_beat_style() -> String {
    "Wave".to_string()
}

fn default_edge_style() -> String {
    "Wave".to_string()
}

fn default_shader_quality() -> String {
    "High".to_string()
}

fn default_glass_blur() -> u32 {
    36
}

fn default_lyric_scale() -> f32 {
    1.0
}

fn default_vibrancy() -> String {
    "mica".to_string()
}

fn default_eq() -> Vec<f32> {
    vec![0.0; 10]
}

fn default_boost() -> u32 {
    100
}

fn default_true() -> bool {
    true
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self {
            typography_mode: default_typography_mode(),
            lyric_animation: default_lyric_animation(),
            background_shader: default_shader(),
            theme_preset: default_theme(),
            mood_name: default_mood(),
            timeline_style: default_timeline(),
            glass_blur_px: default_glass_blur(),
            lyric_scale: default_lyric_scale(),
            vibrancy_mode: default_vibrancy(),
            interpolate_words: true,
            beat_edges: true,
            auto_cover_colors: false,
            autoplay: true,
            eq_enabled: true,
            eq_gains: default_eq(),
            boost_pct: default_boost(),
            vocal_reduce_pct: 0,
            spatial_mode: default_spatial_mode(),
            crossfeed: false,
            clarity: false,
            night_mode: false,
            spatial_360: false,
            beat_style: default_beat_style(),
            edge_style: default_edge_style(),
            shader_quality: default_shader_quality(),
            extreme_lyrics: false,
            crossfade_secs: 0,
            normalize_volume: true,
            show_home_folders: false,
            recent_searches: Vec::new(),
            oscilloscope: false,
        }
    }
}

/// Local privacy-preserving listening statistics.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ListeningStats {
    #[serde(default)]
    pub total_plays: u64,
    #[serde(default)]
    pub total_seconds_listened: u64,
    #[serde(default)]
    pub artist_plays: HashMap<String, u64>,
    #[serde(default)]
    pub track_plays: HashMap<String, u64>,
}

/// Full local user library state stored at `<data_local_dir>/glassnote/library.json`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LibraryState {
    #[serde(default)]
    pub liked: Vec<Track>,
    #[serde(default)]
    pub history: Vec<Track>,
    #[serde(default)]
    pub playlists: Vec<Playlist>,
    /// Per-track lyric sync offset in milliseconds (key = track.uid).
    #[serde(default)]
    pub lyrics_offsets_ms: HashMap<String, i64>,
    #[serde(default)]
    pub preferences: UserPreferences,
    #[serde(default)]
    pub stats: ListeningStats,
}

/// Diagnostics reported to the desktop UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostics {
    pub version: String,
    pub yt_dlp_available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yt_dlp_version: Option<String>,
    pub audius_endpoint: String,
    pub lrclib_endpoint: String,
    pub library_path: String,
    pub cached_streams: usize,
    pub cached_lyrics: usize,
    pub platform: String,
}

/// Unified error type for glassnote-core.
#[derive(Debug, thiserror::Error)]
pub enum GlassnoteError {
    #[error("network request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("invalid URL: {0}")]
    InvalidUrl(#[from] url::ParseError),

    #[error("unsupported or blocked stream URL: {0}")]
    BlockedUrl(String),

    #[error("yt-dlp is not installed or not on PATH. Install it (e.g. `winget install yt-dlp.yt-dlp` / `brew install yt-dlp` / `pip install yt-dlp`) to enable direct YouTube playback.")]
    YtDlpMissing,

    #[error("upstream source error ({source_name}): {message}")]
    Upstream {
        source_name: &'static str,
        message: String,
    },

    #[error("track not found: {0}")]
    NotFound(String),

    #[error("storage error: {0}")]
    Storage(#[from] std::io::Error),

    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("invalid input: {0}")]
    BadRequest(String),
}
