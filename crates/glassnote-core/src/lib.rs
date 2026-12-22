pub mod audius;
pub mod itunes;
pub mod library;
pub mod lyrics;
pub mod models;
pub mod netherflow_api;
pub mod proxy;
pub mod updater;
pub mod youtube;

pub use audius::AudiusClient;
pub use itunes::ItunesClient;
pub use library::LibraryStore;
pub use lyrics::{LyricsClient, LRCLIB_BASE};
pub use models::*;
pub use netherflow_api::{FsAudioInfo, FsVideoInfo, NetherflowCompat, HEAD_BYTES};
pub use proxy::{sanitize_range_header, validate_upstream_url};
pub use updater::{download_verified_setup, sanitize_installer_name, validate_update_url};
pub use youtube::YouTubeClient;

use reqwest::Client;
use std::path::PathBuf;
use std::time::Duration;

/// Unified async music engine powering both the Tauri v2 desktop app and the standalone Axum server.
#[derive(Clone)]
pub struct GlassnoteEngine {
    pub http: Client,
    pub stream_http: Client,
    pub audius: AudiusClient,
    pub itunes: ItunesClient,
    pub youtube: YouTubeClient,
    pub lyrics: LyricsClient,
    pub library: LibraryStore,
    pub compat: NetherflowCompat,
}

impl GlassnoteEngine {
    pub async fn new(library_path: Option<PathBuf>) -> Result<Self, GlassnoteError> {
        let http = Client::builder()
            .user_agent("Glassnote/3.1.0 (https://github.com/bombzyy/glassnote)")
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(25))
            .redirect(reqwest::redirect::Policy::limited(6))
            .build()?;

        // Dedicated streaming client: NO total `.timeout(...)` because reqwest kills the
        // entire response body when a total timeout elapses, cutting songs off mid-play.
        // Instead use connect_timeout + per-read idle timeout + TCP keepalive.
        let stream_http = Client::builder()
            .user_agent("Glassnote/3.1.0 (https://github.com/bombzyy/glassnote)")
            .connect_timeout(Duration::from_secs(12))
            .read_timeout(Duration::from_secs(30))
            .tcp_keepalive(Duration::from_secs(30))
            .pool_idle_timeout(Duration::from_secs(90))
            .redirect(reqwest::redirect::Policy::limited(6))
            .build()?;

        let path = library_path.unwrap_or_else(LibraryStore::default_path);
        let library = LibraryStore::load(path).await;
        let heads_dir = NetherflowCompat::default_heads_dir();

        Ok(Self {
            audius: AudiusClient::new(http.clone()),
            itunes: ItunesClient::new(http.clone()),
            youtube: YouTubeClient::new(http.clone()),
            lyrics: LyricsClient::new(http.clone()),
            compat: NetherflowCompat::new(http.clone(), heads_dir),
            http,
            stream_http,
            library,
        })
    }

    /// Queries iTunes catalog (typo-tolerant + HD art), Audius (320 kbps), and YouTube concurrently.
    pub async fn search(
        &self,
        query: &str,
        filter: SourceFilter,
        limit: usize,
    ) -> SearchResponse {
        let q = query.trim();
        let mut notices = Vec::new();
        if q.is_empty() {
            return SearchResponse {
                query: String::new(),
                filter,
                tracks: Vec::new(),
                notices,
            };
        }

        let tracks = match filter {
            SourceFilter::Audius => match self.audius.search_tracks(q, limit).await {
                Ok(list) => list,
                Err(e) => {
                    notices.push(SourceNotice {
                        source: TrackSource::Audius,
                        message: e.to_string(),
                    });
                    Vec::new()
                }
            },
            SourceFilter::YouTube => match self.youtube.search_tracks(q, limit).await {
                Ok(list) => list,
                Err(e) => {
                    notices.push(SourceNotice {
                        source: TrackSource::YouTube,
                        message: e.to_string(),
                    });
                    Vec::new()
                }
            },
            SourceFilter::All => {
                let slice = (limit / 3).max(6);
                let (cat_res, aud_res, yt_res) = tokio::join!(
                    self.itunes.search_tracks(q, slice),
                    self.audius.search_tracks(q, slice),
                    self.youtube.search_tracks(q, slice)
                );
                let cat = match cat_res {
                    Ok(list) => list,
                    Err(e) => {
                        notices.push(SourceNotice {
                            source: TrackSource::Catalog,
                            message: e.to_string(),
                        });
                        Vec::new()
                    }
                };
                let aud = match aud_res {
                    Ok(list) => list,
                    Err(e) => {
                        notices.push(SourceNotice {
                            source: TrackSource::Audius,
                            message: e.to_string(),
                        });
                        Vec::new()
                    }
                };
                let yt = match yt_res {
                    Ok(list) => list,
                    Err(e) => {
                        notices.push(SourceNotice {
                            source: TrackSource::YouTube,
                            message: e.to_string(),
                        });
                        Vec::new()
                    }
                };
                interleave_three(cat, aud, yt, limit)
            }
        };

        SearchResponse {
            query: q.to_string(),
            filter,
            tracks,
            notices,
        }
    }

    /// Resolves any catalog track (from iTunes Search) to the best playable direct stream:
    /// prefers 320 kbps Audius when an exact upload exists, then falls back to YouTube official audio.
    pub async fn resolve_playable_track(&self, track: &Track) -> Result<Track, GlassnoteError> {
        if track.source != TrackSource::Catalog {
            return Ok(track.clone());
        }
        let query = format!("{} {}", track.artist, track.title);
        let title_l = track.title.to_ascii_lowercase();
        let artist_l = track.artist.to_ascii_lowercase();

        // 1. Check Audius first for artist-direct 320 kbps stream.
        if let Ok(aud_hits) = self.audius.search_tracks(&query, 5).await {
            if let Some(best) = aud_hits.into_iter().find(|cand| {
                let ct = cand.title.to_ascii_lowercase();
                let ca = cand.artist.to_ascii_lowercase();
                let dur_ok = track.duration_secs == 0
                    || (cand.duration_secs as i64 - track.duration_secs as i64).abs() <= 6;
                dur_ok && ct.contains(&title_l) && ca.contains(&artist_l)
            }) {
                let mut merged = best;
                if merged.artwork_url.is_none() {
                    merged.artwork_url = track.artwork_url.clone();
                }
                if merged.album.is_none() {
                    merged.album = track.album.clone();
                }
                return Ok(merged);
            }
        }

        // 2. Fallback to YouTube official audio match.
        let yt_query = format!("{} {} official audio", track.artist, track.title);
        let yt_hits = self.youtube.search_tracks(&yt_query, 5).await?;
        let best = yt_hits
            .into_iter()
            .min_by_key(|c| {
                if track.duration_secs == 0 {
                    0i64
                } else {
                    (c.duration_secs as i64 - track.duration_secs as i64).abs()
                }
            })
            .ok_or_else(|| GlassnoteError::NotFound(query.clone()))?;

        // Keep iTunes' crisp 1000x1000 artwork and clean metadata while streaming from YouTube.
        let mut merged = best;
        merged.title = track.title.clone();
        merged.artist = track.artist.clone();
        merged.album = track.album.clone();
        if track.artwork_url.is_some() {
            merged.artwork_url = track.artwork_url.clone();
        }
        if track.thumbnail_url.is_some() {
            merged.thumbnail_url = track.thumbnail_url.clone();
        }
        Ok(merged)
    }

    /// Fetches trending tracks across Audius and/or YouTube.
    pub async fn trending(
        &self,
        filter: SourceFilter,
        genre: Option<&str>,
        limit: usize,
    ) -> TrendingResponse {
        let mut notices = Vec::new();
        let tracks = match filter {
            SourceFilter::Audius => match self.audius.trending_tracks(genre, Some("week"), limit).await {
                Ok(list) => list,
                Err(e) => {
                    notices.push(SourceNotice {
                        source: TrackSource::Audius,
                        message: e.to_string(),
                    });
                    Vec::new()
                }
            },
            SourceFilter::YouTube => match self.youtube.trending_tracks(genre, limit).await {
                Ok(list) => list,
                Err(e) => {
                    notices.push(SourceNotice {
                        source: TrackSource::YouTube,
                        message: e.to_string(),
                    });
                    Vec::new()
                }
            },
            SourceFilter::All => {
                let half = (limit / 2).max(6);
                let (aud_res, yt_res) = tokio::join!(
                    self.audius.trending_tracks(genre, Some("week"), half),
                    self.youtube.trending_tracks(genre, half)
                );
                let aud = match aud_res {
                    Ok(list) => list,
                    Err(e) => {
                        notices.push(SourceNotice {
                            source: TrackSource::Audius,
                            message: e.to_string(),
                        });
                        Vec::new()
                    }
                };
                let yt = match yt_res {
                    Ok(list) => list,
                    Err(e) => {
                        notices.push(SourceNotice {
                            source: TrackSource::YouTube,
                            message: e.to_string(),
                        });
                        Vec::new()
                    }
                };
                interleave_tracks(aud, yt, limit)
            }
        };

        TrendingResponse {
            filter,
            genre: genre.map(str::to_string),
            tracks,
            notices,
        }
    }

    pub async fn resolve_stream(
        &self,
        source: TrackSource,
        track_id: &str,
    ) -> Result<ResolvedStream, GlassnoteError> {
        match source {
            TrackSource::Audius => self.audius.resolve_stream(track_id).await,
            TrackSource::YouTube => self.youtube.resolve_stream(track_id).await,
            TrackSource::Catalog => Err(GlassnoteError::BadRequest(
                "catalog tracks must be resolved via /api/resolve-play first".to_string(),
            )),
        }
    }

    /// Fast autocomplete suggestions from iTunes + Audius metadata.
    pub async fn suggest(&self, query: &str) -> Vec<String> {
        let q = query.trim();
        if q.len() < 2 {
            return Vec::new();
        }
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        if let Ok(items) = self.itunes.search_tracks(q, 8).await {
            for t in items {
                for cand in [format!("{} {}", t.artist, t.title), t.artist] {
                    let key = cand.to_ascii_lowercase();
                    if seen.insert(key) {
                        out.push(cand);
                        if out.len() >= 8 {
                            return out;
                        }
                    }
                }
            }
        }
        out
    }

    /// Radio / Autoplay recommendations seeded from an artist, genre, or track title.
    pub async fn radio(&self, artist: &str, title: &str, limit: usize) -> Vec<Track> {
        let query = if !artist.trim().is_empty() {
            format!("{} music", artist.trim())
        } else {
            title.trim().to_string()
        };
        let res = self.search(&query, SourceFilter::All, limit).await;
        res.tracks
    }

    /// Pre-resolves up to 3 upcoming YouTube stream URLs in the background for gapless transitions.
    pub fn prefetch_youtube(&self, ids: Vec<String>) {
        self.youtube.prefetch(ids);
    }

    /// Invalidates a cached YouTube stream URL (e.g. when upstream returns 403 or expires).
    pub async fn forget_youtube(&self, id: &str) {
        self.youtube.forget(id).await;
    }

    /// Resolves a pasted YouTube (`watch?v=`, `youtu.be/`, `music.youtube.com/watch?v=`) or Audius permalink URL.
    pub async fn resolve_link(&self, raw_url: &str) -> Result<Vec<Track>, GlassnoteError> {
        let trimmed = raw_url.trim();
        let parsed = url::Url::parse(trimmed)?;
        let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();

        if host.contains("youtube.com") || host == "youtu.be" {
            let vid = if host == "youtu.be" {
                parsed.path().trim_matches('/').split('/').next().map(str::to_string)
            } else {
                parsed.query_pairs().find(|(k, _)| k == "v").map(|(_, v)| v.to_string())
            };
            if let Some(id) = vid.filter(|id| id.len() == 11) {
                let hits = self
                    .youtube
                    .search_tracks(&format!("https://www.youtube.com/watch?v={}", id), 3)
                    .await
                    .unwrap_or_default();
                if let Some(exact) = hits.into_iter().find(|t| t.id == id) {
                    return Ok(vec![exact]);
                }
                return Ok(vec![Track {
                    uid: Track::make_uid(TrackSource::YouTube, &id),
                    id: id.clone(),
                    source: TrackSource::YouTube,
                    title: format!("YouTube Track ({})", id),
                    artist: "YouTube".to_string(),
                    artist_handle: None,
                    album: None,
                    duration_secs: 0,
                    artwork_url: Some(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", id)),
                    thumbnail_url: Some(format!("https://i.ytimg.com/vi/{}/mqdefault.jpg", id)),
                    genre: None,
                    mood: None,
                    play_count: None,
                    permalink: Some(format!("https://www.youtube.com/watch?v={}", id)),
                }]);
            }
            if let Some(list_id) = parsed.query_pairs().find(|(k, _)| k == "list").map(|(_, v)| v.to_string()) {
                let res = self.search(&list_id, SourceFilter::YouTube, 20).await;
                if !res.tracks.is_empty() {
                    return Ok(res.tracks);
                }
            }
            return Err(GlassnoteError::BadRequest(
                "Could not extract a YouTube video or playlist ID from URL".to_string(),
            ));
        }

        if host.contains("audius.co") {
            let slug = parsed.path().trim_matches('/').replace('/', " ").replace('-', " ");
            let tracks = self.audius.search_tracks(&slug, 8).await?;
            if let Some(exact) = tracks.iter().find(|t| {
                t.permalink
                    .as_deref()
                    .map(|p| trimmed.starts_with(p) || p.contains(parsed.path()))
                    .unwrap_or(false)
            }) {
                return Ok(vec![exact.clone()]);
            }
            if !tracks.is_empty() {
                return Ok(tracks);
            }
            return Err(GlassnoteError::NotFound(trimmed.to_string()));
        }

        Err(GlassnoteError::BadRequest(
            "Paste a YouTube or Audius track URL".to_string(),
        ))
    }

    pub async fn diagnostics(&self) -> Diagnostics {
        let yt_ver = self.youtube.detect_yt_dlp().await;
        Diagnostics {
            version: env!("CARGO_PKG_VERSION").to_string(),
            yt_dlp_available: yt_ver.is_some(),
            yt_dlp_version: yt_ver,
            audius_endpoint: self.audius.endpoint().await,
            lrclib_endpoint: LRCLIB_BASE.to_string(),
            library_path: self.library.path().display().to_string(),
            cached_streams: self.youtube.cached_stream_count().await,
            cached_lyrics: self.lyrics.cached_count().await,
            platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        }
    }
}

pub fn interleave_tracks(audius: Vec<Track>, youtube: Vec<Track>, limit: usize) -> Vec<Track> {
    interleave_three(Vec::new(), audius, youtube, limit)
}

pub fn interleave_three(
    catalog: Vec<Track>,
    audius: Vec<Track>,
    youtube: Vec<Track>,
    limit: usize,
) -> Vec<Track> {
    let mut out = Vec::with_capacity(limit);
    let mut ci = catalog.into_iter();
    let mut ai = audius.into_iter();
    let mut yi = youtube.into_iter();
    loop {
        let mut progressed = false;
        for iter in [&mut ci, &mut ai, &mut yi] {
            if let Some(t) = iter.next() {
                out.push(t);
                progressed = true;
                if out.len() >= limit {
                    return out;
                }
            }
        }
        if !progressed {
            break;
        }
    }
    out
}
