use serde::{Deserialize, Serialize};

use super::{
    Bitrate, CameraSettings, CameraSource, Encoder, FrameRate, FrameSize, InputFormat,
    KeyframeDistance, PictureQuality, Preset, Profile, Range, Threads, VideoQuality,
};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct FoundCamera {
    pub source: CameraSource,
    pub name: String,
    pub used_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct CameraSize {
    pub size: FrameSize,
    pub frame_rates: Vec<f32>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct CameraFormat {
    pub format: InputFormat,
    pub description: String,
    pub sizes: Vec<CameraSize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlKind {
    Number,
    Switch,
    Choice,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ControlChoice {
    pub value: i32,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeviceControl {
    pub key: String,
    pub name: String,
    pub kind: ControlKind,
    pub lowest: i32,
    pub highest: i32,
    pub step: i32,
    pub default: i32,
    pub value: i32,
    pub choices: Vec<ControlChoice>,
    pub is_inactive: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RateKind {
    Bitrate,
    Quality,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct EncoderDevice {
    pub path: String,
    pub name: String,
    pub works: bool,
    pub why_not: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct EncoderOffer {
    pub encoder: Encoder,
    pub works: bool,
    pub why_not: Option<String>,
    pub devices: Vec<EncoderDevice>,
    pub rates: Vec<RateKind>,
    pub presets: Vec<Preset>,
    pub profiles: Vec<Profile>,
    pub has_threads: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct CameraRanges {
    pub frame_rate: Range,
    pub picture_quality: Range,
    pub video_quality: Range,
    pub bitrate: Range,
    pub keyframe_every: Range,
    pub threads: Range,
}

impl Default for CameraRanges {
    fn default() -> Self {
        Self {
            frame_rate: FrameRate::RANGE,
            picture_quality: PictureQuality::RANGE,
            video_quality: VideoQuality::RANGE,
            bitrate: Bitrate::RANGE,
            keyframe_every: KeyframeDistance::RANGE,
            threads: Threads::RANGE,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct CameraOptions {
    pub formats: Vec<CameraFormat>,
    pub controls: Vec<DeviceControl>,
    pub encoders: Vec<EncoderOffer>,
    pub automatic_encoder: Option<Encoder>,
    pub ranges: CameraRanges,
    pub defaults: CameraSettings,
    pub trouble: Option<String>,
}
