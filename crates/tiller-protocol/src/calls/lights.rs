use serde::{Deserialize, Serialize};

use crate::{
    Call,
    lights::{LightScene, Look, Rgbw, Stage, StageLooks, StageNow, StripSettings},
};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StripKind {
    Klipper,
    Wled,
    #[serde(other)]
    Unrecognised,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StripFollows {
    Nothing,
    Print,
    Person,
    Outside,
    Preview,
    #[serde(other)]
    Unrecognised,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct HeldLook {
    pub part: Option<String>,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct StripNow {
    pub strip: String,
    pub name: String,
    pub kind: StripKind,
    pub is_there: bool,
    pub leds: Option<u32>,
    pub has_white: bool,
    pub follows: StripFollows,
    pub held: Vec<HeldLook>,
    pub pixels: Vec<Rgbw>,
    pub parts_beyond_the_end: Vec<String>,
    pub trouble: Option<String>,
    pub settings: StripSettings,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct LightsStatus {
    pub now: StageNow,
    pub strips: Vec<StripNow>,
    pub looks: StageLooks,
    pub goes_out_after_minutes: u32,
    pub scenes: Vec<LightScene>,
}

macro_rules! answered_with_everything {
    ($($call:ty: $method:literal;)*) => {
        $(
            impl Call for $call {
                const METHOD: &'static str = $method;

                type Reply = LightsStatus;
            }
        )*
    };
}

answered_with_everything! {
    GetLights: "tiller.lights.status";
    SaveStrip: "tiller.lights.save_strip";
    ForgetStrip: "tiller.lights.forget_strip";
    SaveLooks: "tiller.lights.save_looks";
    SaveScene: "tiller.lights.save_scene";
    DeleteScene: "tiller.lights.delete_scene";
    ApplyScene: "tiller.lights.apply_scene";
    SetLights: "tiller.lights.set";
    ReleaseLights: "tiller.lights.release";
    PreviewLights: "tiller.lights.preview";
    EndPreview: "tiller.lights.end_preview";
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct GetLights {}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SaveStrip {
    pub strip: String,
    pub settings: StripSettings,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ForgetStrip {
    pub strip: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SaveLooks {
    pub looks: StageLooks,
    pub goes_out_after_minutes: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SaveScene {
    pub scene: LightScene,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead_of: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DeleteScene {
    pub name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ApplyScene {
    pub name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SetLights {
    pub strip: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    pub look: Look,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ReleaseLights {
    pub strip: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PreviewLights {
    pub strip: String,
    pub settings: StripSettings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looks: Option<StageLooks>,
    pub stage: Stage,
    #[serde(default)]
    pub progress: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EndPreview {
    pub strip: String,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_status_reads_as_it_is_written() {
        let written = json!({
            "now": {"stage": "printing", "progress": 0.5},
            "strips": [{
                "strip": "neopixel case",
                "name": "case",
                "kind": "klipper",
                "is_there": true,
                "leds": 2,
                "has_white": false,
                "follows": "print",
                "held": [{"part": "logo", "look": {
                    "shows": "still", "color": "#ffffff", "background": "#000000"
                }}],
                "pixels": ["#0078ff", "#000000"],
                "parts_beyond_the_end": [],
                "trouble": null,
                "settings": {
                    "is_used": true, "is_reversed": false, "brightness": 100, "parts": [{
                        "name": "logo", "first": 1, "last": 1, "is_reversed": false,
                        "brightness": 50
                    }]
                }
            }],
            "looks": StageLooks::default(),
            "goes_out_after_minutes": 10,
            "scenes": []
        });

        let read: LightsStatus = serde_json::from_value(written.clone()).unwrap();

        assert_eq!(serde_json::to_value(read).unwrap(), written);
    }
}
