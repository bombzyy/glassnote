pub mod embedded_ui;

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use futures_util::TryStreamExt;
use glassnote_core::{
    sanitize_range_header, validate_upstream_url, GlassnoteEngine, GlassnoteError, SourceFilter,
    Track, TrackSource, UserPreferences,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeDir;

#[derive(Clone)]
pub struct AppState {
    pub engine: Arc<GlassnoteEngine>,
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: Option<String>,
    source: Option<String>,
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct TrendingQuery {
    source: Option<String>,
    genre: Option<String>,
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct LyricsQuery {
    title: String,
    #[serde(default)]
    artist: String,
    album: Option<String>,
    duration: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct PlaylistUpsertRequest {
    id: Option<String>,
    name: String,
    #[serde(default)]
    description: String,
    tracks: Option<Vec<Track>>,
}

#[derive(Debug, Deserialize)]
struct PlaylistAddTrackRequest {
    track: Track,
}

#[derive(Debug, Deserialize)]
struct OffsetRequest {
    track_uid: String,
    offset_ms: i64,
}

#[derive(Debug, Deserialize)]
struct ListenSecondsRequest {
    seconds: u64,
}

#[derive(Debug, Deserialize)]
struct SuggestQuery {
    q: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RadioQuery {
    artist: Option<String>,
    title: Option<String>,
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct PrefetchQuery {
    ids: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ResolveLinkQuery {
    url: Option<String>,
}

#[derive(Debug, Serialize)]
struct LikeResponse {
    liked: bool,
    library: glassnote_core::LibraryState,
}

#[derive(Debug, Serialize)]
struct ApiErrorBody {
    error: String,
}

fn api_error(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(ApiErrorBody { error: msg.into() })).into_response()
}

fn map_core_error(err: GlassnoteError) -> Response {
    let status = match err {
        GlassnoteError::BadRequest(_) | GlassnoteError::InvalidUrl(_) => StatusCode::BAD_REQUEST,
        GlassnoteError::NotFound(_) => StatusCode::NOT_FOUND,
        GlassnoteError::BlockedUrl(_) => StatusCode::FORBIDDEN,
        GlassnoteError::YtDlpMissing => StatusCode::SERVICE_UNAVAILABLE,
        GlassnoteError::Http(_) | GlassnoteError::Upstream { .. } => StatusCode::BAD_GATEWAY,
        GlassnoteError::Storage(_) | GlassnoteError::Json(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    api_error(status, err.to_string())
}

pub fn build_api_router(engine: Arc<GlassnoteEngine>) -> Router {
    let state = AppState { engine };
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
        .expose_headers([
            header::HeaderName::from_static("x-glassnote-loudness-db"),
            header::HeaderName::from_static("x-glassnote-bitrate"),
            header::CONTENT_TYPE,
            header::CONTENT_LENGTH,
            header::CONTENT_RANGE,
        ]);

    Router::new()
        .route("/api/health", get(health))
        .route("/api/diagnostics", get(diagnostics))
        .route("/api/trending", get(trending))
        .route("/api/search", get(search))
        .route("/api/suggest", get(suggest))
        .route("/api/radio", get(radio))
        .route("/api/prefetch", get(prefetch_streams))
        .route("/api/resolve-link", get(resolve_link))
        .route("/api/resolve-play", post(resolve_play))
        .route("/api/stream-meta/{source}/{id}", get(stream_meta))
        .route("/api/stream/{source}/{id}", get(stream_audio))
        .route("/api/lyrics", get(lyrics))
        .route("/api/library", get(get_library))
        .route("/api/library/like", post(toggle_like))
        .route("/api/library/history", post(record_history))
        .route("/api/stats/listen", post(record_listen))
        .route("/api/library/playlists", post(upsert_playlist))
        .route("/api/library/playlists/{id}/tracks", post(add_playlist_track))
        .route("/api/library/playlists/{id}", delete(delete_playlist))
        .route("/api/library/offset", post(set_offset))
        .route("/api/library/preferences", post(update_preferences))
        .layer(cors)
        .with_state(state)
}

pub fn build_full_router(engine: Arc<GlassnoteEngine>, ui_dir: PathBuf) -> Router {
    build_api_router(engine).fallback_service(ServeDir::new(ui_dir).append_index_html_on_directories(true))
}

pub fn build_embedded_router(engine: Arc<GlassnoteEngine>) -> Router {
    build_api_router(engine).fallback(embedded_ui::serve_embedded)
}

async fn health(State(state): State<AppState>) -> impl IntoResponse {
    let diag = state.engine.diagnostics().await;
    Json(serde_json::json!({
        "status": "ok",
        "app": "glassnote",
        "version": diag.version,
        "yt_dlp_available": diag.yt_dlp_available,
        "audius_endpoint": diag.audius_endpoint
    }))
}

async fn diagnostics(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.engine.diagnostics().await)
}

async fn trending(
    State(state): State<AppState>,
    Query(q): Query<TrendingQuery>,
) -> impl IntoResponse {
    let filter = SourceFilter::parse(q.source.as_deref());
    let limit = q.limit.unwrap_or(20).clamp(1, 40);
    Json(state.engine.trending(filter, q.genre.as_deref(), limit).await)
}

async fn search(
    State(state): State<AppState>,
    Query(q): Query<SearchQuery>,
) -> impl IntoResponse {
    let query = q.q.unwrap_or_default();
    let filter = SourceFilter::parse(q.source.as_deref());
    let limit = q.limit.unwrap_or(20).clamp(1, 40);
    Json(state.engine.search(&query, filter, limit).await)
}

async fn lyrics(
    State(state): State<AppState>,
    Query(q): Query<LyricsQuery>,
) -> Response {
    match state
        .engine
        .lyrics
        .fetch_lyrics(&q.title, &q.artist, q.album.as_deref(), q.duration)
        .await
    {
        Ok(payload) => Json(payload).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn prefetch_streams(
    State(state): State<AppState>,
    Query(q): Query<PrefetchQuery>,
) -> impl IntoResponse {
    let ids: Vec<String> = q
        .ids
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(3)
        .map(str::to_string)
        .collect();
    let count = ids.len();
    if !ids.is_empty() {
        state.engine.prefetch_youtube(ids);
    }
    Json(serde_json::json!({ "queued": count }))
}

async fn resolve_link(
    State(state): State<AppState>,
    Query(q): Query<ResolveLinkQuery>,
) -> Response {
    let raw = q.url.unwrap_or_default();
    match state.engine.resolve_link(&raw).await {
        Ok(tracks) => Json(serde_json::json!({ "tracks": tracks })).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn stream_meta(
    State(state): State<AppState>,
    Path((source_raw, id)): Path<(String, String)>,
) -> Response {
    let Some(source) = TrackSource::parse(&source_raw) else {
        return api_error(StatusCode::BAD_REQUEST, format!("unknown source: {}", source_raw));
    };
    match state.engine.resolve_stream(source, &id).await {
        Ok(r) => Json(serde_json::json!({
            "source": r.source,
            "track_id": r.track_id,
            "mime_type": r.mime_type,
            "bitrate_kbps": r.bitrate_kbps,
            "loudness_db": r.loudness_db
        }))
        .into_response(),
        Err(e) => map_core_error(e),
    }
}

/// Proxies direct YouTube or Audius audio streams with full HTTP Range seeking support.
async fn stream_audio(
    State(state): State<AppState>,
    Path((source_raw, id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let Some(source) = TrackSource::parse(&source_raw) else {
        return api_error(StatusCode::BAD_REQUEST, format!("unknown source: {}", source_raw));
    };

    let resolved = match state.engine.resolve_stream(source, &id).await {
        Ok(r) => r,
        Err(e) => return map_core_error(e),
    };

    let safe_url = match validate_upstream_url(&resolved.direct_url) {
        Ok(u) => u,
        Err(e) => return map_core_error(e),
    };

    let mut req = state.engine.http.get(safe_url);
    if let Some(range) = sanitize_range_header(
        headers
            .get(header::RANGE)
            .and_then(|v| v.to_str().ok()),
    ) {
        req = req.header(header::RANGE, range);
    }

    let upstream = match req.send().await {
        Ok(r) => r,
        Err(e) => return api_error(StatusCode::BAD_GATEWAY, format!("upstream audio error: {}", e)),
    };

    // Re-validate final URL after any redirects (e.g. Audius discovery -> content node).
    if let Err(e) = validate_upstream_url(upstream.url().as_str()) {
        return map_core_error(e);
    }

    let upstream_status = upstream.status();
    if !upstream_status.is_success() && upstream_status != StatusCode::PARTIAL_CONTENT {
        if source == TrackSource::YouTube
            && (upstream_status == StatusCode::FORBIDDEN || upstream_status == StatusCode::GONE)
        {
            state.engine.forget_youtube(&id).await;
        }
        return api_error(
            StatusCode::BAD_GATEWAY,
            format!("upstream returned HTTP {}", upstream_status),
        );
    }

    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    resp_headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=600"),
    );

    if let Some(ldb) = resolved.loudness_db {
        if let Ok(v) = HeaderValue::from_str(&format!("{:.2}", ldb)) {
            resp_headers.insert(header::HeaderName::from_static("x-glassnote-loudness-db"), v);
        }
    }
    if let Some(br) = resolved.bitrate_kbps {
        if let Ok(v) = HeaderValue::from_str(&br.to_string()) {
            resp_headers.insert(header::HeaderName::from_static("x-glassnote-bitrate"), v);
        }
    }
    if let Some(ct) = upstream.headers().get(header::CONTENT_TYPE) {
        resp_headers.insert(header::CONTENT_TYPE, ct.clone());
    } else if let Some(mime) = resolved.mime_type.and_then(|m| HeaderValue::from_str(&m).ok()) {
        resp_headers.insert(header::CONTENT_TYPE, mime);
    }
    if let Some(cl) = upstream.headers().get(header::CONTENT_LENGTH) {
        resp_headers.insert(header::CONTENT_LENGTH, cl.clone());
    }
    if let Some(cr) = upstream.headers().get(header::CONTENT_RANGE) {
        resp_headers.insert(header::CONTENT_RANGE, cr.clone());
    }

    let byte_stream = upstream
        .bytes_stream()
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e));
    let body = Body::from_stream(byte_stream);

    let out_status = if upstream_status == StatusCode::PARTIAL_CONTENT {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    (out_status, resp_headers, body).into_response()
}

async fn get_library(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.engine.library.snapshot().await)
}

async fn toggle_like(State(state): State<AppState>, Json(track): Json<Track>) -> Response {
    match state.engine.library.toggle_like(track).await {
        Ok((liked, library)) => Json(LikeResponse { liked, library }).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn record_history(State(state): State<AppState>, Json(track): Json<Track>) -> Response {
    match state.engine.library.record_history(track).await {
        Ok(library) => Json(library).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn upsert_playlist(
    State(state): State<AppState>,
    Json(req): Json<PlaylistUpsertRequest>,
) -> Response {
    match state
        .engine
        .library
        .create_or_update_playlist(req.id, req.name, req.description, req.tracks)
        .await
    {
        Ok((playlist, library)) => Json(serde_json::json!({
            "playlist": playlist,
            "library": library
        }))
        .into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn add_playlist_track(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<PlaylistAddTrackRequest>,
) -> Response {
    match state.engine.library.add_track_to_playlist(&id, req.track).await {
        Ok(library) => Json(library).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn delete_playlist(State(state): State<AppState>, Path(id): Path<String>) -> Response {
    match state.engine.library.delete_playlist(&id).await {
        Ok(library) => Json(library).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn set_offset(State(state): State<AppState>, Json(req): Json<OffsetRequest>) -> Response {
    match state
        .engine
        .library
        .set_lyrics_offset(req.track_uid, req.offset_ms)
        .await
    {
        Ok(library) => Json(library).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn update_preferences(
    State(state): State<AppState>,
    Json(prefs): Json<UserPreferences>,
) -> Response {
    match state.engine.library.update_preferences(prefs).await {
        Ok(library) => Json(library).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn resolve_play(State(state): State<AppState>, Json(track): Json<Track>) -> Response {
    match state.engine.resolve_playable_track(&track).await {
        Ok(resolved) => Json(resolved).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn record_listen(
    State(state): State<AppState>,
    Json(req): Json<ListenSecondsRequest>,
) -> Response {
    match state.engine.library.record_listening_seconds(req.seconds).await {
        Ok(library) => Json(library).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn suggest(
    State(state): State<AppState>,
    Query(q): Query<SuggestQuery>,
) -> impl IntoResponse {
    let items = state.engine.suggest(q.q.as_deref().unwrap_or("")).await;
    Json(serde_json::json!({ "suggestions": items }))
}

async fn radio(
    State(state): State<AppState>,
    Query(q): Query<RadioQuery>,
) -> impl IntoResponse {
    let limit = q.limit.unwrap_or(12).clamp(1, 30);
    let tracks = state
        .engine
        .radio(
            q.artist.as_deref().unwrap_or(""),
            q.title.as_deref().unwrap_or(""),
            limit,
        )
        .await;
    Json(serde_json::json!({ "tracks": tracks }))
}
