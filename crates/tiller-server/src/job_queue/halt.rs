use std::fmt::{self, Display, Formatter};

use tiller_protocol::KlippyState;
use tiller_store::Ending;

use crate::ApiError;

#[derive(Debug)]
pub enum Halt {
    Ended { file: String, how: Ending },
    KlipperLeft(KlippyState),
    KlipperNotHeard,
    EmergencyStop,
    CancelPressed,
    PausePressed,
    AnotherPrint { file: String },
    JobDeleted,
    StartedAgain,
    TransitionFailed(ApiError),
    NotSaved { file: String, error: ApiError },
    NotStarted { file: String, error: ApiError },
}

impl Display for Halt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ended { file, how } => write!(formatter, "{file} {}", words_for(*how)),

            Self::KlipperLeft(KlippyState::Shutdown) => formatter.write_str("Klipper shut down"),

            Self::KlipperLeft(KlippyState::Disconnected) => {
                formatter.write_str("the link to Klipper was lost")
            }

            Self::KlipperLeft(_) => formatter.write_str("Klipper is not ready"),
            Self::KlipperNotHeard => formatter.write_str("not all Klipper said was heard"),

            Self::EmergencyStop => formatter.write_str("the emergency stop was pressed"),
            Self::CancelPressed => formatter.write_str("the print was to be cancelled"),
            Self::PausePressed => formatter.write_str("the printer was to be paused"),

            Self::AnotherPrint { file } => write!(formatter, "{file} was started instead"),
            Self::JobDeleted => formatter.write_str("the job to be started was deleted"),

            Self::StartedAgain => formatter.write_str("tillerd started again"),

            Self::TransitionFailed(error) => {
                write!(formatter, "job_transition_gcode failed: {error}")
            }

            Self::NotSaved { file, error } => {
                write!(
                    formatter,
                    "{file} was not started, as the queue could not be saved: {error}"
                )
            }

            Self::NotStarted { file, error } => {
                write!(formatter, "{file} was not started: {error}")
            }
        }
    }
}

fn words_for(how: Ending) -> &'static str {
    match how {
        Ending::Completed => "is complete",
        Ending::Cancelled => "was cancelled",
        Ending::Error => "ended with an error",
        Ending::KlippyShutdown | Ending::KlippyDisconnect | Ending::Interrupted => "was cut off",
    }
}
