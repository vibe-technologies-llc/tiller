use std::{io, path::PathBuf};

use thiserror::Error;

use crate::{Deed, PowerAction, ServiceAction, ServiceKind};

#[derive(Debug, Error)]
pub enum MachineError {
    #[error("the system's D-Bus cannot be reached, so services and power cannot be managed")]
    NoServiceManager,
    #[error("the system's D-Bus cannot be reached, so services and power cannot be managed")]
    Unreachable(#[source] zbus::Error),
    #[error("systemd did not answer in time")]
    TookTooLong,
    #[error("{0} did not stop in time")]
    StillRunning(String),
    #[error("polkit does not let tillerd {deed}: {}", what_is_missing(.deed))]
    NotPermitted { deed: Deed },
    #[error("systemd did not {deed}: {reason}")]
    Refused { deed: Deed, reason: String },
    #[error("Service '{0}' not allowed")]
    NotAllowed(String),
    #[error("Service '{0}' not installed")]
    NotInstalled(String),
    #[error("Service action '{0}' not available for moonraker")]
    OwnService(ServiceAction),
    #[error("Cannot {} from within a {container} container", .action.as_moonraker_says())]
    InsideContainer {
        action: PowerAction,
        container: String,
    },
    #[error("There is no CAN interface '{0}'")]
    UnknownCanInterface(String),
    #[error("Unable to query the CAN interface '{interface}'")]
    CanBus {
        interface: String,
        #[source]
        source: io::Error,
    },
    #[error("the pin {pin} of this computer cannot be used")]
    Gpio {
        pin: String,
        #[source]
        source: io::Error,
    },
    #[error("there is no {device} in {folder}")]
    NothingNamedSo {
        folder: &'static str,
        device: String,
    },
    #[error("several in {folder} are named {device}, so name the folder of the one meant")]
    SeveralNamedSo {
        folder: &'static str,
        device: String,
    },
    #[error("{} could not be read", path.display())]
    NotMeasured {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("reading about this computer was broken off")]
    BrokenOff,
}

fn what_is_missing(deed: &Deed) -> &'static str {
    match deed {
        Deed::Service(_, service) if service.kind == ServiceKind::Named => {
            "its rule allows only what `services` under `[machine]` names in \
             /etc/tiller/tiller.toml, and only to the service tillerd@<user>"
        }

        _ => {
            "its rule, /usr/share/polkit-1/rules.d/tillerd.rules, is missing, or tillerd was not \
             started as the service tillerd@<user>"
        }
    }
}
