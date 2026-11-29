use std::{path::PathBuf, sync::Arc};
use tauri::{Manager, State};
use tinysquosh_core::{domain::EncodeSettings, error::ErrorBody, runtime::AppRuntime};

#[tauri::command]
async fn api(
    runtime: State<'_, Arc<AppRuntime>>,
    method: String,
    args: Option<serde_json::Value>,
) -> Result<serde_json::Value, ErrorBody> {
    runtime
        .inner()
        .dispatch(&method, args.unwrap_or_else(|| serde_json::json!({})))
        .await
        .map_err(|e| e.public())
}

#[tauri::command]
async fn import_paths(
    runtime: State<'_, Arc<AppRuntime>>,
    key: String,
    paths: Vec<PathBuf>,
) -> Result<serde_json::Value, ErrorBody> {
    let engine = runtime.engine.clone();
    tauri::async_runtime::spawn_blocking(move || {
        engine
            .import_paths(&key, &paths, EncodeSettings::default(), "desktop", false)
            .map(|job| serde_json::json!({"job":job}))
    })
    .await
    .map_err(|_| ErrorBody {
        code: "UNAVAILABLE",
        message: "Image import stopped. Retry the batch.".into(),
    })?
    .map_err(|e| e.public())
}

#[tauri::command]
fn asset_path(
    runtime: State<'_, Arc<AppRuntime>>,
    id: String,
    variant: String,
    key: Option<String>,
) -> Result<String, ErrorBody> {
    runtime
        .engine
        .asset_path(&id, &variant, key.as_deref())
        .map(|p| p.to_string_lossy().to_string())
        .map_err(|e| e.public())
}

#[tauri::command]
async fn save_export(
    runtime: State<'_, Arc<AppRuntime>>,
    key: String,
    path: PathBuf,
) -> Result<(), ErrorBody> {
    let engine = runtime.engine.clone();
    tauri::async_runtime::spawn_blocking(move || engine.save_export(&key, &path))
        .await
        .map_err(|_| ErrorBody {
            code: "UNAVAILABLE",
            message: "Saving stopped. Choose a new filename and retry.".into(),
        })?
        .map_err(|e| e.public())
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .init();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main")
                && let Err(error) = window.set_focus()
            {
                tracing::warn!(%error,"Could not focus TinySquosh");
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let path = std::env::var_os("TINYSQUOSH_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or(app.path().app_local_data_dir()?);
            let runtime = AppRuntime::open(&path)?;
            app.asset_protocol_scope()
                .allow_directory(runtime.engine.data_dir(), true)?;
            app.manage(runtime.clone());
            tauri::async_runtime::spawn(async move {
                runtime.start().await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            api,
            import_paths,
            asset_path,
            save_export
        ])
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                let runtime = window.state::<Arc<AppRuntime>>().inner().clone();
                runtime.engine.shutdown();
                tauri::async_runtime::spawn(async move {
                    runtime.mcp.stop().await;
                });
            }
        })
        .run(tauri::generate_context!())
        .expect("TinySquosh could not start. Check local storage permissions.");
}
