use pal_core::{PersistenceError, ValidationError};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("failed to resolve project directories for pal")]
    MissingProjectDirs,
    #[error("failed to parse default asset {asset}")]
    AssetDefaultParse {
        asset: &'static str,
        #[source]
        source: serde_json::Error,
    },
    #[error("persistence failure")]
    Persistence {
        #[from]
        source: PersistenceError,
    },
    #[error("invalid settings")]
    Validation {
        #[from]
        source: ValidationError,
    },
}
