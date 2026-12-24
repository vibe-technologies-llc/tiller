use thiserror::Error;
use tiller_client::WebRtcTrouble;
use tiller_link::LinkError;

use crate::errand::ErrandError;

#[derive(Debug, Error)]
pub enum PictureTrouble {
    #[error(transparent)]
    NoWay(#[from] ErrandError),
    #[error("the camera's video is of a kind that cannot be decoded")]
    UnknownVideo(#[source] LinkError),
    #[error("what the camera sends is no picture")]
    NoPicture,
    #[error("no picture came although the camera was reached")]
    NeverCame,
    #[error("the camera's thread ended without a word")]
    Vanished,
}

impl From<LinkError> for PictureTrouble {
    fn from(problem: LinkError) -> Self {
        Self::NoWay(problem.into())
    }
}

impl From<&PictureTrouble> for WebRtcTrouble {
    fn from(trouble: &PictureTrouble) -> Self {
        let why = match trouble {
            PictureTrouble::NoWay(ErrandError::Link(why)) => why,

            PictureTrouble::UnknownVideo(_) => return Self::UnknownVideo,
            PictureTrouble::NoPicture | PictureTrouble::NeverCame => return Self::NoPicture,
            PictureTrouble::Vanished => return Self::BrokenOff,

            PictureTrouble::NoWay(ErrandError::NotConnected | ErrandError::NotLetIn) => {
                return Self::Unanswered;
            }
        };

        match why {
            LinkError::NoKnownVideo(_) => Self::UnknownVideo,
            LinkError::NoWayThrough | LinkError::NoPortForVideo(_) => Self::NoWayThrough,
            LinkError::Silent => Self::NoPicture,
            LinkError::ServerLeft | LinkError::BrokenVideoConnection(_) => Self::BrokenOff,

            LinkError::SignalNotUnderstood { .. }
            | LinkError::UnfitOffer { .. }
            | LinkError::NotAPrintersServer(_)
            | LinkError::TooLarge => Self::NotUnderstood,

            LinkError::NothingThere { .. }
            | LinkError::Unauthorised(_)
            | LinkError::NothingBehindProxy(_)
            | LinkError::Redirected { .. }
            | LinkError::TurnedDown { .. } => Self::Refused,

            _ => Self::Unanswered,
        }
    }
}
