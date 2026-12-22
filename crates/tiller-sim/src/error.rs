use std::{io, num::ParseFloatError, path::PathBuf};

use thiserror::Error;
use tokio::runtime::TryCurrentError;

#[derive(Debug, Error)]
pub enum SimError {
    #[error("could not listen on {}", path.display())]
    Listen {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("something already answers on {}", path.display())]
    SocketInUse { path: PathBuf },
    #[error("could not find the G-code folder {}", path.display())]
    Gcodes {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("a simulator needs a tokio runtime around it")]
    NoRuntime(#[from] TryCurrentError),
    #[error("could not start the tokio runtime")]
    Runtime(#[source] io::Error),
    #[error("no client registered the remote method {method}")]
    RemoteMethodNotRegistered { method: String },
    #[error("could not wait for ctrl-c")]
    Interrupt(#[source] io::Error),
    #[error("the speed is not a number")]
    SpeedNotANumber(#[from] ParseFloatError),
    #[error("a speed of {found} is not above 0 and at most {highest}")]
    SpeedOutOfRange { found: f64, highest: f64 },
}
