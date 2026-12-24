use std::fmt;

use tiller_protocol::lights::LightsError;

use super::words::capitalised;
use crate::Reason;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LightsReason {
    NotServed,
    NotReadYet,
    Gone,
    NotUsed,
    FollowsAlready,
    SceneGone,
    NothingOpen,
    NothingChanged,
    BeingKept,
    NowhereToPreview,
    NoPreview,
    NotAColour,
    Unfit(LightsError),
}

impl fmt::Display for LightsReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotServed => "This server does not drive strips of lights",
            Self::NotReadYet => "Still reading the lights",
            Self::Gone => "This strip is not there at the moment",
            Self::NotUsed => "Turn the strip on first",
            Self::FollowsAlready => "It follows the print already",
            Self::SceneGone => "This scene is not there any more",
            Self::NothingOpen => "Nothing is being changed",
            Self::NothingChanged => "Nothing has changed",
            Self::BeingKept => "It is being kept",
            Self::NowhereToPreview => "No strip is there to preview it on",
            Self::NoPreview => "There is no preview",
            Self::NotAColour => "A colour is not written as one yet",
            Self::Unfit(unfit) => return formatter.write_str(&capitalised(&unfit.to_string())),
        })
    }
}

impl From<LightsReason> for Reason {
    fn from(reason: LightsReason) -> Self {
        Self::Lights(reason)
    }
}
