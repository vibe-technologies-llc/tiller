use std::{io, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DesktopError {
    #[error("there is no page named {0:?}")]
    UnknownPage(String),

    #[error("this system names no folder for settings")]
    NoConfigFolder,
    #[error("{path} could not be read")]
    SettingsUnreadable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{path} holds something that is not tiller's settings")]
    SettingsNotUnderstood {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
    #[error(
        "{path} was written by a newer tiller: its version is {found}, this one reads up to {supported}"
    )]
    NewerSettings {
        path: PathBuf,
        found: u32,
        supported: u32,
    },
    #[error("the settings could not be put into words")]
    SettingsNotEncoded(#[from] toml::ser::Error),
    #[error("{path} could not be written")]
    SettingsNotWritten {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}
