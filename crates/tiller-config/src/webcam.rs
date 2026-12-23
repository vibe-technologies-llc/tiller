use serde::{Deserialize, Serialize};
use tiller_protocol::calls::webcams::{
    AspectRatio, DEFAULT_ICON, DEFAULT_LOCATION, DEFAULT_SERVICE, DEFAULT_TARGET_FPS,
    DEFAULT_TARGET_FPS_IDLE, Rotation,
};

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WebcamSection {
    pub stream_url: String,
    #[serde(default)]
    pub snapshot_url: String,
    #[serde(default = "location")]
    pub location: String,
    #[serde(default = "service")]
    pub service: String,
    #[serde(default = "enabled")]
    pub enabled: bool,
    #[serde(default = "icon")]
    pub icon: String,
    #[serde(default = "target_fps")]
    pub target_fps: u32,
    #[serde(default = "target_fps_idle")]
    pub target_fps_idle: u32,
    #[serde(default)]
    pub flip_horizontal: bool,
    #[serde(default)]
    pub flip_vertical: bool,
    #[serde(default)]
    pub rotation: Rotation,
    #[serde(default)]
    pub aspect_ratio: AspectRatio,
}

fn location() -> String {
    DEFAULT_LOCATION.to_owned()
}

fn service() -> String {
    DEFAULT_SERVICE.to_owned()
}

fn enabled() -> bool {
    true
}

fn icon() -> String {
    DEFAULT_ICON.to_owned()
}

fn target_fps() -> u32 {
    DEFAULT_TARGET_FPS
}

fn target_fps_idle() -> u32 {
    DEFAULT_TARGET_FPS_IDLE
}
