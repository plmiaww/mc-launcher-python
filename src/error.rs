//! Structured application errors.

use anyhow::Error as AnyhowError;
use thiserror::Error;

pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("SHA1 mismatch for '{path}': expected {expected}, got {actual}")]
    Sha1Mismatch {
        path: String,
        expected: String,
        actual: String,
    },

    #[error("Minecraft version '{0}' was not found")]
    VersionNotFound(String),

    #[error("Minecraft version '{0}' is not supported by this loader")]
    UnsupportedVersion(String),

    #[error("invalid username '{0}': {1}")]
    InvalidUsername(String, &'static str),

    #[error("Java not found: {0}")]
    JavaNotFound(String),

    #[error("external program failed: {0}")]
    ExternalProgram(String),

    #[error("{0}")]
    Other(String),
}

impl From<AnyhowError> for AppError {
    fn from(err: AnyhowError) -> Self {
        AppError::Other(err.to_string())
    }
}
