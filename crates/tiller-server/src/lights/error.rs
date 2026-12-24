use hyper::StatusCode;
use thiserror::Error;
use tiller_protocol::lights::LightsError;

use crate::{WayOutError, api_error::in_full};

#[derive(Debug, Error)]
pub enum LightTrouble {
    #[error(transparent)]
    Unreached(#[from] WayOutError),
    #[error("it answered {0}")]
    Answered(StatusCode),
    #[error("its answer is not that of a WLED")]
    Unreadable,
}

#[derive(Debug, Error)]
pub enum StripError {
    #[error("there is no strip of lights {0}")]
    Unknown(String),
    #[error("the lights of {0} are not turned on in tiller")]
    NotUsed(String),
    #[error("{strip} has no part named \"{part}\"")]
    PartUnknown { strip: String, part: String },
    #[error("there is no scene named \"{0}\"")]
    SceneUnknown(String),
    #[error("there is a scene named \"{0}\" already")]
    SceneNameTaken(String),
    #[error(transparent)]
    Unfit(#[from] LightsError),
    #[error("No valid strip named {0}")]
    WledUnknown(String),
    #[error("Invalid requested action '{0}'")]
    UnknownAction(String),
    #[error("No arguments provided")]
    NothingNamed,
    #[error("a strip of {leds} lights has no light {index}")]
    NoSuchLight { index: i64, leds: u32 },
    #[error("WLED: Error {}", in_full(.0))]
    Wled(#[from] LightTrouble),
}
