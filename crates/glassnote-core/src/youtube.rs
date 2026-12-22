use crate::models::{GlassnoteError, ResolvedStream, Track, TrackSource};
use reqwest::Client;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::process::Command;
use tokio::sync::RwLock;

const INNERTUBE_API: &str = "https://www.youtube.com/youtubei/v1/";
const VISIONOS_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const ANDROID_VR_UA: &str = "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";
const WEB_VERSION: &str = "2.20261001.00.00";

/// Public Piped API fallback instances (3rd tier after Innertube + yt-dlp).
const PIPED_FALLBACK_HOSTS: &[&str] = &[
    "https://pipedapi.kavin.rocks",
    "https://pipedapi.adminforge.de",
    "https://api.piped.private.coffee",
];

const STREAM_CACHE_TTL_SECS: u64 = 3 * 60 * 60;
const BEST_AUDIO_ITAGS: &[i64] = &[251, 140, 250, 249, 139];

#[derive(Clone)]
pub struct YouTubeClient {
    http: Client,
    visitor_data: Arc<RwLock<Option<String>>>,
    yt_dlp_version: Arc<RwLock<Option<Option<String>>>>,
    stream_cache: Arc<RwLock<HashMap<String, ResolvedStream>>>,
}

#[derive(Debug, Deserialize)]
struct InnertubeVisitorResp {
    #[serde(rename = "responseContext")]
    response_context: Option<InnertubeRespCtx>,
}

#[derive(Debug, Deserialize)]
struct InnertubeRespCtx {
    #[serde(rename = "visitorData")]
    visitor_data: Option<String>,
}

#[derive(Debug, Deserialize)]
struct InnertubePlayerResp {
    #[serde(rename = "playabilityStatus")]
    playability_status: Option<PlayabilityStatus>,
    #[serde(rename = "streamingData")]
    streaming_data: Option<StreamingData>,
}

#[derive(Debug, Deserialize)]
struct PlayabilityStatus {
    status: Option<String>,
    reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct StreamingData {
    #[serde(rename = "expiresInSeconds")]
    expires_in_seconds: Option<String>,
    #[serde(rename = "adaptiveFormats", default)]
    adaptive_formats: Vec<AdaptiveFormat>,
}

#[derive(Debug, Deserialize)]
struct AdaptiveFormat {
    itag: Option<i64>,
    url: Option<String>,
    #[serde(rename = "mimeType")]
    mime_type: Option<String>,
    bitrate: Option<u64>,
    #[serde(rename = "averageBitrate")]
    average_bitrate: Option<u64>,
    #[serde(rename = "loudnessDb")]
    loudness_db: Option<f64>,
    #[serde(rename = "drmFamilies")]
    drm_families: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct YtDlpSearchEntry {
    id: Option<String>,
    title: Option<String>,
    channel: Option<String>,
    uploader: Option<String>,
    duration: Option<f64>,
    view_count: Option<u64>,
    url: Option<String>,
    thumbnails: Option<Vec<YtDlpThumbnail>>,
}

#[derive(Debug, Deserialize)]
struct YtDlpThumbnail {
    url: String,
    width: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct PipedSearchResponse {
    #[serde(default)]
    items: Vec<PipedSearchItem>,
}

#[derive(Debug, Deserialize)]
struct PipedSearchItem {
    url: Option<String>,
    title: Option<String>,
    #[serde(rename = "uploaderName")]
    uploader_name: Option<String>,
    thumbnail: Option<String>,
    duration: Option<i64>,
    views: Option<i64>,
    #[serde(rename = "type")]
    item_type: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PipedStreamResponse {
    #[serde(rename = "audioStreams", default)]
    audio_streams: Vec<PipedAudioStream>,
}

#[derive(Debug, Deserialize)]
struct PipedAudioStream {
    url: String,
    #[serde(rename = "mimeType")]
    mime_type: Option<String>,
    bitrate: Option<u32>,
}

impl YouTubeClient {
    pub fn new(http: Client) -> Self {
        Self {
            http,
            visitor_data: Arc::new(RwLock::new(None)),
            yt_dlp_version: Arc::new(RwLock::new(None)),
            stream_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn detect_yt_dlp(&self) -> Option<String> {
        if let Some(cached) = self.yt_dlp_version.read().await.clone() {
            return cached;
        }
        let detected = match Command::new("yt-dlp").arg("--version").output().await {
            Ok(out) if out.status.success() => {
                let ver = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if ver.is_empty() { None } else { Some(ver) }
            }
            _ => None,
        };
        *self.yt_dlp_version.write().await = Some(detected.clone());
        detected
    }

    pub async fn cached_stream_count(&self) -> usize {
        self.stream_cache.read().await.len()
    }

    /// Pre-resolves up to 3 upcoming YouTube IDs in the background so track transitions are instant.
    pub fn prefetch(&self, video_ids: Vec<String>) {
        let me = self.clone();
        tokio::spawn(async move {
            for id in video_ids.into_iter().take(3) {
                if validate_youtube_id(&id).is_ok() {
                    let _ = me.resolve_stream(&id).await;
                    tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                }
            }
        });
    }

    /// Drops a cached stream URL (e.g., if an upstream URL returned 403/expired).
    pub async fn forget(&self, video_id: &str) {
        self.stream_cache.write().await.remove(video_id);
    }

    /// Pure-Rust Innertube search (no yt-dlp required!), falling back to yt-dlp and Piped.
    pub async fn search_tracks(&self, query: &str, limit: usize) -> Result<Vec<Track>, GlassnoteError> {
        let clamped = limit.clamp(1, 30);
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }

        // 1. Direct Innertube web search (fast, zero external binaries)
        if let Ok(tracks) = self.search_with_innertube(q, clamped).await {
            if !tracks.is_empty() {
                return Ok(tracks);
            }
        }

        // 2. yt-dlp subprocess fallback if installed
        if self.detect_yt_dlp().await.is_some() {
            if let Ok(tracks) = self.search_with_yt_dlp(q, clamped).await {
                if !tracks.is_empty() {
                    return Ok(tracks);
                }
            }
        }

        // 3. Piped public API fallback
        self.search_with_piped(q, clamped).await
    }

    pub async fn trending_tracks(&self, genre: Option<&str>, limit: usize) -> Result<Vec<Track>, GlassnoteError> {
        let query = match genre.map(str::trim).filter(|g| !g.is_empty() && !g.eq_ignore_ascii_case("all")) {
            Some(g) => format!("top {} music official audio 2026", g),
            None => "new music official audio 2026".to_string(),
        };
        self.search_tracks(&query, limit).await
    }

    async fn get_visitor_id(&self, force_fresh: bool) -> Result<String, GlassnoteError> {
        if !force_fresh {
            if let Some(v) = self.visitor_data.read().await.clone() {
                return Ok(v);
            }
        }
        let body = json!({
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": WEB_VERSION,
                    "hl": "en",
                    "gl": "US"
                }
            }
        });
        let resp = self
            .http
            .post(format!("{}visitor_id?prettyPrint=false", INNERTUBE_API))
            .header("User-Agent", VISIONOS_UA)
            .header("Origin", "https://www.youtube.com")
            .json(&body)
            .send()
            .await?;
        let parsed: InnertubeVisitorResp = resp.json().await?;
        let vd = parsed
            .response_context
            .and_then(|c| c.visitor_data)
            .ok_or_else(|| GlassnoteError::Upstream {
                source_name: "youtube",
                message: "missing visitorData".to_string(),
            })?;
        *self.visitor_data.write().await = Some(vd.clone());
        Ok(vd)
    }

    async fn search_with_innertube(&self, query: &str, limit: usize) -> Result<Vec<Track>, GlassnoteError> {
        let body = json!({
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": WEB_VERSION,
                    "hl": "en",
                    "gl": "US"
                }
            },
            "query": query
        });
        let resp = self
            .http
            .post(format!("{}search?prettyPrint=false", INNERTUBE_API))
            .header("User-Agent", VISIONOS_UA)
            .header("Origin", "https://www.youtube.com")
            .json(&body)
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(GlassnoteError::Upstream {
                source_name: "youtube",
                message: format!("Innertube search HTTP {}", resp.status()),
            });
        }
        let v: serde_json::Value = resp.json().await?;
        let mut tracks = Vec::new();
        collect_video_renderers(&v, &mut tracks, limit);
        Ok(tracks)
    }

    /// Resolves a direct audio-only stream URL using:
    /// 1. Pure-Rust Innertube (`VISIONOS` 101 -> `ANDROID_VR` 28) — zero yt-dlp needed, returns `loudnessDb`!
    /// 2. `yt-dlp` subprocess fallback
    /// 3. Piped API fallback
    pub async fn resolve_stream(&self, video_id: &str) -> Result<ResolvedStream, GlassnoteError> {
        validate_youtube_id(video_id)?;
        let now = epoch_secs();

        if let Some(cached) = self.stream_cache.read().await.get(video_id).cloned() {
            if cached.expires_at_epoch_secs.map(|e| e > now + 120).unwrap_or(false) {
                return Ok(cached);
            }
        }

        let resolved = match self.resolve_with_innertube(video_id, now).await {
            Ok(s) => s,
            Err(inn_err) => {
                tracing::warn!("Innertube resolve failed ({}), trying yt-dlp/Piped", inn_err);
                if self.detect_yt_dlp().await.is_some() {
                    match self.resolve_with_yt_dlp(video_id, now).await {
                        Ok(s) => s,
                        Err(_) => self.resolve_with_piped(video_id, now).await?,
                    }
                } else {
                    self.resolve_with_piped(video_id, now).await?
                }
            }
        };

        self.stream_cache.write().await.insert(video_id.to_string(), resolved.clone());
        Ok(resolved)
    }

    async fn resolve_with_innertube(&self, video_id: &str, now_secs: u64) -> Result<ResolvedStream, GlassnoteError> {
        let clients = [
            (
                "101",
                VISIONOS_UA,
                json!({
                    "clientName": "VISIONOS",
                    "clientVersion": "1.02",
                    "deviceMake": "Apple",
                    "deviceModel": "RealityDevice17,1",
                    "userAgent": VISIONOS_UA,
                    "osName": "visionOS",
                    "osVersion": "26.5.23O471",
                    "hl": "en",
                    "gl": "US"
                }),
            ),
            (
                "28",
                ANDROID_VR_UA,
                json!({
                    "clientName": "ANDROID_VR",
                    "clientVersion": "1.65.10",
                    "deviceMake": "Oculus",
                    "deviceModel": "Quest 3",
                    "androidSdkVersion": 32,
                    "osName": "Android",
                    "osVersion": "12L",
                    "userAgent": ANDROID_VR_UA,
                    "hl": "en",
                    "gl": "US"
                }),
            ),
        ];

        let mut last_err = "no Innertube client returned playable audio".to_string();
        for (client_num, ua, mut client_obj) in clients {
            let visitor = match self.get_visitor_id(false).await {
                Ok(v) => v,
                Err(_) => String::new(),
            };
            if !visitor.is_empty() {
                client_obj["visitorData"] = json!(visitor);
            }
            let body = json!({
                "context": { "client": client_obj },
                "videoId": video_id,
                "contentCheckOk": true,
                "racyCheckOk": true
            });

            let mut req = self
                .http
                .post(format!("{}player?prettyPrint=false", INNERTUBE_API))
                .header("User-Agent", ua)
                .header("Origin", "https://www.youtube.com")
                .header("X-YouTube-Client-Name", client_num)
                .json(&body);
            if !visitor.is_empty() {
                req = req.header("X-Goog-Visitor-Id", &visitor);
            }

            let resp = match req.send().await {
                Ok(r) if r.status().is_success() => r,
                Ok(r) => {
                    last_err = format!("HTTP {}", r.status());
                    continue;
                }
                Err(e) => {
                    last_err = e.to_string();
                    continue;
                }
            };

            let parsed: InnertubePlayerResp = match resp.json().await {
                Ok(p) => p,
                Err(e) => {
                    last_err = e.to_string();
                    continue;
                }
            };

            let status = parsed
                .playability_status
                .as_ref()
                .and_then(|s| s.status.as_deref())
                .map(str::to_string);
            if status.as_deref() != Some("OK") {
                if status.as_deref() == Some("LOGIN_REQUIRED") {
                    let _ = self.get_visitor_id(true).await;
                }
                last_err = parsed
                    .playability_status
                    .and_then(|s| s.reason)
                    .unwrap_or_else(|| status.unwrap_or_else(|| "UNPLAYABLE".to_string()));
                continue;
            }

            if let Some(sd) = parsed.streaming_data {
                let public_audio: Vec<AdaptiveFormat> = sd
                    .adaptive_formats
                    .into_iter()
                    .filter(|f| {
                        f.drm_families.is_none()
                            && f.url.as_deref().map(|u| u.starts_with("https://")).unwrap_or(false)
                            && f.mime_type.as_deref().map(|m| m.starts_with("audio/")).unwrap_or(false)
                    })
                    .collect();

                let picked = BEST_AUDIO_ITAGS
                    .iter()
                    .find_map(|tag| public_audio.iter().find(|f| f.itag == Some(*tag)))
                    .or_else(|| {
                        public_audio
                            .iter()
                            .max_by_key(|f| f.average_bitrate.or(f.bitrate).unwrap_or(0))
                    });

                if let Some(fmt) = picked {
                    let expires_secs = sd
                        .expires_in_seconds
                        .as_deref()
                        .and_then(|s| s.parse::<u64>().ok())
                        .unwrap_or(STREAM_CACHE_TTL_SECS)
                        .min(STREAM_CACHE_TTL_SECS);
                    let bitrate_bps = fmt.average_bitrate.or(fmt.bitrate).unwrap_or(0);
                    let mime = fmt.mime_type.clone().map(|m| {
                        m.split(';').next().unwrap_or(&m).trim().to_string()
                    });
                    return Ok(ResolvedStream {
                        source: TrackSource::YouTube,
                        track_id: video_id.to_string(),
                        direct_url: fmt.url.clone().unwrap(),
                        mime_type: mime,
                        bitrate_kbps: if bitrate_bps > 0 { Some((bitrate_bps / 1000) as u32) } else { None },
                        loudness_db: fmt.loudness_db,
                        expires_at_epoch_secs: Some(now_secs + expires_secs),
                    });
                }
            }
        }

        Err(GlassnoteError::Upstream {
            source_name: "youtube",
            message: last_err,
        })
    }

    async fn search_with_yt_dlp(&self, query: &str, limit: usize) -> Result<Vec<Track>, GlassnoteError> {
        let target = format!("ytsearch{}:{}", limit, query);
        let output = Command::new("yt-dlp")
            .args(["--dump-json", "--flat-playlist", "--no-warnings", "--ignore-errors", &target])
            .output()
            .await
            .map_err(|e| GlassnoteError::Upstream {
                source_name: "youtube",
                message: e.to_string(),
            })?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut tracks = Vec::new();
        for line in stdout.lines() {
            if let Ok(entry) = serde_json::from_str::<YtDlpSearchEntry>(line.trim()) {
                if let Some(t) = entry.into_track() {
                    tracks.push(t);
                }
            }
        }
        Ok(tracks)
    }

    async fn search_with_piped(&self, query: &str, limit: usize) -> Result<Vec<Track>, GlassnoteError> {
        for host in PIPED_FALLBACK_HOSTS {
            if let Ok(r) = self.http.get(format!("{}/search", host)).query(&[("q", query), ("filter", "music_songs")]).send().await {
                if r.status().is_success() {
                    if let Ok(parsed) = r.json::<PipedSearchResponse>().await {
                        let tracks: Vec<Track> = parsed
                            .items
                            .into_iter()
                            .filter(|i| i.item_type.as_deref().map(|t| t == "stream").unwrap_or(true))
                            .filter_map(PipedSearchItem::into_track)
                            .take(limit)
                            .collect();
                        if !tracks.is_empty() {
                            return Ok(tracks);
                        }
                    }
                }
            }
        }
        Err(GlassnoteError::Upstream {
            source_name: "youtube",
            message: "Innertube, yt-dlp, and Piped search all failed".to_string(),
        })
    }

    async fn resolve_with_yt_dlp(&self, video_id: &str, now_secs: u64) -> Result<ResolvedStream, GlassnoteError> {
        let watch_url = format!("https://www.youtube.com/watch?v={}", video_id);
        let output = Command::new("yt-dlp")
            .args(["-f", "bestaudio[ext=webm]/bestaudio[ext=m4a]/bestaudio", "--no-playlist", "--no-warnings", "--print", "%(url)s\n%(ext)s\n%(abr)s", &watch_url])
            .output()
            .await
            .map_err(|e| GlassnoteError::Upstream { source_name: "youtube", message: e.to_string() })?;
        if !output.status.success() {
            return Err(GlassnoteError::Upstream {
                source_name: "youtube",
                message: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let mut lines = text.lines();
        let direct_url = lines.next().map(str::trim).filter(|s| s.starts_with("https://")).ok_or_else(|| {
            GlassnoteError::Upstream { source_name: "youtube", message: "no HTTPS url".to_string() }
        })?.to_string();
        let ext = lines.next().map(str::trim).unwrap_or("webm");
        let mime_type = match ext { "m4a" | "mp4" => "audio/mp4", "mp3" => "audio/mpeg", _ => "audio/webm" }.to_string();
        let bitrate_kbps = lines.next().and_then(|s| s.trim().parse::<f64>().ok()).map(|b| b.round() as u32);
        Ok(ResolvedStream {
            source: TrackSource::YouTube,
            track_id: video_id.to_string(),
            direct_url,
            mime_type: Some(mime_type),
            bitrate_kbps,
            loudness_db: None,
            expires_at_epoch_secs: Some(now_secs + STREAM_CACHE_TTL_SECS),
        })
    }

    async fn resolve_with_piped(&self, video_id: &str, now_secs: u64) -> Result<ResolvedStream, GlassnoteError> {
        for host in PIPED_FALLBACK_HOSTS {
            if let Ok(r) = self.http.get(format!("{}/streams/{}", host, video_id)).send().await {
                if r.status().is_success() {
                    if let Ok(parsed) = r.json::<PipedStreamResponse>().await {
                        if let Some(stream) = parsed.audio_streams.into_iter().filter(|s| s.url.starts_with("https://")).max_by_key(|s| s.bitrate.unwrap_or(0)) {
                            return Ok(ResolvedStream {
                                source: TrackSource::YouTube,
                                track_id: video_id.to_string(),
                                direct_url: stream.url,
                                mime_type: stream.mime_type,
                                bitrate_kbps: stream.bitrate.map(|b| b / 1000),
                                loudness_db: None,
                                expires_at_epoch_secs: Some(now_secs + STREAM_CACHE_TTL_SECS),
                            });
                        }
                    }
                }
            }
        }
        Err(GlassnoteError::Upstream {
            source_name: "youtube",
            message: "could not resolve YouTube audio stream".to_string(),
        })
    }
}

/// Recursively walks Innertube search JSON to extract `videoRenderer` entries cleanly.
fn collect_video_renderers(val: &serde_json::Value, out: &mut Vec<Track>, limit: usize) {
    if out.len() >= limit {
        return;
    }
    match val {
        serde_json::Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer") {
                if let Some(id) = vr.get("videoId").and_then(|v| v.as_str()) {
                    if validate_youtube_id(id).is_ok() {
                        let title = extract_runs_text(vr.get("title"));
                        let artist = extract_runs_text(vr.get("ownerText"))
                            .or_else(|| extract_runs_text(vr.get("shortBylineText")))
                            .unwrap_or_else(|| "YouTube".to_string())
                            .replace(" - Topic", "");
                        let dur_str = vr
                            .get("lengthText")
                            .and_then(|l| l.get("simpleText"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        let duration_secs = parse_duration_hms(dur_str);
                        if let Some(title) = title.filter(|t| !t.trim().is_empty()) {
                            if duration_secs == 0 || duration_secs <= 1800 {
                                out.push(Track {
                                    uid: Track::make_uid(TrackSource::YouTube, id),
                                    id: id.to_string(),
                                    source: TrackSource::YouTube,
                                    title,
                                    artist,
                                    artist_handle: None,
                                    album: None,
                                    duration_secs,
                                    artwork_url: Some(format!("https://i.ytimg.com/vi/{}/maxresdefault.jpg", id)),
                                    thumbnail_url: Some(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", id)),
                                    genre: None,
                                    mood: None,
                                    play_count: None,
                                    permalink: Some(format!("https://www.youtube.com/watch?v={}", id)),
                                });
                            }
                        }
                    }
                }
                return;
            }
            for child in map.values() {
                collect_video_renderers(child, out, limit);
                if out.len() >= limit {
                    return;
                }
            }
        }
        serde_json::Value::Array(arr) => {
            for child in arr {
                collect_video_renderers(child, out, limit);
                if out.len() >= limit {
                    return;
                }
            }
        }
        _ => {}
    }
}

fn extract_runs_text(v: Option<&serde_json::Value>) -> Option<String> {
    let v = v?;
    if let Some(s) = v.get("simpleText").and_then(|x| x.as_str()) {
        return Some(s.to_string());
    }
    let runs = v.get("runs")?.as_array()?;
    let joined: String = runs.iter().filter_map(|r| r.get("text").and_then(|t| t.as_str())).collect();
    if joined.is_empty() { None } else { Some(joined) }
}

pub fn parse_duration_hms(raw: &str) -> u64 {
    let mut total = 0u64;
    for part in raw.trim().split(':') {
        let Ok(n) = part.trim().parse::<u64>() else { return 0; };
        total = total * 60 + n;
    }
    total
}

impl YtDlpSearchEntry {
    fn into_track(self) -> Option<Track> {
        let id = self.id.or_else(|| self.url.as_deref().and_then(extract_video_id_from_url))?;
        if validate_youtube_id(&id).is_err() { return None; }
        let thumb = self.thumbnails.and_then(|mut l| { l.sort_by_key(|t| t.width.unwrap_or(0)); l.pop().map(|t| t.url) })
            .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", id));
        Some(Track {
            uid: Track::make_uid(TrackSource::YouTube, &id),
            id: id.clone(),
            source: TrackSource::YouTube,
            title: self.title?,
            artist: self.channel.or(self.uploader).unwrap_or_else(|| "YouTube".into()).replace(" - Topic", ""),
            artist_handle: None,
            album: None,
            duration_secs: self.duration.unwrap_or(0.0).max(0.0).round() as u64,
            artwork_url: Some(format!("https://i.ytimg.com/vi/{}/maxresdefault.jpg", id)),
            thumbnail_url: Some(thumb),
            genre: None,
            mood: None,
            play_count: self.view_count,
            permalink: Some(format!("https://www.youtube.com/watch?v={}", id)),
        })
    }
}

impl PipedSearchItem {
    fn into_track(self) -> Option<Track> {
        let id = self.url.as_deref().and_then(extract_video_id_from_url)?;
        if validate_youtube_id(&id).is_err() { return None; }
        Some(Track {
            uid: Track::make_uid(TrackSource::YouTube, &id),
            id: id.clone(),
            source: TrackSource::YouTube,
            title: self.title?,
            artist: self.uploader_name.unwrap_or_else(|| "YouTube".into()).replace(" - Topic", ""),
            artist_handle: None,
            album: None,
            duration_secs: self.duration.unwrap_or(0).max(0) as u64,
            artwork_url: Some(format!("https://i.ytimg.com/vi/{}/maxresdefault.jpg", id)),
            thumbnail_url: self.thumbnail.or_else(|| Some(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", id))),
            genre: None,
            mood: None,
            play_count: self.views.map(|v| v.max(0) as u64),
            permalink: Some(format!("https://www.youtube.com/watch?v={}", id)),
        })
    }
}

pub fn validate_youtube_id(video_id: &str) -> Result<(), GlassnoteError> {
    if video_id.len() < 6 || video_id.len() > 20 || !video_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(GlassnoteError::BadRequest(format!("invalid YouTube video id: {}", video_id)));
    }
    Ok(())
}

pub fn extract_video_id_from_url(url_str: &str) -> Option<String> {
    if let Some(idx) = url_str.find("v=") {
        let id: String = url_str[idx + 2..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect();
        if !id.is_empty() { return Some(id); }
    }
    url_str.rsplit('/').next().map(|s| s.split('?').next().unwrap_or(s).to_string()).filter(|s| !s.is_empty())
}

fn epoch_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_video_ids() {
        assert_eq!(extract_video_id_from_url("/watch?v=dQw4w9WgXcQ"), Some("dQw4w9WgXcQ".into()));
        assert_eq!(extract_video_id_from_url("https://youtu.be/xyz78901234?t=10"), Some("xyz78901234".into()));
    }

    #[test]
    fn parses_durations() {
        assert_eq!(parse_duration_hms("3:45"), 225);
        assert_eq!(parse_duration_hms("1:02:03"), 3723);
    }

    #[test]
    fn rejects_invalid_video_ids() {
        assert!(validate_youtube_id("dQw4w9WgXcQ").is_ok());
        assert!(validate_youtube_id("bad;rm -rf /").is_err());
    }
}
