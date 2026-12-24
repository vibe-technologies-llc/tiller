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
    #[error("could not read the macros in {}", path.display())]
    Include {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("could not find the configuration {}", path.display())]
    Config {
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
    #[error("only [gcode_macro] can be included, not [{section}]")]
    NotAMacro { section: String },
    #[error("\"{line}\" stands before the first section")]
    OptionOutsideASection { line: String },
    #[error("\"{line}\" is an option without a value")]
    OptionWithoutAValue { line: String },
    #[error("the variable {variable} is {value}, which is no literal")]
    VariableNotALiteral { variable: String, value: String },
    #[error("could not wait for ctrl-c")]
    Interrupt(#[source] io::Error),
    #[error("this is not a number")]
    NotANumber(#[from] ParseFloatError),
    #[error("\"{0}\" is not a place and a depth, as 15,15,0.2 is")]
    NotADent(String),
    #[error("a speed of {found} is not above 0 and at most {highest}")]
    SpeedOutOfRange { found: f64, highest: f64 },
}
