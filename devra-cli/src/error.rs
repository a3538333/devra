use thiserror::Error;

use crate::output::AuthorizationInfo;

#[derive(Debug, Error)]
pub enum DevraError {
    #[error("Plugin not found: {0}")]
    PluginNotFound(String),

    #[error("Backend not available: {0}")]
    BackendNotAvailable(String),

    #[error("Execution failed: {0}")]
    ExecutionFailed(String),

    #[error("Invalid arguments: {0}")]
    InvalidArguments(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("{message}")]
    PermissionDenied {
        message: String,
        authorization: AuthorizationInfo,
    },
}

pub type Result<T> = std::result::Result<T, DevraError>;
