use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{
    Bitrate, FrameRate, FrameSize, KeyframeDistance, NetworkCamera, PictureQuality, Threads,
    VideoQuality,
};
use crate::calls::webcams::Rotation;

const LONGEST_NAME: usize = 64;
const LONGEST_DEVICE: usize = 512;
const DEVICES: &str = "/dev/";

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum NameError {
    #[error("Invalid value for 'name': a camera needs a name")]
    Empty,
    #[error("Invalid value for 'name': it is longer than {LONGEST_NAME} characters")]
    TooLong,
    #[error("Invalid value for 'name': {0:?} has no place in a name")]
    UnfitCharacter(char),
    #[error("Invalid value for 'device': {0:?} is no device")]
    NoDevice(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct CameraName(String);

impl CameraName {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn nearest(wanted: &str) -> Self {
        let fit = wanted
            .chars()
            .filter(|sign| !sign.is_control())
            .take(LONGEST_NAME)
            .collect::<String>();

        fit.try_into().unwrap_or_else(|_| Self("Camera".to_owned()))
    }
}

impl TryFrom<String> for CameraName {
    type Error = NameError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        let name = written.trim();

        if name.is_empty() {
            return Err(NameError::Empty);
        }

        if name.chars().count() > LONGEST_NAME {
            return Err(NameError::TooLong);
        }

        match name.chars().find(|sign| sign.is_control()) {
            Some(unfit) => Err(NameError::UnfitCharacter(unfit)),
            None => Ok(Self(name.to_owned())),
        }
    }
}

impl From<CameraName> for String {
    fn from(name: CameraName) -> Self {
        name.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct DeviceName(String);

impl DeviceName {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for DeviceName {
    type Error = NameError;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        let is_one = name.len() <= LONGEST_DEVICE
            && name.starts_with(DEVICES)
            && !name.split('/').any(|part| part == "..")
            && !name.chars().any(char::is_control);

        if is_one {
            Ok(Self(name))
        } else {
            Err(NameError::NoDevice(name))
        }
    }
}

impl From<DeviceName> for String {
    fn from(name: DeviceName) -> Self {
        name.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraSource {
    Device(DeviceName),
    Network(NetworkCamera),
    RaspberryPi(u8),
    TestPicture,
}

impl CameraSource {
    #[must_use]
    pub fn without_password(&self) -> Self {
        match self {
            Self::Network(camera) => Self::Network(camera.without_password()),
            other => other.clone(),
        }
    }

    #[must_use]
    pub fn with_password_kept_from(self, before: &Self) -> Self {
        match (self, before) {
            (Self::Network(camera), Self::Network(before)) => {
                Self::Network(camera.with_password_kept_from(before))
            }

            (other, _) => other,
        }
    }

    #[must_use]
    pub fn without_a_password_nobody_gave(self) -> Self {
        match self {
            Self::Network(camera) => Self::Network(NetworkCamera {
                has_password: camera.password.is_some(),
                ..camera
            }),
            other => other,
        }
    }

    pub fn is_the_same_camera_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Device(one), Self::Device(other)) => one == other,
            (Self::RaspberryPi(one), Self::RaspberryPi(other)) => one == other,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InputFormat {
    Mjpeg,
    H264,
    Nv12,
    Yuyv,
    Uyvy,
    Yuv420,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Encoder {
    Vaapi,
    QuickSync,
    Nvenc,
    V4l2,
    X264,
    OpenH264,
}

impl Encoder {
    pub const ALL: [Self; 6] = [
        Self::Vaapi,
        Self::QuickSync,
        Self::Nvenc,
        Self::V4l2,
        Self::X264,
        Self::OpenH264,
    ];

    pub fn is_hardware(self) -> bool {
        !matches!(self, Self::X264 | Self::OpenH264)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    Fastest,
    Faster,
    Balanced,
    Better,
    Best,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Baseline,
    Main,
    High,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoRate {
    #[default]
    Automatic,
    Bitrate(Bitrate),
    Quality(VideoQuality),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ShownAs {
    #[default]
    Automatic,
    Pictures,
    Video,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct VideoSettings {
    pub encoder: Option<Encoder>,
    pub device: Option<String>,
    pub rate: VideoRate,
    pub keyframe_every: KeyframeDistance,
    pub preset: Option<Preset>,
    pub profile: Option<Profile>,
    pub threads: Option<Threads>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct CameraSettings {
    pub name: CameraName,
    #[serde(default = "yes")]
    pub enabled: bool,
    pub source: CameraSource,
    #[serde(default)]
    pub size: Option<FrameSize>,
    #[serde(default)]
    pub frame_rate: FrameRate,
    #[serde(default)]
    pub idle_frame_rate: Option<FrameRate>,
    #[serde(default)]
    pub format: Option<InputFormat>,
    #[serde(default)]
    pub shown_as: ShownAs,
    #[serde(default)]
    pub picture_quality: PictureQuality,
    #[serde(default)]
    pub video: VideoSettings,
    #[serde(default)]
    pub rotation: Rotation,
    #[serde(default)]
    pub flip_horizontal: bool,
    #[serde(default)]
    pub flip_vertical: bool,
    #[serde(default)]
    pub controls: BTreeMap<String, i32>,
}

fn yes() -> bool {
    true
}

impl CameraSettings {
    pub fn new(name: CameraName, source: CameraSource) -> Self {
        Self {
            name,
            enabled: true,
            source,
            size: None,
            frame_rate: FrameRate::default(),
            idle_frame_rate: None,
            format: None,
            shown_as: ShownAs::default(),
            picture_quality: PictureQuality::default(),
            video: VideoSettings::default(),
            rotation: Rotation::default(),
            flip_horizontal: false,
            flip_vertical: false,
            controls: BTreeMap::new(),
        }
    }
}
