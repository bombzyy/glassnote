use crate::models::{GlassnoteError, ResolvedStream, Track, TrackSource};
use reqwest::Client;
use serde::Deserialize;
use std::sync::Arc;
use tokio::sync::RwLock;
use url::Url;

const DEFAULT_API_HOST: &str = "https://api.audius.co";
const APP_NAME: &str = "glassnote";

#[derive(Clone)]
pub struct AudiusClient {
    http: Client,
    primary_host: Arc<RwLock<String>>,
}

#[derive(Debug, Deserialize)]
struct AudiusTracksResponse {
    #[serde(default)]
    data: Vec<AudiusTrack>,
}

#[derive(Debug, Deserialize)]
struct AudiusTrackResponse {
    data: Option<AudiusTrack>,
}

#[derive(Debug, Deserialize)]
struct AudiusHostsResponse {
    #[serde(default)]
    data: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct AudiusArtwork {
    #[serde(rename = "1000x1000")]
    large: Option<String>,
    #[serde(rename = "480x480")]
    medium: Option<String>,
    #[serde(rename = "150x150")]
    small: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AudiusUser {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AudiusTrack {
    id: String,
    title: String,
    #[serde(default)]
    duration: u64,
    artwork: Option<AudiusArtwork>,
    user: Option<AudiusUser>,
    genre: Option<String>,
    mood: Option<String>,
    play_count: Option<u64>,
    permalink: Option<String>,
    #[serde(default = "default_true")]
    is_streamable: bool,
}

fn default_true() -> bool {
    true
}

impl AudiusTrack {
    fn into_track(self) -> Track {
        let artist = self
            .user
            .as_ref()
            .and_then(|u| u.name.clone().or_else(|| u.handle.clone()))
            .unwrap_or_else(|| "Unknown Artist".to_string());
        let artist_handle = self.user.as_ref().and_then(|u| u.handle.clone());
        let artwork_url = self
            .artwork
            .as_ref()
            .and_then(|a| a.large.clone().or_else(|| a.medium.clone()).or_else(|| a.small.clone()));
        let thumbnail_url = self
            .artwork
            .as_ref()
            .and_then(|a| a.medium.clone().or_else(|| a.small.clone()).or_else(|| a.large.clone()));
        let permalink = self.permalink.map(|p| {
            if p.starts_with("http://") || p.starts_with("https://") {
                p
            } else {
                format!("https://audius.co{}", p)
            }
        });

        Track {
            uid: Track::make_uid(TrackSource::Audius, &self.id),
            id: self.id,
            source: TrackSource::Audius,
            title: self.title,
            artist,
            artist_handle,
            album: None,
            duration_secs: self.duration,
            artwork_url,
            thumbnail_url,
            genre: self.genre,
            mood: self.mood,
            play_count: self.play_count,
            permalink,
        }
    }
}

impl AudiusClient {
    pub fn new(http: Client) -> Self {
        Self {
            http,
            primary_host: Arc::new(RwLock::new(DEFAULT_API_HOST.to_string())),
        }
    }

    pub async fn endpoint(&self) -> String {
        self.primary_host.read().await.clone()
    }

    /// Queries the Audius discovery directory to pick an alternate healthy host if the default fails.
    async fn refresh_discovery_host(&self) -> Option<String> {
        let resp = self.http.get(DEFAULT_API_HOST).send().await.ok()?;
        let payload: AudiusHostsResponse = resp.json().await.ok()?;
        let host = payload
            .data
            .into_iter()
            .find(|h| h.starts_with("https://"))?
            .trim_end_matches('/')
            .to_string();
        *self.primary_host.write().await = host.clone();
        Some(host)
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T, GlassnoteError> {
        let host = self.endpoint().await;
        let mut all_query: Vec<(&str, String)> = query.to_vec();
        all_query.push(("app_name", APP_NAME.to_string()));

        let primary_res = self
            .http
            .get(format!("{}{}", host, path))
            .query(&all_query)
            .send()
            .await;

        let resp = match primary_res {
            Ok(r) if r.status().is_success() => r,
            _ => {
                // Attempt one fallback against a fresh discovery node.
                if let Some(alt_host) = self.refresh_discovery_host().await {
                    let retry = self
                        .http
                        .get(format!("{}{}", alt_host, path))
                        .query(&all_query)
                        .send()
                        .await?;
                    if !retry.status().is_success() {
                        return Err(GlassnoteError::Upstream {
                            source_name: "audius",
                            message: format!("HTTP {} from {}", retry.status(), alt_host),
                        });
                    }
                    retry
                } else {
                    match primary_res {
                        Ok(r) => {
                            return Err(GlassnoteError::Upstream {
                                source_name: "audius",
                                message: format!("HTTP {} from {}", r.status(), host),
                            })
                        }
                        Err(e) => return Err(GlassnoteError::Http(e)),
                    }
                }
            }
        };

        Ok(resp.json::<T>().await?)
    }

    /// Searches Audius tracks directly via Open Audio Protocol v1 API (no API key required).
    pub async fn search_tracks(&self, query: &str, limit: usize) -> Result<Vec<Track>, GlassnoteError> {
        let clamped = limit.clamp(1, 50);
        let res: AudiusTracksResponse = self
            .get_json(
                "/v1/tracks/search",
                &[
                    ("query", query.trim().to_string()),
                    ("limit", clamped.to_string()),
                ],
            )
            .await?;

        Ok(res
            .data
            .into_iter()
            .filter(|t| t.is_streamable)
            .map(AudiusTrack::into_track)
            .collect())
    }

    /// Fetches trending tracks on Audius (optionally filtered by genre and time window).
    pub async fn trending_tracks(
        &self,
        genre: Option<&str>,
        time: Option<&str>,
        limit: usize,
    ) -> Result<Vec<Track>, GlassnoteError> {
        let clamped = limit.clamp(1, 50);
        let mut params = vec![
            ("limit", clamped.to_string()),
            ("time", time.unwrap_or("week").to_string()),
        ];
        if let Some(g) = genre.filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("all")) {
            params.push(("genre", g.trim().to_string()));
        }

        let res: AudiusTracksResponse =
            self.get_json("/v1/tracks/trending", &params).await?;

        Ok(res
            .data
            .into_iter()
            .filter(|t| t.is_streamable)
            .map(AudiusTrack::into_track)
            .collect())
    }

    /// Retrieves a single track's metadata.
    pub async fn get_track(&self, track_id: &str) -> Result<Track, GlassnoteError> {
        validate_audius_id(track_id)?;
        let res: AudiusTrackResponse = self
            .get_json(&format!("/v1/tracks/{}", track_id), &[])
            .await?;
        res.data
            .map(AudiusTrack::into_track)
            .ok_or_else(|| GlassnoteError::NotFound(format!("audius:{}", track_id)))
    }

    /// Builds the direct Audius stream endpoint URL (which redirects to the hosting content node).
    pub async fn resolve_stream(&self, track_id: &str) -> Result<ResolvedStream, GlassnoteError> {
        validate_audius_id(track_id)?;
        let host = self.endpoint().await;
        let mut url = Url::parse(&format!("{}/v1/tracks/{}/stream", host, track_id))?;
        url.query_pairs_mut().append_pair("app_name", APP_NAME);

        Ok(ResolvedStream {
            source: TrackSource::Audius,
            track_id: track_id.to_string(),
            direct_url: url.to_string(),
            mime_type: Some("audio/mpeg".to_string()),
            bitrate_kbps: Some(320),
            loudness_db: None,
            expires_at_epoch_secs: None,
        })
    }
}

pub fn validate_audius_id(track_id: &str) -> Result<(), GlassnoteError> {
    if track_id.is_empty()
        || track_id.len() > 32
        || !track_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(GlassnoteError::BadRequest(format!(
            "invalid Audius track id: {}",
            track_id
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_audius_track_payload() {
        let raw = r#"{
            "id": "D7KyD",
            "title": "Neon Horizon",
            "duration": 214,
            "artwork": {
                "150x150": "https://cdn.example/150.jpg",
                "480x480": "https://cdn.example/480.jpg",
                "1000x1000": "https://cdn.example/1000.jpg"
            },
            "user": { "name": "Aether", "handle": "aether_music" },
            "genre": "Electronic",
            "mood": "Dreamy",
            "play_count": 4200,
            "permalink": "/aether_music/neon-horizon",
            "is_streamable": true
        }"#;
        let track: AudiusTrack = serde_json::from_str(raw).unwrap();
        let unified = track.into_track();
        assert_eq!(unified.uid, "audius:D7KyD");
        assert_eq!(unified.artist, "Aether");
        assert_eq!(unified.artwork_url.as_deref(), Some("https://cdn.example/1000.jpg"));
        assert_eq!(
            unified.permalink.as_deref(),
            Some("https://audius.co/aether_music/neon-horizon")
        );
    }

    #[test]
    fn validates_audius_ids() {
        assert!(validate_audius_id("D7KyD").is_ok());
        assert!(validate_audius_id("../etc/passwd").is_err());
        assert!(validate_audius_id("").is_err());
    }
}
