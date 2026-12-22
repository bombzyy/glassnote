use axum::{
    body::Body,
    http::{header, HeaderMap, HeaderValue, StatusCode, Uri},
    response::{IntoResponse, Response},
};

include!(concat!(env!("OUT_DIR"), "/embedded_assets.rs"));

/// Serves Glassnote UI assets embedded directly into the binary so Glassnote
/// works as a single portable executable without needing an external `ui/` folder.
/// Sets COOP/COEP headers for cross-origin-isolated WebAudio / WASM compatibility.
pub async fn serve_embedded(uri: Uri) -> Response {
    let raw_path = uri.path().trim_start_matches('/');
    let key = if raw_path.is_empty() { "index.html" } else { raw_path };

    match lookup_asset(key) {
        Some((bytes, content_type)) => {
            let mut headers = HeaderMap::new();
            if let Ok(ct) = HeaderValue::from_str(content_type) {
                headers.insert(header::CONTENT_TYPE, ct);
            }
            headers.insert(
                header::HeaderName::from_static("cross-origin-resource-policy"),
                HeaderValue::from_static("same-origin"),
            );
            if key.ends_with(".html") || key == "index.html" {
                headers.insert(
                    header::HeaderName::from_static("cross-origin-opener-policy"),
                    HeaderValue::from_static("same-origin"),
                );
                headers.insert(
                    header::HeaderName::from_static("cross-origin-embedder-policy"),
                    HeaderValue::from_static("credentialless"),
                );
            } else if key.starts_with("fonts/") || key.starts_with("emoji/") {
                headers.insert(
                    header::CACHE_CONTROL,
                    HeaderValue::from_static("public, max-age=31536000, immutable"),
                );
            }
            (StatusCode::OK, headers, Body::from(bytes)).into_response()
        }
        None => (StatusCode::NOT_FOUND, "Not found").into_response(),
    }
}
