//! Exact NetherFlow API-compatible upstream engine implemented in pure Rust.
//! Provides zero-Node, zero-yt-dlp parity for every endpoint consumed by the UI:
//! `/api/yt`, `/api/ytm`, `/api/audius`, `/api/suggest`, `/api/radio`, `/api/song`,
//! `/api/explore`, `/api/charts`, `/api/mood`, `/api/album`, `/api/toppods`,
//! `/api/playlist`, `/api/words`, `/api/videolyrics`, and `/api/fs/*`.
//!
//! Based on NetherFlow (lib.js, flowstream.js, endverse.js, bridgethemusic.js)
//! by Volodya.rua — https://github.com/volodya-rua/NetherFlow (GPL-3.0).

use crate::lyrics::{parse_ttml, LyricsClient};
use crate::models::GlassnoteError;
use crate::proxy::validate_upstream_url;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use flate2::read::ZlibDecoder;
use regex::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;

const BROWSER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";
const VISIONOS_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const ANDROID_VR_UA: &str = "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip";
const IOS_UA: &str = "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
const ANDROID_MUSIC_UA: &str = "com.google.android.apps.youtube.music/7.21.50 (Linux; U; Android 11) gzip";
const WEB_VERSION: &str = "2.20261001.00.00";
const MUSIC_API: &str = "https://music.youtube.com/youtubei/v1/";
const YT_API: &str = "https://www.youtube.com/youtubei/v1/";
const KRC_KEY: [u8; 16] = [64, 71, 97, 119, 94, 50, 116, 71, 81, 54, 49, 45, 206, 210, 110, 105];
pub const HEAD_BYTES: usize = 262_144;
const MAX_KEPT_HEADS: usize = 100;
const CLIENT_DEMOTE_MS: u64 = 15 * 60_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsAudioInfo {
    pub url: String,
    pub itag: i64,
    pub mime: String,
    pub bitrate: u64,
    #[serde(rename = "loudnessDb")]
    pub loudness_db: Option<f64>,
    pub duration: u64,
    pub via: String,
    #[serde(skip)]
    pub ua: String,
    #[serde(skip)]
    pub client_name: String,
    #[serde(skip)]
    pub content_length: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsVideoInfo {
    pub url: String,
    pub itag: i64,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    #[serde(skip)]
    pub ua: String,
    #[serde(skip)]
    pub client_name: String,
    #[serde(skip)]
    pub content_length: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeptHeadMeta {
    pub mime: String,
    pub total: u64,
    pub itag: i64,
    pub bitrate: u64,
    #[serde(rename = "loudnessDb")]
    pub loudness_db: Option<f64>,
    pub duration: u64,
}

#[derive(Clone)]
struct CachedPlayer {
    formats: Vec<Value>,
    duration: u64,
    expires_ms: u64,
    client_name: String,
    ua: String,
}

#[derive(Clone)]
pub struct NetherflowCompat {
    http: Client,
    visitor_data: Arc<RwLock<Option<String>>>,
    player_cache: Arc<RwLock<HashMap<String, CachedPlayer>>>,
    demoted_clients: Arc<RwLock<HashMap<String, u64>>>,
    heads_dir: PathBuf,
    kept_era: Arc<RwLock<Option<String>>>,
}

impl NetherflowCompat {
    pub fn new(http: Client, heads_dir: PathBuf) -> Self {
        Self {
            http,
            visitor_data: Arc::new(RwLock::new(None)),
            player_cache: Arc::new(RwLock::new(HashMap::new())),
            demoted_clients: Arc::new(RwLock::new(HashMap::new())),
            heads_dir,
            kept_era: Arc::new(RwLock::new(None)),
        }
    }

    pub async fn demote_client(&self, client_name: &str) {
        if !client_name.is_empty() {
            self.demoted_clients
                .write()
                .await
                .insert(client_name.to_string(), Self::now_ms() + CLIENT_DEMOTE_MS);
        }
    }

    pub fn heads_dir(&self) -> &PathBuf {
        &self.heads_dir
    }

    pub fn default_heads_dir() -> PathBuf {
        dirs::cache_dir()
            .or_else(dirs::data_local_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("glassnote")
            .join("heads")
    }

    pub fn valid_vid(id: &str) -> bool {
        id.len() == 11
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    }

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    // ---------- Instant-start 256 KB head cache ----------

    pub fn read_head_meta(&self, id: &str) -> Option<KeptHeadMeta> {
        if !Self::valid_vid(id) {
            return None;
        }
        let path = self.heads_dir.join(format!("{}.json", id));
        let raw = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub async fn read_head_bytes(&self, id: &str) -> Option<Vec<u8>> {
        if !Self::valid_vid(id) {
            return None;
        }
        let path = self.heads_dir.join(format!("{}.head", id));
        tokio::fs::read(path).await.ok()
    }

    pub fn drop_head(&self, id: &str) {
        if !Self::valid_vid(id) {
            return;
        }
        let _ = std::fs::remove_file(self.heads_dir.join(format!("{}.json", id)));
        let _ = std::fs::remove_file(self.heads_dir.join(format!("{}.head", id)));
    }

    pub async fn clear_heads(&self, era: Option<String>) {
        *self.kept_era.write().await = era;
        let _ = tokio::fs::remove_dir_all(&self.heads_dir).await;
    }

    pub async fn save_head(&self, id: &str, bytes: &[u8], info: &FsAudioInfo, total: u64, era: Option<&str>) {
        if !Self::valid_vid(id) || bytes.len() < HEAD_BYTES || total == 0 || era == Some("off") {
            return;
        }
        let cur_era = self.kept_era.read().await.clone();
        if let Some(ref expected) = cur_era {
            if era != Some(expected.as_str()) {
                return;
            }
        }
        if tokio::fs::create_dir_all(&self.heads_dir).await.is_err() {
            return;
        }
        let head_path = self.heads_dir.join(format!("{}.head", id));
        let meta_path = self.heads_dir.join(format!("{}.json", id));
        if tokio::fs::write(&head_path, &bytes[..HEAD_BYTES]).await.is_err() {
            return;
        }
        let meta = KeptHeadMeta {
            mime: info.mime.split(';').next().unwrap_or("audio/webm").to_string(),
            total,
            itag: info.itag,
            bitrate: info.bitrate,
            loudness_db: info.loudness_db,
            duration: info.duration,
        };
        if let Ok(js) = serde_json::to_string(&meta) {
            let _ = tokio::fs::write(&meta_path, js).await;
        }
        // Prune oldest beyond MAX_KEPT_HEADS
        if let Ok(mut rd) = tokio::fs::read_dir(&self.heads_dir).await {
            let mut entries = Vec::new();
            while let Ok(Some(e)) = rd.next_entry().await {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()) == Some("json") {
                    if let Ok(m) = e.metadata().await {
                        if let Ok(mod_t) = m.modified() {
                            entries.push((mod_t, p));
                        }
                    }
                }
            }
            if entries.len() > MAX_KEPT_HEADS + 10 {
                entries.sort_by(|a, b| b.0.cmp(&a.0));
                for (_, old_meta) in entries.into_iter().skip(MAX_KEPT_HEADS) {
                    if let Some(stem) = old_meta.file_stem().and_then(|s| s.to_str()) {
                        self.drop_head(stem);
                    }
                }
            }
        }
    }

    pub fn forget_player(&self, id: &str) {
        let cache = self.player_cache.clone();
        let key = id.to_string();
        tokio::spawn(async move {
            cache.write().await.remove(&key);
        });
    }

    pub async fn forget_player_sync(&self, id: &str) {
        self.player_cache.write().await.remove(id);
    }

    // ---------- FlowStream (Innertube player + quality selector) ----------

    async fn get_visitor_id(&self, force_fresh: bool) -> Result<String, GlassnoteError> {
        if !force_fresh {
            if let Some(v) = self.visitor_data.read().await.clone() {
                return Ok(v);
            }
        }
        let body = json!({
            "context": { "client": { "clientName": "WEB", "clientVersion": WEB_VERSION, "hl": "en", "gl": "US" } }
        });
        let resp = self
            .http
            .post(format!("{}visitor_id?prettyPrint=false", YT_API))
            .header("User-Agent", VISIONOS_UA)
            .header("Origin", "https://www.youtube.com")
            .json(&body)
            .send()
            .await?;
        let val: Value = resp.json().await?;
        let vd = val
            .pointer("/responseContext/visitorData")
            .and_then(Value::as_str)
            .ok_or_else(|| GlassnoteError::Upstream {
                source_name: "youtube",
                message: "missing visitorData".to_string(),
            })?
            .to_string();
        *self.visitor_data.write().await = Some(vd.clone());
        Ok(vd)
    }

    async fn fetch_player(&self, id: &str) -> Result<CachedPlayer, GlassnoteError> {
        self.fetch_player_excluding(id, &[]).await
    }

    async fn fetch_player_excluding(&self, id: &str, exclude: &[&str]) -> Result<CachedPlayer, GlassnoteError> {
        if !Self::valid_vid(id) {
            return Err(GlassnoteError::BadRequest(format!("invalid video id: {}", id)));
        }
        if let Some(hit) = self.player_cache.read().await.get(id).cloned() {
            if hit.expires_ms > Self::now_ms() + 5 * 60_000
                && !exclude.iter().any(|c| *c == hit.client_name)
            {
                return Ok(hit);
            }
        }

        let mut clients = vec![
            (
                "VISIONOS",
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
                "ANDROID_VR",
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
            (
                "IOS",
                "5",
                IOS_UA,
                json!({
                    "clientName": "IOS",
                    "clientVersion": "20.10.4",
                    "deviceMake": "Apple",
                    "deviceModel": "iPhone16,2",
                    "osName": "iPhone",
                    "osVersion": "18.3.2.22D82",
                    "userAgent": IOS_UA,
                    "hl": "en",
                    "gl": "US"
                }),
            ),
        ];

        // Put healthy (non-demoted) clients first so dead clients never slow every song
        let now = Self::now_ms();
        let demoted = self.demoted_clients.read().await.clone();
        clients.sort_by_key(|(name, _, _, _)| {
            if demoted.get(*name).copied().unwrap_or(0) > now { 1 } else { 0 }
        });

        let mut last_err = "no public stream".to_string();
        for (client_name, client_num, ua, mut client_obj) in clients {
            if exclude.iter().any(|c| *c == client_name) {
                continue;
            }
            let mut visitor = self.get_visitor_id(false).await.unwrap_or_default();
            for attempt in 0..2 {
                if !visitor.is_empty() {
                    client_obj["visitorData"] = Value::String(visitor.clone());
                }
                let body = json!({
                    "context": { "client": client_obj },
                    "videoId": id,
                    "contentCheckOk": true,
                    "racyCheckOk": true
                });
                let mut req = self
                    .http
                    .post(format!("{}player?prettyPrint=false", YT_API))
                    .header("Origin", "https://www.youtube.com")
                    .header("User-Agent", ua)
                    .header("X-YouTube-Client-Name", client_num)
                    .header(
                        "X-YouTube-Client-Version",
                        client_obj["clientVersion"].as_str().unwrap_or(""),
                    )
                    .timeout(std::time::Duration::from_secs(8));
                if !visitor.is_empty() {
                    req = req.header("X-Goog-Visitor-Id", &visitor);
                }
                let Ok(resp) = req.json(&body).send().await else {
                    last_err = format!("{} timeout", client_name);
                    break;
                };
                let Ok(val) = resp.json::<Value>().await else {
                    last_err = format!("{} invalid JSON", client_name);
                    break;
                };
                let status = val
                    .pointer("/playabilityStatus/status")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if status == "LOGIN_REQUIRED" && attempt == 0 {
                    visitor = self.get_visitor_id(true).await.unwrap_or_default();
                    continue;
                }
                if status != "OK" {
                    last_err = val
                        .pointer("/playabilityStatus/reason")
                        .and_then(Value::as_str)
                        .unwrap_or(status)
                        .to_string();
                    break;
                }
                let formats: Vec<Value> = val
                    .pointer("/streamingData/adaptiveFormats")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|f| {
                        f.get("url").and_then(Value::as_str).map(|u| u.starts_with("https://")).unwrap_or(false)
                            && f.get("drmFamilies").is_none()
                    })
                    .collect();
                if formats.is_empty() {
                    last_err = "DRM or no direct formats".to_string();
                    break;
                }
                let dur = val
                    .pointer("/videoDetails/lengthSeconds")
                    .and_then(Value::as_str)
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                let exp_secs = val
                    .pointer("/streamingData/expiresInSeconds")
                    .and_then(Value::as_str)
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(21_600);
                let entry = CachedPlayer {
                    formats,
                    duration: dur,
                    expires_ms: Self::now_ms() + exp_secs * 1000,
                    client_name: client_name.to_string(),
                    ua: ua.to_string(),
                };
                let mut cache = self.player_cache.write().await;
                if cache.len() >= 100 {
                    if let Some(k) = cache.keys().next().cloned() {
                        cache.remove(&k);
                    }
                }
                cache.insert(id.to_string(), entry.clone());
                return Ok(entry);
            }
        }
        Err(GlassnoteError::Upstream {
            source_name: "youtube",
            message: last_err,
        })
    }

    pub async fn resolve_fs_audio(&self, id: &str, quality: &str) -> Result<FsAudioInfo, GlassnoteError> {
        self.resolve_fs_audio_excluding(id, quality, &[]).await
    }

    pub async fn resolve_fs_audio_excluding(
        &self,
        id: &str,
        quality: &str,
        exclude: &[&str],
    ) -> Result<FsAudioInfo, GlassnoteError> {
        let p = self.fetch_player_excluding(id, exclude).await?;
        let order: &[i64] = match quality {
            "normal" => &[250, 249, 251, 140, 139],
            "low" => &[249, 250, 139, 251, 140],
            _ => &[251, 140, 250, 249, 139],
        };
        let picked = order
            .iter()
            .find_map(|&it| p.formats.iter().find(|f| f.get("itag").and_then(Value::as_i64) == Some(it)))
            .or_else(|| {
                let mut audio: Vec<&Value> = p
                    .formats
                    .iter()
                    .filter(|f| f.get("mimeType").and_then(Value::as_str).map(|m| m.starts_with("audio/")).unwrap_or(false))
                    .collect();
                audio.sort_by_key(|f| {
                    let br = f.get("bitrate").and_then(Value::as_u64).unwrap_or(0);
                    if quality == "best" { std::cmp::Reverse(br) } else { std::cmp::Reverse(u64::MAX - br) }
                });
                audio.into_iter().next()
            })
            .ok_or_else(|| GlassnoteError::NotFound(format!("audio stream for {}", id)))?;

        let content_length = picked
            .get("contentLength")
            .and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| v.as_u64()))
            .filter(|&n| n > 0);

        Ok(FsAudioInfo {
            url: picked["url"].as_str().unwrap_or("").to_string(),
            itag: picked["itag"].as_i64().unwrap_or(251),
            mime: picked["mimeType"].as_str().unwrap_or("audio/webm").to_string(),
            bitrate: picked
                .get("averageBitrate")
                .or_else(|| picked.get("bitrate"))
                .and_then(Value::as_u64)
                .unwrap_or(0),
            loudness_db: picked.get("loudnessDb").and_then(Value::as_f64),
            duration: p.duration,
            via: "Glassnote-Rust".to_string(),
            ua: p.ua,
            client_name: p.client_name,
            content_length,
        })
    }

    pub async fn resolve_fs_video(&self, id: &str, max_h: u32, max_fps: u32, codecs: &[String]) -> Result<FsVideoInfo, GlassnoteError> {
        self.resolve_fs_video_excluding(id, max_h, max_fps, codecs, &[]).await
    }

    pub async fn resolve_fs_video_excluding(
        &self,
        id: &str,
        max_h: u32,
        max_fps: u32,
        codecs: &[String],
        exclude: &[&str],
    ) -> Result<FsVideoInfo, GlassnoteError> {
        let p = self.fetch_player_excluding(id, exclude).await?;
        let codec_rank = |f: &Value| -> Option<usize> {
            let mime = f.get("mimeType").and_then(Value::as_str)?;
            if !mime.starts_with("video/") {
                return None;
            }
            let c = mime.split("codecs=\"").nth(1)?.split('"').next()?.split('.').next()?;
            codecs.iter().position(|want| want == c)
        };
        let mut cands: Vec<(usize, u32, u32, &Value)> = p
            .formats
            .iter()
            .filter_map(|f| {
                let rank = codec_rank(f)?;
                let h = f.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
                let fps = f.get("fps").and_then(Value::as_u64).unwrap_or(30) as u32;
                if h <= max_h && fps <= max_fps {
                    Some((rank, h, fps, f))
                } else {
                    None
                }
            })
            .collect();
        cands.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)).then_with(|| a.0.cmp(&b.0)));
        let (_, h, fps, f) = cands
            .into_iter()
            .next()
            .ok_or_else(|| GlassnoteError::NotFound(format!("video stream for {}", id)))?;
        let content_length = f
            .get("contentLength")
            .and_then(|v| v.as_str().and_then(|s| s.parse::<u64>().ok()).or_else(|| v.as_u64()))
            .filter(|&n| n > 0);
        Ok(FsVideoInfo {
            url: f["url"].as_str().unwrap_or("").to_string(),
            itag: f["itag"].as_i64().unwrap_or(0),
            mime: f["mimeType"].as_str().unwrap_or("video/mp4").to_string(),
            width: f.get("width").and_then(Value::as_u64).unwrap_or(0) as u32,
            height: h,
            fps,
            ua: p.ua,
            client_name: p.client_name,
            content_length,
        })
    }

    pub async fn resolve_fs_cast(&self, id: &str) -> Result<Value, GlassnoteError> {
        let p = self.fetch_player(id).await?;
        let cast_order: &[i64] = &[140, 251, 250, 249, 139];
        let picked = cast_order
            .iter()
            .find_map(|&it| p.formats.iter().find(|f| f.get("itag").and_then(Value::as_i64) == Some(it)))
            .ok_or_else(|| GlassnoteError::NotFound("no audio stream".to_string()))?;
        let mime = picked["mimeType"]
            .as_str()
            .unwrap_or("audio/mp4")
            .split(';')
            .next()
            .unwrap_or("audio/mp4");
        Ok(json!({ "url": picked["url"].as_str().unwrap_or(""), "mime": mime }))
    }

    pub fn prefetch_ahead(&self, ids: Vec<String>, era: Option<String>) {
        let me = self.clone();
        tokio::spawn(async move {
            for id in ids.into_iter().take(2) {
                if !Self::valid_vid(&id) || me.read_head_meta(&id).is_some() {
                    continue;
                }
                if let Ok(info) = me.resolve_fs_audio(&id, "best").await {
                    if let Ok(safe) = validate_upstream_url(&info.url) {
                        let mut req = me
                            .http
                            .get(safe)
                            .header(reqwest::header::RANGE, format!("bytes=0-{}", HEAD_BYTES - 1))
                            .timeout(std::time::Duration::from_secs(12));
                        if !info.ua.is_empty() {
                            req = req.header(reqwest::header::USER_AGENT, &info.ua);
                        }
                        if let Ok(resp) = req.send().await {
                            if resp.status().as_u16() == 206 {
                                let total = resp
                                    .headers()
                                    .get(reqwest::header::CONTENT_RANGE)
                                    .and_then(|v| v.to_str().ok())
                                    .and_then(|s| s.split('/').nth(1))
                                    .and_then(|s| s.parse::<u64>().ok())
                                    .unwrap_or(0);
                                if let Ok(buf) = resp.bytes().await {
                                    me.save_head(&id, &buf, &info, total, era.as_deref()).await;
                                }
                            }
                        }
                    }
                }
                tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            }
        });
    }

    // ---------- YouTube Music Web Remix helper ----------

    async fn ytm_post(&self, path: &str, body: Value) -> Result<Value, GlassnoteError> {
        let resp = self
            .http
            .post(format!("{}{}?prettyPrint=false", MUSIC_API, path))
            .header("Content-Type", "application/json")
            .header("User-Agent", BROWSER_UA)
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .timeout(std::time::Duration::from_secs(9))
            .json(&body)
            .send()
            .await?;
        let text = resp.text().await?;
        if text.contains("<title>Sorry...</title>") || text.contains("unusual traffic from your computer network") {
            return Err(GlassnoteError::Upstream {
                source_name: "youtube_music",
                message: "limited: YouTube is limiting this connection for now".to_string(),
            });
        }
        serde_json::from_str(&text).map_err(GlassnoteError::from)
    }

    fn web_music_ctx(gl: &str) -> Value {
        let g = if gl.len() == 2 && gl.bytes().all(|b| b.is_ascii_alphabetic()) {
            gl.to_ascii_uppercase()
        } else {
            "US".to_string()
        };
        json!({ "client": { "clientName": "WEB_REMIX", "clientVersion": "1.20250101.01.00", "hl": "en", "gl": g } })
    }

    // ---------- /api/yt ----------

    pub async fn yt_search_raw(&self, q: &str) -> Result<Vec<Value>, GlassnoteError> {
        let query = q.trim();
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
        let url = format!("https://www.youtube.com/results?sp=EgIQAQ%253D%253D&search_query={}", encoded);
        let html = self
            .http
            .get(url)
            .header("User-Agent", BROWSER_UA)
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Cookie", "SOCS=CAI; CONSENT=YES+1")
            .timeout(std::time::Duration::from_secs(9))
            .send()
            .await?
            .text()
            .await?;
        static DATA1: OnceLock<Regex> = OnceLock::new();
        static DATA2: OnceLock<Regex> = OnceLock::new();
        let r1 = DATA1.get_or_init(|| Regex::new(r#"(?s)<script[^>]*id="yt-initial-data"[^>]*>(.*?)</script>"#).unwrap());
        let r2 = DATA2.get_or_init(|| Regex::new(r#"(?s)var ytInitialData = (\{.*?\});</script>"#).unwrap());
        let json_str = r1
            .captures(&html)
            .or_else(|| r2.captures(&html))
            .and_then(|c| c.get(1))
            .map(|m| m.as_str())
            .ok_or_else(|| GlassnoteError::Upstream {
                source_name: "youtube",
                message: "YouTube search page changed".to_string(),
            })?;
        let val: Value = serde_json::from_str(json_str)?;
        let mut out = Vec::new();
        collect_yt_videos(&val, &mut out);
        Ok(out)
    }

    // ---------- /api/ytm ----------

    pub async fn ytm_search_raw(&self, q: &str) -> Result<Value, GlassnoteError> {
        if q.trim().is_empty() {
            return Ok(json!({ "songs": [], "corrected": "" }));
        }
        let val = self
            .ytm_post(
                "search",
                json!({
                    "context": Self::web_music_ctx("US"),
                    "query": q.trim(),
                    "params": "EgWKAQIIAWoKEAkQBRAKEAMQBA=="
                }),
            )
            .await?;
        let mut songs = Vec::new();
        let mut corrected = String::new();
        collect_ytm_songs(&val, &mut songs, &mut corrected);
        Ok(json!({ "songs": songs, "corrected": corrected }))
    }

    // ---------- /api/suggest ----------

    pub async fn ytm_suggest_raw(&self, q: &str) -> Vec<String> {
        if q.trim().is_empty() {
            return Vec::new();
        }
        let Ok(val) = self
            .ytm_post(
                "music/get_search_suggestions",
                json!({ "context": Self::web_music_ctx("US"), "input": q.trim() }),
            )
            .await
        else {
            return Vec::new();
        };
        let mut out = Vec::new();
        collect_suggestions(&val, &mut out);
        out
    }

    // ---------- /api/radio & /api/song ----------

    async fn ytm_next(&self, id: &str) -> Result<Vec<Value>, GlassnoteError> {
        if !Self::valid_vid(id) {
            return Err(GlassnoteError::BadRequest("invalid video id".to_string()));
        }
        let val = self
            .ytm_post(
                "next",
                json!({
                    "context": Self::web_music_ctx("US"),
                    "videoId": id,
                    "playlistId": format!("RDAMVM{}", id),
                    "isAudioOnly": true
                }),
            )
            .await?;
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        collect_next_tracks(&val, &mut out, &mut seen);
        Ok(out)
    }

    pub async fn ytm_radio_raw(&self, id: &str) -> Vec<Value> {
        self.ytm_next(id)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|v| v.get("id").and_then(Value::as_str) != Some(id))
            .collect()
    }

    pub async fn ytm_song_raw(&self, id: &str) -> Result<Option<Value>, GlassnoteError> {
        let items = self.ytm_next(id).await?;
        Ok(items
            .into_iter()
            .find(|v| v.get("id").and_then(Value::as_str) == Some(id)))
    }

    // ---------- /api/explore, /api/charts, /api/mood, /api/album ----------

    pub async fn ytm_explore_raw(&self, gl: &str) -> Result<Value, GlassnoteError> {
        let val = self
            .ytm_post(
                "browse",
                json!({ "context": Self::web_music_ctx(gl), "browseId": "FEmusic_explore" }),
            )
            .await?;
        let mut albums = Vec::new();
        let mut moods = Vec::new();
        let mut trending = Vec::new();
        let mut shelves = Vec::new();
        collect_shelves(&val, &mut shelves);
        for (_title, items) in shelves {
            for c in items {
                if let Some(t) = parse_two_row(&c) {
                    if t.0.starts_with("MPREb_") {
                        let mut parts = t.2.split(" • ");
                        let first = parts.next().unwrap_or("");
                        let rest: Vec<&str> = parts.collect();
                        let (kind, artist) = if rest.is_empty() {
                            ("Album", first.to_string())
                        } else {
                            (first, rest.join(" • "))
                        };
                        albums.push(json!({ "id": t.0, "title": t.1, "artist": artist, "kind": kind, "art": t.3 }));
                        continue;
                    }
                }
                if let Some(n) = c.get("musicNavigationButtonRenderer") {
                    if let Some(be) = n.pointer("/clickCommand/browseEndpoint") {
                        if be.get("browseId").and_then(Value::as_str) == Some("FEmusic_moods_and_genres_category") {
                            if let Some(params) = be.get("params").and_then(Value::as_str) {
                                let color = n
                                    .pointer("/solid/leftStripeColor")
                                    .and_then(Value::as_u64)
                                    .map(|c| format!("#{:06x}", c & 0xffffff))
                                    .unwrap_or_default();
                                moods.push(json!({ "title": runs_of(n.get("buttonText")), "params": params, "color": color }));
                                continue;
                            }
                        }
                    }
                }
                if let Some(r) = c.get("musicResponsiveListItemRenderer") {
                    if let Some(id) = r.pointer("/playlistItemData/videoId").and_then(Value::as_str) {
                        if Self::valid_vid(id) {
                            let title = flex_col(r, 0);
                            let artist = flex_col(r, 1).split(" • ").next().unwrap_or("").to_string();
                            let art = art_of(r.get("thumbnail"));
                            trending.push(json!({ "id": id, "title": title, "artist": artist, "art": art }));
                        }
                    }
                }
            }
        }
        Ok(json!({ "albums": albums, "moods": moods, "trending": trending }))
    }

    pub async fn ytm_charts_raw(&self, gl: &str) -> Result<Value, GlassnoteError> {
        let g = if gl.len() == 2 && gl.bytes().all(|b| b.is_ascii_alphabetic()) {
            gl.to_ascii_uppercase()
        } else {
            "US".to_string()
        };
        let val = self
            .ytm_post(
                "browse",
                json!({
                    "context": Self::web_music_ctx(&g),
                    "browseId": "FEmusic_charts",
                    "formData": { "selectedValues": [g] }
                }),
            )
            .await?;
        let mut lists = Vec::new();
        let mut shelves = Vec::new();
        collect_shelves(&val, &mut shelves);
        for (group, items) in shelves {
            for c in items {
                if let Some(t) = parse_two_row(&c) {
                    if let Some(stripped) = t.0.strip_prefix("VL") {
                        lists.push(json!({ "id": stripped, "title": t.1, "sub": t.2, "art": t.3, "group": group }));
                    }
                }
            }
        }
        let where_lbl = find_first_key(&val, "musicSortFilterButtonRenderer")
            .and_then(|v| v.get("title"))
            .map(|t| runs_of(Some(t)))
            .unwrap_or_default();
        Ok(json!({ "where": where_lbl, "lists": lists }))
    }

    pub async fn ytm_mood_raw(&self, params: &str, gl: &str) -> Result<Value, GlassnoteError> {
        let val = self
            .ytm_post(
                "browse",
                json!({
                    "context": Self::web_music_ctx(gl),
                    "browseId": "FEmusic_moods_and_genres_category",
                    "params": params
                }),
            )
            .await?;
        let mut shelves = Vec::new();
        collect_shelves(&val, &mut shelves);
        let groups: Vec<Value> = shelves
            .into_iter()
            .filter_map(|(title, items)| {
                let lists: Vec<Value> = items
                    .into_iter()
                    .filter_map(|c| {
                        let t = parse_two_row(&c)?;
                        let stripped = t.0.strip_prefix("VL")?;
                        Some(json!({ "id": stripped, "title": t.1, "sub": t.2, "art": t.3 }))
                    })
                    .collect();
                if lists.is_empty() { None } else { Some(json!({ "title": title, "lists": lists })) }
            })
            .collect();
        let title = find_first_key(&val, "musicHeaderRenderer")
            .and_then(|v| v.get("title"))
            .map(|t| runs_of(Some(t)))
            .unwrap_or_default();
        Ok(json!({ "title": title, "groups": groups }))
    }

    pub async fn ytm_album_raw(&self, id: &str, gl: &str) -> Result<Value, GlassnoteError> {
        if !id.starts_with("MPREb_") {
            return Err(GlassnoteError::BadRequest("not an album id".to_string()));
        }
        let val = self
            .ytm_post(
                "browse",
                json!({ "context": Self::web_music_ctx(gl), "browseId": id }),
            )
            .await?;
        let h = find_first_key(&val, "musicResponsiveHeaderRenderer")
            .or_else(|| find_first_key(&val, "musicDetailHeaderRenderer"));
        let title = h.and_then(|v| v.get("title")).map(|t| runs_of(Some(t))).unwrap_or_default();
        let sub_str = h.and_then(|v| v.get("subtitle")).map(|t| runs_of(Some(t))).unwrap_or_default();
        let sub: Vec<&str> = sub_str.split(" • ").collect();
        let artist = h
            .and_then(|v| v.get("straplineTextOne"))
            .map(|t| runs_of(Some(t)))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| sub.get(1).copied().unwrap_or("").to_string());
        let year = sub
            .iter()
            .find(|s| s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let art = art_of(h.and_then(|v| v.get("thumbnail")));
        let mut tracks = Vec::new();
        collect_album_tracks(&val, &artist, &mut tracks);
        Ok(json!({
            "title": title,
            "artist": artist,
            "kind": sub.first().copied().unwrap_or("Album"),
            "year": year,
            "art": art,
            "tracks": tracks
        }))
    }

    // ---------- /api/audius ----------

    pub async fn audius_raw(&self, q: &str) -> Vec<Value> {
        if q.trim().is_empty() {
            return Vec::new();
        }
        let Ok(resp) = self
            .http
            .get("https://api.audius.co/v1/tracks/search")
            .header("User-Agent", BROWSER_UA)
            .query(&[("query", q.trim()), ("app_name", "Glassnote")])
            .timeout(std::time::Duration::from_secs(7))
            .send()
            .await
        else {
            return Vec::new();
        };
        let Ok(val) = resp.json::<Value>().await else {
            return Vec::new();
        };
        val.get("data")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|t| {
                t.get("is_streamable").and_then(Value::as_bool).unwrap_or(true)
                    && !t.get("is_stream_gated").and_then(Value::as_bool).unwrap_or(false)
            })
            .filter_map(|t| {
                let id = t.get("id")?.as_str()?;
                Some(json!({
                    "id": id,
                    "title": t.get("title").and_then(Value::as_str).unwrap_or(""),
                    "artist": t.pointer("/user/name").and_then(Value::as_str).unwrap_or(""),
                    "verified": t.pointer("/user/is_verified").and_then(Value::as_bool).unwrap_or(false),
                    "dur": t.get("duration").and_then(Value::as_u64).unwrap_or(0),
                    "url": format!("https://api.audius.co/v1/tracks/{}/stream?app_name=Glassnote", id)
                }))
            })
            .collect()
    }

    // ---------- /api/toppods ----------

    pub async fn top_podcasts_raw(&self, cc: &str) -> Result<Vec<Value>, GlassnoteError> {
        let code = if cc.len() == 2 && cc.bytes().all(|b| b.is_ascii_alphabetic()) {
            cc.to_ascii_lowercase()
        } else {
            "us".to_string()
        };
        let url = format!("https://rss.marketingtools.apple.com/api/v2/{}/podcasts/top/50/podcasts.json", code);
        let val: Value = self
            .http
            .get(url)
            .header("User-Agent", BROWSER_UA)
            .timeout(std::time::Duration::from_secs(9))
            .send()
            .await?
            .json()
            .await?;
        let out = val
            .pointer("/feed/results")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|x| {
                let id = x.get("id").and_then(Value::as_str)?.parse::<u64>().ok()?;
                Some(json!({
                    "id": id,
                    "name": x.get("name").and_then(Value::as_str).unwrap_or(""),
                    "artist": x.get("artistName").and_then(Value::as_str).unwrap_or(""),
                    "art": x.get("artworkUrl100").and_then(Value::as_str).unwrap_or(""),
                    "genre": x.pointer("/genres/0/name").and_then(Value::as_str).unwrap_or("")
                }))
            })
            .collect();
        Ok(out)
    }

    // ---------- /api/playlist (YouTube / YTM / Spotify / Apple Music) ----------

    pub async fn import_playlist_raw(&self, link: &str) -> Result<Value, GlassnoteError> {
        let parsed = url::Url::parse(link.trim())?;
        let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();

        if host.contains("youtube.com") || host == "youtu.be" {
            let mut list_id = parsed
                .query_pairs()
                .find(|(k, _)| k == "list")
                .map(|(_, v)| v.to_string());
            if list_id.is_none() {
                if let Some(idx) = parsed.path().find("/browse/VL") {
                    list_id = Some(parsed.path()[idx + 10..].to_string());
                } else if let Some(idx) = parsed.path().find("/browse/MPREb_") {
                    let album = &parsed.path()[idx + 8..];
                    let alb_val = self
                        .ytm_post("browse", json!({ "context": Self::web_music_ctx("US"), "browseId": album }))
                        .await?;
                    static OL_RE: OnceLock<Regex> = OnceLock::new();
                    let re = OL_RE.get_or_init(|| Regex::new(r#""playlistId":"(OLAK5uy_[\w-]+)""#).unwrap());
                    list_id = re
                        .captures(&alb_val.to_string())
                        .and_then(|c| c.get(1))
                        .map(|m| m.as_str().to_string());
                }
            }
            let Some(lid) = list_id else {
                return Err(GlassnoteError::BadRequest("not a playlist link".to_string()));
            };
            let mut val = self
                .ytm_post(
                    "browse",
                    json!({ "context": Self::web_music_ctx("US"), "browseId": format!("VL{}", lid) }),
                )
                .await?;
            let head = find_first_key(&val, "musicResponsiveHeaderRenderer")
                .or_else(|| find_first_key(&val, "musicDetailHeaderRenderer"))
                .or_else(|| find_first_key(&val, "musicEditablePlaylistDetailHeaderRenderer"));
            let name = head
                .and_then(|h| find_first_key(h, "title"))
                .map(|t| runs_of(Some(t)))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "YouTube playlist".to_string());
            let mut tracks = Vec::new();
            let mut seen = HashSet::new();
            for _page in 0..8 {
                collect_playlist_items(&val, &mut tracks, &mut seen);
                let token = find_first_key(&val, "continuationCommand")
                    .and_then(|v| v.get("token"))
                    .or_else(|| find_first_key(&val, "nextContinuationData").and_then(|v| v.get("continuation")))
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let Some(tok) = token else { break };
                match self
                    .ytm_post("browse", json!({ "context": Self::web_music_ctx("US"), "continuation": tok }))
                    .await
                {
                    Ok(next) => val = next,
                    Err(_) => break,
                }
            }
            return Ok(json!({ "name": name, "from": "YouTube", "tracks": tracks, "partial": false }));
        }

        if host.contains("spotify.com") || host.contains("spotify.link") || host.contains("spotify.app.link") {
            let mut target = link.to_string();
            if host.contains("spotify.link") || host.contains("spotify.app.link") {
                let html = self.http.get(&target).header("User-Agent", BROWSER_UA).send().await?.text().await?;
                static SP_SHORT: OnceLock<Regex> = OnceLock::new();
                let re = SP_SHORT.get_or_init(|| Regex::new(r"open\.spotify\.com/(playlist|album|track)/([A-Za-z0-9]{22})").unwrap());
                let caps = re.captures(&html).ok_or_else(|| GlassnoteError::BadRequest("not a Spotify link".to_string()))?;
                target = format!("https://open.spotify.com/{}/{}", &caps[1], &caps[2]);
            }
            static SP_PATH: OnceLock<Regex> = OnceLock::new();
            let re = SP_PATH.get_or_init(|| Regex::new(r"/(playlist|album|track)/([A-Za-z0-9]+)").unwrap());
            let caps = re.captures(&target).ok_or_else(|| GlassnoteError::BadRequest("not a Spotify playlist link".to_string()))?;
            let kind = &caps[1];
            let sid = &caps[2];
            let html = self
                .http
                .get(format!("https://open.spotify.com/embed/{}/{}", kind, sid))
                .header("User-Agent", BROWSER_UA)
                .send()
                .await?
                .text()
                .await?;
            static NEXT_RE: OnceLock<Regex> = OnceLock::new();
            let nre = NEXT_RE.get_or_init(|| Regex::new(r#"(?s)<script id="__NEXT_DATA__" type="application/json">(.*?)</script>"#).unwrap());
            let next_js = nre.captures(&html).and_then(|c| c.get(1)).map(|m| m.as_str()).unwrap_or("{}");
            let parsed_nd: Value = serde_json::from_str(next_js).unwrap_or(Value::Null);
            let e = parsed_nd.pointer("/props/pageProps/state/data/entity");
            if kind == "track" {
                let title = e.and_then(|v| v.get("name")).and_then(Value::as_str).unwrap_or("").to_string();
                let artist = e.and_then(|v| v.pointer("/artists/0/name")).and_then(Value::as_str).unwrap_or("").to_string();
                let dur = e.and_then(|v| v.get("duration")).and_then(Value::as_u64).unwrap_or(0) / 1000;
                return Ok(json!({ "name": title, "from": "Spotify", "song": true, "partial": false, "tracks": [{ "title": title, "artist": artist, "dur": dur }] }));
            }
            let name = e.and_then(|v| v.get("name")).and_then(Value::as_str).unwrap_or("Spotify playlist").to_string();
            let tracks: Vec<Value> = e
                .and_then(|v| v.get("trackList"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|t| {
                    let sub = t.get("subtitle").and_then(Value::as_str).unwrap_or("");
                    json!({
                        "title": t.get("title").and_then(Value::as_str).unwrap_or(""),
                        "artist": sub.split(',').next().unwrap_or("").trim(),
                        "album": if kind == "album" { name.as_str() } else { "" },
                        "dur": t.get("duration").and_then(Value::as_u64).unwrap_or(0) / 1000
                    })
                })
                .collect();
            return Ok(json!({ "name": name, "from": "Spotify", "tracks": tracks, "partial": false }));
        }

        if host.contains("apple.com") {
            let html = self.http.get(link).header("User-Agent", BROWSER_UA).send().await?.text().await?;
            static AM_RE: OnceLock<Regex> = OnceLock::new();
            let re = AM_RE.get_or_init(|| Regex::new(r#"(?s)<script type="application/json" id="serialized-server-data">(.*?)</script>"#).unwrap());
            let raw = re.captures(&html).and_then(|c| c.get(1)).map(|m| m.as_str()).ok_or_else(|| GlassnoteError::Upstream {
                source_name: "apple_music",
                message: "Apple Music page changed".to_string(),
            })?;
            let val: Value = serde_json::from_str(raw)?;
            let mut tracks = Vec::new();
            let mut seen = HashSet::new();
            collect_apple_tracks(&val, &mut tracks, &mut seen);
            static META_TITLE: OnceLock<Regex> = OnceLock::new();
            let mt = META_TITLE.get_or_init(|| Regex::new(r#"<meta name="apple:title" content="([^"]*)""#).unwrap());
            let name = mt
                .captures(&html)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str().to_string())
                .unwrap_or_else(|| "Apple Music playlist".to_string());
            return Ok(json!({ "name": name, "from": "Apple Music", "tracks": tracks, "partial": false }));
        }

        Err(GlassnoteError::BadRequest("not a playlist link".to_string()))
    }

    // ---------- /api/videolyrics (YouTube Music synced lyrics) ----------

    pub async fn video_lyrics_raw(&self, id: &str) -> Value {
        if !Self::valid_vid(id) {
            return json!({});
        }
        let Ok(next) = self
            .ytm_post(
                "next",
                json!({ "context": Self::web_music_ctx("US"), "videoId": id, "isAudioOnly": true }),
            )
            .await
        else {
            return json!({});
        };
        let Some(browse_id) = find_first_string_matching(&next, "browseId", "MPLY") else {
            return json!({});
        };
        let Ok(resp) = self
            .http
            .post(format!("{}browse?prettyPrint=false", MUSIC_API))
            .header("Content-Type", "application/json")
            .header("User-Agent", ANDROID_MUSIC_UA)
            .header("Origin", "https://music.youtube.com")
            .header("Referer", "https://music.youtube.com/")
            .timeout(std::time::Duration::from_secs(7))
            .json(&json!({
                "context": { "client": { "clientName": "ANDROID_MUSIC", "clientVersion": "7.21.50", "androidSdkVersion": 30, "hl": "en", "gl": "US" } },
                "browseId": browse_id
            }))
            .send()
            .await
        else {
            return json!({});
        };
        let Ok(val) = resp.json::<Value>().await else {
            return json!({});
        };
        let source = find_first_source_label(&val).unwrap_or_default();
        if let Some(timed) = find_first_key(&val, "timedLyricsData").and_then(Value::as_array) {
            let lines: Vec<Value> = timed
                .iter()
                .filter_map(|l| {
                    let cue = l.get("cueRange")?;
                    let start = cue.get("startTimeMilliseconds")?.as_str()?.parse::<f64>().ok()? / 1000.0;
                    let end = cue.get("endTimeMilliseconds")?.as_str()?.parse::<f64>().ok()? / 1000.0;
                    let text = l.get("lyricLine").and_then(Value::as_str).unwrap_or("").trim().to_string();
                    if text.is_empty() || text == "♪" { None } else { Some(json!({ "t": start, "end": end, "text": text })) }
                })
                .collect();
            if !lines.is_empty() {
                return json!({ "lines": lines, "source": source });
            }
        }
        if let Some(desc) = find_first_key(&val, "musicDescriptionShelfRenderer") {
            let plain = runs_of(desc.pointer("/description"));
            if !plain.is_empty() {
                return json!({ "plain": plain, "source": source });
            }
        }
        json!({})
    }

    // ---------- /api/words (AMLL TTML DB -> NetEase YRC -> Kugou KRC) ----------

    pub async fn words_raw(&self, artist: &str, title: &str, dur: f64) -> Value {
        if artist.trim().is_empty() || title.trim().is_empty() {
            return json!({});
        }
        let (a_res, b_res) = tokio::join!(
            self.words_amll_netease(artist, title, dur),
            self.words_kugou(artist, title, dur)
        );
        let mut found = Vec::new();
        if let Some(v) = a_res {
            found.push(v);
        }
        if let Some(v) = b_res {
            found.push(v);
        }
        // Prefer AMLL word timing, then closest-duration YRC, then line-synced LRC
        if let Some(amll) = found.iter().find(|x| x.get("amll").and_then(Value::as_bool).unwrap_or(false)) {
            return amll.clone();
        }
        let mut yrcs: Vec<Value> = found.iter().filter(|x| x.get("yrc").is_some()).cloned().collect();
        yrcs.sort_by(|a, b| {
            let da = (a.get("dur").and_then(Value::as_f64).unwrap_or(0.0) - dur).abs();
            let db = (b.get("dur").and_then(Value::as_f64).unwrap_or(0.0) - dur).abs();
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        });
        if let Some(best_yrc) = yrcs.into_iter().next() {
            return best_yrc;
        }
        found
            .into_iter()
            .find(|x| x.get("lrc").is_some())
            .unwrap_or_else(|| json!({}))
    }

    async fn words_amll_netease(&self, artist: &str, title: &str, dur: f64) -> Option<Value> {
        let q = format!("{} {}", title, artist);
        let resp = self
            .http
            .get("https://music.163.com/api/cloudsearch/pc")
            .header("User-Agent", BROWSER_UA)
            .header("Referer", "https://music.163.com/")
            .query(&[("s", q.as_str()), ("type", "1"), ("limit", "10")])
            .timeout(std::time::Duration::from_secs(6))
            .send()
            .await
            .ok()?;
        let val: Value = resp.json().await.ok()?;
        let who = artist.to_ascii_lowercase();
        let hit = val
            .pointer("/result/songs")
            .and_then(Value::as_array)?
            .iter()
            .find(|x| {
                let name = x.get("name").and_then(Value::as_str).unwrap_or("");
                let dt_s = x.get("dt").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
                let artist_ok = x
                    .get("ar")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter().any(|a| {
                            let n = a.get("name").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
                            n.len() > 1 && (who.contains(&n) || n.contains(&who))
                        })
                    })
                    .unwrap_or(false);
                artist_ok && same_song(name, title) && (dur <= 0.0 || (dt_s - dur).abs() < 3.5)
            })?;
        let ncm_id = hit.get("id")?.as_u64()?;
        let hit_dur = hit.get("dt").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
        let hit_name = hit.get("name").and_then(Value::as_str).unwrap_or("");
        let hit_artists = hit
            .get("ar")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(|a| a.get("name").and_then(Value::as_str)).collect::<Vec<_>>().join(", "))
            .unwrap_or_default();

        // 1. Open AMLL TTML DB -> YRC string
        let amll_url = format!("https://raw.githubusercontent.com/amll-dev/amll-ttml-db/refs/heads/main/ncm-lyrics/{}.ttml", ncm_id);
        if let Ok(r) = self.http.get(amll_url).header("User-Agent", BROWSER_UA).timeout(std::time::Duration::from_secs(5)).send().await {
            if r.status().is_success() {
                if let Ok(bytes) = r.bytes().await {
                    if bytes.len() <= 1_000_000 {
                        if let Ok(xml) = std::str::from_utf8(&bytes) {
                            let yrc = ttml_to_yrc(xml);
                            if !yrc.is_empty() {
                                return Some(json!({
                                    "yrc": yrc,
                                    "dur": hit_dur,
                                    "src": format!("{} — {} (AMLL)", hit_artists, hit_name),
                                    "amll": true
                                }));
                            }
                        }
                    }
                }
            }
        }

        // 2. NetEase YRC / LRC
        let lyr_url = format!("https://music.163.com/api/song/lyric/v1?id={}&lv=0&yv=0", ncm_id);
        let lr: Value = self
            .http
            .get(lyr_url)
            .header("User-Agent", BROWSER_UA)
            .header("Referer", "https://music.163.com/")
            .timeout(std::time::Duration::from_secs(5))
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        let src = format!("{} — {} (NetEase)", hit_artists, hit_name);
        if let Some(yrc) = lr.pointer("/yrc/lyric").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
            return Some(json!({ "yrc": yrc, "dur": hit_dur, "src": src }));
        }
        if let Some(lrc) = lr.pointer("/lrc/lyric").and_then(Value::as_str).filter(|s| !s.contains("纯音乐") && s.contains('[')) {
            return Some(json!({ "lrc": lrc, "dur": hit_dur, "src": src }));
        }
        None
    }

    async fn words_kugou(&self, artist: &str, title: &str, dur: f64) -> Option<Value> {
        let first_artist = artist
            .split(&[',', '&'][..])
            .next()
            .unwrap_or(artist)
            .split(" feat")
            .next()
            .unwrap_or(artist)
            .trim();
        let clean_title = strip_brackets(title);
        let kw = format!("{} - {}", first_artist, clean_title);
        let dur_ms = ((dur.max(0.0)) * 1000.0).round() as u64;
        let s: Value = self
            .http
            .get("https://lyrics.kugou.com/search")
            .header("User-Agent", BROWSER_UA)
            .query(&[
                ("ver", "1"),
                ("man", "yes"),
                ("client", "pc"),
                ("keyword", kw.as_str()),
                ("duration", &dur_ms.to_string()),
                ("hash", ""),
            ])
            .timeout(std::time::Duration::from_secs(6))
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        let hit = s.get("candidates").and_then(Value::as_array)?.iter().find(|x| {
            let song = x.get("song").and_then(Value::as_str).unwrap_or("");
            let singer = x.get("singer").and_then(Value::as_str).unwrap_or("");
            let d = x.get("duration").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
            same_song(song, &clean_title)
                && norm_key(singer).contains(&norm_key(first_artist))
                && (dur <= 0.0 || (d - dur).abs() < 3.5)
        })?;
        let cid = hit.get("id").and_then(Value::as_str).map(str::to_string)
            .or_else(|| hit.get("id").and_then(Value::as_u64).map(|u| u.to_string()))?;
        let accesskey = hit.get("accesskey").and_then(Value::as_str)?;
        let dl: Value = self
            .http
            .get("https://lyrics.kugou.com/download")
            .header("User-Agent", BROWSER_UA)
            .query(&[
                ("ver", "1"),
                ("client", "pc"),
                ("id", cid.as_str()),
                ("accesskey", accesskey),
                ("fmt", "krc"),
                ("charset", "utf8"),
            ])
            .timeout(std::time::Duration::from_secs(6))
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        let b64 = dl.get("content").and_then(Value::as_str)?;
        let raw = B64.decode(b64).ok()?;
        if raw.len() <= 4 {
            return None;
        }
        let xored: Vec<u8> = raw[4..]
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ KRC_KEY[i % 16])
            .collect();
        let mut decoder = ZlibDecoder::new(&xored[..]);
        let mut krc = String::new();
        decoder.read_to_string(&mut krc).ok()?;
        let yrc = krc_to_yrc(&krc);
        if yrc.is_empty() {
            return None;
        }
        let hit_dur = hit.get("duration").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
        let singer = hit.get("singer").and_then(Value::as_str).unwrap_or("");
        let song = hit.get("song").and_then(Value::as_str).unwrap_or("");
        Some(json!({
            "yrc": yrc,
            "dur": hit_dur,
            "src": format!("{} — {} (Kugou)", singer, song)
        }))
    }

    pub async fn lyrics_client_fallback(&self, lyrics: &LyricsClient, artist: &str, title: &str, dur: f64) -> Value {
        let d_opt = if dur > 0.0 { Some(dur.round() as u64) } else { None };
        if let Ok(p) = lyrics.fetch_lyrics(title, artist, None, d_opt).await {
            if p.has_exact_word_sync {
                let yrc = lines_to_yrc(&p.lines);
                if !yrc.is_empty() {
                    return json!({
                        "yrc": yrc,
                        "dur": p.matched_duration_secs.unwrap_or(dur),
                        "src": p.source
                    });
                }
            }
        }
        json!({})
    }
}

// ---------- Helpers & parsers ----------

fn parse_hms(s: &str) -> u64 {
    s.trim()
        .split(':')
        .filter_map(|p| p.parse::<u64>().ok())
        .fold(0, |acc, n| acc * 60 + n)
}

fn runs_of(val: Option<&Value>) -> String {
    val.and_then(|v| v.get("runs"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|r| r.get("text").and_then(Value::as_str))
                .collect::<String>()
        })
        .unwrap_or_default()
}

fn flex_col(r: &Value, i: usize) -> String {
    runs_of(r.pointer(&format!("/flexColumns/{}/musicResponsiveListItemFlexColumnRenderer/text", i)))
}

fn art_of(node: Option<&Value>) -> String {
    let arr = node
        .and_then(|n| n.pointer("/musicThumbnailRenderer/thumbnail/thumbnails"))
        .or_else(|| node.and_then(|n| n.get("thumbnails")))
        .and_then(Value::as_array);
    let url = arr
        .and_then(|a| a.last())
        .and_then(|t| t.get("url"))
        .and_then(Value::as_str)
        .unwrap_or("");
    static SZ_RE: OnceLock<Regex> = OnceLock::new();
    let re = SZ_RE.get_or_init(|| Regex::new(r"=w\d+-h\d+[\w-]*$").unwrap());
    re.replace(url, "=w544-h544-l90-rj").to_string()
}

fn parse_two_row(c: &Value) -> Option<(String, String, String, String)> {
    let t = c.get("musicTwoRowItemRenderer")?;
    let id = t.pointer("/navigationEndpoint/browseEndpoint/browseId").and_then(Value::as_str).unwrap_or("").to_string();
    let title = runs_of(t.get("title"));
    let sub = runs_of(t.get("subtitle"));
    let art = art_of(t.get("thumbnailRenderer"));
    Some((id, title, sub, art))
}

fn collect_shelves(v: &Value, out: &mut Vec<(String, Vec<Value>)>) {
    match v {
        Value::Object(map) => {
            if let Some(sh) = map.get("musicCarouselShelfRenderer").or_else(|| map.get("gridRenderer")) {
                let title = runs_of(sh.pointer("/header/musicCarouselShelfBasicHeaderRenderer/title"));
                let title = if title.is_empty() { runs_of(sh.pointer("/header/gridHeaderRenderer/title")) } else { title };
                let items = sh.get("contents").or_else(|| sh.get("items")).and_then(Value::as_array).cloned().unwrap_or_default();
                out.push((title, items));
                return;
            }
            for child in map.values() {
                collect_shelves(child, out);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_shelves(child, out);
            }
        }
        _ => {}
    }
}

fn collect_yt_videos(v: &Value, out: &mut Vec<Value>) {
    if out.len() >= 12 {
        return;
    }
    match v {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer") {
                if let (Some(id), Some(len)) = (
                    vr.get("videoId").and_then(Value::as_str),
                    vr.pointer("/lengthText/simpleText").and_then(Value::as_str),
                ) {
                    if NetherflowCompat::valid_vid(id) {
                        out.push(json!({
                            "id": id,
                            "title": runs_of(vr.get("title")),
                            "channel": vr.pointer("/ownerText/runs/0/text").and_then(Value::as_str).unwrap_or(""),
                            "dur": parse_hms(len)
                        }));
                    }
                }
            }
            for child in map.values() {
                collect_yt_videos(child, out);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_yt_videos(child, out);
            }
        }
        _ => {}
    }
}

fn collect_ytm_songs(v: &Value, out: &mut Vec<Value>, corrected: &mut String) {
    if out.len() >= 10 {
        return;
    }
    match v {
        Value::Object(map) => {
            if let Some(sr) = map.get("showingResultsForRenderer") {
                let c = runs_of(sr.get("correctedQuery"));
                if !c.is_empty() {
                    *corrected = c;
                }
            }
            if let Some(r) = map.get("musicResponsiveListItemRenderer") {
                if let Some(id) = r.pointer("/playlistItemData/videoId").and_then(Value::as_str) {
                    let meta_str = flex_col(r, 1);
                    let meta: Vec<&str> = meta_str.split(" • ").collect();
                    let len = meta.iter().find(|x| {
                        let p: Vec<&str> = x.split(':').collect();
                        p.len() >= 2 && p.iter().all(|seg| !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_digit()))
                    });
                    if let Some(l) = len {
                        let artist = meta.first().copied().unwrap_or("");
                        let album = if meta.len() > 2 { meta[1] } else { "" };
                        let art = art_of(r.get("thumbnail"));
                        out.push(json!({
                            "id": id,
                            "title": flex_col(r, 0),
                            "channel": format!("{} - Topic", artist),
                            "artist": artist,
                            "album": album,
                            "dur": parse_hms(l),
                            "art": art
                        }));
                        return;
                    }
                }
            }
            for child in map.values() {
                collect_ytm_songs(child, out, corrected);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_ytm_songs(child, out, corrected);
            }
        }
        _ => {}
    }
}

fn collect_suggestions(v: &Value, out: &mut Vec<String>) {
    if out.len() >= 8 {
        return;
    }
    match v {
        Value::Object(map) => {
            if let Some(sr) = map.get("searchSuggestionRenderer") {
                let txt = runs_of(sr.get("suggestion"));
                if !txt.is_empty() {
                    out.push(txt);
                }
                return;
            }
            for child in map.values() {
                collect_suggestions(child, out);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_suggestions(child, out);
            }
        }
        _ => {}
    }
}

fn collect_next_tracks(v: &Value, out: &mut Vec<Value>, seen: &mut HashSet<String>) {
    match v {
        Value::Object(map) => {
            if let Some(pv) = map.get("playlistPanelVideoRenderer") {
                if let Some(id) = pv.get("videoId").and_then(Value::as_str) {
                    let len = pv.pointer("/lengthText/runs/0/text").and_then(Value::as_str).unwrap_or("");
                    if !len.is_empty() && seen.insert(id.to_string()) {
                        let by_str = runs_of(pv.get("longBylineText"));
                        let by: Vec<&str> = by_str.split(" • ").collect();
                        let album = if by.len() > 2 && !by[1].to_ascii_lowercase().contains("view") && !by[1].to_ascii_lowercase().contains("play") {
                            by[1]
                        } else {
                            ""
                        };
                        let year = by
                            .iter()
                            .find(|s| s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit()))
                            .and_then(|s| s.parse::<u64>().ok())
                            .unwrap_or(0);
                        let art = pv
                            .pointer("/thumbnail/thumbnails")
                            .and_then(Value::as_array)
                            .and_then(|a| a.last())
                            .and_then(|t| t.get("url"))
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .replace("=w60-h60", "=w544-h544")
                            .replace("=w120-h120", "=w544-h544");
                        let mvt = pv
                            .pointer("/navigationEndpoint/watchEndpoint/watchEndpointMusicSupportedConfigs/watchEndpointMusicConfig/musicVideoType")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .replace("MUSIC_VIDEO_TYPE_", "");
                        out.push(json!({
                            "id": id,
                            "title": runs_of(pv.get("title")),
                            "artist": by.first().copied().unwrap_or(""),
                            "album": album,
                            "year": year,
                            "dur": parse_hms(len),
                            "art": art,
                            "type": mvt
                        }));
                        return;
                    }
                }
            }
            for child in map.values() {
                collect_next_tracks(child, out, seen);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_next_tracks(child, out, seen);
            }
        }
        _ => {}
    }
}

fn collect_album_tracks(v: &Value, default_artist: &str, out: &mut Vec<Value>) {
    match v {
        Value::Object(map) => {
            if let Some(r) = map.get("musicResponsiveListItemRenderer") {
                if let Some(vid) = r.pointer("/playlistItemData/videoId").and_then(Value::as_str) {
                    let a = flex_col(r, 1);
                    let len = runs_of(r.pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text"));
                    out.push(json!({
                        "id": vid,
                        "title": flex_col(r, 0),
                        "artist": if a.is_empty() { default_artist } else { a.as_str() },
                        "dur": parse_hms(&len)
                    }));
                    return;
                }
            }
            for child in map.values() {
                collect_album_tracks(child, default_artist, out);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_album_tracks(child, default_artist, out);
            }
        }
        _ => {}
    }
}

fn collect_playlist_items(v: &Value, out: &mut Vec<Value>, seen: &mut HashSet<String>) {
    match v {
        Value::Object(map) => {
            if let Some(r) = map.get("musicResponsiveListItemRenderer") {
                if let Some(vid) = r.pointer("/playlistItemData/videoId").and_then(Value::as_str) {
                    if seen.insert(vid.to_string()) {
                        let len = runs_of(r.pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text"));
                        out.push(json!({
                            "title": flex_col(r, 0),
                            "artist": flex_col(r, 1).split(" • ").next().unwrap_or(""),
                            "album": flex_col(r, 2),
                            "dur": parse_hms(&len),
                            "yt": vid
                        }));
                        return;
                    }
                }
            }
            for child in map.values() {
                collect_playlist_items(child, out, seen);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_playlist_items(child, out, seen);
            }
        }
        _ => {}
    }
}

fn collect_apple_tracks(v: &Value, out: &mut Vec<Value>, seen: &mut HashSet<String>) {
    match v {
        Value::Object(map) => {
            if v.pointer("/contentDescriptor/kind").and_then(Value::as_str) == Some("song") {
                if let Some(id) = v.pointer("/contentDescriptor/identifiers/storeAdamID").and_then(Value::as_str) {
                    if let Some(title) = map.get("title").and_then(Value::as_str) {
                        if seen.insert(id.to_string()) {
                            let artist = map
                                .get("artistName")
                                .and_then(Value::as_str)
                                .or_else(|| v.pointer("/subtitleLinks/0/title").and_then(Value::as_str))
                                .unwrap_or("");
                            let dur = map.get("duration").and_then(Value::as_u64).unwrap_or(0) / 1000;
                            let album = v.pointer("/tertiaryLinks/0/title").and_then(Value::as_str);
                            out.push(json!({
                                "title": title,
                                "artist": artist,
                                "dur": dur,
                                "apple": id,
                                "album": album
                            }));
                            return;
                        }
                    }
                }
            }
            for child in map.values() {
                collect_apple_tracks(child, out, seen);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                collect_apple_tracks(child, out, seen);
            }
        }
        _ => {}
    }
}

fn find_first_key<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(map) => {
            if let Some(found) = map.get(key) {
                return Some(found);
            }
            for child in map.values() {
                if let Some(f) = find_first_key(child, key) {
                    return Some(f);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(|c| find_first_key(c, key)),
        _ => None,
    }
}

fn find_first_string_matching(v: &Value, key: &str, prefix: &str) -> Option<String> {
    match v {
        Value::Object(map) => {
            if let Some(s) = map.get(key).and_then(Value::as_str) {
                if s.starts_with(prefix) {
                    return Some(s.to_string());
                }
            }
            for child in map.values() {
                if let Some(f) = find_first_string_matching(child, key, prefix) {
                    return Some(f);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(|c| find_first_string_matching(c, key, prefix)),
        _ => None,
    }
}

fn find_first_source_label(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if s.starts_with("Source: ") && s.len() > 8 => {
            Some(s.trim_start_matches("Source: ").to_string())
        }
        Value::Object(map) => map.values().find_map(find_first_source_label),
        Value::Array(arr) => arr.iter().find_map(find_first_source_label),
        _ => None,
    }
}

fn strip_brackets(s: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\s*[\(\[].*?[\)\]]").unwrap());
    re.replace_all(s, "").split(" - ").next().unwrap_or(s).trim().to_string()
}

fn norm_key(s: &str) -> String {
    strip_brackets(s)
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

fn same_song(a: &str, b: &str) -> bool {
    let ka = norm_key(a);
    let kb = norm_key(b);
    !ka.is_empty() && !kb.is_empty() && (ka.starts_with(&kb) || kb.starts_with(&ka))
}

fn lines_to_yrc(lines: &[crate::models::LyricLine]) -> String {
    lines
        .iter()
        .filter_map(|l| {
            let ls = l.start_ms?;
            let le = l.end_ms.unwrap_or(ls + 2000);
            let ws: String = l
                .words
                .iter()
                .map(|w| format!("({},{},0){}", w.start_ms, w.end_ms.saturating_sub(w.start_ms), w.text))
                .collect();
            if ws.is_empty() { None } else { Some(format!("[{},{}]{}", ls, le.saturating_sub(ls), ws)) }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Converts AMLL TTML XML into YRC word timing (filtering to entries with genuine per-word timing).
pub fn ttml_to_yrc(ttml: &str) -> String {
    if !ttml.contains("<tt") {
        return String::new();
    }
    let lines = parse_ttml(ttml);
    let word_timed = lines
        .iter()
        .filter(|l| l.words.iter().filter(|w| w.exact).count() > 1)
        .count();
    if lines.is_empty() || word_timed * 2 < lines.len() {
        return String::new();
    }
    lines_to_yrc(&lines)
}

/// Converts Kugou KRC `[lineMs,durMs]<relStartMs,durMs,0>word...` to YRC `[lineMs,durMs](absMs,durMs,0)word...`
pub fn krc_to_yrc(krc: &str) -> String {
    static LINE_RE: OnceLock<Regex> = OnceLock::new();
    static WORD_RE: OnceLock<Regex> = OnceLock::new();
    let lr = LINE_RE.get_or_init(|| Regex::new(r"^\[(\d+),(\d+)\](.*)$").unwrap());
    let wr = WORD_RE.get_or_init(|| Regex::new(r"<(\d+),(\d+),\d+>([^<]*)").unwrap());

    let mut opening = true;
    let mut out = Vec::new();
    for raw in krc.lines() {
        let Some(caps) = lr.captures(raw.trim()) else {
            continue;
        };
        let line_ms: u64 = caps[1].parse().unwrap_or(0);
        let dur_ms: u64 = caps[2].parse().unwrap_or(0);
        let words: Vec<(u64, u64, &str)> = wr
            .captures_iter(&caps[3])
            .map(|c| (c[1].parse().unwrap_or(0), c[2].parse().unwrap_or(0), c.get(3).map(|m| m.as_str()).unwrap_or("")))
            .collect();
        let text: String = words.iter().map(|w| w.2).collect();
        if opening && (text.contains(" - ") || text.contains(':') || text.contains('：') || (words.len() > 1 && words.iter().all(|w| w.1 == words[0].1))) {
            continue;
        }
        opening = false;
        let encoded: String = words
            .iter()
            .map(|(at, len, t)| format!("({},{},0){}", line_ms + at, len, t))
            .collect();
        if !encoded.is_empty() {
            out.push(format!("[{},{}]{}", line_ms, dur_ms, encoded));
        }
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_krc_to_yrc() {
        let krc = "[0,1000]<0,500,0>Title - Artist\n[1200,2000]<0,400,0>Hold <400,600,0>on <1000,900,0>tight\n";
        let yrc = krc_to_yrc(krc);
        assert_eq!(yrc, "[1200,2000](1200,400,0)Hold (1600,600,0)on (2200,900,0)tight");
    }

    #[test]
    fn validates_video_ids_and_hms() {
        assert!(NetherflowCompat::valid_vid("dQw4w9WgXcQ"));
        assert!(!NetherflowCompat::valid_vid("bad"));
        assert_eq!(parse_hms("1:02:03"), 3723);
        assert_eq!(parse_hms("3:45"), 225);
    }
}
