use std::{io, path::PathBuf, process::ExitStatus};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum XtaskError {
    #[error("usage: cargo xtask check | web [debug] | install-ios [IPA] | comments [FILE]...")]
    CommandMissing,
    #[error("unknown command {0:?}, there are `check`, `web`, `install-ios` and `comments`")]
    UnknownCommand(String),
    #[error("the web app is built as it ships, or with `debug`, not as {0:?}")]
    UnknownBuild(String),
    #[error("could not read {}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("could not write {}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("could not list {}", path.display())]
    ListDirectory {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("could not start `{command}`")]
    Start {
        command: String,
        #[source]
        source: io::Error,
    },
    #[error("`{command}` failed: {status}")]
    Failed { command: String, status: ExitStatus },
    #[error("{0} comments were found")]
    Comments(usize),
}
