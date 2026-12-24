use std::io;

use thiserror::Error;
use tiller_protocol::calls::cameras::Encoder;

#[derive(Debug, Error)]
pub enum CameraError {
    #[error(
        "ffmpeg is not installed, and tillerd streams a camera with it: install the package \
         ffmpeg (ffmpeg-free on Fedora)"
    )]
    FfmpegMissing,
    #[error(
        "rpicam-vid is not installed, and a Raspberry Pi's own camera is read with it: install \
         the package rpicam-apps-lite"
    )]
    RpicamMissing,
    #[error("{program} could not be started")]
    NotStarted {
        program: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("the camera is not plugged in")]
    Unplugged,
    #[error("the camera offers no format that can be read")]
    NoFormat,
    #[error("the camera has {0} viewers already, which is all it takes")]
    TooManyViewers(usize),
    #[error("no such camera is on")]
    NotOn,
    #[error("the camera is used by \"{0}\" already")]
    SourceTaken(String),
    #[error("no picture came within {0} s")]
    NoPicture(u64),
    #[error("the camera sends nothing any more")]
    Stuck,
    #[error("{0}")]
    Ended(String),
    #[error("{0}")]
    NetworkCamera(String),
    #[error("{} does not work here: {why}", in_words(*.encoder))]
    EncoderDoesNotWork { encoder: Encoder, why: String },
    #[error("no encoder for video works here; the camera can still be watched as pictures")]
    NoEncoder,
    #[error("a picture is larger than {0} bytes")]
    PictureTooLarge(usize),
    #[error("a piece of video is larger than {0} bytes")]
    FragmentTooLarge(usize),
    #[error("the first picture of the video says nothing of its size")]
    NoSizeOfAFilm,
    #[error("ffmpeg wrote something that is no picture")]
    NoPictureStream,
    #[error("ffmpeg wrote something that is no video")]
    NoVideoStream,
    #[error("what ffmpeg wrote could not be read")]
    Unreadable(#[source] io::Error),
}

pub fn in_words(encoder: Encoder) -> &'static str {
    match encoder {
        Encoder::Vaapi => "VAAPI",
        Encoder::QuickSync => "Quick Sync",
        Encoder::Nvenc => "NVENC",
        Encoder::V4l2 => "the encoder of the board (V4L2)",
        Encoder::X264 => "x264",
        Encoder::OpenH264 => "OpenH264",
    }
}
