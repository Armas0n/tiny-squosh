use serde::Serialize;

pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Invalid(String),
    #[error("This image or batch no longer exists.")]
    NotFound,
    #[error("{0}")]
    Conflict(String),
    #[error("Access denied. Choose an allowed folder in Settings first.")]
    AccessDenied,
    #[error("{0}")]
    Busy(String),
    #[error("{0}")]
    Unavailable(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorBody {
    pub code: &'static str,
    pub message: String,
}

impl AppError {
    pub fn public(&self) -> ErrorBody {
        let (code, message) = match self {
            Self::Invalid(s) => ("VALIDATION_ERROR", s.clone()),
            Self::NotFound => ("NOT_FOUND", self.to_string()),
            Self::Conflict(s) => ("CONFLICT", s.clone()),
            Self::AccessDenied => ("ACCESS_DENIED", self.to_string()),
            Self::Busy(s) => ("BUSY", s.clone()),
            Self::Unavailable(s) => ("UNAVAILABLE", s.clone()),
            Self::Io(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (
                "ALREADY_EXISTS",
                "A file with this name already exists. Choose another name; originals are never replaced.".into(),
            ),
            Self::Io(_) => ("STORAGE_ERROR", "Could not read or write local storage. Check disk space and file permissions, then retry.".into()),
            Self::Database(_) | Self::Json(_) => ("STORAGE_ERROR", "Could not update the local workspace. Retry or restart the application.".into()),
        };
        ErrorBody { code, message }
    }
}
