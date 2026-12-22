use crate::models::{GlassnoteError, LyricLine, LyricWord, LyricsPayload, LyricsSyncMode};
use regex::Regex;
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use tokio::sync::RwLock;

pub const LRCLIB_BASE: &str = "https://lrclib.net";
const USER_AGENT: &str = "Glassnote/2.0.0 (https://github.com/bombzyy/glassnote)";
const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";

#[derive(Clone)]
pub struct LyricsClient {
    http: Client,
    cache: Arc<RwLock<HashMap<String, LyricsPayload>>>,
}

#[derive(Debug, Deserialize)]
struct NcmSearchResp {
    result: Option<NcmSearchResult>,
}

#[derive(Debug, Deserialize)]
struct NcmSearchResult {
    #[serde(default)]
    songs: Vec<NcmSong>,
}

#[derive(Debug, Deserialize)]
struct NcmSong {
    id: u64,
    name: String,
    #[serde(default)]
    ar: Vec<NcmArtist>,
    #[serde(default)]
    dt: u64,
}

#[derive(Debug, Deserialize)]
struct NcmArtist {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct NcmLyricResp {
    yrc: Option<NcmLyricBody>,
    lrc: Option<NcmLyricBody>,
}

#[derive(Debug, Deserialize)]
struct NcmLyricBody {
    lyric: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibRecord {
    track_name: Option<String>,
    artist_name: Option<String>,
    duration: Option<f64>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    has_word_sync: bool,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
    lyricsfile: Option<String>,
}

impl LyricsClient {
    pub fn new(http: Client) -> Self {
        Self {
            http,
            cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn cached_count(&self) -> usize {
        self.cache.read().await.len()
    }

    /// Multi-tier word-synced lyrics waterfall:
    /// 1. Open AMLL TTML DB (hand-made word-by-word timing, keyed by NetEase id)
    /// 2. NetEase Cloud Music YRC (exact word-by-word timing)
    /// 3. LRCLIB exact `/api/get` & fuzzy `/api/search` (Lyricsfile YAML -> LRC -> plain)
    /// 4. NetEase line-synced LRC fallback when LRCLIB misses
    pub async fn fetch_lyrics(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_secs: Option<u64>,
    ) -> Result<LyricsPayload, GlassnoteError> {
        let (clean_title, clean_artist) = clean_track_metadata(title, artist);
        let cache_key = format!(
            "{}|{}|{}",
            clean_title.to_ascii_lowercase(),
            clean_artist.to_ascii_lowercase(),
            duration_secs.unwrap_or(0)
        );

        if let Some(mut hit) = self.cache.read().await.get(&cache_key).cloned() {
            hit.cached = true;
            return Ok(hit);
        }

        // Run AMLL/NetEase word-sync lookup concurrently with LRCLIB lookup for snappy latency.
        let (word_res, lrc_res) = tokio::join!(
            self.fetch_amll_or_netease(&clean_title, &clean_artist, duration_secs),
            self.fetch_lrclib_best(&clean_title, &clean_artist, album, duration_secs)
        );

        let payload = if let Some(exact_words) = word_res.as_ref().filter(|p| p.has_exact_word_sync) {
            exact_words.clone()
        } else if let Some(lrclib_p) = lrc_res.filter(|p| p.mode != LyricsSyncMode::NotFound) {
            if lrclib_p.has_exact_word_sync || lrclib_p.mode == LyricsSyncMode::LineSynced {
                lrclib_p
            } else if let Some(ncm_lrc) = word_res.filter(|p| p.mode == LyricsSyncMode::LineSynced) {
                ncm_lrc
            } else {
                lrclib_p
            }
        } else if let Some(ncm_fallback) = word_res {
            ncm_fallback
        } else {
            LyricsPayload {
                mode: LyricsSyncMode::NotFound,
                source: "amll/netease/lrclib".to_string(),
                matched_title: None,
                matched_artist: None,
                matched_duration_secs: None,
                lines: Vec::new(),
                plain_text: None,
                has_exact_word_sync: false,
                cached: false,
            }
        };

        if payload.mode != LyricsSyncMode::NotFound {
            self.cache.write().await.insert(cache_key, payload.clone());
        }
        Ok(payload)
    }

    async fn fetch_lrclib_best(
        &self,
        clean_title: &str,
        clean_artist: &str,
        album: Option<&str>,
        duration_secs: Option<u64>,
    ) -> Option<LyricsPayload> {
        // Tier 1: exact /api/get
        let exact_attempt = self
            .try_get_exact(clean_title, clean_artist, album, duration_secs)
            .await;

        if let Ok(Some(record)) = exact_attempt {
            return Some(build_payload_from_record(record));
        }

        // Tier 2: fuzzy /api/search
        let search_query = if clean_artist.is_empty() {
            clean_title.to_string()
        } else {
            format!("{} {}", clean_artist, clean_title)
        };
        let candidates = self.search_lrclib(&search_query).await.unwrap_or_default();
        if let Some(rec) = pick_best_record(candidates, clean_title, clean_artist, duration_secs) {
            return Some(build_payload_from_record(rec));
        }

        // Fallback search using cleaned title alone when artist string is noisy.
        let alt = self.search_lrclib(clean_title).await.unwrap_or_default();
        pick_best_record(alt, clean_title, clean_artist, duration_secs).map(build_payload_from_record)
    }

    async fn fetch_amll_or_netease(
        &self,
        clean_title: &str,
        clean_artist: &str,
        duration_secs: Option<u64>,
    ) -> Option<LyricsPayload> {
        if clean_title.is_empty() {
            return None;
        }
        let q = format!("{} {}", clean_title, clean_artist).trim().to_string();
        let search_resp = self
            .http
            .get("https://music.163.com/api/cloudsearch/pc")
            .header("User-Agent", BROWSER_UA)
            .header("Referer", "https://music.163.com/")
            .timeout(std::time::Duration::from_secs(6))
            .query(&[("s", q.as_str()), ("type", "1"), ("limit", "10")])
            .send()
            .await
            .ok()?;
        let parsed: NcmSearchResp = search_resp.json().await.ok()?;
        let songs = parsed.result?.songs;
        let who = clean_artist.to_ascii_lowercase();
        let hit = songs.into_iter().find(|s| {
            let dur_ok = match duration_secs {
                Some(d) if d > 0 => ((s.dt as f64 / 1000.0) - d as f64).abs() <= 4.0,
                _ => true,
            };
            let artist_ok = who.is_empty()
                || s.ar.iter().any(|a| {
                    let an = a.name.to_ascii_lowercase();
                    an.len() > 1 && (who.contains(&an) || an.contains(&who))
                });
            dur_ok && artist_ok && same_song_name(&s.name, clean_title)
        })?;

        let matched_artist = hit
            .ar
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let matched_dur = Some(hit.dt as f64 / 1000.0);

        // 1. Open, hand-made AMLL TTML DB (cap 1 MB, must be genuinely word-by-word)
        let amll_url = format!(
            "https://raw.githubusercontent.com/amll-dev/amll-ttml-db/refs/heads/main/ncm-lyrics/{}.ttml",
            hit.id
        );
        if let Ok(resp) = self
            .http
            .get(&amll_url)
            .header("User-Agent", BROWSER_UA)
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(bytes) = resp.bytes().await {
                    if bytes.len() <= 1_000_000 {
                        if let Ok(xml) = std::str::from_utf8(&bytes) {
                            let lines = parse_ttml(xml);
                            let word_timed_lines =
                                lines.iter().filter(|l| l.words.iter().filter(|w| w.exact).count() > 1).count();
                            if !lines.is_empty() && word_timed_lines * 2 >= lines.len() {
                                return Some(LyricsPayload {
                                    mode: LyricsSyncMode::WordSynced,
                                    source: "amll (ttml)".to_string(),
                                    matched_title: Some(hit.name),
                                    matched_artist: Some(matched_artist),
                                    matched_duration_secs: matched_dur,
                                    lines,
                                    plain_text: None,
                                    has_exact_word_sync: true,
                                    cached: false,
                                });
                            }
                        }
                    }
                }
            }
        }

        // 2. NetEase YRC exact word timing, or LRC fallback
        let lyr_url = format!(
            "https://music.163.com/api/song/lyric/v1?id={}&lv=0&yv=0",
            hit.id
        );
        let lyr_resp = self
            .http
            .get(&lyr_url)
            .header("User-Agent", BROWSER_UA)
            .header("Referer", "https://music.163.com/")
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await
            .ok()?;
        let body: NcmLyricResp = lyr_resp.json().await.ok()?;

        if let Some(yrc) = body.yrc.and_then(|y| y.lyric).filter(|s| !s.trim().is_empty()) {
            let mut lines = parse_yrc(&yrc);
            if !lines.is_empty() {
                assign_overlap_lanes(&mut lines);
                return Some(LyricsPayload {
                    mode: LyricsSyncMode::WordSynced,
                    source: "netease (yrc)".to_string(),
                    matched_title: Some(hit.name),
                    matched_artist: Some(matched_artist),
                    matched_duration_secs: matched_dur,
                    lines,
                    plain_text: None,
                    has_exact_word_sync: true,
                    cached: false,
                });
            }
        }

        if let Some(lrc_raw) = body.lrc.and_then(|l| l.lyric).filter(|s| !s.trim().is_empty()) {
            if !lrc_raw.contains("纯音乐") {
                static CREDIT_RE: OnceLock<Regex> = OnceLock::new();
                let credit_re = CREDIT_RE.get_or_init(|| {
                    Regex::new(r"(?i)^\s*(\[[^\]]*\])*\s*(作词|作曲|编曲|制作人?|混音|母带|和声|吉他|贝斯|鼓|弦乐|lyricist|composer|producer|arranger|mix(ing)?|master(ing)?|lyrics|music|written by)\s*[:：]").unwrap()
                });
                let cleaned: String = lrc_raw
                    .lines()
                    .filter(|l| !credit_re.is_match(l))
                    .collect::<Vec<_>>()
                    .join("\n");
                let mut lines = parse_lrc(&cleaned, matched_dur);
                if !lines.is_empty() {
                    assign_overlap_lanes(&mut lines);
                    return Some(LyricsPayload {
                        mode: LyricsSyncMode::LineSynced,
                        source: "netease (lrc)".to_string(),
                        matched_title: Some(hit.name),
                        matched_artist: Some(matched_artist),
                        matched_duration_secs: matched_dur,
                        lines,
                        plain_text: None,
                        has_exact_word_sync: false,
                        cached: false,
                    });
                }
            }
        }
        None
    }

    async fn try_get_exact(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_secs: Option<u64>,
    ) -> Result<Option<LrcLibRecord>, GlassnoteError> {
        if title.is_empty() || artist.is_empty() {
            return Ok(None);
        }
        let mut params = vec![
            ("track_name", title.to_string()),
            ("artist_name", artist.to_string()),
        ];
        if let Some(a) = album.filter(|s| !s.trim().is_empty()) {
            params.push(("album_name", a.trim().to_string()));
        }
        if let Some(d) = duration_secs.filter(|&d| d > 0) {
            params.push(("duration", d.to_string()));
        }

        let resp = self
            .http
            .get(format!("{}/api/get", LRCLIB_BASE))
            .header("User-Agent", USER_AGENT)
            .query(&params)
            .send()
            .await?;

        if resp.status().as_u16() == 404 {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(GlassnoteError::Upstream {
                source_name: "lrclib",
                message: format!("HTTP {}", resp.status()),
            });
        }
        Ok(Some(resp.json::<LrcLibRecord>().await?))
    }

    async fn search_lrclib(&self, query: &str) -> Result<Vec<LrcLibRecord>, GlassnoteError> {
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }
        let resp = self
            .http
            .get(format!("{}/api/search", LRCLIB_BASE))
            .header("User-Agent", USER_AGENT)
            .query(&[("q", query.trim())])
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(GlassnoteError::Upstream {
                source_name: "lrclib",
                message: format!("HTTP {}", resp.status()),
            });
        }
        Ok(resp.json::<Vec<LrcLibRecord>>().await?)
    }
}

fn pick_best_record(
    records: Vec<LrcLibRecord>,
    clean_title: &str,
    clean_artist: &str,
    duration_secs: Option<u64>,
) -> Option<LrcLibRecord> {
    let target_title = clean_title.to_ascii_lowercase();
    let target_artist = clean_artist.to_ascii_lowercase();

    records.into_iter().max_by_key(|rec| {
        let mut score: i64 = 0;

        if rec.has_word_sync {
            score += 40;
        } else if rec.synced_lyrics.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false) {
            score += 25;
        } else if rec.plain_lyrics.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false) {
            score += 10;
        } else if rec.instrumental {
            score += 5;
        }

        if let Some(rt) = rec.track_name.as_deref() {
            let l = rt.to_ascii_lowercase();
            if l == target_title {
                score += 45;
            } else if l.contains(&target_title) || target_title.contains(&l) {
                score += 25;
            }
        }
        if let Some(ra) = rec.artist_name.as_deref() {
            let l = ra.to_ascii_lowercase();
            if !target_artist.is_empty() && l == target_artist {
                score += 35;
            } else if !target_artist.is_empty()
                && (l.contains(&target_artist) || target_artist.contains(&l))
            {
                score += 18;
            }
        }

        if let (Some(target_d), Some(rec_d)) = (duration_secs, rec.duration) {
            if target_d > 0 {
                let diff = (target_d as f64 - rec_d).abs();
                if diff <= 3.0 {
                    score += 30;
                } else if diff <= 8.0 {
                    score += 15;
                } else if diff > 25.0 {
                    score -= 20;
                }
            }
        }
        score
    })
}

fn build_payload_from_record(rec: LrcLibRecord) -> LyricsPayload {
    if rec.instrumental {
        return LyricsPayload {
            mode: LyricsSyncMode::Instrumental,
            source: "lrclib".to_string(),
            matched_title: rec.track_name,
            matched_artist: rec.artist_name,
            matched_duration_secs: rec.duration,
            lines: Vec::new(),
            plain_text: None,
            has_exact_word_sync: false,
            cached: false,
        };
    }

    // 1. Prefer native word-synced Lyricsfile YAML when available.
    if let Some(yaml) = rec.lyricsfile.as_deref() {
        let mut parsed = parse_lyricsfile_yaml(yaml);
        if !parsed.is_empty() && parsed.iter().any(|l| l.words.iter().any(|w| w.exact)) {
            assign_overlap_lanes(&mut parsed);
            fill_missing_word_end_times(&mut parsed, rec.duration);
            return LyricsPayload {
                mode: LyricsSyncMode::WordSynced,
                source: "lrclib (lyricsfile)".to_string(),
                matched_title: rec.track_name,
                matched_artist: rec.artist_name,
                matched_duration_secs: rec.duration,
                lines: parsed,
                plain_text: rec.plain_lyrics,
                has_exact_word_sync: true,
                cached: false,
            };
        }
    }

    // 2. Parse line-synced LRC and compute smooth syllable-weighted word sweep timings.
    if let Some(lrc) = rec.synced_lyrics.as_deref().filter(|s| !s.trim().is_empty()) {
        let mut lines = parse_lrc(lrc, rec.duration);
        if !lines.is_empty() {
            assign_overlap_lanes(&mut lines);
            return LyricsPayload {
                mode: LyricsSyncMode::LineSynced,
                source: "lrclib (lrc)".to_string(),
                matched_title: rec.track_name,
                matched_artist: rec.artist_name,
                matched_duration_secs: rec.duration,
                lines,
                plain_text: rec.plain_lyrics,
                has_exact_word_sync: false,
                cached: false,
            };
        }
    }

    // 3. Fallback to plain unsynced lyrics.
    if let Some(plain) = rec.plain_lyrics.clone().filter(|s| !s.trim().is_empty()) {
        let lines = plain
            .lines()
            .map(|l| LyricLine {
                text: l.trim().to_string(),
                start_ms: None,
                end_ms: None,
                words: Vec::new(),
                lane: 0,
            })
            .collect();
        return LyricsPayload {
            mode: LyricsSyncMode::Plain,
            source: "lrclib (plain)".to_string(),
            matched_title: rec.track_name,
            matched_artist: rec.artist_name,
            matched_duration_secs: rec.duration,
            lines,
            plain_text: Some(plain),
            has_exact_word_sync: false,
            cached: false,
        };
    }

    LyricsPayload {
        mode: LyricsSyncMode::NotFound,
        source: "lrclib".to_string(),
        matched_title: rec.track_name,
        matched_artist: rec.artist_name,
        matched_duration_secs: rec.duration,
        lines: Vec::new(),
        plain_text: None,
        has_exact_word_sync: false,
        cached: false,
    }
}

/// Strips noisy YouTube suffixes like `(Official Video)`, `[Lyrics]`, `ft. ...`, `4K`, `- Topic`.
/// Also splits `"Artist - Title"` patterns when the channel name doesn't match the performer.
pub fn clean_track_metadata(raw_title: &str, raw_artist: &str) -> (String, String) {
    static BRACKET_NOISE_RE: OnceLock<Regex> = OnceLock::new();
    static TRAILING_FEAT_RE: OnceLock<Regex> = OnceLock::new();

    let noise_re = BRACKET_NOISE_RE.get_or_init(|| {
        Regex::new(r"(?i)\s*[\(\[](official|music\s*video|lyric|lyrics|audio|visualizer|mv|hd|4k|uhd|hq|remaster|remastered|live|performance|video|explicit|clean|prod\.?|directed|full\s*song|with\s*lyrics).*?[\)\]]")
            .unwrap()
    });
    let feat_re = TRAILING_FEAT_RE.get_or_init(|| {
        Regex::new(r"(?i)\s*[\(\[]?\b(feat\.?|ft\.?)\s+[^\)\]]+[\)\]]?").unwrap()
    });

    let mut title = noise_re.replace_all(raw_title, "").to_string();
    let mut artist = raw_artist
        .replace(" - Topic", "")
        .replace("VEVO", "")
        .trim()
        .to_string();

    // Remove pipe-separated SEO clutter like "Song Name | Official Music Video | Label"
    if let Some((first, _)) = title.split_once(" | ") {
        title = first.to_string();
    }

    // Handle "Artist - Song Title" format common on YouTube uploads.
    if let Some((left, right)) = title.split_once(" - ") {
        let left_clean = left.trim();
        let right_clean = right.trim();
        if !left_clean.is_empty() && !right_clean.is_empty() {
            let artist_lower = artist.to_ascii_lowercase();
            let looks_like_label = artist.is_empty()
                || artist_lower == "youtube"
                || artist_lower.contains("records")
                || artist_lower.contains("music")
                || artist_lower.contains("official")
                || artist_lower.contains("colors")
                || artist_lower.contains("vevo")
                || left_clean.to_ascii_lowercase().contains(&artist_lower);
            if looks_like_label {
                artist = left_clean.to_string();
            }
            title = right_clean.to_string();
        }
    }

    title = feat_re.replace_all(&title, "").to_string();
    title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    artist = feat_re.replace_all(&artist, "").to_string();
    artist = artist.split_whitespace().collect::<Vec<_>>().join(" ");

    (title, artist)
}

/// Parses standard LRC `[mm:ss.xx]` or `[mm:ss.xxx]` lines, expanding multi-timestamps
/// and synthesizing smooth syllable-weighted word timing sweeps.
pub fn parse_lrc(lrc: &str, total_duration_secs: Option<f64>) -> Vec<LyricLine> {
    static TS_RE: OnceLock<Regex> = OnceLock::new();
    let ts_re = TS_RE.get_or_init(|| Regex::new(r"\[(\d{1,3}):(\d{2})(?:[\.:](\d{1,3}))?\]").unwrap());

    let mut entries: Vec<(u64, String)> = Vec::new();
    for raw_line in lrc.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let mut timestamps = Vec::new();
        let mut last_end = 0;
        for caps in ts_re.captures_iter(line) {
            let m = caps.get(0).unwrap();
            let mins: u64 = caps[1].parse().unwrap_or(0);
            let secs: u64 = caps[2].parse().unwrap_or(0);
            let frac_ms: u64 = match caps.get(3).map(|f| f.as_str()) {
                Some(f) if f.len() == 1 => f.parse::<u64>().unwrap_or(0) * 100,
                Some(f) if f.len() == 2 => f.parse::<u64>().unwrap_or(0) * 10,
                Some(f) if f.len() == 3 => f.parse::<u64>().unwrap_or(0),
                _ => 0,
            };
            timestamps.push(mins * 60_000 + secs * 1_000 + frac_ms);
            last_end = m.end();
        }
        if timestamps.is_empty() {
            continue;
        }
        let text = line[last_end..].trim().to_string();
        if text.is_empty() {
            // Preserve instrumental break markers cleanly as empty timed anchors
            for ts in timestamps {
                entries.push((ts, String::new()));
            }
        } else {
            for ts in timestamps {
                entries.push((ts, text.clone()));
            }
        }
    }

    entries.sort_by_key(|(ts, _)| *ts);

    let fallback_total_ms = total_duration_secs
        .filter(|&d| d > 0.0)
        .map(|d| (d * 1000.0) as u64);

    let mut lines: Vec<LyricLine> = Vec::with_capacity(entries.len());
    for i in 0..entries.len() {
        let (start_ms, text) = &entries[i];
        if text.is_empty() {
            continue;
        }
        let next_start = entries.get(i + 1).map(|(ts, _)| *ts);
        let max_line_ms = 6_500u64;
        let end_ms = match next_start {
            Some(ns) if ns > *start_ms => ns.min(start_ms + max_line_ms.max(2_200)),
            _ => fallback_total_ms
                .filter(|&t| t > *start_ms)
                .map(|t| t.min(start_ms + max_line_ms))
                .unwrap_or(start_ms + 4_000),
        };

        let words = interpolate_words(text, *start_ms, end_ms);
        lines.push(LyricLine {
            text: text.clone(),
            start_ms: Some(*start_ms),
            end_ms: Some(end_ms),
            words,
            lane: 0,
        });
    }

    lines
}

/// Synthesizes smooth per-word timing weighted by character length and punctuation pauses.
pub fn interpolate_words(text: &str, start_ms: u64, end_ms: u64) -> Vec<LyricWord> {
    let raw_words: Vec<&str> = text.split_whitespace().collect();
    if raw_words.is_empty() || end_ms <= start_ms {
        return Vec::new();
    }
    let span = (end_ms - start_ms) as f64;
    // Slight vocal anticipation: finish illuminating at ~92% of the line window so holds feel natural.
    let active_span = span * 0.92;

    let weights: Vec<f64> = raw_words
        .iter()
        .map(|w| {
            let base = w.chars().filter(|c| c.is_alphanumeric()).count().max(1) as f64;
            let pause = if w.ends_with(',') || w.ends_with(';') {
                1.4
            } else if w.ends_with('.') || w.ends_with('?') || w.ends_with('!') {
                1.8
            } else {
                0.0
            };
            base.powf(0.85) + 0.6 + pause
        })
        .collect();

    let total_w: f64 = weights.iter().sum();
    let mut cursor = start_ms as f64;
    let mut out = Vec::with_capacity(raw_words.len());

    for (idx, (word, w)) in raw_words.iter().zip(weights.iter()).enumerate() {
        let dur = active_span * (*w / total_w);
        let ws = cursor.round() as u64;
        let we = if idx + 1 == raw_words.len() {
            (start_ms as f64 + active_span).round() as u64
        } else {
            (cursor + dur).round() as u64
        };
        out.push(LyricWord {
            text: if idx + 1 == raw_words.len() {
                (*word).to_string()
            } else {
                format!("{} ", word)
            },
            start_ms: ws,
            end_ms: we.max(ws + 40),
            exact: false,
        });
        cursor += dur;
    }
    out
}

/// Focused parser for the open LRCLIB Lyricsfile YAML 1.0 draft format, supporting
/// `lines[].text`, `lines[].start_ms`, `lines[].end_ms`, and `lines[].words[]`.
pub fn parse_lyricsfile_yaml(yaml: &str) -> Vec<LyricLine> {
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut in_lines_section = false;
    let mut in_words_section = false;
    let mut lines_indent = 0usize;
    let mut words_indent = 0usize;

    let mut current_line: Option<LyricLine> = None;
    let mut current_word: Option<LyricWord> = None;

    let flush_word = |cl: &mut Option<LyricLine>, cw: &mut Option<LyricWord>| {
        if let (Some(line), Some(word)) = (cl.as_mut(), cw.take()) {
            line.words.push(word);
        }
    };
    let flush_line = |all: &mut Vec<LyricLine>, cl: &mut Option<LyricLine>, cw: &mut Option<LyricWord>| {
        flush_word(cl, cw);
        if let Some(line) = cl.take() {
            if !line.text.trim().is_empty() || !line.words.is_empty() {
                all.push(line);
            }
        }
    };

    for raw in yaml.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw.chars().take_while(|c| *c == ' ').count();

        if !in_lines_section {
            if trimmed == "lines:" {
                in_lines_section = true;
                lines_indent = indent;
            }
            continue;
        }

        // Exit `lines:` once indentation drops back to or above the `lines:` key.
        if indent <= lines_indent && !trimmed.starts_with('-') {
            flush_line(&mut lines, &mut current_line, &mut current_word);
            break;
        }

        if in_words_section && indent <= words_indent && !trimmed.starts_with("- ") {
            // Check if a new line entry started at the outer indent.
            if indent <= lines_indent + 2 {
                in_words_section = false;
            }
        }

        if let Some(after_dash) = trimmed.strip_prefix("- ") {
            if in_words_section && indent > lines_indent + 2 {
                flush_word(&mut current_line, &mut current_word);
                current_word = Some(LyricWord {
                    text: String::new(),
                    start_ms: 0,
                    end_ms: 0,
                    exact: true,
                });
                if let Some((k, v)) = after_dash.split_once(':') {
                    apply_word_kv(current_word.as_mut().unwrap(), k.trim(), v.trim());
                }
            } else {
                // Start of a new lyric line item
                in_words_section = false;
                flush_line(&mut lines, &mut current_line, &mut current_word);
                current_line = Some(LyricLine {
                    text: String::new(),
                    start_ms: None,
                    end_ms: None,
                    words: Vec::new(),
                    lane: 0,
                });
                if let Some((k, v)) = after_dash.split_once(':') {
                    apply_line_kv(current_line.as_mut().unwrap(), k.trim(), v.trim());
                }
            }
            continue;
        }

        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if key == "words" && val.is_empty() {
                in_words_section = true;
                words_indent = indent;
                continue;
            }
            if in_words_section && indent > words_indent {
                if let Some(w) = current_word.as_mut() {
                    apply_word_kv(w, key, val);
                }
            } else if let Some(l) = current_line.as_mut() {
                apply_line_kv(l, key, val);
            }
        }
    }

    flush_line(&mut lines, &mut current_line, &mut current_word);
    lines.sort_by_key(|l| l.start_ms.unwrap_or(0));
    lines
}

fn unquote_yaml(raw: &str) -> String {
    let s = raw.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        s[1..s.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
            .replace("\\n", "\n")
    } else if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        s[1..s.len() - 1].replace("''", "'")
    } else {
        s.to_string()
    }
}

fn apply_line_kv(line: &mut LyricLine, key: &str, val: &str) {
    match key {
        "text" => line.text = unquote_yaml(val),
        "start_ms" => line.start_ms = val.parse::<u64>().ok(),
        "end_ms" => line.end_ms = val.parse::<u64>().ok(),
        _ => {}
    }
}

fn apply_word_kv(word: &mut LyricWord, key: &str, val: &str) {
    match key {
        "text" => word.text = unquote_yaml(val),
        "start_ms" => word.start_ms = val.parse::<u64>().unwrap_or(0),
        "end_ms" => word.end_ms = val.parse::<u64>().unwrap_or(0),
        _ => {}
    }
}

fn fill_missing_word_end_times(lines: &mut [LyricLine], total_duration_secs: Option<f64>) {
    let fallback_end = total_duration_secs
        .filter(|&d| d > 0.0)
        .map(|d| (d * 1000.0) as u64);

    for i in 0..lines.len() {
        let line_end = lines[i]
            .end_ms
            .or_else(|| lines.get(i + 1).and_then(|next| next.start_ms))
            .or(fallback_end)
            .unwrap_or_else(|| lines[i].start_ms.unwrap_or(0) + 4_000);

        let wlen = lines[i].words.len();
        for j in 0..wlen {
            if lines[i].words[j].end_ms <= lines[i].words[j].start_ms {
                let next_ws = if j + 1 < wlen {
                    lines[i].words[j + 1].start_ms
                } else {
                    line_end
                };
                let start = lines[i].words[j].start_ms;
                lines[i].words[j].end_ms = next_ws.max(start + 80);
            }
        }
        if lines[i].end_ms.is_none() {
            lines[i].end_ms = Some(line_end);
        }
    }
}

fn assign_overlap_lanes(lines: &mut [LyricLine]) {
    let mut lane_ends: Vec<u64> = Vec::new();
    for line in lines.iter_mut() {
        let (Some(start), Some(end)) = (line.start_ms, line.end_ms) else {
            continue;
        };
        if let Some((idx, slot)) = lane_ends
            .iter_mut()
            .enumerate()
            .find(|(_, le)| **le <= start + 150)
        {
            line.lane = idx as u8;
            *slot = end;
        } else {
            let idx = lane_ends.len().min(3) as u8;
            if lane_ends.len() < 4 {
                lane_ends.push(end);
            }
            line.lane = idx;
        }
    }
}

/// Parses Apple Music / AMLL-style TTML `<p begin="..." end="..."><span begin="..." end="...">word</span></p>`
/// word-synced lyrics into `LyricLine` items.
pub fn parse_ttml(xml: &str) -> Vec<LyricLine> {
    static P_RE: OnceLock<Regex> = OnceLock::new();
    static SPAN_RE: OnceLock<Regex> = OnceLock::new();

    let p_re = P_RE.get_or_init(|| {
        Regex::new(r#"(?s)<p\b[^>]*?begin="([^"]+)"[^>]*?(?:end="([^"]+)")?[^>]*>(.*?)</p>"#)
            .unwrap()
    });
    let span_re = SPAN_RE.get_or_init(|| {
        Regex::new(r#"(?s)<span\b[^>]*?begin="([^"]+)"[^>]*?end="([^"]+)"[^>]*>(.*?)</span>"#)
            .unwrap()
    });

    let mut lines = Vec::new();
    for caps in p_re.captures_iter(xml) {
        let line_start = parse_ttml_time(&caps[1]);
        let line_end = caps.get(2).and_then(|m| parse_ttml_time(m.as_str()));
        let inner = &caps[3];

        let mut words = Vec::new();
        for sc in span_re.captures_iter(inner) {
            let ws = match parse_ttml_time(&sc[1]) {
                Some(v) => v,
                None => continue,
            };
            let we = parse_ttml_time(&sc[2]).unwrap_or(ws + 180);
            let txt = unescape_xml(sc[3].trim());
            if !txt.is_empty() {
                words.push(LyricWord {
                    text: format!("{} ", txt),
                    start_ms: ws,
                    end_ms: we.max(ws + 40),
                    exact: true,
                });
            }
        }
        if let Some(last) = words.last_mut() {
            last.text = last.text.trim_end().to_string();
        }

        let full_text = if !words.is_empty() {
            words.iter().map(|w| w.text.as_str()).collect::<String>()
        } else {
            static TAG_STRIP: OnceLock<Regex> = OnceLock::new();
            let strip = TAG_STRIP.get_or_init(|| Regex::new(r"<[^>]+>").unwrap());
            unescape_xml(strip.replace_all(inner, "").trim())
        };

        if full_text.trim().is_empty() {
            continue;
        }
        let end_resolved = line_end
            .or_else(|| words.last().map(|w| w.end_ms))
            .or_else(|| line_start.map(|s| s + 3500));

        if words.is_empty() {
            if let (Some(s), Some(e)) = (line_start, end_resolved) {
                words = interpolate_words(&full_text, s, e);
            }
        }

        lines.push(LyricLine {
            text: full_text,
            start_ms: line_start,
            end_ms: end_resolved,
            words,
            lane: 0,
        });
    }

    lines.sort_by_key(|l| l.start_ms.unwrap_or(0));
    assign_overlap_lanes(&mut lines);
    lines
}

fn parse_ttml_time(raw: &str) -> Option<u64> {
    let s = raw.trim().trim_end_matches('s');
    let parts: Vec<&str> = s.split(':').collect();
    let total_secs: f64 = match parts.as_slice() {
        [sec] => sec.parse().ok()?,
        [min, sec] => min.parse::<f64>().ok()? * 60.0 + sec.parse::<f64>().ok()?,
        [hr, min, sec] => {
            hr.parse::<f64>().ok()? * 3600.0
                + min.parse::<f64>().ok()? * 60.0
                + sec.parse::<f64>().ok()?
        }
        _ => return None,
    };
    Some((total_secs * 1000.0).round() as u64)
}

fn unescape_xml(raw: &str) -> String {
    raw.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn normalize_song_key(s: &str) -> String {
    static PAREN_RE: OnceLock<Regex> = OnceLock::new();
    let paren_re = PAREN_RE.get_or_init(|| Regex::new(r"\s*[\(\[].*?[\)\]]").unwrap());
    paren_re
        .replace_all(&s.to_ascii_lowercase(), "")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn same_song_name(a: &str, b: &str) -> bool {
    let ka = normalize_song_key(a);
    let kb = normalize_song_key(b);
    !ka.is_empty() && !kb.is_empty() && (ka.starts_with(&kb) || kb.starts_with(&ka))
}

/// Parses NetEase YRC word-synced lyrics: `[lineStart,lineDur](wordStart,wordDur,0)word...`
pub fn parse_yrc(yrc: &str) -> Vec<LyricLine> {
    static LINE_RE: OnceLock<Regex> = OnceLock::new();
    static WORD_RE: OnceLock<Regex> = OnceLock::new();
    let line_re = LINE_RE.get_or_init(|| Regex::new(r"^\[(\d+),(\d+)\](.*)$").unwrap());
    let word_re = WORD_RE.get_or_init(|| Regex::new(r"\((\d+),(\d+),\d+\)([^\(]*)").unwrap());

    let mut lines = Vec::new();
    for raw in yrc.lines() {
        let row = raw.trim();
        let Some(caps) = line_re.captures(row) else {
            continue;
        };
        let line_start: u64 = caps[1].parse().unwrap_or(0);
        let line_dur: u64 = caps[2].parse().unwrap_or(0);
        let body = &caps[3];

        let mut words = Vec::new();
        for wc in word_re.captures_iter(body) {
            let ws: u64 = wc[1].parse().unwrap_or(line_start);
            let wd: u64 = wc[2].parse().unwrap_or(120);
            let txt = wc[3].to_string();
            if !txt.is_empty() {
                words.push(LyricWord {
                    text: txt,
                    start_ms: ws,
                    end_ms: ws + wd.max(30),
                    exact: true,
                });
            }
        }
        if words.is_empty() {
            continue;
        }
        let full_text: String = words.iter().map(|w| w.text.as_str()).collect();
        let cleaned = full_text.trim().to_string();
        if cleaned.is_empty() || cleaned.contains("作词") || cleaned.contains("作曲") {
            continue;
        }
        let line_end = line_start + line_dur.max(words.last().map(|w| w.end_ms.saturating_sub(line_start)).unwrap_or(1500));
        lines.push(LyricLine {
            text: cleaned,
            start_ms: Some(line_start),
            end_ms: Some(line_end),
            words,
            lane: 0,
        });
    }
    lines.sort_by_key(|l| l.start_ms.unwrap_or(0));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_youtube_noise_from_title_and_artist() {
        let (title, artist) = clean_track_metadata(
            "Frank Ocean - Pink + White (Official Music Video) [4K]",
            "RecordsVEVO",
        );
        assert_eq!(title, "Pink + White");
        assert_eq!(artist, "Frank Ocean");

        let (t2, a2) = clean_track_metadata("Midnight City (Lyrics) feat. Someone", "M83 - Topic");
        assert_eq!(t2, "Midnight City");
        assert_eq!(a2, "M83");
    }

    #[test]
    fn parses_lrc_and_generates_word_interpolation() {
        let lrc = "[00:10.50] Hold on to the light\n[00:14.00] Before it fades away\n";
        let lines = parse_lrc(lrc, Some(30.0));
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].start_ms, Some(10_500));
        assert_eq!(lines[0].end_ms, Some(14_000));
        assert_eq!(lines[0].words.len(), 5);
        assert!(!lines[0].words[0].exact);
        assert!(lines[0].words.last().unwrap().end_ms <= 14_000);
    }

    #[test]
    fn parses_lyricsfile_yaml_with_word_sync_and_overlaps() {
        let yaml = r#"version: "1.0"
metadata:
  title: Small Hours
  artist: Example Artist
lines:
  - text: "Stay until the morning"
    start_ms: 4200
    end_ms: 6800
    words:
      - text: "Stay "
        start_ms: 4200
        end_ms: 4800
      - text: "until "
        start_ms: 4800
        end_ms: 5400
      - text: "the "
        start_ms: 5400
        end_ms: 5750
      - text: "morning"
        start_ms: 5750
        end_ms: 6800
  - text: "Wait right here"
    start_ms: 5500
    end_ms: 7500
plain: |
  Stay until the morning
"#;
        let mut parsed = parse_lyricsfile_yaml(yaml);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].words.len(), 4);
        assert!(parsed[0].words[0].exact);
        assert_eq!(parsed[0].words[2].text, "the ");
        assert_eq!(parsed[0].words[2].start_ms, 5400);
        assign_overlap_lanes(&mut parsed);
        assert_eq!(parsed[0].lane, 0);
        assert_eq!(parsed[1].lane, 1);
    }

    #[test]
    fn parses_ttml_word_sync() {
        let ttml = r#"<tt><body><div>
          <p begin="00:01.200" end="00:03.600">
            <span begin="00:01.200" end="00:01.800">Turn</span>
            <span begin="00:01.800" end="00:02.400">silence</span>
            <span begin="00:02.400" end="00:03.600">into &amp; song</span>
          </p>
        </div></body></tt>"#;
        let lines = parse_ttml(ttml);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].start_ms, Some(1200));
        assert_eq!(lines[0].words.len(), 3);
        assert!(lines[0].words[0].exact);
        assert_eq!(lines[0].words[2].text, "into & song");
    }

    #[test]
    fn parses_yrc_word_sync() {
        let yrc = "[1200,2400](1200,400,0)Hold (1600,300,0)on (1900,800,0)tight\n[4000,1500](4000,500,0)Tonight";
        let lines = parse_yrc(yrc);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].words.len(), 3);
        assert!(lines[0].words[0].exact);
        assert_eq!(lines[0].words[0].start_ms, 1200);
        assert_eq!(lines[0].words[0].end_ms, 1600);
        assert_eq!(lines[0].text, "Hold on tight");
        assert_eq!(lines[1].start_ms, Some(4000));
    }
}
