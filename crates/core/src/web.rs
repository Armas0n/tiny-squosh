//! Local browser harness. Packaged desktops use Tauri IPC; this adapter exists
//! for development and real-backend end-to-end verification only.
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path as AxumPath, Query, Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;
use tokio_util::io::ReaderStream;

use crate::{
    domain::{MAX_BATCH, MAX_BATCH_BYTES, MAX_FILE_BYTES, OutputFormat},
    engine::ImportFile,
    error::{AppError, Result},
    runtime::AppRuntime,
};

#[derive(Clone)]
struct WebState {
    runtime: Arc<AppRuntime>,
    port: u16,
    cookie: String,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = match &self {
            Self::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::AccessDenied => StatusCode::FORBIDDEN,
            Self::Busy(_) => StatusCode::TOO_MANY_REQUESTS,
            Self::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(json!({"error":self.public()}))).into_response()
    }
}

pub fn router(runtime: Arc<AppRuntime>, ui: &Path, port: u16) -> Router {
    let state = WebState {
        runtime,
        port,
        cookie: format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        ),
    };
    Router::new()
        .route("/health", get(|| async { Json(json!({"ok":true})) }))
        .route("/api/rpc", post(rpc))
        .route(
            "/api/import",
            post(upload).layer(tower::limit::ConcurrencyLimitLayer::new(1)),
        )
        .route("/api/assets/{id}/{variant}", get(asset))
        .route("/api/exports/{key}", get(download))
        .fallback_service(tower_http::services::ServeDir::new(ui))
        .with_state(state.clone())
        .layer(DefaultBodyLimit::max(
            MAX_BATCH_BYTES as usize + 1024 * 1024,
        ))
        .layer(middleware::from_fn_with_state(state, security))
}

async fn security(State(state): State<WebState>, request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    let local =
        host == format!("127.0.0.1:{}", state.port) || host == format!("localhost:{}", state.port);
    if !local {
        return (StatusCode::FORBIDDEN, "Invalid local host").into_response();
    }
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|o| o.to_str().ok());
    if origin.is_some_and(|o| o != format!("http://{host}")) {
        return (StatusCode::FORBIDDEN, "Invalid local origin").into_response();
    }
    let api = request.uri().path().starts_with("/api/");
    if api {
        let cookie = request
            .headers()
            .get(header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| {
                v.split(';')
                    .find_map(|c| c.trim().strip_prefix("tinysquosh="))
            })
            .unwrap_or("");
        if !bool::from(state.cookie.as_bytes().ct_eq(cookie.as_bytes())) {
            return (StatusCode::UNAUTHORIZED,Json(json!({"error":{"code":"UNAUTHORIZED","message":"Reload TinySquosh to reconnect to this local workspace."}}))).into_response();
        }
        if request.method() != Method::GET && origin.is_none() {
            return (
                StatusCode::FORBIDDEN,
                "A same-origin browser request is required",
            )
                .into_response();
        }
    }
    let shell =
        request.method() == Method::GET && matches!(request.uri().path(), "/" | "/index.html");
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
    headers.insert("content-security-policy",HeaderValue::from_static("default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob: data:; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'"));
    if api {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    if shell {
        let cookie = format!(
            "tinysquosh={}; Path=/; HttpOnly; SameSite=Strict",
            state.cookie
        );
        if let Ok(cookie) = HeaderValue::from_str(&cookie) {
            headers.insert(header::SET_COOKIE, cookie);
        }
    }
    response
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rpc {
    method: String,
    #[serde(default)]
    args: Value,
}
async fn rpc(State(state): State<WebState>, Json(request): Json<Rpc>) -> Result<Json<Value>> {
    Ok(Json(
        state
            .runtime
            .dispatch(&request.method, request.args)
            .await?,
    ))
}

#[derive(Deserialize)]
struct UploadQuery {
    key: String,
}
async fn upload(
    State(state): State<WebState>,
    Query(query): Query<UploadQuery>,
    mut multipart: Multipart,
) -> Result<Json<Value>> {
    let mut files = Vec::new();
    while let Some(mut field) = multipart.next_field().await.map_err(|_| {
        AppError::Invalid("Could not read the image batch. Retry the import.".into())
    })? {
        if field.name() != Some("files") {
            continue;
        }
        if files.len() >= MAX_BATCH {
            return Err(AppError::Invalid(
                "Choose at most 100 files per batch.".into(),
            ));
        }
        let name = field.file_name().unwrap_or("image").to_string();
        let mut bytes = Vec::new();
        let mut length = 0u64;
        while let Some(chunk) = field.chunk().await.map_err(|_| {
            AppError::Invalid(
                "Batch upload was interrupted or exceeds the 512 MiB limit. Try fewer files."
                    .into(),
            )
        })? {
            length += chunk.len() as u64;
            if length <= MAX_FILE_BYTES {
                bytes.extend_from_slice(&chunk);
            } else {
                bytes.clear();
            }
        }
        if length > MAX_FILE_BYTES {
            files.push(ImportFile::failed(
                name,
                length,
                "File exceeds the 32 MiB per-image limit.".into(),
            ));
        } else {
            files.push(ImportFile::new(name, bytes));
        }
    }
    let engine = state.runtime.engine.clone();
    let job = tokio::task::spawn_blocking(move || {
        engine.submit_bytes(&query.key, files, Default::default(), "browser")
    })
    .await
    .map_err(|_| AppError::Unavailable("Image import stopped. Retry the batch.".into()))??;
    Ok(Json(json!({"job":job})))
}

#[derive(Deserialize)]
struct AssetQuery {
    key: Option<String>,
}
async fn asset(
    State(state): State<WebState>,
    AxumPath((id, variant)): AxumPath<(String, String)>,
    Query(query): Query<AssetQuery>,
) -> Result<Response> {
    let path = state
        .runtime
        .engine
        .asset_path(&id, &variant, query.key.as_deref())?;
    let mime = if variant == "original" {
        state
            .runtime
            .engine
            .store
            .image(&id)?
            .source_format
            .ok_or(AppError::NotFound)?
            .mime()
    } else {
        mime_from_path(&path)
    };
    stream_file(path, mime, None).await
}

async fn download(
    State(state): State<WebState>,
    AxumPath(key): AxumPath<String>,
) -> Result<Response> {
    let export = state.runtime.engine.export_path(&key)?;
    let mime = if export.filename.ends_with(".zip") {
        "application/zip"
    } else {
        mime_from_path(&export.path)
    };
    stream_file(export.path, mime, Some(&export.filename)).await
}

fn mime_from_path(path: &Path) -> &'static str {
    match path.extension().and_then(|s| s.to_str()) {
        Some("jpg" | "jpeg") => OutputFormat::Jpeg.mime(),
        Some("png") => OutputFormat::Png.mime(),
        Some("webp") => OutputFormat::Webp.mime(),
        _ => "application/octet-stream",
    }
}

async fn stream_file(path: PathBuf, mime: &str, filename: Option<&str>) -> Result<Response> {
    let file = tokio::fs::File::open(path).await?;
    let size = file.metadata().await?.len();
    let mut response = Response::new(Body::from_stream(ReaderStream::new(file)));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(mime).map_err(|_| AppError::NotFound)?,
    );
    response.headers_mut().insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&size.to_string()).map_err(|_| AppError::NotFound)?,
    );
    if let Some(filename) = filename {
        let encoded =
            percent_encoding::utf8_percent_encode(filename, percent_encoding::NON_ALPHANUMERIC);
        let disposition =
            format!("attachment; filename=\"tinysquosh-download\"; filename*=UTF-8''{encoded}");
        response.headers_mut().insert(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_str(&disposition).map_err(|_| AppError::NotFound)?,
        );
    }
    Ok(response)
}
