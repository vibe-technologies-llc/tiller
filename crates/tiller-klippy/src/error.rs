use std::{io, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum KlippyError {
    #[error("could not connect to klippy at {}", path.display())]
    Connect {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("klippy is not connected")]
    Disconnected,
    #[error("klippy refused the request: {message}")]
    Refused { message: String },
    #[error("a message from klippy is longer than {limit} bytes")]
    MessageTooLong { limit: usize },
    #[error("a message from klippy is not json")]
    Malformed(#[from] serde_json::Error),
}
