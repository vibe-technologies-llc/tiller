use thiserror::Error;
use tiller_link::LinkError;

use crate::errand::ErrandError;

#[derive(Debug, Error)]
pub enum PictureTrouble {
    #[error(transparent)]
    NoWay(#[from] ErrandError),
    #[error("the camera's video is of a kind that cannot be decoded")]
    UnknownVideo(#[source] Option<rusty_h264_decoder::DecodeError>),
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
