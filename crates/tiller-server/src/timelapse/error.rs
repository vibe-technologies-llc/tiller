use thiserror::Error;
use tiller_camera::CameraError;

use crate::ApiError;

#[derive(Debug, Error)]
pub enum TimelapseError {
    #[error("there is no camera to take pictures with")]
    NoCamera,
    #[error("there is no camera called \"{0}\"")]
    CameraUnknown(String),
    #[error("the camera \"{0}\" gave no picture")]
    NoPicture(String),
    #[error("a time-lapse has at most {0} frames")]
    TooManyFrames(u32),
    #[error("the frames take up {0} bytes, which is all they may")]
    TooManyBytes(u64),
    #[error("none of the frames can be read")]
    NoReadableFrame,
    #[error("no encoder for video works here")]
    NoEncoder,
    #[error("a print began, so the video is made once it is over")]
    APrintBegan,
    #[error("tillerd stopped {0} times while it made this video, so it waits to be asked for")]
    CutShortTooOften(u32),
    #[error(transparent)]
    Camera(#[from] CameraError),
    #[error(transparent)]
    Work(#[from] ApiError),
}
