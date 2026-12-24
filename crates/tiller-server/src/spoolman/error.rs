use hyper::StatusCode;
use thiserror::Error;
use tokio_tungstenite::tungstenite;

use crate::{WayOutError, api_error::in_full};

#[derive(Debug, Error)]
pub enum SpoolmanTrouble {
    #[error(transparent)]
    Unreached(#[from] WayOutError),
    #[error("Spoolman answered {}", in_words(*status, message.as_deref()))]
    Refused {
        status: StatusCode,
        message: Option<String>,
    },
    #[error("it answered {0}, which leads elsewhere and is not followed")]
    LeadsElsewhere(StatusCode),
    #[error("its answer cannot be read")]
    Unreadable,
    #[error("its live connection did not come about")]
    NoLiveConnection(#[source] Box<tungstenite::Error>),
    #[error("its live connection did not come about within {seconds} s")]
    LiveConnectionTookTooLong { seconds: u64 },
}

impl SpoolmanTrouble {
    pub fn may_have_been_done(&self) -> bool {
        match self {
            Self::Unreached(error) => {
                error.may_have_arrived() || matches!(error, WayOutError::UnreadableAnswer { .. })
            }

            Self::Refused { status, .. } => status.is_server_error(),
            Self::Unreadable => true,

            Self::LeadsElsewhere(_)
            | Self::NoLiveConnection(_)
            | Self::LiveConnectionTookTooLong { .. } => false,
        }
    }

    pub fn status(&self) -> StatusCode {
        match self {
            Self::Refused { status, .. } if *status != StatusCode::UNAUTHORIZED => *status,
            Self::Refused { .. } | Self::LeadsElsewhere(_) => StatusCode::BAD_GATEWAY,

            Self::Unreached(_)
            | Self::Unreadable
            | Self::NoLiveConnection(_)
            | Self::LiveConnectionTookTooLong { .. } => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn for_the_client(&self) -> String {
        match self {
            Self::Refused {
                message: Some(message),
                ..
            } => message.clone(),
            Self::Refused { status, .. } => format!("HTTP {}", in_words(*status, None)),
            other => in_full(other),
        }
    }
}

fn in_words(status: StatusCode, message: Option<&str>) -> String {
    let reason = message.or(status.canonical_reason()).unwrap_or("Unknown");

    format!("{}: {reason}", status.as_u16())
}

#[derive(Debug, Error)]
pub enum SpoolmanError {
    #[error("Invalid HTTP method: {0}")]
    InvalidMethod(String),
    #[error("GET requests cannot have a body")]
    BodyOfAGet,
    #[error("Invalid path, must start with the API version, e.g. /v1")]
    InvalidPath,
    #[error("Invalid path, it has to be a plain one that leads nowhere else")]
    PathLeadsElsewhere,
    #[error("a path and its query have {0} bytes at most")]
    PathTooLong(usize),
    #[error("a request to Spoolman has {0} bytes at most")]
    BodyTooLarge(usize),
    #[error("Spoolman server not available")]
    NotAvailable,
    #[error("{}", .0.for_the_client())]
    Trouble(#[source] SpoolmanTrouble),
}

impl SpoolmanError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::InvalidMethod(_)
            | Self::BodyOfAGet
            | Self::InvalidPath
            | Self::PathLeadsElsewhere
            | Self::PathTooLong(_) => StatusCode::BAD_REQUEST,

            Self::BodyTooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
            Self::NotAvailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::Trouble(trouble) => trouble.status(),
        }
    }
}
