use std::{io, path::PathBuf};

use thiserror::Error;
use tiller_config::ConfigError;
use tiller_store::StoreError;

use crate::{WayOutError, api_error::in_full};

#[derive(Debug, Error)]
pub enum ImportError {
    #[error(
        "name a Moonraker with `--from <address>`, its configuration with `--config <moonraker.conf>`, or both"
    )]
    NothingToImport,
    #[error("the runtime could not start")]
    Runtime(#[source] io::Error),
    #[error("the configuration of tillerd was not loaded")]
    OurConfig(#[from] ConfigError),
    #[error("there is no home to keep the store in, name the data folder with `--data`")]
    NoDataFolder,
    #[error("there is no folder {}, name the one with config, gcodes and logs with `--data`", path.display())]
    DataFolderMissing { path: PathBuf },
    #[error(
        "{} belongs to somebody else, run this as the user that tillerd runs as",
        path.display()
    )]
    DataFolderOfSomebodyElse { path: PathBuf },
    #[error(
        "{} belongs to the printer whose files are in {}, but tillerd would keep them in {}: say `--data {}` before `import`",
        conf.display(),
        theirs.display(),
        ours.display(),
        theirs.display()
    )]
    ConfOfAnotherPrinter {
        conf: PathBuf,
        theirs: PathBuf,
        ours: PathBuf,
    },
    #[error(
        "tillerd is running, and its store is written by one program at a time: stop it, then import again"
    )]
    StoreInUse(#[source] StoreError),
    #[error("the store cannot be used, nothing was imported")]
    Store(#[from] StoreError),

    #[error("could not read {}", path.display())]
    FileUnreadable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is not a file", path.display())]
    NotAFile { path: PathBuf },
    #[error("{} is larger than {limit} bytes", path.display())]
    FileTooLarge { path: PathBuf, limit: u64 },
    #[error("more than {limit} files are included")]
    TooManyFiles { limit: usize },
    #[error("{} includes itself", path.display())]
    IncludesItself { path: PathBuf },
    #[error("line {line} of {} is neither a section, an option nor a comment", path.display())]
    LineNotUnderstood { path: PathBuf, line: usize },
    #[error("the configuration cannot be written")]
    Unwritable(#[from] toml::ser::Error),
    #[error("could not write {}", path.display())]
    FileNotWritten {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is there already and says something else, it is left as it is", path.display())]
    FileInTheWay { path: PathBuf },
    #[error("there are {limit} files such as {} already", path.display())]
    TooManyFilesInTheWay { path: PathBuf, limit: usize },

    #[error(
        "`--from` is the address of a Moonraker, such as `printer.local` or `http://192.168.1.20:7125`, without a login"
    )]
    UnfitAddress(#[source] ConfigError),
    #[error("{address} is a tillerd, not a Moonraker")]
    ATillerd { address: String },
    #[error("{moonraker} gives its history to nobody")]
    NoHistory { moonraker: String },
    #[error("{moonraker} did not answer {path}")]
    NoAnswer {
        moonraker: String,
        path: String,
        #[source]
        source: WayOutError,
    },
    #[error(
        "{moonraker} asks for a sign-in: say its API key with `--api-key`, or in MOONRAKER_API_KEY. {hint}"
    )]
    SignInNeeded {
        moonraker: String,
        hint: &'static str,
    },
    #[error("{moonraker} answered {path} with {status}: {words}")]
    Refused {
        moonraker: String,
        path: String,
        status: u16,
        words: String,
    },
    #[error("what {moonraker} answered to {path} is not what a Moonraker answers")]
    NotAMoonraker {
        moonraker: String,
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("{moonraker} has more than {limit} {what}, nothing was imported")]
    TooMany {
        moonraker: String,
        what: &'static str,
        limit: usize,
    },
    #[error("{moonraker} sent more than {limit} bytes, nothing was imported")]
    TooMuch { moonraker: String, limit: usize },
}

impl ImportError {
    pub(crate) fn words_for_an_app(&self) -> String {
        match self {
            Self::UnfitAddress(_) => {
                "that is not the address of a Moonraker, such as printer.local or \
                 192.168.1.20:7125"
                    .to_owned()
            }

            Self::SignInNeeded { moonraker, hint } => {
                format!("{moonraker} asks for its API key. {hint}")
            }

            told => in_full(told),
        }
    }

    pub(super) fn of_the_store(error: StoreError) -> Self {
        if error.is_open_elsewhere() {
            Self::StoreInUse(error)
        } else {
            Self::Store(error)
        }
    }
}
