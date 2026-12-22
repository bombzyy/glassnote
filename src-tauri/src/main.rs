#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use glassnote_core::GlassnoteEngine;
use glassnote_server::build_embedded_router;
use std::net::SocketAddr;
use std::sync::Arc;
use tauri::{Emitter, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tauri::command]
fn sync_island_state(app: tauri::AppHandle, visible: bool) -> Result<(), String> {
    if let Some(island) = app.get_webview_window("island") {
        if visible {
            let _ = island.set_always_on_top(true);
            let _ = island.show();
        } else {
            let _ = island.hide();
        }
        let _ = island.emit("glassnote-island-visible", visible);
    }
    Ok(())
}

#[tauri::command]
fn resize_island(app: tauri::AppHandle, width: f64, height: f64) -> Result<(), String> {
    if let Some(island) = app.get_webview_window("island") {
        let w = width.clamp(160.0, 480.0);
        let h = height.clamp(44.0, 280.0);
        let _ = island.set_size(LogicalSize::new(w, h));
    }
    Ok(())
}

#[tauri::command]
fn island_place(app: tauri::AppHandle, what: String) -> Result<(), String> {
    if let Some(island) = app.get_webview_window("island") {
        match what.as_str() {
            "move" => {
                let _ = island.emit("glassnote-island-moving", true);
                let _ = island.show();
            }
            "done" => {
                let _ = island.emit("glassnote-island-moving", false);
            }
            "reset" => {
                let _ = island.center();
                let _ = island.emit("glassnote-island-moving", false);
            }
            _ => {}
        }
    }
    Ok(())
}

#[tauri::command]
fn focus_main_window(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_focus();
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
            if apply_mica(window, Some(true)).is_err() {
                let _ = apply_acrylic(window, Some((8, 10, 14, 165)));
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn apply_platform_vibrancy(_window: &WebviewWindow, _mode: &str) {}

fn spawn_loopback_server(engine: Arc<GlassnoteEngine>) -> String {
    let rt = tokio::runtime::Handle::current();
    let (tx, rx) = std::sync::mpsc::channel::<String>();

    rt.spawn(async move {
        let app = build_embedded_router(engine);
        let addr = SocketAddr::from(([127, 0, 0, 1], 0));
        match tokio::net::TcpListener::bind(addr).await {
            Ok(listener) => {
                let bound = listener.local_addr().expect("local addr");
                let base = format!("http://{}", bound);
                let _ = tx.send(base);
                let _ = axum::serve(listener, app).await;
            }
            Err(err) => {
                tracing::error!("Failed to bind loopback server: {}", err);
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
    let server_base = spawn_loopback_server(engine);
    tracing::info!("Embedded Glassnote v3.0 server bound at {}", server_base);

    let main_url: url::Url = format!("{}/", server_base).parse().expect("valid main URL");
    let island_url: url::Url = format!("{}/island.html", server_base)
        .parse()
        .expect("valid island URL");

    tauri::Builder::default()
        .setup(move |app| {
            let main_win = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(main_url))
                .title("Glassnote")
                .inner_size(1280.0, 820.0)
                .min_inner_size(880.0, 600.0)
                .decorations(false)
                .transparent(true)
                .shadow(true)
                .center()
                .resizable(true)
                .build()?;
            apply_platform_vibrancy(&main_win, &initial_vibrancy);

            let _island_win =
                WebviewWindowBuilder::new(app, "island", WebviewUrl::External(island_url))
                    .title("Glassnote Island")
                    .inner_size(240.0, 72.0)
                    .decorations(false)
                    .transparent(true)
                    .shadow(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .resizable(false)
                    .visible(false)
                    .build();

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            sync_island_state,
            resize_island,
            island_place,
            focus_main_window,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Glassnote desktop app");
}
