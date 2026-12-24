use serde_json::Value;
use tiller_protocol::calls::database::GetItem;

use super::{
    LONGEST_NAME, Preset, SettingsDeed,
    preset::{believable, names_of_what_is_heated},
};
use crate::{Action, Session, kept::key, readable::readable, reply::Reply};

const MOST_TAKEN: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OtherApp {
    Mainsail,
    Fluidd,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Look {
    #[default]
    NotWanted,
    Wanted,
    Asked,
}

#[derive(Clone, Debug, PartialEq)]
struct Found {
    by: OtherApp,
    name: String,
    targets: Vec<(String, f64)>,
    has_gcode: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Elsewhere {
    look: Look,
    mainsail: Vec<Found>,
    fluidd: Vec<Found>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OfferedPreset {
    pub from: &'static str,
    pub name: String,
    pub words: String,
    pub note: Option<String>,
    pub press: Action,
    preset: Preset,
}

impl OtherApp {
    pub const ALL: [Self; 2] = [Self::Mainsail, Self::Fluidd];

    pub fn call(self) -> GetItem {
        let (namespace, place): (_, &[&str]) = match self {
            Self::Mainsail => ("mainsail", &["presets", "presets"]),
            Self::Fluidd => ("fluidd", &["uiSettings", "dashboard", "tempPresets"]),
        };

        GetItem {
            namespace: namespace.to_owned(),
            key: Some(key(place)),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Mainsail => "Mainsail",
            Self::Fluidd => "Fluidd",
        }
    }

    fn read(self, kept: &Value) -> Vec<Found> {
        let presets: Vec<&Value> = match kept {
            Value::Object(by_id) => by_id.values().collect(),
            Value::Array(listed) => listed.iter().collect(),
            _ => Vec::new(),
        };

        presets
            .into_iter()
            .take(MOST_TAKEN)
            .filter_map(|preset| self.read_one(preset))
            .collect()
    }

    fn read_one(self, preset: &Value) -> Option<Found> {
        let is_used = |value: &Value| match self {
            Self::Mainsail => value["bool"].as_bool().unwrap_or(false),
            Self::Fluidd => value["active"].as_bool().unwrap_or(true),
        };
        let targets = preset["values"]
            .as_object()?
            .iter()
            .filter(|(_, value)| is_used(value))
            .filter_map(|(heater, value)| {
                Some((heater.clone(), believable(number(&value["value"])?)?))
            })
            .collect();

        Some(Found {
            by: self,
            name: readable(preset["name"].as_str()?, LONGEST_NAME),
            targets,
            has_gcode: preset["gcode"]
                .as_str()
                .is_some_and(|gcode| !gcode.trim().is_empty()),
        })
    }
}

impl Elsewhere {
    pub fn want(&mut self) {
        self.look = Look::Wanted;
    }

    pub fn asks(&mut self) -> bool {
        let asks = self.look == Look::Wanted;

        if asks {
            self.look = Look::Asked;
        }

        asks
    }

    pub fn lost(&mut self) {
        if self.look == Look::Asked {
            self.look = Look::Wanted;
        }
    }

    pub fn took(&mut self, app: OtherApp, answer: Reply<Value>) -> bool {
        let found = match answer {
            Reply::Told(kept) => app.read(&kept),
            Reply::NotServed | Reply::Failed(_) => Vec::new(),
        };
        let known = match app {
            OtherApp::Mainsail => &mut self.mainsail,
            OtherApp::Fluidd => &mut self.fluidd,
        };

        let is_new = *known != found;

        *known = found;
        is_new
    }
}

impl OfferedPreset {
    pub const TITLE: &str = "From other apps";
    pub const TAKE: &str = "Take over";
    pub const TAKE_ALL: &str = "Take all over";

    pub fn all(session: &Session) -> Vec<Self> {
        let settings = session.settings();
        let Some(kept) = settings.kept() else {
            return Vec::new();
        };

        let heated = names_of_what_is_heated(session);
        let degrees = session.units().degrees;
        let elsewhere = &settings.elsewhere;

        elsewhere
            .mainsail
            .iter()
            .chain(&elsewhere.fluidd)
            .filter_map(|found| {
                let here = |heater: &str| {
                    heated
                        .iter()
                        .map(|(object, _)| object)
                        .find(|object| {
                            *object == heater
                                || object.split_whitespace().next_back() == Some(heater)
                        })
                        .cloned()
                };
                let (known, unknown): (Vec<_>, Vec<_>) = found
                    .targets
                    .iter()
                    .map(|(heater, target)| (heater, here(heater), *target))
                    .partition(|(_, object, _)| object.is_some());
                let preset = Preset::of(
                    &found.name,
                    known
                        .into_iter()
                        .filter_map(|(_, object, target)| Some((object?, target))),
                )?;

                let was_taken_over = kept
                    .presets()
                    .values()
                    .any(|own| own.targets == preset.targets && own.name.starts_with(&preset.name));

                if was_taken_over {
                    return None;
                }

                let missing = unknown.iter().map(|(heater, ..)| heater.as_str());

                Some(Self {
                    from: found.by.name(),
                    name: preset.name.clone(),
                    words: preset.in_words(&heated, degrees),
                    note: found.what_stays_behind(&missing.collect::<Vec<_>>()),
                    press: SettingsDeed::TakeOver(vec![preset.clone()]).action(),
                    preset,
                })
            })
            .collect()
    }

    pub fn example() -> Self {
        let preset = Preset {
            name: "PETG".to_owned(),
            targets: [("extruder".to_owned(), 240.0)].into(),
        };

        Self {
            from: OtherApp::Mainsail.name(),
            name: preset.name.clone(),
            words: "Extruder 240 °C".to_owned(),
            note: Some("Its G-code stays in Mainsail.".to_owned()),
            press: SettingsDeed::TakeOver(vec![preset.clone()]).action(),
            preset,
        }
    }

    pub fn take_all(offered: &[Self]) -> Option<Action> {
        let presets: Vec<_> = offered.iter().map(|one| one.preset.clone()).collect();

        (presets.len() > 1).then(|| SettingsDeed::TakeOver(presets).action())
    }
}

impl Found {
    fn what_stays_behind(&self, missing: &[&str]) -> Option<String> {
        let gcode = self
            .has_gcode
            .then(|| format!("Its G-code stays in {}.", self.by.name()));
        let heaters = (!missing.is_empty()).then(|| {
            format!(
                "Comes without {}, which this printer has not.",
                missing.join(", ")
            )
        });

        let notes: Vec<_> = heaters.into_iter().chain(gcode).collect();

        (!notes.is_empty()).then(|| notes.join(" "))
    }
}

fn number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str()?.trim().parse().ok())
}
