use thiserror::Error;

pub type Result<T> = std::result::Result<T, SssError>;

#[derive(Debug, Error)]
pub enum SssError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Missing environment variable: {0}")]
    MissingEnv(String),
    #[error("Session directory not found. Set it in config: {0}")]
    SessionDirNotFound(String),
    #[error("Snapshot not found: {0}")]
    SnapshotNotFound(String),
    #[error("Multiple snapshots matched name: {0}")]
    SnapshotAmbiguous(String),
    #[error("Sublime is running. Close it or use --force.")]
    SublimeRunning,
    #[error("Sublime executable not found. Set sublime_exe_path in config.")]
    SublimeExeNotFound,
    #[error("Invalid config: {0}")]
    InvalidConfig(String),
}
