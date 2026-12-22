use crate::models::{GlassnoteError, LibraryState, Playlist, Track, UserPreferences};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::RwLock;
use uuid::Uuid;

const MAX_HISTORY_ITEMS: usize = 60;

#[derive(Clone)]
pub struct LibraryStore {
    path: PathBuf,
    state: Arc<RwLock<LibraryState>>,
}

impl LibraryStore {
    pub fn default_path() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("glassnote")
            .join("library.json")
    }

    pub async fn load(path: PathBuf) -> Self {
        let initial = match tokio::fs::read_to_string(&path).await {
            Ok(raw) => serde_json::from_str::<LibraryState>(&raw).unwrap_or_default(),
            Err(_) => LibraryState::default(),
        };
        Self {
            path,
            state: Arc::new(RwLock::new(initial)),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub async fn snapshot(&self) -> LibraryState {
        self.state.read().await.clone()
    }

    async fn persist(&self, state: &LibraryState) -> Result<(), GlassnoteError> {
        if let Some(parent) = self.path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let json = serde_json::to_string_pretty(state)?;
        let tmp_path = self.path.with_extension("json.tmp");
        tokio::fs::write(&tmp_path, json).await?;
        tokio::fs::rename(&tmp_path, &self.path).await?;
        Ok(())
    }

    pub async fn toggle_like(&self, track: Track) -> Result<(bool, LibraryState), GlassnoteError> {
        let mut guard = self.state.write().await;
        let liked = if let Some(pos) = guard.liked.iter().position(|t| t.uid == track.uid) {
            guard.liked.remove(pos);
            false
        } else {
            guard.liked.insert(0, track);
            true
        };
        self.persist(&guard).await?;
        Ok((liked, guard.clone()))
    }

    pub async fn record_history(&self, track: Track) -> Result<LibraryState, GlassnoteError> {
        let mut guard = self.state.write().await;
        guard.stats.total_plays += 1;
        *guard
            .stats
            .artist_plays
            .entry(track.artist.clone())
            .or_insert(0) += 1;
        *guard
            .stats
            .track_plays
            .entry(format!("{} — {}", track.title, track.artist))
            .or_insert(0) += 1;
        guard.history.retain(|t| t.uid != track.uid);
        guard.history.insert(0, track);
        guard.history.truncate(MAX_HISTORY_ITEMS);
        self.persist(&guard).await?;
        Ok(guard.clone())
    }

    pub async fn record_listening_seconds(&self, seconds: u64) -> Result<LibraryState, GlassnoteError> {
        let safe_secs = seconds.min(600);
        let mut guard = self.state.write().await;
        guard.stats.total_seconds_listened += safe_secs;
        self.persist(&guard).await?;
        Ok(guard.clone())
    }

    pub async fn create_or_update_playlist(
        &self,
        id: Option<String>,
        name: String,
        description: String,
        tracks: Option<Vec<Track>>,
    ) -> Result<(Playlist, LibraryState), GlassnoteError> {
        let clean_name = name.trim().to_string();
        if clean_name.is_empty() {
            return Err(GlassnoteError::BadRequest(
                "playlist name cannot be empty".to_string(),
            ));
        }
        let now = now_ms();
        let mut guard = self.state.write().await;
        let playlist = if let Some(existing_id) = id {
            if let Some(p) = guard.playlists.iter_mut().find(|p| p.id == existing_id) {
                p.name = clean_name;
                p.description = description;
                if let Some(t) = tracks {
                    p.tracks = t;
                }
                p.updated_at_ms = now;
                p.clone()
            } else {
                let p = Playlist {
                    id: existing_id,
                    name: clean_name,
                    description,
                    tracks: tracks.unwrap_or_default(),
                    created_at_ms: now,
                    updated_at_ms: now,
                };
                guard.playlists.insert(0, p.clone());
                p
            }
        } else {
            let p = Playlist {
                id: Uuid::new_v4().to_string(),
                name: clean_name,
                description,
                tracks: tracks.unwrap_or_default(),
                created_at_ms: now,
                updated_at_ms: now,
            };
            guard.playlists.insert(0, p.clone());
            p
        };
        self.persist(&guard).await?;
        Ok((playlist, guard.clone()))
    }

    pub async fn add_track_to_playlist(
        &self,
        playlist_id: &str,
        track: Track,
    ) -> Result<LibraryState, GlassnoteError> {
        let mut guard = self.state.write().await;
        let p = guard
            .playlists
            .iter_mut()
            .find(|p| p.id == playlist_id)
            .ok_or_else(|| GlassnoteError::NotFound(format!("playlist:{}", playlist_id)))?;
        if !p.tracks.iter().any(|t| t.uid == track.uid) {
            p.tracks.push(track);
            p.updated_at_ms = now_ms();
        }
        self.persist(&guard).await?;
        Ok(guard.clone())
    }

    pub async fn delete_playlist(&self, playlist_id: &str) -> Result<LibraryState, GlassnoteError> {
        let mut guard = self.state.write().await;
        guard.playlists.retain(|p| p.id != playlist_id);
        self.persist(&guard).await?;
        Ok(guard.clone())
    }

    pub async fn set_lyrics_offset(
        &self,
        track_uid: String,
        offset_ms: i64,
    ) -> Result<LibraryState, GlassnoteError> {
        let clamped = offset_ms.clamp(-15_000, 15_000);
        let mut guard = self.state.write().await;
        if clamped == 0 {
            guard.lyrics_offsets_ms.remove(&track_uid);
        } else {
            guard.lyrics_offsets_ms.insert(track_uid, clamped);
        }
        self.persist(&guard).await?;
        Ok(guard.clone())
    }

    pub async fn update_preferences(
        &self,
        mut prefs: UserPreferences,
    ) -> Result<LibraryState, GlassnoteError> {
        prefs.glass_blur_px = prefs.glass_blur_px.clamp(12, 80);
        prefs.lyric_scale = prefs.lyric_scale.clamp(0.75, 1.5);
        prefs.boost_pct = prefs.boost_pct.clamp(100, 300);
        prefs.vocal_reduce_pct = prefs.vocal_reduce_pct.clamp(0, 100);
        prefs.crossfade_secs = prefs.crossfade_secs.clamp(0, 12);
        prefs.recent_searches.truncate(12);
        if prefs.eq_gains.len() != 10 {
            prefs.eq_gains.resize(10, 0.0);
        }
        for g in prefs.eq_gains.iter_mut() {
            *g = g.clamp(-12.0, 12.0);
        }
        let mut guard = self.state.write().await;
        guard.preferences = prefs;
        self.persist(&guard).await?;
        Ok(guard.clone())
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::TrackSource;

    fn sample_track(id: &str) -> Track {
        Track {
            uid: Track::make_uid(TrackSource::Audius, id),
            id: id.to_string(),
            source: TrackSource::Audius,
            title: "Glass Skyline".to_string(),
            artist: "Kira".to_string(),
            artist_handle: Some("kira".to_string()),
            album: None,
            duration_secs: 198,
            artwork_url: None,
            thumbnail_url: None,
            genre: Some("Electronic".to_string()),
            mood: None,
            play_count: Some(100),
            permalink: None,
        }
    }

    #[tokio::test]
    async fn persists_likes_playlists_and_offsets() {
        let dir = std::env::temp_dir().join(format!("glassnote_test_{}", Uuid::new_v4()));
        let file = dir.join("library.json");
        let store = LibraryStore::load(file.clone()).await;

        let t = sample_track("abc1");
        let (liked, _) = store.toggle_like(t.clone()).await.unwrap();
        assert!(liked);

        let (pl, _) = store
            .create_or_update_playlist(None, "Night Drive".into(), "Ambient cuts".into(), None)
            .await
            .unwrap();
        store.add_track_to_playlist(&pl.id, t.clone()).await.unwrap();
        store.set_lyrics_offset(t.uid.clone(), -350).await.unwrap();

        let reloaded = LibraryStore::load(file.clone()).await.snapshot().await;
        assert_eq!(reloaded.liked.len(), 1);
        assert_eq!(reloaded.playlists.len(), 1);
        assert_eq!(reloaded.playlists[0].tracks.len(), 1);
        assert_eq!(reloaded.lyrics_offsets_ms.get(&t.uid), Some(&-350));

        let _ = tokio::fs::remove_dir_all(dir).await;
    }
}
