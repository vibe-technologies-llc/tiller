use serde_json::{Map, Value, json};
use tiller_protocol::calls::timelapse::{TimelapseMode, TimelapseSettings};

use super::{
    TimelapseDeed, TimelapseReason,
    changes::with,
    choices::{LENGTHS, MODES, ParkingPlace},
    parking::{never_parked, what_parking_costs},
};
use crate::{Action, Scale, Session};

const PICTURES_A_SECOND: &str = "pictures a second";
const SECONDS: &str = "s";
const MILLIMETRES: &str = "mm";
const MILLIMETRES_A_SECOND: &str = "mm/s";

const LABELS: [(&str, &str); 28] = [
    ("enabled", "Record a time-lapse of every print"),
    ("mode", "Take a picture"),
    ("hyperlapse_cycle", "One picture every"),
    ("camera", "Camera"),
    ("variable_fps", "Length of the video"),
    ("targetlength", "Length"),
    ("output_framerate", "Speed"),
    ("parkhead", "Park the nozzle for every picture"),
    ("parkpos", "Where it goes"),
    ("park_custom_pos_x", "Place in X"),
    ("park_custom_pos_y", "Place in Y"),
    ("park_custom_pos_dz", "Lift by"),
    ("park_time", "Wait there for"),
    ("park_travel_speed", "Speed on the way"),
    ("fw_retract", "Retract as the firmware is set to"),
    ("park_retract_distance", "Pull filament back by"),
    ("park_retract_speed", "Pull back at"),
    ("park_extrude_distance", "Push filament out by"),
    ("park_extrude_speed", "Push out at"),
    ("gcode_verbose", "Tell about it in the console"),
    ("autorender", "Make the video by itself after a print"),
    ("constant_rate_factor", "Compression"),
    ("duplicatelastframe", "Hold the last picture for"),
    ("variable_fps_min", "Slowest speed"),
    ("variable_fps_max", "Fastest speed"),
    ("previewimage", "Keep a picture beside the video"),
    ("saveframes", "Keep the single pictures too"),
    ("stream_delay_compensation", "Wait for the camera for"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingChange {
    setting: &'static str,
    value: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingKnob {
    Switch(bool),
    Number {
        value: f64,
        scale: Scale,
        unit: &'static str,
    },
    Choice {
        options: Vec<String>,
        chosen: Option<usize>,
    },
    Menu {
        options: Vec<String>,
        chosen: Option<usize>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownSetting {
    pub setting: &'static str,
    pub label: &'static str,
    pub help: Option<String>,
    pub knob: SettingKnob,
    pub refused: Option<String>,
    pub(super) values: Vec<Value>,
    pub(super) is_whole: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingGroup {
    pub title: &'static str,
    pub words: Vec<String>,
    pub settings: Vec<ShownSetting>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimelapseChoices {
    pub switch: ShownSetting,
    pub first: Vec<ShownSetting>,
    pub folds: Vec<SettingGroup>,
}

struct Settings<'a> {
    session: &'a Session,
    known: &'a TimelapseSettings,
}

impl SettingChange {
    pub(super) fn label(&self) -> &'static str {
        label_of(self.setting)
    }

    pub(crate) fn over(&self, settings: &TimelapseSettings) -> TimelapseSettings {
        let changed = Map::from_iter([(self.setting.to_owned(), self.value.clone())]);

        with(settings, changed)
    }

    pub(crate) fn parts(&self) -> (&'static str, &Value) {
        (self.setting, &self.value)
    }

    pub(super) fn refused(&self, settings: &TimelapseSettings) -> Option<TimelapseReason> {
        if is_blocked(settings, self.setting) {
            return Some(TimelapseReason::SetInConfiguration);
        }

        let wanted = self.value.as_f64()?;
        let number = settings
            .numbers()
            .into_iter()
            .find(|number| number.setting == self.setting)?;

        (!(number.least..=number.most).contains(&wanted)).then(|| TimelapseReason::NotOnTheScale {
            least: number.least.to_string(),
            most: number.most.to_string(),
        })
    }

    pub(crate) fn changes_nothing(&self, settings: &TimelapseSettings) -> bool {
        self.over(settings) == *settings
    }

    pub(crate) fn into_parts(self) -> (&'static str, Value) {
        (self.setting, self.value)
    }
}

impl ShownSetting {
    pub fn new(setting: &'static str, label: &'static str, knob: SettingKnob) -> Self {
        Self {
            setting,
            label,
            help: None,
            knob,
            refused: None,
            values: Vec::new(),
            is_whole: false,
        }
    }

    pub fn is_on(&self) -> bool {
        matches!(self.knob, SettingKnob::Switch(true))
    }

    pub fn turned(&self, on: bool) -> Action {
        self.set_to(Value::Bool(on))
    }

    pub fn at(&self, value: f64) -> Action {
        #[allow(clippy::cast_possible_truncation)]
        let whole = value.round() as i64;

        self.set_to(if self.is_whole {
            json!(whole)
        } else {
            json!(value)
        })
    }

    pub fn choosing(&self, option: usize) -> Option<Action> {
        self.values
            .get(option)
            .cloned()
            .map(|value| self.set_to(value))
    }

    fn set_to(&self, value: Value) -> Action {
        TimelapseDeed::Set(SettingChange {
            setting: self.setting,
            value,
        })
        .into()
    }
}

impl TimelapseChoices {
    pub fn of(session: &Session) -> Option<Self> {
        let timelapse = session.timelapse();

        if !timelapse.is_known() {
            return None;
        }

        let settings = Settings {
            session,
            known: timelapse.settings(),
        };

        Some(Self {
            switch: settings.switch("enabled", settings.known.enabled, None),
            first: settings.what_matters(),
            folds: vec![
                settings.parking(),
                settings.of_the_video(),
                settings.of_the_camera(),
            ],
        })
    }
}

impl Settings<'_> {
    fn what_matters(&self) -> Vec<ShownSetting> {
        let by_the_clock = self.known.mode == TimelapseMode::Hyperlapse;

        let mode = self.choice(
            "mode",
            MODES.map(|(label, value)| (label.to_owned(), json!(value))).into(),
            &json!(self.known.mode),
            by_the_clock.then_some(
                "By the clock a tall part and a long layer take as much of the video as they take of \
                 the time.",
            ),
        );
        let every = by_the_clock.then(|| self.number("hyperlapse_cycle", 5.0, 0, SECONDS, None));

        let length = self.choice(
            "variable_fps",
            LENGTHS
                .map(|(label, value)| (label.to_owned(), json!(value)))
                .into(),
            &json!(self.known.variable_fps),
            None,
        );
        let how_long = if self.known.variable_fps {
            self.number("targetlength", 1.0, 0, SECONDS, None)
        } else {
            self.number("output_framerate", 5.0, 0, PICTURES_A_SECOND, None)
        };

        [
            Some(mode),
            every,
            self.camera(),
            Some(length),
            Some(ShownSetting {
                help: Some(self.how_long_it_gets()),
                ..how_long
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn camera(&self) -> Option<ShownSetting> {
        let timelapse = self.session.timelapse();
        let cameras = timelapse.cameras()?;

        let is_worth_a_choice =
            cameras.len() > 1 || (timelapse.camera().is_none() && !cameras.is_empty());

        if !is_worth_a_choice {
            return None;
        }

        let chosen = timelapse.camera().map(|camera| json!(camera.name));
        let help = chosen.is_none().then(|| {
            format!(
                "{} is not there anymore. Choose another one.",
                self.known.camera
            )
        });

        Some(ShownSetting {
            help,
            ..self.menu(
                "camera",
                cameras
                    .iter()
                    .map(|camera| (camera.name.clone(), json!(camera.name)))
                    .collect(),
                &chosen.unwrap_or(Value::Null),
            )
        })
    }

    fn how_long_it_gets(&self) -> String {
        const AN_EXAMPLE: u32 = 200;

        let layers = self
            .session
            .printer()
            .job()
            .layer
            .and_then(|layer| layer.total)
            .filter(|_| {
                self.known.mode == TimelapseMode::LayerMacro && self.session.printer().has_a_job()
            });
        let pictures = layers.unwrap_or(AN_EXAMPLE);
        let length = super::head::length_of(self.known, pictures);

        match layers {
            Some(_) => format!("The {pictures} layers of this print become a video of {length}."),
            None => format!("{pictures} pictures become a video of {length}."),
        }
    }

    fn parking(&self) -> SettingGroup {
        const TITLE: &str = "Parking the nozzle";

        let timelapse = self.session.timelapse();

        if let Some(words) = never_parked(timelapse.is_ours(), self.known.mode) {
            return SettingGroup {
                title: TITLE,
                words: vec![words.to_owned()],
                settings: Vec::new(),
            };
        }

        let is_parked = self.known.parkhead;
        let mut settings = vec![self.switch("parkhead", is_parked, None)];

        if is_parked {
            settings.push(
                self.menu(
                    "parkpos",
                    ParkingPlace::all()
                        .map(|(label, value)| (label.to_owned(), json!(value)))
                        .into(),
                    &json!(self.known.parkpos),
                ),
            );

            if ParkingPlace::is_ones_own(self.known.parkpos) {
                settings.extend([
                    self.number("park_custom_pos_x", 5.0, 1, MILLIMETRES, None),
                    self.number("park_custom_pos_y", 5.0, 1, MILLIMETRES, None),
                    self.number("park_custom_pos_dz", 0.5, 1, MILLIMETRES, None),
                ]);
            }

            settings.extend([
                self.number(
                    "park_time",
                    0.1,
                    1,
                    SECONDS,
                    Some("Longer if the nozzle is already leaving in your pictures."),
                ),
                self.number("park_travel_speed", 10.0, 0, MILLIMETRES_A_SECOND, None),
                self.switch("fw_retract", self.known.fw_retract, None),
            ]);

            if !self.known.fw_retract {
                settings.extend([
                    self.number("park_retract_distance", 0.1, 1, MILLIMETRES, None),
                    self.number("park_retract_speed", 5.0, 0, MILLIMETRES_A_SECOND, None),
                    self.number("park_extrude_distance", 0.1, 1, MILLIMETRES, None),
                    self.number("park_extrude_speed", 5.0, 0, MILLIMETRES_A_SECOND, None),
                ]);
            }

            settings.push(self.switch("gcode_verbose", self.known.gcode_verbose, None));
        }

        SettingGroup {
            title: TITLE,
            words: what_parking_costs(self.session, self.known),
            settings,
        }
    }

    fn of_the_video(&self) -> SettingGroup {
        let known = self.known;

        let mut settings = vec![
            self.switch(
                "autorender",
                known.autorender,
                (!known.autorender)
                    .then_some("Until then the pictures wait for a press on Make the video."),
            ),
            self.number(
                "constant_rate_factor",
                1.0,
                0,
                "",
                Some("23 is usual. Less looks better and takes more room, more is smaller."),
            ),
            self.number("duplicatelastframe", 5.0, 0, "pictures", None),
        ];

        if known.variable_fps {
            settings.extend([
                self.number("variable_fps_min", 5.0, 0, PICTURES_A_SECOND, None),
                self.number("variable_fps_max", 5.0, 0, PICTURES_A_SECOND, None),
            ]);
        }

        settings.extend([
            self.switch("previewimage", known.previewimage, None),
            self.switch(
                "saveframes",
                known.saveframes,
                Some("They are packed into one file, much larger than the video."),
            ),
        ]);

        SettingGroup {
            title: "The video",
            words: Vec::new(),
            settings,
        }
    }

    fn of_the_camera(&self) -> SettingGroup {
        SettingGroup {
            title: "The camera",
            words: Vec::new(),
            settings: vec![self.number(
                "stream_delay_compensation",
                0.05,
                2,
                SECONDS,
                Some("Longer if your pictures show the moment before the nozzle was parked."),
            )],
        }
    }

    fn switch(&self, setting: &'static str, is_on: bool, help: Option<&str>) -> ShownSetting {
        self.shown(setting, SettingKnob::Switch(is_on), help)
    }

    fn number(
        &self,
        setting: &'static str,
        step: f64,
        decimals: usize,
        unit: &'static str,
        help: Option<&str>,
    ) -> ShownSetting {
        let number = self
            .known
            .numbers()
            .into_iter()
            .find(|number| number.setting == setting);
        let (value, lowest, highest) = number.map_or((0.0, 0.0, 0.0), |number| {
            (number.value, number.least, number.most)
        });

        ShownSetting {
            is_whole: decimals == 0,
            ..self.shown(
                setting,
                SettingKnob::Number {
                    value,
                    scale: Scale {
                        lowest,
                        highest,
                        step,
                        decimals,
                    },
                    unit,
                },
                help,
            )
        }
    }

    fn choice(
        &self,
        setting: &'static str,
        options: Vec<(String, Value)>,
        chosen: &Value,
        help: Option<&str>,
    ) -> ShownSetting {
        let chosen = options.iter().position(|(_, value)| value == chosen);
        let (options, values) = options.into_iter().unzip();

        ShownSetting {
            values,
            ..self.shown(setting, SettingKnob::Choice { options, chosen }, help)
        }
    }

    fn menu(
        &self,
        setting: &'static str,
        options: Vec<(String, Value)>,
        chosen: &Value,
    ) -> ShownSetting {
        let chosen = options.iter().position(|(_, value)| value == chosen);
        let (options, values) = options.into_iter().unzip();

        ShownSetting {
            values,
            ..self.shown(setting, SettingKnob::Menu { options, chosen }, None)
        }
    }

    fn shown(&self, setting: &'static str, knob: SettingKnob, help: Option<&str>) -> ShownSetting {
        let refused = is_blocked(self.known, setting)
            .then(|| TimelapseReason::SetInConfiguration.to_string());

        ShownSetting {
            help: help.map(str::to_owned),
            refused,
            ..ShownSetting::new(setting, label_of(setting), knob)
        }
    }
}

fn label_of(setting: &str) -> &'static str {
    LABELS
        .into_iter()
        .find(|(known, _)| *known == setting)
        .map_or("Time-lapse", |(_, label)| label)
}

fn is_blocked(settings: &TimelapseSettings, setting: &str) -> bool {
    settings
        .blockedsettings
        .iter()
        .any(|blocked| blocked == setting)
}
