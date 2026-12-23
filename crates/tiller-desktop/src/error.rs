use std::{io, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DesktopError {
    #[error("there is no page named {0:?}")]
    UnknownPage(String),

    #[error("this system names no folder for settings")]
    NoConfigFolder,
    #[error("{path} could not be locked, so another start would not find this window")]
    LockUnusable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("no port on this computer could be opened for another start to reach this window")]
    NotListening(#[source] io::Error),
    #[error("this system gives no random numbers")]
    NoRandomness(#[from] getrandom::Error),
    #[error("{path} could not be written, so another start would not find this window")]
    DoorNotWritten {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the tiller already open with the settings in {folder} does not answer")]
    OpenWindowSilent { folder: PathBuf },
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
