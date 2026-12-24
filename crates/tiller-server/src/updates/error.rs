use axum::http::StatusCode;
use thiserror::Error;
use tiller_machine::ToolError;
use tiller_protocol::calls::updates::UpdateResponse;

use crate::{ApiError, api_error::in_full};

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("Update Refused: {0} is under way")]
    Busy(String),
    #[error(transparent)]
    PrintIsOn(Box<ApiError>),
    #[error("Updater {0} not available")]
    Unknown(String),
    #[error("No updater registered for '{0}'")]
    NothingToRefresh(String),
    #[error(
        "tillerd may not install the packages of the system: do so in a terminal, on Debian and \
         its kin with `sudo apt upgrade`"
    )]
    PackagesNotPermitted,
    #[error(
        "tiller is updated with the package it came in: it has no signed release yet that a \
         download could be checked against"
    )]
    ComesAsAPackage,
    #[error("An update of {0} was cut short and is not undone yet")]
    NotUndoneYet(String),
    #[error(
        "The Python packages of {0} changed, and where they are installed is not known: name it \
         as `virtualenv` under [repository.{0}] in tiller.toml"
    )]
    PythonUnknown(String),
    #[error("Klipper did not come back within {seconds} s")]
    KlipperStaysAway { seconds: u64 },
    #[error("There is nothing {0} could be rolled back to")]
    NoWayBack(String),
    #[error("{name} {}: {}", UpdateResponse::AS_IT_WAS_BEFORE, in_full(.why))]
    AsItWasBefore {
        name: String,
        #[source]
        why: Box<ApiError>,
    },
    #[error(
        "{name} {}: {}. It is tried again. What failed: {}",
        UpdateResponse::NOT_AS_IT_WAS_BEFORE,
        in_full(.trouble),
        in_full(.why)
    )]
    NotAsItWasBefore {
        name: String,
        #[source]
        why: Box<ApiError>,
        trouble: Box<ApiError>,
    },
    #[error("{name} {}: {}", UpdateResponse::RECOVERED_IN_PART, in_full(.why))]
    RecoveredInPart {
        name: String,
        #[source]
        why: Box<ApiError>,
    },
    #[error("{}", in_full(.0))]
    Tool(#[from] ToolError),
}

impl UpdateError {
    pub(crate) fn status(&self) -> StatusCode {
        match self {
            Self::Busy(_) | Self::PrintIsOn(_) => StatusCode::SERVICE_UNAVAILABLE,
            Self::Unknown(_) => StatusCode::NOT_FOUND,
            Self::PackagesNotPermitted => StatusCode::FORBIDDEN,
            Self::ComesAsAPackage => StatusCode::NOT_IMPLEMENTED,

            Self::NothingToRefresh(_)
            | Self::NotUndoneYet(_)
            | Self::PythonUnknown(_)
            | Self::NoWayBack(_)
            | Self::Tool(_) => StatusCode::BAD_REQUEST,

            Self::KlipperStaysAway { .. }
            | Self::AsItWasBefore { .. }
            | Self::NotAsItWasBefore { .. }
            | Self::RecoveredInPart { .. } => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl From<ToolError> for ApiError {
    fn from(error: ToolError) -> Self {
        Self::Update(error.into())
    }
}
