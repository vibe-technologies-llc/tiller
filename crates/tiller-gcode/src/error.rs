use std::io;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum GcodeError {
    #[error("the file could not be read")]
    Read(#[from] io::Error),
    #[error("metadata extraction is not built yet")]
    MetadataNotBuilt,
}
