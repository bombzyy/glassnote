use axum::{
    body::Body,
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
};

/// Serves Glassnote UI assets embedded directly into the binary so Glassnote.exe
/// works as a single portable executable without needing an external `ui/` folder.
pub async fn serve_embedded(uri: Uri) -> Response {
    let raw_path = uri.path().trim_start_matches('/');
    let key = if raw_path.is_empty() { "index.html" } else { raw_path };

    let asset: Option<(&'static [u8], &'static str)> = match key {
        "index.html" => Some((include_bytes!("../../../ui/index.html"), "text/html; charset=utf-8")),
        "island.html" => Some((include_bytes!("../../../ui/island.html"), "text/html; charset=utf-8")),
        "css/styles.css" => Some((include_bytes!("../../../ui/css/styles.css"), "text/css; charset=utf-8")),
        "js/api.js" => Some((include_bytes!("../../../ui/js/api.js"), "text/javascript; charset=utf-8")),
        "js/app.js" => Some((include_bytes!("../../../ui/js/app.js"), "text/javascript; charset=utf-8")),
        "js/audio-dsp.js" => Some((include_bytes!("../../../ui/js/audio-dsp.js"), "text/javascript; charset=utf-8")),
        "js/catalogs.js" => Some((include_bytes!("../../../ui/js/catalogs.js"), "text/javascript; charset=utf-8")),
        "js/color.js" => Some((include_bytes!("../../../ui/js/color.js"), "text/javascript; charset=utf-8")),
        "js/eq-graph.js" => Some((include_bytes!("../../../ui/js/eq-graph.js"), "text/javascript; charset=utf-8")),
        "js/lyrics.js" => Some((include_bytes!("../../../ui/js/lyrics.js"), "text/javascript; charset=utf-8")),
        "js/shaders.js" => Some((include_bytes!("../../../ui/js/shaders.js"), "text/javascript; charset=utf-8")),
        "js/timeline.js" => Some((include_bytes!("../../../ui/js/timeline.js"), "text/javascript; charset=utf-8")),
        "js/viz.js" => Some((include_bytes!("../../../ui/js/viz.js"), "text/javascript; charset=utf-8")),
        _ => None,
    };

    match asset {
        Some((bytes, content_type)) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, content_type)],
            Body::from(bytes),
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, "Not found").into_response(),
    }
}
