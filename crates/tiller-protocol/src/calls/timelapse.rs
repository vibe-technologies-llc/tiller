mod in_text;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use thiserror::Error;

use crate::{Call, calls::webcams::Rotation};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TimelapseMode {
    #[default]
    LayerMacro,
    Hyperlapse,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ParkPosition {
    Center,
    FrontLeft,
    FrontRight,
    #[default]
    BackLeft,
    BackRight,
    Custom,
    XOnly,
    YOnly,
}

impl ParkPosition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Center => "center",
            Self::FrontLeft => "front_left",
            Self::FrontRight => "front_right",
            Self::BackLeft => "back_left",
            Self::BackRight => "back_right",
            Self::Custom => "custom",
            Self::XOnly => "x_only",
            Self::YOnly => "y_only",
        }
    }
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct TimelapseSettings {
    pub enabled: bool,
    pub mode: TimelapseMode,
    pub camera: String,
    pub snapshoturl: String,
    pub stream_delay_compensation: f64,
    pub gcode_verbose: bool,
    pub parkhead: bool,
    pub parkpos: ParkPosition,
    pub park_custom_pos_x: f64,
    pub park_custom_pos_y: f64,
    pub park_custom_pos_dz: f64,
    pub park_travel_speed: u32,
    pub park_retract_speed: u32,
    pub park_extrude_speed: u32,
    pub park_retract_distance: f64,
    pub park_extrude_distance: f64,
    pub park_time: f64,
    pub fw_retract: bool,
    pub hyperlapse_cycle: u32,
    pub autorender: bool,
    pub constant_rate_factor: u32,
    pub output_framerate: u32,
    pub pixelformat: String,
    pub time_format_code: String,
    pub extraoutputparams: String,
    pub variable_fps: bool,
    pub targetlength: u32,
    pub variable_fps_min: u32,
    pub variable_fps_max: u32,
    pub rotation: Rotation,
    pub flip_x: bool,
    pub flip_y: bool,
    pub duplicatelastframe: u32,
    pub previewimage: bool,
    pub saveframes: bool,
    pub blockedsettings: Vec<String>,
}

impl Default for TimelapseSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: TimelapseMode::LayerMacro,
            camera: String::new(),
            snapshoturl: String::new(),
            stream_delay_compensation: 0.05,
            gcode_verbose: false,
            parkhead: false,
            parkpos: ParkPosition::BackLeft,
            park_custom_pos_x: 10.0,
            park_custom_pos_y: 10.0,
            park_custom_pos_dz: 0.0,
            park_travel_speed: 100,
            park_retract_speed: 15,
            park_extrude_speed: 15,
            park_retract_distance: 1.0,
            park_extrude_distance: 1.0,
            park_time: 0.5,
            fw_retract: false,
            hyperlapse_cycle: 30,
            autorender: true,
            constant_rate_factor: 23,
            output_framerate: 30,
            pixelformat: "yuv420p".to_owned(),
            time_format_code: "%Y%m%d_%H%M".to_owned(),
            extraoutputparams: String::new(),
            variable_fps: false,
            targetlength: 10,
            variable_fps_min: 5,
            variable_fps_max: 60,
            rotation: Rotation::default(),
            flip_x: false,
            flip_y: false,
            duplicatelastframe: 5,
            previewimage: true,
            saveframes: false,
            blockedsettings: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimelapseNumber {
    pub setting: &'static str,
    pub value: f64,
    pub least: f64,
    pub most: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Error)]
#[error("Invalid value for '{setting}': {value} is not from {least} to {most}")]
pub struct TimelapseOutOfRange {
    pub setting: &'static str,
    pub value: f64,
    pub least: f64,
    pub most: f64,
}

impl TimelapseSettings {
    pub fn numbers(&self) -> [TimelapseNumber; 17] {
        [
            (
                "stream_delay_compensation",
                self.stream_delay_compensation,
                0.0,
                10.0,
            ),
            ("park_custom_pos_x", self.park_custom_pos_x, -2000.0, 2000.0),
            ("park_custom_pos_y", self.park_custom_pos_y, -2000.0, 2000.0),
            ("park_custom_pos_dz", self.park_custom_pos_dz, 0.0, 100.0),
            (
                "park_travel_speed",
                self.park_travel_speed.into(),
                1.0,
                1000.0,
            ),
            (
                "park_retract_speed",
                self.park_retract_speed.into(),
                1.0,
                200.0,
            ),
            (
                "park_extrude_speed",
                self.park_extrude_speed.into(),
                1.0,
                200.0,
            ),
            (
                "park_retract_distance",
                self.park_retract_distance,
                0.0,
                20.0,
            ),
            (
                "park_extrude_distance",
                self.park_extrude_distance,
                0.0,
                20.0,
            ),
            ("park_time", self.park_time, 0.0, 10.0),
            (
                "hyperlapse_cycle",
                self.hyperlapse_cycle.into(),
                1.0,
                3600.0,
            ),
            (
                "constant_rate_factor",
                self.constant_rate_factor.into(),
                0.0,
                51.0,
            ),
            ("output_framerate", self.output_framerate.into(), 1.0, 120.0),
            ("targetlength", self.targetlength.into(), 1.0, 3600.0),
            ("variable_fps_min", self.variable_fps_min.into(), 1.0, 120.0),
            ("variable_fps_max", self.variable_fps_max.into(), 1.0, 120.0),
            (
                "duplicatelastframe",
                self.duplicatelastframe.into(),
                0.0,
                600.0,
            ),
        ]
        .map(|(setting, value, least, most)| TimelapseNumber {
            setting,
            value,
            least,
            most,
        })
    }

    pub fn refuse_what_is_out_of_range(&self) -> Result<(), TimelapseOutOfRange> {
        let refused = self
            .numbers()
            .into_iter()
            .find(|number| !(number.least..=number.most).contains(&number.value));

        match refused {
            None => Ok(()),

            Some(TimelapseNumber {
                setting,
                value,
                least,
                most,
            }) => Err(TimelapseOutOfRange {
                setting,
                value,
                least,
                most,
            }),
        }
    }

    pub fn frame_rate_for(&self, frames: u32) -> u32 {
        if !self.variable_fps {
            return self.output_framerate;
        }

        let slowest = self.variable_fps_min;
        let fastest = self.variable_fps_max.max(slowest);

        (frames / self.targetlength.max(1)).clamp(slowest, fastest)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct LastFrame {
    pub framecount: u32,
    pub lastframefile: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum NewFrame {
    Success {
        #[serde(with = "in_text")]
        frame: u32,
        framefile: String,
    },
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct RenderedWith {
    pub framerate: u32,
    pub crf: u32,
    pub pixelformat: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct FailedRender {
    #[serde(with = "in_text")]
    pub framecount: u32,
    pub settings: RenderedWith,
    pub cmd: String,
    pub cmdresponse: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum RenderEvent {
    Started {
        #[serde(with = "in_text")]
        framecount: u32,
        settings: RenderedWith,
    },
    Running {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        progress: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        msg: Option<String>,
    },
    Success {
        #[serde(with = "in_text")]
        framecount: u32,
        filename: String,
        printfile: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        previewimage: Option<String>,
        msg: String,
    },
    Skipped {
        msg: String,
    },
    Error {
        msg: String,
        #[serde(flatten)]
        attempt: Option<FailedRender>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum TimelapseEvent {
    NewFrame(NewFrame),
    Render(RenderEvent),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Finished {
    Finished,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "action", rename = "saveframes")]
pub struct SavedFrames {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<Finished>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zipfile: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct TimelapseStatus {
    pub print: Option<String>,
    pub is_recording: bool,
    pub frames: u32,
    pub missed_frames: u32,
    pub last_frame: Option<String>,
    pub is_waiting_to_be_rendered: bool,
    pub render_progress: Option<u32>,
    pub trouble: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct GetTimelapseSettings {}

impl Call for GetTimelapseSettings {
    const METHOD: &'static str = "machine.timelapse.get_settings";
    type Reply = TimelapseSettings;
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct PostTimelapseSettings {
    pub changed: Map<String, Value>,
}

impl Call for PostTimelapseSettings {
    const METHOD: &'static str = "machine.timelapse.post_settings";
    type Reply = TimelapseSettings;
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct GetLastFrame {}

impl Call for GetLastFrame {
    const METHOD: &'static str = "machine.timelapse.lastframeinfo";
    type Reply = LastFrame;
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct RenderTimelapse {}

impl Call for RenderTimelapse {
    const METHOD: &'static str = "machine.timelapse.render";
    type Reply = TimelapseEvent;
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct SaveFrames {}

impl Call for SaveFrames {
    const METHOD: &'static str = "machine.timelapse.saveframes";
    type Reply = SavedFrames;
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct GetTimelapseStatus {}

impl Call for GetTimelapseStatus {
    const METHOD: &'static str = "tiller.timelapse.status";
    type Reply = TimelapseStatus;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_no_printer_or_encoder_can_use_is_refused_by_name() {
        let refusal_of = |change: fn(&mut TimelapseSettings)| {
            let mut settings = TimelapseSettings::default();

            change(&mut settings);

            settings
                .refuse_what_is_out_of_range()
                .map_err(|error| error.setting)
        };

        assert_eq!(refusal_of(|_| {}), Ok(()));
        assert_eq!(
            refusal_of(|settings| settings.park_time = 10.1),
            Err("park_time")
        );
        assert_eq!(
            refusal_of(|settings| settings.park_custom_pos_x = f64::NAN),
            Err("park_custom_pos_x")
        );
        assert_eq!(
            refusal_of(|settings| settings.output_framerate = 0),
            Err("output_framerate")
        );
    }

    #[test]
    fn a_video_of_a_wanted_length_keeps_to_the_slowest_and_the_fastest_rate() {
        let mut settings = TimelapseSettings::default();

        assert_eq!(settings.frame_rate_for(2000), 30);

        settings.variable_fps = true;

        assert_eq!(settings.frame_rate_for(3), 5);
        assert_eq!(settings.frame_rate_for(200), 20);
        assert_eq!(settings.frame_rate_for(100_000), 60);

        settings.variable_fps_min = 100;

        assert_eq!(settings.frame_rate_for(200), 100);
    }
}
