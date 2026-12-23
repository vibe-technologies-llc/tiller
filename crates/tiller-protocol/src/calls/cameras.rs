mod address;
mod numbers;
mod offer;
mod settings;

use serde::{Deserialize, Serialize};

pub use self::{
    address::{AddressError, CameraAddress, CameraPassword, NetworkCamera, Scheme},
    numbers::{
        Bitrate, FrameRate, FrameSize, KeyframeDistance, NumberError, PictureQuality, Range,
        Threads, VideoQuality,
    },
    offer::{
        CameraFormat, CameraOptions, CameraRanges, CameraSize, ControlChoice, ControlKind,
        DeviceControl, EncoderDevice, EncoderOffer, FoundCamera, RateKind,
    },
    settings::{
        CameraName, CameraSettings, CameraSource, DeviceName, Encoder, InputFormat, NameError,
        Preset, Profile, ShownAs, VideoRate, VideoSettings,
    },
};
use crate::Call;

pub const PICTURES_PATH: &str = "/tiller/camera/{uid}";
pub const VIDEO_PATH: &str = "/tiller/camera/{uid}/video";

pub fn stream_path(uid: &str) -> String {
    format!("{}?action=stream", PICTURES_PATH.replace("{uid}", uid))
}

pub fn snapshot_path(uid: &str) -> String {
    format!("{}?action=snapshot", PICTURES_PATH.replace("{uid}", uid))
}

pub fn video_path(uid: &str) -> String {
    VIDEO_PATH.replace("{uid}", uid)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraPhase {
    Off,
    #[default]
    Resting,
    Starting,
    Live,
    TryingAgain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Making {
    Untouched,
    Made,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct RunningCamera {
    pub format: Option<InputFormat>,
    pub size: Option<FrameSize>,
    pub frame_rate: f32,
    pub pictures: Option<Making>,
    pub video: Option<Making>,
    pub encoder: Option<Encoder>,
    pub encoder_device: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct CameraStanding {
    pub phase: CameraPhase,
    pub trouble: Option<String>,
    pub viewers: usize,
    pub is_on_trial: bool,
    pub running: Option<RunningCamera>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Camera {
    pub uid: String,
    pub is_saved: bool,
    pub settings: CameraSettings,
    pub standing: CameraStanding,
    pub best_shown_as: ShownAs,
    pub stream_url: String,
    pub snapshot_url: String,
    pub video_url: String,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct ListCameras {}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct CameraList {
    pub cameras: Vec<Camera>,
    pub found: Vec<FoundCamera>,
    pub ffmpeg: Option<String>,
    pub trouble: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct CamerasChanged {
    pub cameras: Vec<Camera>,
}

impl Call for ListCameras {
    const METHOD: &'static str = "tiller.cameras.list";

    type Reply = CameraList;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GetCameraOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<CameraSource>,
    #[serde(default)]
    pub try_encoders_again: bool,
}

impl Call for GetCameraOptions {
    const METHOD: &'static str = "tiller.cameras.options";

    type Reply = CameraOptions;
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct CameraItem {
    pub camera: Camera,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AddCamera {
    pub source: CameraSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<CameraName>,
}

impl Call for AddCamera {
    const METHOD: &'static str = "tiller.cameras.add";

    type Reply = CameraItem;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SaveCamera {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    pub settings: CameraSettings,
}

impl Call for SaveCamera {
    const METHOD: &'static str = "tiller.cameras.save";

    type Reply = CameraItem;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DeleteCamera {
    pub uid: String,
}

impl Call for DeleteCamera {
    const METHOD: &'static str = "tiller.cameras.delete";

    type Reply = CameraItem;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TryCamera {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    pub settings: CameraSettings,
}

impl Call for TryCamera {
    const METHOD: &'static str = "tiller.cameras.try";

    type Reply = CameraItem;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct EndCameraTrial {}

impl Call for EndCameraTrial {
    const METHOD: &'static str = "tiller.cameras.end_trial";

    type Reply = String;
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoNews {
    Begins { codec: String },
}
