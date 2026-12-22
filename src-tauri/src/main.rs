#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use glassnote_core::{
    Diagnostics, GlassnoteEngine, LibraryState, LyricsPayload, SearchResponse, SourceFilter, Track,
    TrendingResponse, UserPreferences,
};
use glassnote_server::build_api_router;
use std::net::SocketAddr;
use std::sync::Arc;
use tauri::{Manager, State, WebviewWindow};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

struct DesktopState {
    engine: Arc<GlassnoteEngine>,
    proxy_base_url: String,
}

#[tauri::command]
fn get_proxy_base_url(state: State<'_, DesktopState>) -> String {
    state.proxy_base_url.clone()
}

#[tauri::command]
async fn get_diagnostics(state: State<'_, DesktopState>) -> Result<Diagnostics, String> {
    Ok(state.engine.diagnostics().await)
}

#[tauri::command]
async fn search_tracks(
    state: State<'_, DesktopState>,
    query: String,
    source: Option<String>,
    limit: Option<usize>,
) -> Result<SearchResponse, String> {
    let filter = SourceFilter::parse(source.as_deref());
    Ok(state
        .engine
        .search(&query, filter, limit.unwrap_or(20).clamp(1, 40))
        .await)
}

#[tauri::command]
async fn get_trending(
    state: State<'_, DesktopState>,
    source: Option<String>,
    genre: Option<String>,
    limit: Option<usize>,
) -> Result<TrendingResponse, String> {
    let filter = SourceFilter::parse(source.as_deref());
    Ok(state
        .engine
        .trending(filter, genre.as_deref(), limit.unwrap_or(20).clamp(1, 40))
        .await)
}

#[tauri::command]
async fn get_lyrics(
    state: State<'_, DesktopState>,
    title: String,
    artist: String,
    album: Option<String>,
    duration: Option<u64>,
) -> Result<LyricsPayload, String> {
    state
        .engine
        .lyrics
        .fetch_lyrics(&title, &artist, album.as_deref(), duration)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_library(state: State<'_, DesktopState>) -> Result<LibraryState, String> {
    Ok(state.engine.library.snapshot().await)
}

#[tauri::command]
async fn toggle_like(
    state: State<'_, DesktopState>,
    track: Track,
) -> Result<serde_json::Value, String> {
    let (liked, library) = state
        .engine
        .library
        .toggle_like(track)
        .await
        .map_err(|e| e.to_string())?;
    Ok(serde_json::json!({ "liked": liked, "library": library }))
}

#[tauri::command]
async fn record_history(
    state: State<'_, DesktopState>,
    track: Track,
) -> Result<LibraryState, String> {
    state
        .engine
        .library
        .record_history(track)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_lyrics_offset(
    state: State<'_, DesktopState>,
    track_uid: String,
    offset_ms: i64,
) -> Result<LibraryState, String> {
    state
        .engine
        .library
        .set_lyrics_offset(track_uid, offset_ms)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_preferences(
    state: State<'_, DesktopState>,
    prefs: UserPreferences,
) -> Result<LibraryState, String> {
    let updated = state
        .engine
        .library
        .update_preferences(prefs)
        .await
        .map_err(|e| e.to_string())?;
    Ok(updated)
}

#[tauri::command]
fn set_vibrancy_mode(window: WebviewWindow, mode: String) -> Result<(), String> {
    apply_platform_vibrancy(&window, &mode);
    Ok(())
}

#[tauri::command]
async fn resolve_playable_track(
    state: State<'_, DesktopState>,
    track: Track,
) -> Result<Track, String> {
    state
        .engine
        .resolve_playable_track(&track)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn record_listening_seconds(
    state: State<'_, DesktopState>,
    seconds: u64,
) -> Result<LibraryState, String> {
    state
        .engine
        .library
        .record_listening_seconds(seconds)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_island_mode(app: tauri::AppHandle, enabled: bool) -> Result<(), String> {
    if let Some(island) = app.get_webview_window("island") {
        if enabled {
            let _ = island.set_always_on_top(true);
            let _ = island.show();
            let _ = island.set_focus();
        } else {
            let _ = island.hide();
        }
        return Ok(());
    }
    if let Some(window) = app.get_webview_window("main") {
        use tauri::LogicalSize;
        let _ = window.set_always_on_top(enabled);
        if enabled {
            let _ = window.set_size(LogicalSize::new(420.0, 92.0));
        } else {
            let _ = window.set_size(LogicalSize::new(1240.0, 800.0));
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn apply_platform_vibrancy(window: &WebviewWindow, mode: &str) {
    use window_vibrancy::{
        apply_liquid_glass, apply_vibrancy, clear_liquid_glass, clear_vibrancy,
        LiquidGlassOptions, NSVisualEffectMaterial,
    };
    let _ = clear_liquid_glass(window);
    let _ = clear_vibrancy(window);
    match mode {
        "liquid_glass" => {
            if apply_liquid_glass(window, LiquidGlassOptions::default()).is_err() {
                let _ = apply_vibrancy(window, NSVisualEffectMaterial::HudWindow, None, Some(16.0));
            }
        }
        _ => {
            let _ = apply_vibrancy(
                window,
                NSVisualEffectMaterial::UnderWindowBackground,
                None,
                Some(16.0),
            );
        }
    }
}

#[cfg(target_os = "windows")]
fn apply_platform_vibrancy(window: &WebviewWindow, mode: &str) {
    use window_vibrancy::{apply_acrylic, apply_mica, clear_acrylic, clear_mica};
    let _ = clear_acrylic(window);
    let _ = clear_mica(window);
    match mode {
        "acrylic" => {
            let _ = apply_acrylic(window, Some((8, 10, 14, 150)));
        }
        _ => {
            // Mica on Windows 11 with automatic fallback to Acrylic on Windows 10.
            if apply_mica(window, Some(true)).is_err() {
                let _ = apply_acrylic(window, Some((8, 10, 14, 165)));
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn apply_platform_vibrancy(_window: &WebviewWindow, _mode: &str) {
    // On Linux, desktop compositor transparency handles window blur seamlessly.
}

fn spawn_loopback_proxy(engine: Arc<GlassnoteEngine>) -> String {
    let rt = tokio::runtime::Handle::current();
    let (tx, rx) = std::sync::mpsc::channel::<String>();

    rt.spawn(async move {
        let app = build_api_router(engine);
        let addr = SocketAddr::from(([127, 0, 0, 1], 0));
        match tokio::net::TcpListener::bind(addr).await {
            Ok(listener) => {
                let bound = listener.local_addr().expect("local addr");
                let base = format!("http://{}", bound);
                let _ = tx.send(base);
                let _ = axum::serve(listener, app).await;
            }
            Err(err) => {
                tracing::error!("Failed to bind loopback proxy: {}", err);
                let _ = tx.send("http://127.0.0.1:4789".to_string());
            }
        }
    });

    rx.recv().unwrap_or_else(|_| "http://127.0.0.1:4789".to_string())
}

fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "glassnote_desktop=info,glassnote_core=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let engine = Arc::new(
        rt.block_on(GlassnoteEngine::new(None))
            .expect("initialize GlassnoteEngine"),
    );
    let initial_vibrancy = rt
        .block_on(engine.library.snapshot())
        .preferences
        .vibrancy_mode;

    let _guard = rt.enter();
    let proxy_base_url = spawn_loopback_proxy(engine.clone());
    tracing::info!("Embedded Range audio proxy bound at {}", proxy_base_url);

    tauri::Builder::default()
        .manage(DesktopState {
            engine,
            proxy_base_url,
        })
        .setup(move |app| {
            if let Some(window) = app.get_webview_window("main") {
                apply_platform_vibrancy(&window, &initial_vibrancy);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_proxy_base_url,
            get_diagnostics,
            search_tracks,
            get_trending,
            get_lyrics,
            get_library,
            toggle_like,
            record_history,
            set_lyrics_offset,
            update_preferences,
            set_vibrancy_mode,
            resolve_playable_track,
            record_listening_seconds,
            toggle_island_mode,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Glassnote desktop app");
}
