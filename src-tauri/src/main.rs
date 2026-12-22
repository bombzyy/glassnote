#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use glassnote_core::{download_verified_setup, GlassnoteEngine};
use glassnote_server::build_embedded_router;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

struct IslandRuntime {
    url: url::Url,
    last_visible: Option<bool>,
    last_size: Option<(u32, u32)>,
    moving: bool,
}

struct UpdaterState {
    engine: Arc<GlassnoteEngine>,
    downloaded_setup: Mutex<Option<PathBuf>>,
}

#[tauri::command]
async fn download_glassnote_update(
    app: AppHandle,
    updater: State<'_, UpdaterState>,
    download_url: String,
    file_name: String,
) -> Result<String, String> {
    let dest_dir = std::env::temp_dir().join("glassnote-update");
    let app_for_progress = app.clone();
    let path = download_verified_setup(
        &updater.engine.stream_http,
        &download_url,
        &file_name,
        &dest_dir,
        move |frac| {
            let _ = app_for_progress.emit("glassnote-update-progress", frac);
        },
    )
    .await
    .map_err(|e| e.to_string())?;

    let display = path.to_string_lossy().to_string();
    *updater
        .downloaded_setup
        .lock()
        .map_err(|_| "updater state poisoned".to_string())? = Some(path);
    Ok(display)
}

#[tauri::command]
fn launch_glassnote_update(
    app: AppHandle,
    updater: State<'_, UpdaterState>,
) -> Result<(), String> {
    let path = updater
        .downloaded_setup
        .lock()
        .map_err(|_| "updater state poisoned".to_string())?
        .clone()
        .ok_or_else(|| "no downloaded setup installer ready".to_string())?;

    if !path.is_file() {
        return Err("downloaded setup installer is missing".to_string());
    }
    let name_ok = path
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase().ends_with("-setup.exe"))
        .unwrap_or(false);
    if !name_ok {
        return Err("invalid installer target".to_string());
    }

    std::process::Command::new(&path)
        .spawn()
        .map_err(|e| format!("failed to launch installer: {}", e))?;
    app.exit(0);
    Ok(())
}

fn ensure_island_window(app: &AppHandle, url: &url::Url) -> Option<WebviewWindow> {
    if let Some(existing) = app.get_webview_window("island") {
        return Some(existing);
    }
    WebviewWindowBuilder::new(app, "island", WebviewUrl::External(url.clone()))
        .title("Glassnote Island")
        .inner_size(240.0, 72.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .build()
        .ok()
}

#[tauri::command]
fn sync_island_state(
    app: AppHandle,
    island_state: State<'_, Mutex<IslandRuntime>>,
    visible: bool,
) -> Result<(), String> {
    let url_to_open = {
        let mut rt = island_state.lock().map_err(|_| "island state poisoned")?;
        let target = visible || rt.moving;
        if rt.last_visible == Some(target) {
            return Ok(());
        }
        rt.last_visible = Some(target);
        if target {
            Some(rt.url.clone())
        } else {
            None
        }
    };

    if let Some(url) = url_to_open {
        if let Some(island) = ensure_island_window(&app, &url) {
            let _ = island.show();
            let _ = island.emit("glassnote-island-visible", true);
        }
    } else if let Some(island) = app.get_webview_window("island") {
        let _ = island.emit("glassnote-island-visible", false);
        let _ = island.hide();
    }
    Ok(())
}

#[tauri::command]
fn resize_island(
    app: AppHandle,
    island_state: State<'_, Mutex<IslandRuntime>>,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let w = width.clamp(160.0, 480.0).round() as u32;
    let h = height.clamp(44.0, 280.0).round() as u32;
    {
        let mut rt = island_state.lock().map_err(|_| "island state poisoned")?;
        if let Some((pw, ph)) = rt.last_size {
            if pw.abs_diff(w) < 2 && ph.abs_diff(h) < 2 {
                return Ok(());
            }
        }
        rt.last_size = Some((w, h));
    }
    if let Some(island) = app.get_webview_window("island") {
        let _ = island.set_size(LogicalSize::new(w as f64, h as f64));
    }
    Ok(())
}

#[tauri::command]
fn island_place(
    app: AppHandle,
    island_state: State<'_, Mutex<IslandRuntime>>,
    what: String,
) -> Result<(), String> {
    let url_for_move = {
        let mut rt = island_state.lock().map_err(|_| "island state poisoned")?;
        match what.as_str() {
            "move" => {
                rt.moving = true;
                rt.last_visible = Some(true);
                Some(rt.url.clone())
            }
            "done" | "reset" => {
                rt.moving = false;
                None
            }
            _ => return Ok(()),
        }
    };

    match what.as_str() {
        "move" => {
            if let Some(url) = url_for_move {
                if let Some(island) = ensure_island_window(&app, &url) {
                    let _ = island.show();
                    let _ = island.emit("glassnote-island-visible", true);
                    let _ = island.emit("glassnote-island-moving", true);
                }
            }
        }
        "done" => {
            if let Some(island) = app.get_webview_window("island") {
                let _ = island.emit("glassnote-island-moving", false);
            }
        }
        "reset" => {
            if let Some(island) = app.get_webview_window("island") {
                let _ = island.center();
                let _ = island.emit("glassnote-island-moving", false);
            }
        }
        _ => {}
    }
    Ok(())
}

#[tauri::command]
fn focus_main_window(app: AppHandle) -> Result<(), String> {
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

#[cfg(not(target_os = "macos"))]
fn apply_platform_vibrancy(_window: &WebviewWindow, _mode: &str) {}

fn spawn_loopback_server(rt: &tokio::runtime::Runtime, engine: Arc<GlassnoteEngine>) -> String {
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

    let server_base = spawn_loopback_server(&rt, engine.clone());
    tracing::info!("Embedded Glassnote v3.1.0 server bound at {}", server_base);

    let main_url: url::Url = format!("{}/", server_base).parse().expect("valid main URL");
    let island_url: url::Url = format!("{}/island.html", server_base)
        .parse()
        .expect("valid island URL");

    let island_state = Mutex::new(IslandRuntime {
        url: island_url,
        last_visible: Some(false),
        last_size: None,
        moving: false,
    });
    let updater_state = UpdaterState {
        engine,
        downloaded_setup: Mutex::new(None),
    };

    tauri::Builder::default()
        .manage(island_state)
        .manage(updater_state)
        .setup(move |app| {
            let main_win = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(main_url))
                .title("Glassnote")
                .inner_size(1280.0, 820.0)
                .min_inner_size(880.0, 600.0)
                .decorations(false)
                .transparent(cfg!(target_os = "macos"))
                .shadow(true)
                .center()
                .resizable(true)
                .build()?;
            apply_platform_vibrancy(&main_win, &initial_vibrancy);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            sync_island_state,
            resize_island,
            island_place,
            focus_main_window,
            download_glassnote_update,
            launch_glassnote_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Glassnote desktop app");
}
