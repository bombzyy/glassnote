use glassnote_core::GlassnoteEngine;
use glassnote_server::{build_embedded_router, build_full_router};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "glassnote_server=info,glassnote_core=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let port: u16 = std::env::var("GLASSNOTE_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4789);

    let engine = Arc::new(GlassnoteEngine::new(None).await?);
    let diag = engine.diagnostics().await;
    tracing::info!(
        "Glassnote v{} ready (yt-dlp: {}, audius: {}, library: {})",
        diag.version,
        diag.yt_dlp_version
            .as_deref()
            .unwrap_or("missing — Piped fallback active"),
        diag.audius_endpoint,
        diag.library_path
    );

    // If GLASSNOTE_UI_DIR points to a folder on disk, serve it (useful during UI dev);
    // otherwise serve the embedded UI compiled right inside Glassnote.exe!
    let app = match std::env::var("GLASSNOTE_UI_DIR").ok().map(PathBuf::from) {
        Some(dir) if dir.is_dir() => {
            tracing::info!("Serving external UI from {}", dir.display());
            build_full_router(engine, dir)
        }
        _ => {
            tracing::info!("Serving embedded Glassnote UI");
            build_embedded_router(engine)
        }
    };

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let url = format!("http://{}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Glassnote running at {} — close this window to exit.", url);

    if std::env::var("GLASSNOTE_NO_OPEN").is_err() {
        open_app_window(&url);
    }

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn open_app_window(url: &str) {
    use std::process::Command;
    // Try opening as a frameless desktop app window via Edge (built into Windows 10/11),
    // then Chrome, then default browser fallback.
    let app_arg = format!("--app={}", url);
    let launched = Command::new("cmd")
        .args(["/C", "start", "", "msedge", &app_arg])
        .spawn()
        .is_ok();
    if !launched {
        let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
}

#[cfg(not(target_os = "windows"))]
fn open_app_window(_url: &str) {}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("Shutting down Glassnote...");
}
