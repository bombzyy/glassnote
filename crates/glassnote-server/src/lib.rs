pub mod embedded_ui;

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use futures_util::{StreamExt, TryStreamExt};
use glassnote_core::{
    sanitize_range_header, validate_upstream_url, FsAudioInfo, GlassnoteEngine, GlassnoteError,
    SourceFilter, Track, TrackSource, UserPreferences, HEAD_BYTES,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::ServeDir;

#[derive(Clone)]
pub struct AppState {
    pub engine: Arc<GlassnoteEngine>,
}

#[derive(Debug, Deserialize)]
struct QParam {
    q: Option<String>,
}

#[derive(Debug, Deserialize)]
struct IdParam {
    id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UrlParam {
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ExploreParam {
    gl: Option<String>,
    p: Option<String>,
    id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PodsParam {
    cc: Option<String>,
}

#[derive(Debug, Deserialize)]
struct WordsParam {
    artist: Option<String>,
    title: Option<String>,
    dur: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct FsAudioParam {
    id: Option<String>,
    q: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FsMediaParam {
    id: Option<String>,
    q: Option<String>,
    kind: Option<String>,
    h: Option<u32>,
    fps: Option<u32>,
    codecs: Option<String>,
    g: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FsAheadParam {
    ids: Option<String>,
    g: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FsKeptParam {
    g: Option<String>,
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
        // Exact NetherFlow frontend API routes (100% pure Rust)
        .route("/api/yt", get(nf_yt))
        .route("/api/ytm", get(nf_ytm))
        .route("/api/audius", get(nf_audius))
        .route("/api/suggest", get(nf_suggest))
        .route("/api/radio", get(nf_radio))
        .route("/api/song", get(nf_song))
        .route("/api/explore", get(nf_explore))
        .route("/api/charts", get(nf_charts))
        .route("/api/mood", get(nf_mood))
        .route("/api/album", get(nf_album))
        .route("/api/playlist", get(nf_playlist))
        .route("/api/toppods", get(nf_toppods))
        .route("/api/feed", get(nf_feed))
        .route("/api/media", get(nf_media))
        .route("/api/words", get(nf_words))
        .route("/api/videolyrics", get(nf_videolyrics))
        .route("/api/fs/audio", get(nf_fs_audio))
        .route("/api/fs/media", get(nf_fs_media))
        .route("/api/fs/cast", get(nf_fs_cast))
        .route("/api/fs/ahead", get(nf_fs_ahead))
        .route("/api/fs/kept", delete(nf_fs_kept_clear))
        // Glassnote legacy / diagnostics routes
        .route("/api/health", get(health))
        .route("/api/diagnostics", get(diagnostics))
        .route("/api/trending", get(trending))
        .route("/api/search", get(search))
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

// ---------- Exact NetherFlow API Route Handlers ----------

async fn nf_yt(State(state): State<AppState>, Query(p): Query<QParam>) -> Response {
    let q = p.q.unwrap_or_default();
    match state.engine.compat.yt_search_raw(&q).await {
        Ok(list) => Json(list).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn nf_ytm(State(state): State<AppState>, Query(p): Query<QParam>) -> Response {
    let q = p.q.unwrap_or_default();
    match state.engine.compat.ytm_search_raw(&q).await {
        Ok(val) => Json(val).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn nf_audius(State(state): State<AppState>, Query(p): Query<QParam>) -> impl IntoResponse {
    let q = p.q.unwrap_or_default();
    Json(state.engine.compat.audius_raw(&q).await)
}

async fn nf_suggest(State(state): State<AppState>, Query(p): Query<QParam>) -> impl IntoResponse {
    let q = p.q.unwrap_or_default();
    Json(state.engine.compat.ytm_suggest_raw(&q).await)
}

async fn nf_radio(State(state): State<AppState>, Query(p): Query<IdParam>) -> Response {
    let id = p.id.unwrap_or_default();
    if !glassnote_core::NetherflowCompat::valid_vid(&id) {
        return (StatusCode::BAD_REQUEST, Json(json!([]))).into_response();
    }
    Json(state.engine.compat.ytm_radio_raw(&id).await).into_response()
}

async fn nf_song(State(state): State<AppState>, Query(p): Query<IdParam>) -> Response {
    let id = p.id.unwrap_or_default();
    if !glassnote_core::NetherflowCompat::valid_vid(&id) {
        return (StatusCode::BAD_REQUEST, Json(serde_json::Value::Null)).into_response();
    }
    match state.engine.compat.ytm_song_raw(&id).await {
        Ok(opt) => Json(opt).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn nf_explore(State(state): State<AppState>, Query(p): Query<ExploreParam>) -> Response {
    let gl = p.gl.unwrap_or_else(|| "US".to_string());
    match state.engine.compat.ytm_explore_raw(&gl).await {
        Ok(val) => Json(val).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn nf_charts(State(state): State<AppState>, Query(p): Query<ExploreParam>) -> Response {
    let gl = p.gl.unwrap_or_else(|| "US".to_string());
    match state.engine.compat.ytm_charts_raw(&gl).await {
        Ok(val) => Json(val).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn nf_mood(State(state): State<AppState>, Query(p): Query<ExploreParam>) -> Response {
    let gl = p.gl.unwrap_or_else(|| "US".to_string());
    let params = p.p.unwrap_or_default();
    match state.engine.compat.ytm_mood_raw(&params, &gl).await {
        Ok(val) => Json(val).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn nf_album(State(state): State<AppState>, Query(p): Query<ExploreParam>) -> Response {
    let gl = p.gl.unwrap_or_else(|| "US".to_string());
    let id = p.id.unwrap_or_default();
    match state.engine.compat.ytm_album_raw(&id, &gl).await {
        Ok(val) => Json(val).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn nf_playlist(State(state): State<AppState>, Query(p): Query<UrlParam>) -> Response {
    let link = p.url.unwrap_or_default();
    match state.engine.compat.import_playlist_raw(&link).await {
        Ok(val) => Json(val).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn nf_toppods(State(state): State<AppState>, Query(p): Query<PodsParam>) -> Response {
    let cc = p.cc.unwrap_or_else(|| "us".to_string());
    match state.engine.compat.top_podcasts_raw(&cc).await {
        Ok(val) => Json(val).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn nf_feed(State(state): State<AppState>, Query(p): Query<UrlParam>) -> Response {
    let raw = p.url.unwrap_or_default();
    let safe = match validate_upstream_url(&raw) {
        Ok(u) => u,
        Err(e) => return map_core_error(e),
    };
    let resp = match state
        .engine
        .http
        .get(safe)
        .header(header::ACCEPT, "application/rss+xml, application/xml, text/xml, */*")
        .timeout(std::time::Duration::from_secs(25))
        .send()
        .await
    {
        Ok(r) => r,
        Err(_) => return api_error(StatusCode::BAD_GATEWAY, "the feed didn't load"),
    };
    if let Err(e) = validate_upstream_url(resp.url().as_str()) {
        return map_core_error(e);
    }
    if !resp.status().is_success() {
        return api_error(StatusCode::BAD_GATEWAY, format!("the feed answered {}", resp.status()));
    }
    match resp.bytes().await {
        Ok(bytes) if bytes.len() <= 30_000_000 => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/xml; charset=utf-8")],
            Body::from(bytes),
        )
            .into_response(),
        _ => api_error(StatusCode::BAD_GATEWAY, "the feed is too big or unreadable"),
    }
}

async fn nf_media(State(state): State<AppState>, Query(p): Query<UrlParam>, headers: HeaderMap) -> Response {
    let raw = p.url.unwrap_or_default();
    let safe = match validate_upstream_url(&raw) {
        Ok(u) => u,
        Err(e) => return map_core_error(e),
    };
    let mut req = state.engine.stream_http.get(safe);
    if let Some(range) = sanitize_range_header(headers.get(header::RANGE).and_then(|v| v.to_str().ok())) {
        req = req.header(header::RANGE, range);
    }
    let upstream = match req.send().await {
        Ok(r) => r,
        Err(_) => return api_error(StatusCode::BAD_GATEWAY, "its host didn't answer"),
    };
    if let Err(e) = validate_upstream_url(upstream.url().as_str()) {
        return map_core_error(e);
    }
    if !upstream.status().is_success() && upstream.status() != StatusCode::PARTIAL_CONTENT {
        return api_error(StatusCode::BAD_GATEWAY, format!("its host answered {}", upstream.status()));
    }
    let mut out_h = HeaderMap::new();
    let ct_raw = upstream
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream");
    let safe_ct = if ct_raw.starts_with("audio/") || ct_raw.starts_with("video/") {
        ct_raw
    } else if ct_raw.starts_with("text/") || ct_raw.starts_with("application/json") || ct_raw.starts_with("application/xml") {
        "text/plain"
    } else {
        "application/octet-stream"
    };
    if let Ok(v) = HeaderValue::from_str(safe_ct) {
        out_h.insert(header::CONTENT_TYPE, v);
    }
    if let Some(cl) = upstream.headers().get(header::CONTENT_LENGTH) {
        out_h.insert(header::CONTENT_LENGTH, cl.clone());
    }
    if let Some(cr) = upstream.headers().get(header::CONTENT_RANGE) {
        out_h.insert(header::CONTENT_RANGE, cr.clone());
    }
    let status = if upstream.status() == StatusCode::PARTIAL_CONTENT { StatusCode::PARTIAL_CONTENT } else { StatusCode::OK };
    let body = Body::from_stream(upstream.bytes_stream().map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e)));
    (status, out_h, body).into_response()
}

async fn nf_words(State(state): State<AppState>, Query(p): Query<WordsParam>) -> impl IntoResponse {
    let artist = p.artist.unwrap_or_default();
    let title = p.title.unwrap_or_default();
    let dur = p.dur.unwrap_or(0.0);
    let val = state.engine.compat.words_raw(&artist, &title, dur).await;
    if val.as_object().map(|m| m.is_empty()).unwrap_or(true) {
        return Json(state.engine.compat.lyrics_client_fallback(&state.engine.lyrics, &artist, &title, dur).await);
    }
    Json(val)
}

async fn nf_videolyrics(State(state): State<AppState>, Query(p): Query<IdParam>) -> impl IntoResponse {
    let id = p.id.unwrap_or_default();
    Json(state.engine.compat.video_lyrics_raw(&id).await)
}

async fn nf_fs_audio(State(state): State<AppState>, Query(p): Query<FsAudioParam>) -> Response {
    let id = p.id.unwrap_or_default();
    let q = match p.q.as_deref() {
        Some("normal") => "normal",
        Some("low") => "low",
        _ => "best",
    };
    if q == "best" {
        if let Some(kept) = state.engine.compat.read_head_meta(&id) {
            let compat = state.engine.compat.clone();
            let vid = id.clone();
            tokio::spawn(async move { let _ = compat.resolve_fs_audio(&vid, "best").await; });
            return Json(json!({
                "itag": kept.itag,
                "mime": kept.mime,
                "bitrate": kept.bitrate,
                "loudnessDb": kept.loudness_db,
                "duration": kept.duration,
                "via": "Glassnote-Rust",
                "kept": true
            }))
            .into_response();
        }
    }
    match state.engine.compat.resolve_fs_audio(&id, q).await {
        Ok(s) => Json(json!({
            "itag": s.itag,
            "mime": s.mime,
            "bitrate": s.bitrate,
            "loudnessDb": s.loudness_db,
            "duration": s.duration,
            "via": s.via,
            "why": ""
        }))
        .into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn nf_fs_cast(State(state): State<AppState>, Query(p): Query<IdParam>) -> Response {
    let id = p.id.unwrap_or_default();
    match state.engine.compat.resolve_fs_cast(&id).await {
        Ok(val) => Json(val).into_response(),
        Err(e) => map_core_error(e),
    }
}

async fn nf_fs_ahead(State(state): State<AppState>, Query(p): Query<FsAheadParam>) -> StatusCode {
    let ids: Vec<String> = p
        .ids
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if !ids.is_empty() {
        state.engine.compat.prefetch_ahead(ids, p.g);
    }
    StatusCode::NO_CONTENT
}

async fn nf_fs_kept_clear(State(state): State<AppState>, Query(p): Query<FsKeptParam>) -> StatusCode {
    state.engine.compat.clear_heads(p.g).await;
    StatusCode::NO_CONTENT
}

const UPSTREAM_CHUNK_BYTES: u64 = 2 * 1024 * 1024;

/// Parses a single HTTP `bytes=START-[END]` header into `(start, end_inclusive)`.
fn parse_single_range(raw: Option<&str>) -> Option<(u64, Option<u64>)> {
    let val = sanitize_range_header(raw)?;
    let spec = val.strip_prefix("bytes=")?.trim();
    if spec.contains(',') {
        return None;
    }
    let (start_s, end_s) = spec.split_once('-')?;
    if start_s.is_empty() {
        return None;
    }
    let start = start_s.trim().parse::<u64>().ok()?;
    let end = if end_s.trim().is_empty() {
        None
    } else {
        let e = end_s.trim().parse::<u64>().ok()?;
        if e < start {
            return None;
        }
        Some(e)
    };
    Some((start, end))
}

/// Caps open-ended `bytes=START-` requests to 2 MB bursts when `content_length` is known
/// so `googlevideo.com` serves full speed without long-lived stream throttling/resets.
fn chunked_upstream_range(raw: Option<&str>, content_length: Option<u64>) -> Option<String> {
    let sanitized = sanitize_range_header(raw)?;
    let Some((start, None)) = parse_single_range(Some(&sanitized)) else {
        return Some(sanitized);
    };
    if let Some(total) = content_length {
        if start < total && total - start > UPSTREAM_CHUNK_BYTES {
            let end = (start + UPSTREAM_CHUNK_BYTES - 1).min(total - 1);
            return Some(format!("bytes={}-{}", start, end));
        }
    }
    Some(sanitized)
}

/// Tees the first `HEAD_BYTES` from a live `bytes=0-...` upstream response so we cache
/// the instant-start head with zero duplicate competing HTTP request during playback.
fn tee_head_stream(
    upstream: reqwest::Response,
    compat: glassnote_core::NetherflowCompat,
    vid: String,
    info: FsAudioInfo,
    total: u64,
    era: Option<String>,
) -> Body {
    let inner = upstream.bytes_stream();
    let state = (inner, Vec::<u8>::with_capacity(HEAD_BYTES.min(65_536)), false, compat, vid, info, total, era);
    let stream = futures_util::stream::unfold(state, |(mut s, mut buf, mut saved, compat, vid, info, total, era)| async move {
        let next = s.next().await?;
        if let Ok(ref chunk) = next {
            if !saved && buf.len() < HEAD_BYTES {
                let need = HEAD_BYTES - buf.len();
                let take = need.min(chunk.len());
                buf.extend_from_slice(&chunk[..take]);
                if buf.len() >= HEAD_BYTES && total >= HEAD_BYTES as u64 {
                    saved = true;
                    let captured = std::mem::take(&mut buf);
                    let c = compat.clone();
                    let v = vid.clone();
                    let i = info.clone();
                    let e = era.clone();
                    tokio::spawn(async move {
                        c.save_head(&v, &captured, &i, total, e.as_deref()).await;
                    });
                }
            }
        }
        let item = next.map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e));
        Some((item, (s, buf, saved, compat, vid, info, total, era)))
    });
    Body::from_stream(stream)
}

async fn nf_fs_media(
    State(state): State<AppState>,
    Query(p): Query<FsMediaParam>,
    headers: HeaderMap,
) -> Response {
    let id = p.id.unwrap_or_default();
    let is_video = p.kind.as_deref() == Some("video");
    let q = match p.q.as_deref() {
        Some("normal") => "normal",
        Some("low") => "low",
        _ => "best",
    };
    let best = !is_video && q == "best";
    let range_str = headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let parsed_range = parse_single_range(range_str.as_deref());
    let is_start_req = matches!(parsed_range, Some((0, _)));

    // Serve first 256 KB (or exact requested sub-slice) instantly from disk cache if available
    if best && is_start_req {
        if let (Some(meta), Some(buf)) = (
            state.engine.compat.read_head_meta(&id),
            state.engine.compat.read_head_bytes(&id).await,
        ) {
            if !buf.is_empty() && meta.total > 0 {
                let end_inclusive = parsed_range
                    .and_then(|(_, e)| e)
                    .map(|e| (e as usize).min(buf.len() - 1))
                    .unwrap_or(buf.len() - 1);
                let slice = buf[..=end_inclusive].to_vec();
                let mut h = HeaderMap::new();
                if let Ok(v) = HeaderValue::from_str(&meta.mime) {
                    h.insert(header::CONTENT_TYPE, v);
                }
                h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
                h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                h.insert(header::CONTENT_LENGTH, HeaderValue::from(slice.len() as u64));
                if let Ok(cr) = HeaderValue::from_str(&format!("bytes 0-{}/{}", end_inclusive, meta.total)) {
                    h.insert(header::CONTENT_RANGE, cr);
                }
                return (StatusCode::PARTIAL_CONTENT, h, Body::from(slice)).into_response();
            }
        }
    }

    let codecs: Vec<String> = p
        .codecs
        .as_deref()
        .unwrap_or("av01,vp9,avc1")
        .split(',')
        .map(|s| s.trim().to_string())
        .collect();

    // Try up to 3 times, rotating across VISIONOS -> ANDROID_VR -> IOS on 403/410/errors
    let mut last_err = "no stream".to_string();
    let mut tried_clients: Vec<String> = Vec::new();
    for attempt in 0..3 {
        let exclude_refs: Vec<&str> = tried_clients.iter().map(String::as_str).collect();
        let (target_url, mime_raw, client_name, client_ua, content_length, picked_audio_info) =
            if is_video {
                match state
                    .engine
                    .compat
                    .resolve_fs_video_excluding(&id, p.h.unwrap_or(1080), p.fps.unwrap_or(60), &codecs, &exclude_refs)
                    .await
                {
                    Ok(v) => (v.url, v.mime, v.client_name, v.ua, v.content_length, None),
                    Err(e) => {
                        last_err = e.to_string();
                        if !exclude_refs.is_empty() {
                            tried_clients.clear();
                        }
                        state.engine.compat.forget_player_sync(&id).await;
                        continue;
                    }
                }
            } else {
                match state
                    .engine
                    .compat
                    .resolve_fs_audio_excluding(&id, q, &exclude_refs)
                    .await
                {
                    Ok(a) => {
                        let u = a.url.clone();
                        let m = a.mime.clone();
                        let cn = a.client_name.clone();
                        let ua = a.ua.clone();
                        let cl = a.content_length;
                        (u, m, cn, ua, cl, Some(a))
                    }
                    Err(e) => {
                        last_err = e.to_string();
                        if !exclude_refs.is_empty() {
                            tried_clients.clear();
                        }
                        state.engine.compat.forget_player_sync(&id).await;
                        continue;
                    }
                }
            };

        let Ok(safe_url) = validate_upstream_url(&target_url) else {
            last_err = "blocked stream url".to_string();
            break;
        };
        // CRITICAL: use stream_http (NO total timeout — only connect 12s + read 30s + keepalive)
        let mut req = state.engine.stream_http.get(safe_url);
        if !client_ua.is_empty() {
            req = req.header(header::USER_AGENT, &client_ua);
        }
        if let Some(rng) = chunked_upstream_range(range_str.as_deref(), content_length) {
            req = req.header(header::RANGE, rng);
        }
        match req.send().await {
            Ok(upstream) if upstream.status().is_success() || upstream.status() == StatusCode::PARTIAL_CONTENT => {
                if validate_upstream_url(upstream.url().as_str()).is_err() {
                    return api_error(StatusCode::FORBIDDEN, "blocked redirect");
                }
                let total = upstream
                    .headers()
                    .get(header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.split('/').nth(1))
                    .and_then(|s| s.parse::<u64>().ok())
                    .or(content_length)
                    .or_else(|| {
                        upstream
                            .headers()
                            .get(header::CONTENT_LENGTH)
                            .and_then(|v| v.to_str().ok())
                            .and_then(|s| s.parse::<u64>().ok())
                    })
                    .unwrap_or(0);

                let had_meta = if best { state.engine.compat.read_head_meta(&id) } else { None };
                if let Some(ref had) = had_meta {
                    if total > 0 && had.total != total {
                        state.engine.compat.drop_head(&id);
                        if !is_start_req {
                            return api_error(StatusCode::BAD_GATEWAY, "the kept start was another file");
                        }
                    }
                }

                let mime_clean = mime_raw.split(';').next().unwrap_or("audio/webm");
                let mut h = HeaderMap::new();
                if let Ok(v) = HeaderValue::from_str(mime_clean) {
                    h.insert(header::CONTENT_TYPE, v);
                }
                h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
                h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                if let Some(cl) = upstream.headers().get(header::CONTENT_LENGTH) {
                    h.insert(header::CONTENT_LENGTH, cl.clone());
                }
                if let Some(cr) = upstream.headers().get(header::CONTENT_RANGE) {
                    h.insert(header::CONTENT_RANGE, cr.clone());
                }
                let st = if upstream.status() == StatusCode::PARTIAL_CONTENT {
                    StatusCode::PARTIAL_CONTENT
                } else {
                    StatusCode::OK
                };

                let should_capture_head = best
                    && had_meta.is_none()
                    && total >= HEAD_BYTES as u64
                    && p.g.as_deref() != Some("off")
                    && (range_str.is_none() || is_start_req);

                let body = if should_capture_head {
                    if let Some(info) = picked_audio_info {
                        tee_head_stream(upstream, state.engine.compat.clone(), id, info, total, p.g)
                    } else {
                        Body::from_stream(upstream.bytes_stream().map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e)))
                    }
                } else {
                    Body::from_stream(upstream.bytes_stream().map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e)))
                };
                return (st, h, body).into_response();
            }
            Ok(upstream) => {
                let code = upstream.status();
                last_err = format!("stream answered {}", code);
                tracing::warn!(video_id = %id, client = %client_name, status = %code, attempt, "fs/media upstream error");
                if code == StatusCode::FORBIDDEN || code == StatusCode::GONE {
                    state.engine.compat.demote_client(&client_name).await;
                }
                if !client_name.is_empty() && !tried_clients.iter().any(|c| c == &client_name) {
                    tried_clients.push(client_name);
                }
                state.engine.compat.forget_player_sync(&id).await;
            }
            Err(e) => {
                last_err = e.to_string();
                tracing::warn!(video_id = %id, client = %client_name, error = %e, attempt, "fs/media upstream request failed");
                if !client_name.is_empty() && !tried_clients.iter().any(|c| c == &client_name) {
                    tried_clients.push(client_name);
                }
                state.engine.compat.forget_player_sync(&id).await;
            }
        }
        if attempt < 2 {
            tokio::time::sleep(std::time::Duration::from_millis(if attempt == 0 { 250 } else { 700 })).await;
        }
    }
    tracing::warn!(video_id = %id, error = %last_err, "fs/media exhausted all retries");
    api_error(StatusCode::BAD_GATEWAY, last_err)
}

// ---------- Glassnote legacy / diagnostics endpoints ----------

async fn health(State(state): State<AppState>) -> impl IntoResponse {
    let diag = state.engine.diagnostics().await;
    Json(json!({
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

async fn trending(State(state): State<AppState>, Query(q): Query<TrendingQuery>) -> impl IntoResponse {
    let filter = SourceFilter::parse(q.source.as_deref());
    let limit = q.limit.unwrap_or(20).clamp(1, 40);
    Json(state.engine.trending(filter, q.genre.as_deref(), limit).await)
}

async fn search(State(state): State<AppState>, Query(q): Query<SearchQuery>) -> impl IntoResponse {
    let query = q.q.unwrap_or_default();
    let filter = SourceFilter::parse(q.source.as_deref());
    let limit = q.limit.unwrap_or(20).clamp(1, 40);
    Json(state.engine.search(&query, filter, limit).await)
}

async fn lyrics(State(state): State<AppState>, Query(q): Query<LyricsQuery>) -> Response {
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

async fn resolve_link(State(state): State<AppState>, Query(q): Query<UrlParam>) -> Response {
    let raw = q.url.unwrap_or_default();
    match state.engine.resolve_link(&raw).await {
        Ok(tracks) => Json(json!({ "tracks": tracks })).into_response(),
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
        Ok(r) => Json(json!({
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
    let mut req = state.engine.stream_http.get(safe_url);
    if let Some(range) = sanitize_range_header(headers.get(header::RANGE).and_then(|v| v.to_str().ok())) {
        req = req.header(header::RANGE, range);
    }
    let upstream = match req.send().await {
        Ok(r) => r,
        Err(e) => return api_error(StatusCode::BAD_GATEWAY, format!("upstream audio error: {}", e)),
    };
    if let Err(e) = validate_upstream_url(upstream.url().as_str()) {
        return map_core_error(e);
    }
    let upstream_status = upstream.status();
    if !upstream_status.is_success() && upstream_status != StatusCode::PARTIAL_CONTENT {
        if source == TrackSource::YouTube && (upstream_status == StatusCode::FORBIDDEN || upstream_status == StatusCode::GONE) {
            state.engine.forget_youtube(&id).await;
        }
        return api_error(StatusCode::BAD_GATEWAY, format!("upstream returned HTTP {}", upstream_status));
    }
    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    resp_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=600"));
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
    }
    if let Some(cl) = upstream.headers().get(header::CONTENT_LENGTH) {
        resp_headers.insert(header::CONTENT_LENGTH, cl.clone());
    }
    if let Some(cr) = upstream.headers().get(header::CONTENT_RANGE) {
        resp_headers.insert(header::CONTENT_RANGE, cr.clone());
    }
    let body = Body::from_stream(upstream.bytes_stream().map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e)));
    let out_status = if upstream_status == StatusCode::PARTIAL_CONTENT { StatusCode::PARTIAL_CONTENT } else { StatusCode::OK };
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
async fn upsert_playlist(State(state): State<AppState>, Json(req): Json<PlaylistUpsertRequest>) -> Response {
    match state.engine.library.create_or_update_playlist(req.id, req.name, req.description, req.tracks).await {
        Ok((playlist, library)) => Json(json!({ "playlist": playlist, "library": library })).into_response(),
        Err(e) => map_core_error(e),
    }
}
async fn add_playlist_track(State(state): State<AppState>, Path(id): Path<String>, Json(req): Json<PlaylistAddTrackRequest>) -> Response {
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
    match state.engine.library.set_lyrics_offset(req.track_uid, req.offset_ms).await {
        Ok(library) => Json(library).into_response(),
        Err(e) => map_core_error(e),
    }
}
async fn update_preferences(State(state): State<AppState>, Json(prefs): Json<UserPreferences>) -> Response {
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
async fn record_listen(State(state): State<AppState>, Json(req): Json<ListenSecondsRequest>) -> Response {
    match state.engine.library.record_listening_seconds(req.seconds).await {
        Ok(library) => Json(library).into_response(),
        Err(e) => map_core_error(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_byte_ranges() {
        assert_eq!(parse_single_range(Some("bytes=0-1023")), Some((0, Some(1023))));
        assert_eq!(parse_single_range(Some("bytes=0-")), Some((0, None)));
        assert_eq!(parse_single_range(Some("bytes=262144-")), Some((262144, None)));
        assert_eq!(parse_single_range(Some("bytes=0-10, 20-30")), None);
        assert_eq!(parse_single_range(Some("bytes=50-10")), None);
        assert_eq!(parse_single_range(Some("bytes=-500")), None);
        assert_eq!(parse_single_range(None), None);
    }

    #[test]
    fn chunks_open_ended_ranges_to_two_mb() {
        assert_eq!(
            chunked_upstream_range(Some("bytes=0-"), Some(5_000_000)),
            Some(format!("bytes=0-{}", UPSTREAM_CHUNK_BYTES - 1))
        );
        assert_eq!(
            chunked_upstream_range(Some("bytes=4500000-"), Some(5_000_000)),
            Some("bytes=4500000-".to_string())
        );
        assert_eq!(
            chunked_upstream_range(Some("bytes=0-1023"), Some(5_000_000)),
            Some("bytes=0-1023".to_string())
        );
        assert_eq!(
            chunked_upstream_range(Some("bytes=0-"), None),
            Some("bytes=0-".to_string())
        );
        assert_eq!(chunked_upstream_range(None, Some(5_000_000)), None);
    }
}
