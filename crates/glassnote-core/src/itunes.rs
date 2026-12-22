use crate::models::{GlassnoteError, Track, TrackSource};
use reqwest::Client;
use serde::Deserialize;

const ITUNES_SEARCH_URL: &str = "https://itunes.apple.com/search";

#[derive(Clone)]
pub struct ItunesClient {
    http: Client,
}

#[derive(Debug, Deserialize)]
struct ItunesSearchResponse {
    #[serde(default)]
    results: Vec<ItunesItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItunesItem {
    track_id: Option<u64>,
    track_name: Option<String>,
    artist_name: Option<String>,
    collection_name: Option<String>,
    artwork_url100: Option<String>,
    track_time_millis: Option<u64>,
    primary_genre_name: Option<String>,
    track_view_url: Option<String>,
}

impl ItunesClient {
    pub fn new(http: Client) -> Self {
        Self { http }
    }

    /// Searches Apple's public iTunes Search API for typo-tolerant songs, albums, and crisp artwork.
    /// No API key required. Playback resolves automatically to Audius (320 kbps) or YouTube.
    pub async fn search_tracks(&self, query: &str, limit: usize) -> Result<Vec<Track>, GlassnoteError> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let clamped = limit.clamp(1, 30);
        let resp = self
            .http
            .get(ITUNES_SEARCH_URL)
            .query(&[
                ("term", q),
                ("media", "music"),
                ("entity", "song"),
                ("limit", &clamped.to_string()),
            ])
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(GlassnoteError::Upstream {
                source_name: "itunes",
                message: format!("HTTP {}", resp.status()),
            });
        }

        let payload: ItunesSearchResponse = resp.json().await?;
        Ok(payload
            .results
            .into_iter()
            .filter_map(ItunesItem::into_track)
            .collect())
    }
}

impl ItunesItem {
    fn into_track(self) -> Option<Track> {
        let id = self.track_id?.to_string();
        let title = self.track_name?;
        let artist = self.artist_name.unwrap_or_else(|| "Unknown Artist".to_string());
        let art_100 = self.artwork_url100;
        let artwork_url = art_100
            .as_deref()
            .map(|u| u.replace("100x100bb", "1000x1000bb"));
        let thumbnail_url = art_100
            .as_deref()
            .map(|u| u.replace("100x100bb", "400x400bb"));

        Some(Track {
            uid: Track::make_uid(TrackSource::Catalog, &id),
            id,
            source: TrackSource::Catalog,
            title,
            artist,
            artist_handle: None,
            album: self.collection_name,
            duration_secs: self.track_time_millis.unwrap_or(0) / 1000,
            artwork_url,
            thumbnail_url,
            genre: self.primary_genre_name,
            mood: None,
            play_count: None,
            permalink: self.track_view_url,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_itunes_song_and_upgrades_artwork_resolution() {
        let raw = r#"{
            "trackId": 1440857781,
            "trackName": "Midnight Echo",
            "artistName": "Solstice",
            "collectionName": "Glass Rooms",
            "artworkUrl100": "https://is1-ssl.mzstatic.com/image/thumb/100x100bb.jpg",
            "trackTimeMillis": 212000,
            "primaryGenreName": "Electronic",
            "trackViewUrl": "https://music.apple.com/song/1"
        }"#;
        let item: ItunesItem = serde_json::from_str(raw).unwrap();
        let track = item.into_track().unwrap();
        assert_eq!(track.uid, "catalog:1440857781");
        assert_eq!(track.duration_secs, 212);
        assert_eq!(
            track.artwork_url.as_deref(),
            Some("https://is1-ssl.mzstatic.com/image/thumb/1000x1000bb.jpg")
        );
        assert_eq!(
            track.thumbnail_url.as_deref(),
            Some("https://is1-ssl.mzstatic.com/image/thumb/400x400bb.jpg")
        );
    }
}
