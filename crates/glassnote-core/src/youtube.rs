use crate::models::{GlassnoteError, ResolvedStream, Track, TrackSource};
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::process::Command;
use tokio::sync::RwLock;

/// Public Piped API fallback instances used when `yt-dlp` is unavailable.
const PIPED_FALLBACK_HOSTS: &[&str] = &[
    "https://pipedapi.kavin.rocks",
    "https://pipedapi.adminforge.de",
    "https://api.piped.private.coffee",
];

const STREAM_CACHE_TTL_SECS: u64 = 3 * 60 * 60; // 3h (YouTube URLs typically expire ~5-6h)

#[derive(Clone)]
pub struct YouTubeClient {
    http: Client,
    yt_dlp_version: Arc<RwLock<Option<Option<String>>>>,
    stream_cache: Arc<RwLock<HashMap<String, ResolvedStream>>>,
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
            yt_dlp_version: Arc::new(RwLock::new(None)),
            stream_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Probes whether `yt-dlp` is installed on PATH and caches its version string.
    pub async fn detect_yt_dlp(&self) -> Option<String> {
        if let Some(cached) = self.yt_dlp_version.read().await.clone() {
            return cached;
        }
        let detected = match Command::new("yt-dlp").arg("--version").output().await {
            Ok(out) if out.status.success() => {
                let ver = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if ver.is_empty() {
                    None
                } else {
                    Some(ver)
                }
            }
            _ => None,
        };
        *self.yt_dlp_version.write().await = Some(detected.clone());
        detected
    }

    pub async fn cached_stream_count(&self) -> usize {
        self.stream_cache.read().await.len()
    }

    /// Searches YouTube songs directly using `yt-dlp`, falling back to Piped API instances.
    pub async fn search_tracks(&self, query: &str, limit: usize) -> Result<Vec<Track>, GlassnoteError> {
        let clamped = limit.clamp(1, 30);
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }

        if self.detect_yt_dlp().await.is_some() {
            match self.search_with_yt_dlp(q, clamped).await {
                Ok(tracks) if !tracks.is_empty() => return Ok(tracks),
                Ok(_) => {}
                Err(err) => {
                    tracing::warn!("yt-dlp search failed, trying Piped fallback: {}", err);
                }
            }
        }

        self.search_with_piped(q, clamped).await
    }

    /// Returns popular/music-discovery YouTube tracks via yt-dlp query or Piped fallback.
    pub async fn trending_tracks(&self, genre: Option<&str>, limit: usize) -> Result<Vec<Track>, GlassnoteError> {
        let query = match genre.map(str::trim).filter(|g| !g.is_empty() && !g.eq_ignore_ascii_case("all")) {
            Some(g) => format!("top {} music official audio 2026", g),
            None => "new music official audio 2026".to_string(),
        };
        self.search_tracks(&query, limit).await
    }

    async fn search_with_yt_dlp(&self, query: &str, limit: usize) -> Result<Vec<Track>, GlassnoteError> {
        // Passes argv directly (never via a shell) to eliminate command injection.
        let target = format!("ytsearch{}:{}", limit, query);
        let output = Command::new("yt-dlp")
            .args([
                "--dump-json",
                "--flat-playlist",
                "--no-warnings",
                "--ignore-errors",
                "--default-search",
                "ytsearch",
                &target,
            ])
            .output()
            .await
            .map_err(|e| GlassnoteError::Upstream {
                source_name: "youtube",
                message: format!("failed to launch yt-dlp: {}", e),
            })?;

        if !output.status.success() && output.stdout.is_empty() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(GlassnoteError::Upstream {
                source_name: "youtube",
                message: format!("yt-dlp exited with error: {}", stderr.trim()),
            });
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut tracks = Vec::new();
        for line in stdout.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(entry) = serde_json::from_str::<YtDlpSearchEntry>(trimmed) {
                if let Some(track) = entry.into_track() {
                    tracks.push(track);
                }
            }
        }
        Ok(tracks)
    }

    async fn search_with_piped(&self, query: &str, limit: usize) -> Result<Vec<Track>, GlassnoteError> {
        let mut last_err = None;
        for host in PIPED_FALLBACK_HOSTS {
            let resp = self
                .http
                .get(format!("{}/search", host))
                .query(&[("q", query), ("filter", "music_songs")])
                .send()
                .await;

            match resp {
                Ok(r) if r.status().is_success() => {
                    if let Ok(parsed) = r.json::<PipedSearchResponse>().await {
                        let tracks: Vec<Track> = parsed
                            .items
                            .into_iter()
                            .filter(|item| {
                                item.item_type
                                    .as_deref()
                                    .map(|t| t == "stream")
                                    .unwrap_or(true)
                            })
                            .filter_map(PipedSearchItem::into_track)
                            .take(limit)
                            .collect();
                        if !tracks.is_empty() {
                            return Ok(tracks);
                        }
                    }
                }
                Ok(r) => {
                    last_err = Some(format!("{} returned HTTP {}", host, r.status()));
                }
                Err(e) => {
                    last_err = Some(format!("{}: {}", host, e));
                }
            }
        }

        Err(if self.detect_yt_dlp().await.is_none() {
            GlassnoteError::YtDlpMissing
        } else {
            GlassnoteError::Upstream {
                source_name: "youtube",
                message: last_err.unwrap_or_else(|| "all YouTube search backends failed".to_string()),
            }
        })
    }

    /// Resolves a direct audio-only stream URL for a YouTube video ID, caching for 3h.
    pub async fn resolve_stream(&self, video_id: &str) -> Result<ResolvedStream, GlassnoteError> {
        validate_youtube_id(video_id)?;
        let now = epoch_secs();

        if let Some(cached) = self.stream_cache.read().await.get(video_id).cloned() {
            let still_valid = cached
                .expires_at_epoch_secs
                .map(|exp| exp > now + 60)
                .unwrap_or(false);
            if still_valid {
                return Ok(cached);
            }
        }

        let resolved = if self.detect_yt_dlp().await.is_some() {
            match self.resolve_with_yt_dlp(video_id, now).await {
                Ok(s) => s,
                Err(err) => {
                    tracing::warn!("yt-dlp stream resolve failed, trying Piped: {}", err);
                    self.resolve_with_piped(video_id, now).await?
                }
            }
        } else {
            self.resolve_with_piped(video_id, now).await?
        };

        self.stream_cache
            .write()
            .await
            .insert(video_id.to_string(), resolved.clone());
        Ok(resolved)
    }

    async fn resolve_with_yt_dlp(
        &self,
        video_id: &str,
        now_secs: u64,
    ) -> Result<ResolvedStream, GlassnoteError> {
        let watch_url = format!("https://www.youtube.com/watch?v={}", video_id);
        let output = Command::new("yt-dlp")
            .args([
                "-f",
                "bestaudio[ext=m4a]/bestaudio[ext=webm]/bestaudio",
                "--no-playlist",
                "--no-warnings",
                "--print",
                "%(url)s\n%(ext)s\n%(abr)s",
                &watch_url,
            ])
            .output()
            .await
            .map_err(|e| GlassnoteError::Upstream {
                source_name: "youtube",
                message: format!("failed to run yt-dlp: {}", e),
            })?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(GlassnoteError::Upstream {
                source_name: "youtube",
                message: format!("yt-dlp stream error: {}", stderr.trim()),
            });
        }

        let text = String::from_utf8_lossy(&output.stdout);
        let mut lines = text.lines();
        let direct_url = lines
            .next()
            .map(str::trim)
            .filter(|s| s.starts_with("https://"))
            .ok_or_else(|| GlassnoteError::Upstream {
                source_name: "youtube",
                message: "yt-dlp returned no HTTPS stream URL".to_string(),
            })?
            .to_string();

        let ext = lines.next().map(str::trim).unwrap_or("m4a");
        let mime_type = match ext {
            "m4a" | "mp4" => "audio/mp4",
            "webm" | "opus" => "audio/webm",
            "mp3" => "audio/mpeg",
            _ => "audio/mp4",
        }
        .to_string();

        let bitrate_kbps = lines
            .next()
            .and_then(|s| s.trim().parse::<f64>().ok())
            .map(|b| b.round() as u32);

        Ok(ResolvedStream {
            source: TrackSource::YouTube,
            track_id: video_id.to_string(),
            direct_url,
            mime_type: Some(mime_type),
            bitrate_kbps,
            expires_at_epoch_secs: Some(now_secs + STREAM_CACHE_TTL_SECS),
        })
    }

    async fn resolve_with_piped(
        &self,
        video_id: &str,
        now_secs: u64,
    ) -> Result<ResolvedStream, GlassnoteError> {
        let mut last_err = None;
        for host in PIPED_FALLBACK_HOSTS {
            let resp = self
                .http
                .get(format!("{}/streams/{}", host, video_id))
                .send()
                .await;
            match resp {
                Ok(r) if r.status().is_success() => {
                    if let Ok(parsed) = r.json::<PipedStreamResponse>().await {
                        // Prefer m4a/mp4 or highest bitrate audio-only stream.
                        let best = parsed
                            .audio_streams
                            .into_iter()
                            .filter(|s| s.url.starts_with("https://"))
                            .max_by_key(|s| {
                                let is_m4a = s
                                    .mime_type
                                    .as_deref()
                                    .map(|m| m.contains("mp4") || m.contains("m4a"))
                                    .unwrap_or(false);
                                (is_m4a, s.bitrate.unwrap_or(0))
                            });
                        if let Some(stream) = best {
                            return Ok(ResolvedStream {
                                source: TrackSource::YouTube,
                                track_id: video_id.to_string(),
                                direct_url: stream.url,
                                mime_type: stream.mime_type,
                                bitrate_kbps: stream.bitrate.map(|b| b / 1000),
                                expires_at_epoch_secs: Some(now_secs + STREAM_CACHE_TTL_SECS),
                            });
                        }
                    }
                }
                Ok(r) => last_err = Some(format!("{} HTTP {}", host, r.status())),
                Err(e) => last_err = Some(format!("{}: {}", host, e)),
            }
        }

        Err(if self.detect_yt_dlp().await.is_none() {
            GlassnoteError::YtDlpMissing
        } else {
            GlassnoteError::Upstream {
                source_name: "youtube",
                message: last_err.unwrap_or_else(|| "could not resolve YouTube audio stream".to_string()),
            }
        })
    }
}

impl YtDlpSearchEntry {
    fn into_track(self) -> Option<Track> {
        let id = self.id.or_else(|| {
            self.url
                .as_deref()
                .and_then(extract_video_id_from_url)
        })?;
        if validate_youtube_id(&id).is_err() {
            return None;
        }
        let raw_title = self.title?;
        let raw_artist = self
            .channel
            .or(self.uploader)
            .unwrap_or_else(|| "YouTube".to_string())
            .replace(" - Topic", "");

        let thumb = self
            .thumbnails
            .and_then(|mut list| {
                list.sort_by_key(|t| t.width.unwrap_or(0));
                list.pop().map(|t| t.url)
            })
            .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", id));
        let artwork = format!("https://i.ytimg.com/vi/{}/maxresdefault.jpg", id);

        Some(Track {
            uid: Track::make_uid(TrackSource::YouTube, &id),
            id: id.clone(),
            source: TrackSource::YouTube,
            title: raw_title,
            artist: raw_artist,
            artist_handle: None,
            album: None,
            duration_secs: self.duration.unwrap_or(0.0).max(0.0).round() as u64,
            artwork_url: Some(artwork),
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
        if validate_youtube_id(&id).is_err() {
            return None;
        }
        Some(Track {
            uid: Track::make_uid(TrackSource::YouTube, &id),
            id: id.clone(),
            source: TrackSource::YouTube,
            title: self.title?,
            artist: self
                .uploader_name
                .unwrap_or_else(|| "YouTube".to_string())
                .replace(" - Topic", ""),
            artist_handle: None,
            album: None,
            duration_secs: self.duration.unwrap_or(0).max(0) as u64,
            artwork_url: Some(format!("https://i.ytimg.com/vi/{}/maxresdefault.jpg", id)),
            thumbnail_url: self
                .thumbnail
                .or_else(|| Some(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", id))),
            genre: None,
            mood: None,
            play_count: self.views.map(|v| v.max(0) as u64),
            permalink: Some(format!("https://www.youtube.com/watch?v={}", id)),
        })
    }
}

pub fn validate_youtube_id(video_id: &str) -> Result<(), GlassnoteError> {
    if video_id.len() < 6
        || video_id.len() > 20
        || !video_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(GlassnoteError::BadRequest(format!(
            "invalid YouTube video id: {}",
            video_id
        )));
    }
    Ok(())
}

pub fn extract_video_id_from_url(url_str: &str) -> Option<String> {
    if let Some(idx) = url_str.find("v=") {
        let rest = &url_str[idx + 2..];
        let id: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        if !id.is_empty() {
            return Some(id);
        }
    }
    url_str
        .rsplit('/')
        .next()
        .map(|s| s.split('?').next().unwrap_or(s).to_string())
        .filter(|s| !s.is_empty())
}

fn epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_video_ids() {
        assert_eq!(
            extract_video_id_from_url("/watch?v=dQw4w9WgXcQ"),
            Some("dQw4w9WgXcQ".to_string())
        );
        assert_eq!(
            extract_video_id_from_url("https://www.youtube.com/watch?v=abcDEF_12-34&list=RD"),
            Some("abcDEF_12-34".to_string())
        );
        assert_eq!(
            extract_video_id_from_url("https://youtu.be/xyz78901234?t=10"),
            Some("xyz78901234".to_string())
        );
    }

    #[test]
    fn rejects_invalid_video_ids() {
        assert!(validate_youtube_id("dQw4w9WgXcQ").is_ok());
        assert!(validate_youtube_id("bad;rm -rf /").is_err());
        assert!(validate_youtube_id("a").is_err());
    }
}
