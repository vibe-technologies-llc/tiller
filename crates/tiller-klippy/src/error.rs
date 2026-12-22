use std::{error::Error, io, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum KlippyError {
    #[error("could not connect to klippy at {}", path.display())]
    Connect {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("Klippy Host not connected")]
    Disconnected,
    #[error("Klippy Disconnected")]
    HungUp,
    #[error("could not read from klippy")]
    Read(#[source] io::Error),
    #[error("could not write to klippy")]
    Write(#[source] io::Error),
    #[error("{message}")]
    Refused { message: String },
    #[error("a message from klippy is longer than {limit} bytes")]
    MessageTooLong { limit: usize },
    #[error("a message from klippy is not json")]
    Malformed(#[from] serde_json::Error),
    #[error("{limit} calls are already waiting to be sent to klippy")]
    TooManyCalls { limit: usize },
    #[error("{count} messages from klippy came faster than they were read and were lost")]
    Missed { count: u64 },
    #[error("the remote method {name} is already registered")]
    RemoteMethodTaken { name: String },
}

impl KlippyError {
    pub(crate) fn with_causes(&self) -> String {
        let mut text = self.to_string();
        let mut cause = self.source();

        while let Some(error) = cause {
            text.push_str(": ");
            text.push_str(&error.to_string());
            cause = error.source();
        }

        text
    }
}
