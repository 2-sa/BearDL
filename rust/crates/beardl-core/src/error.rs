use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("Invalid media URL: {0}")]
    InvalidUrl(String),

    #[error("Executable '{tool}' was not found at '{path}'")]
    ExecutableNotFound { tool: String, path: String },

    #[error("Media discovery failed (exit code: {exit_code:?}): {stderr}")]
    DiscoveryFailed {
        exit_code: Option<i32>,
        stderr: String,
    },

    #[error("Failed to parse media output: {0}")]
    ParseError(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration error: {0}")]
    ConfigError(String),

    #[error("Database error: {0}")]
    DatabaseError(String),

    #[error("Keyring error: {0}")]
    KeyringError(String),

    #[error("Network error: {0}")]
    NetworkError(String),

    #[error("Operation cancelled")]
    Cancelled,
}

impl From<rusqlite::Error> for CoreError {
    fn from(err: rusqlite::Error) -> Self {
        Self::DatabaseError(err.to_string())
    }
}
