use std::{error::Error as StdError, io, path::PathBuf};

use thiserror::Error;
use tiller_link::LinkError;
use tiller_tray::TrayError;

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
    #[error("printers on this network cannot be looked for")]
    CannotLookForPrinters(#[source] mdns_sd::Error),
    #[error("the printer's new address could not be asked who is there")]
    NewAddressNotReached(#[source] LinkError),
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
    #[error("the tray or the notifications of this desktop could not be used")]
    NoTray(#[source] TrayError),
    #[error("the assistant that started this could not be read or answered")]
    AssistantCutOff(#[source] io::Error),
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

    #[cfg(target_os = "linux")]
    #[error("this system names no folder for startup entries")]
    NoAutostartFolder,
    #[cfg(target_os = "linux")]
    #[error("the path of tiller could not be found")]
    NoProgramPath(#[source] io::Error),
    #[cfg(target_os = "linux")]
    #[error("the path of tiller is not valid UTF-8, so a startup entry cannot name it")]
    ProgramPathNotUtf8,
    #[cfg(target_os = "linux")]
    #[error("the path of tiller, {path}, is not absolute, so a startup entry cannot name it")]
    ProgramPathNotAbsolute { path: PathBuf },
    #[cfg(target_os = "linux")]
    #[error("the path of tiller contains a control character, so a startup entry cannot name it")]
    ProgramPathHasControlCharacters,
    #[cfg(target_os = "linux")]
    #[error("{path} was not written by tiller, so it was left alone")]
    AutostartIsForeign { path: PathBuf },
    #[cfg(target_os = "linux")]
    #[error("{path} could not be read")]
    AutostartUnreadable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[cfg(target_os = "linux")]
    #[error("{path} could not be written")]
    AutostartNotWritten {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[cfg(target_os = "linux")]
    #[error("{path} could not be removed")]
    AutostartNotRemoved {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[cfg(any(target_os = "linux", test))]
    #[error("the system's secret store stayed locked")]
    SecretStoreStayedLocked,
    #[error("this system has no secret store tiller can use")]
    SecretStoreFailed(#[source] Box<dyn StdError + Send + Sync>),
    #[error("what the system's secret store holds for this printer is not a key")]
    KeyNotUnderstood,
    #[error("what the system's secret store holds for this printer is not a sign-in at Cloudflare")]
    PassNotUnderstood,
}

impl DesktopError {
    #[cfg_attr(not(target_os = "linux"), allow(clippy::unused_self))]
    pub fn is_foreign_autostart(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            matches!(self, Self::AutostartIsForeign { .. })
        }

        #[cfg(not(target_os = "linux"))]
        {
            false
        }
    }
}

pub fn tell(error: &DesktopError) {
    eprintln!("tiller: {error}");

    let mut cause = error.source();

    while let Some(reason) = cause {
        eprintln!("  because {reason}");
        cause = reason.source();
    }
}
