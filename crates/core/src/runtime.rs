use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    domain::{EncodeSettings, MAX_IMAGES},
    engine::Engine,
    error::{AppError, Result},
    mcp::McpController,
};

pub struct AppRuntime {
    pub engine: Arc<Engine>,
    pub mcp: Arc<McpController>,
    settings_lock: tokio::sync::Mutex<()>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Selection {
    ids: Vec<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Apply {
    ids: Vec<String>,
    settings: Option<EncodeSettings>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Archive {
    job_id: String,
    archived: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Preview {
    id: String,
    settings: EncodeSettings,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Export {
    ids: Vec<String>,
    #[serde(default)]
    as_zip: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct UpdateSettings {
    mcp_enabled: bool,
    mcp_port: u16,
    allowed_roots: Vec<String>,
}

fn parse<T: serde::de::DeserializeOwned>(args: Value) -> Result<T> {
    serde_json::from_value(args).map_err(|_| {
        AppError::Invalid("Invalid request. Check the entered values and try again.".into())
    })
}

fn check_selection(ids: &[String]) -> Result<()> {
    if ids.len() > MAX_IMAGES {
        return Err(AppError::Invalid(
            "Too many images in this selection.".into(),
        ));
    }
    for id in ids {
        uuid::Uuid::parse_str(id)
            .map_err(|_| AppError::Invalid("Invalid image identifier.".into()))?;
    }
    Ok(())
}

impl AppRuntime {
    pub fn open(path: &Path) -> Result<Arc<Self>> {
        let engine = Engine::open(path)?;
        let mcp = McpController::new(engine.clone());
        Ok(Arc::new(Self {
            engine,
            mcp,
            settings_lock: tokio::sync::Mutex::new(()),
        }))
    }

    pub async fn start(&self) {
        self.engine.start();
        if let Err(error) = self.mcp.sync().await {
            tracing::warn!(
                code = error.public().code,
                "MCP could not start; see Settings"
            );
        }
    }

    pub async fn shutdown(&self) {
        self.mcp.stop().await;
        self.engine.shutdown();
    }

    pub async fn dispatch(self: &Arc<Self>, method: &str, args: Value) -> Result<Value> {
        match method {
            "workspace" => {
                Ok(json!({"jobs":self.engine.store.jobs(true)?,"mcp":self.mcp.status().await}))
            }
            "settings" => Ok(
                json!({"settings":self.engine.store.settings()?,"mcp":self.mcp.status().await,"dataDir":self.engine.data_dir().to_string_lossy()}),
            ),
            "apply" => {
                let args: Apply = parse(args)?;
                check_selection(&args.ids)?;
                self.engine.apply(&args.ids, args.settings.as_ref())?;
                Ok(json!({"ok":true}))
            }
            "cancel" => {
                let args: Selection = parse(args)?;
                check_selection(&args.ids)?;
                self.engine.cancel(&args.ids)?;
                Ok(json!({"ok":true}))
            }
            "remove" => {
                let args: Selection = parse(args)?;
                check_selection(&args.ids)?;
                self.engine.remove(&args.ids)?;
                Ok(json!({"ok":true}))
            }
            "archive" => {
                let args: Archive = parse(args)?;
                self.engine.store.archive(&args.job_id, args.archived)?;
                Ok(json!({"ok":true}))
            }
            "preview" => {
                let args: Preview = parse(args)?;
                Ok(serde_json::to_value(
                    self.engine.preview(&args.id, args.settings).await?,
                )?)
            }
            "export" => {
                let args: Export = parse(args)?;
                check_selection(&args.ids)?;
                let engine = self.engine.clone();
                let export = tokio::task::spawn_blocking(move || {
                    engine.prepare_export(&args.ids, args.as_zip)
                })
                .await
                .map_err(|_| {
                    AppError::Unavailable("Export creation stopped. Retry the download.".into())
                })??;
                Ok(serde_json::to_value(export)?)
            }
            "saveSettings" => {
                let args: UpdateSettings = parse(args)?;
                if args.mcp_port < 1024 {
                    return Err(AppError::Invalid(
                        "Choose an MCP port between 1024 and 65535.".into(),
                    ));
                }
                if args.allowed_roots.len() > 20 {
                    return Err(AppError::Invalid(
                        "Choose no more than 20 folders for agent access.".into(),
                    ));
                }
                let mut roots = Vec::new();
                for path in args.allowed_roots {
                    let path = PathBuf::from(path).canonicalize().map_err(|_| {
                        AppError::Invalid(
                            "An allowed folder no longer exists. Choose it again.".into(),
                        )
                    })?;
                    if !path.is_dir() || path.parent().is_none() {
                        return Err(AppError::Invalid(
                            "Choose a folder, rather than an entire filesystem.".into(),
                        ));
                    }
                    let path = path.to_string_lossy().to_string();
                    if !roots.contains(&path) {
                        roots.push(path);
                    }
                }
                let _guard = self.settings_lock.lock().await;
                let mut settings = self.engine.store.settings()?;
                settings.mcp_enabled = args.mcp_enabled;
                settings.mcp_port = args.mcp_port;
                settings.allowed_roots = roots;
                self.engine.store.set_settings(&settings)?;
                if let Err(error) = self.mcp.sync().await {
                    tracing::warn!(
                        code = error.public().code,
                        "MCP configuration saved but listener could not start"
                    );
                }
                Ok(
                    json!({"settings":settings,"mcp":self.mcp.status().await,"dataDir":self.engine.data_dir().to_string_lossy()}),
                )
            }
            "restartMcp" => {
                self.mcp.sync().await?;
                Ok(serde_json::to_value(self.mcp.status().await)?)
            }
            "seed" => {
                let engine = self.engine.clone();
                let jobs = tokio::task::spawn_blocking(move || crate::seed::seed(&engine))
                    .await
                    .map_err(|_| {
                        AppError::Unavailable("Could not create sample images.".into())
                    })??;
                Ok(json!({"jobs":jobs}))
            }
            _ => Err(AppError::Invalid("Unknown application command.".into())),
        }
    }
}
