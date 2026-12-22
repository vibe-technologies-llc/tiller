use std::{io, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum FilesError {
    #[error("{0:?} is not a path inside a root")]
    Escapes(String),
    #[error("the {root} root is read-only")]
    ReadOnly { root: String },
    #[error("{} could not be reached", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}
