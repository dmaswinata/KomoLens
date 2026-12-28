//! Core error types for KomoLens Rust library.

use thiserror::Error;

/// Unified error type returned across the KomoLens Rust core.
#[derive(Error, Debug)]
pub enum Error {
    #[error("JNI error: {0}")]
    Jni(#[from] jni::errors::Error),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Image preprocessing error: {0}")]
    Image(String),

    #[error("Translation error: {0}")]
    Translation(String),

    #[error("Offline model unavailable: {0}")]
    ModelUnavailable(String),

    #[error("Model load error: {0}")]
    ModelLoad(String),

    #[error("Cache error: {0}")]
    Cache(String),

    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("Serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Operation cancelled")]
    Cancelled,
}

/// Convenience alias for fallible core operations.
pub type Result<T> = std::result::Result<T, Error>;
