use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::domain::{EncodeSettings, ImageState, OutputFormat};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ImageRevision {
    pub image_id: String,
    pub revision: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageResult {
    pub id: String,
    pub job_id: String,
    pub ordinal: u32,
    pub original_name: String,
    pub source_bytes: u64,
    pub source_format: Option<OutputFormat>,
    pub source_width: Option<u32>,
    pub source_height: Option<u32>,
    pub output_format: Option<OutputFormat>,
    pub output_width: Option<u32>,
    pub output_height: Option<u32>,
    pub output_bytes: Option<u64>,
    pub status: ImageState,
    pub settings: EncodeSettings,
    pub revision: i64,
    pub attempts: u32,
    pub error: Option<String>,
    pub elapsed_ms: Option<u64>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(skip)]
    pub source_path: PathBuf,
    #[serde(skip)]
    pub output_path: Option<PathBuf>,
    #[serde(skip)]
    pub thumbnail_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessingJob {
    pub id: String,
    pub origin: String,
    pub status: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub archived_at: Option<i64>,
    pub images: Vec<ImageResult>,
}

#[derive(Debug, Clone)]
pub struct StagedImage {
    pub id: String,
    pub name: String,
    pub bytes: u64,
    pub source_path: PathBuf,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct AppSettings {
    pub mcp_enabled: bool,
    pub mcp_port: u16,
    pub mcp_token: String,
    pub allowed_roots: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            mcp_enabled: true,
            mcp_port: 47832,
            mcp_token: format!(
                "{}{}",
                uuid::Uuid::new_v4().simple(),
                uuid::Uuid::new_v4().simple()
            ),
            allowed_roots: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResult {
    pub key: String,
    pub format: OutputFormat,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    pub elapsed_ms: u64,
    #[serde(skip)]
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub key: String,
    pub filename: String,
    pub bytes: u64,
    pub filenames: Vec<String>,
    pub excluded: usize,
    #[serde(skip)]
    pub image_ids: Vec<String>,
    #[serde(skip)]
    pub path: PathBuf,
}
