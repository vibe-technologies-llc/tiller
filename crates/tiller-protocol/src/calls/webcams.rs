mod signalling;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use thiserror::Error;

pub use self::signalling::{
    FromAStreamer, FromAViewer, Signalling, SignallingError, WebRtcSession,
};
use crate::Call;

pub const DEFAULT_LOCATION: &str = "printer";
pub const DEFAULT_ICON: &str = "mdiWebcam";
pub const DEFAULT_SERVICE: &str = "mjpegstreamer";
pub const DEFAULT_TARGET_FPS: u32 = 15;
pub const DEFAULT_TARGET_FPS_IDLE: u32 = 5;

const DEFAULT_ASPECT_RATIO: &str = "4:3";

#[derive(Debug, Error)]
pub enum WebcamFieldError {
    #[error("Invalid value for 'rotation': {0}")]
    Rotation(i64),
    #[error("Invalid value for 'aspect_ratio': {0}")]
    AspectRatio(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "i64", into = "u16")]
pub enum Rotation {
    #[default]
    Upright,
    Clockwise,
    UpsideDown,
    CounterClockwise,
}

impl TryFrom<i64> for Rotation {
    type Error = WebcamFieldError;

    fn try_from(degrees: i64) -> Result<Self, Self::Error> {
        match degrees {
            0 => Ok(Self::Upright),
            90 => Ok(Self::Clockwise),
            180 => Ok(Self::UpsideDown),
            270 => Ok(Self::CounterClockwise),
            other => Err(WebcamFieldError::Rotation(other)),
        }
    }
}

impl From<Rotation> for u16 {
    fn from(rotation: Rotation) -> Self {
        match rotation {
            Rotation::Upright => 0,
            Rotation::Clockwise => 90,
            Rotation::UpsideDown => 180,
            Rotation::CounterClockwise => 270,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct AspectRatio(String);

impl AspectRatio {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for AspectRatio {
    fn default() -> Self {
        Self(DEFAULT_ASPECT_RATIO.to_owned())
    }
}

impl TryFrom<String> for AspectRatio {
    type Error = WebcamFieldError;

    fn try_from(ratio: String) -> Result<Self, Self::Error> {
        let is_count = |side: &str| !side.is_empty() && side.bytes().all(|b| b.is_ascii_digit());

        match ratio.split_once(':') {
            Some((width, height)) if is_count(width) && is_count(height) => Ok(Self(ratio)),
            _ => Err(WebcamFieldError::AspectRatio(ratio)),
        }
    }
}

impl From<AspectRatio> for String {
    fn from(ratio: AspectRatio) -> Self {
        ratio.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WebcamSource {
    Config,
    Database,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Webcam {
    pub name: String,
    pub location: String,
    pub service: String,
    pub enabled: bool,
    pub icon: String,
    pub target_fps: u32,
    pub target_fps_idle: u32,
    pub stream_url: String,
    pub snapshot_url: String,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
    pub rotation: Rotation,
    pub aspect_ratio: AspectRatio,
    #[serde(default)]
    pub extra_data: Map<String, Value>,
    pub source: WebcamSource,
    pub uid: String,
}

impl Webcam {
    pub fn new(name: String, stream_url: String, source: WebcamSource, uid: String) -> Self {
        Self {
            name,
            location: DEFAULT_LOCATION.to_owned(),
            service: DEFAULT_SERVICE.to_owned(),
            enabled: true,
            icon: DEFAULT_ICON.to_owned(),
            target_fps: DEFAULT_TARGET_FPS,
            target_fps_idle: DEFAULT_TARGET_FPS_IDLE,
            stream_url,
            snapshot_url: String::new(),
            flip_horizontal: false,
            flip_vertical: false,
            rotation: Rotation::default(),
            aspect_ratio: AspectRatio::default(),
            extra_data: Map::new(),
            source,
            uid,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct ListWebcams {}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct WebcamList {
    pub webcams: Vec<Webcam>,
}

impl Call for ListWebcams {
    const METHOD: &'static str = "server.webcams.list";

    type Reply = WebcamList;
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct WebcamItem {
    pub webcam: Webcam,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct GetWebcam {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Call for GetWebcam {
    const METHOD: &'static str = "server.webcams.get_item";

    type Reply = WebcamItem;
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct PostWebcam {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_fps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_fps_idle: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flip_horizontal: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flip_vertical: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<Rotation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect_ratio: Option<AspectRatio>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extra_data: Option<Map<String, Value>>,
}

impl Call for PostWebcam {
    const METHOD: &'static str = "server.webcams.post_item";

    type Reply = WebcamItem;
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct DeleteWebcam {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl Call for DeleteWebcam {
    const METHOD: &'static str = "server.webcams.delete_item";

    type Reply = WebcamItem;
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct TestWebcam {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct WebcamTest {
    pub name: String,
    pub snapshot_reachable: bool,
    pub snapshot_url: String,
    pub stream_url: String,
}

impl Call for TestWebcam {
    const METHOD: &'static str = "server.webcams.test";

    type Reply = WebcamTest;
}
