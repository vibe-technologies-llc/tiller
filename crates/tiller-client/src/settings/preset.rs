use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use super::{LONGEST_NAME, SettingsDeed};
use crate::{
    Action, Degrees, Printer, Question, Session, Thermal, natural, printer::display_name,
    readable::readable,
};

const HOTTEST_KEPT: f64 = 2000.0;
const NAME: &str = "name";
const TARGETS: &str = "targets";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preset {
    pub name: String,
    pub targets: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PresetRow {
    pub id: String,
    pub name: String,
    pub words: String,
    pub spoken: String,
    pub preset: Preset,
    pub press: Action,
    pub deletion: Action,
}

impl Preset {
    pub const TITLE: &str = "Presets";
    pub const ABOUT: &str = "Temperatures set with one press on the dashboard. Kept with the \
                             printer, for every app.";

    pub fn words_for_none(session: &Session) -> String {
        match session.settings().problem() {
            _ if session.settings().is_known() => "No preset yet.",
            Some(problem) => problem,
            None => "Reading what the printer keeps.",
        }
        .to_owned()
    }

    pub(super) fn kept(id: &str, value: &Value) -> Option<Self> {
        let targets = value[TARGETS]
            .as_object()?
            .iter()
            .filter_map(|(object, target)| Some((object.clone(), believable(target.as_f64()?)?)));

        Self::of(value[NAME].as_str().unwrap_or(id), targets)
    }

    pub(super) fn of(name: &str, targets: impl IntoIterator<Item = (String, f64)>) -> Option<Self> {
        let preset = Self {
            name: readable(name, LONGEST_NAME),
            targets: targets.into_iter().collect(),
        };

        (!preset.name.is_empty() && !preset.targets.is_empty()).then_some(preset)
    }

    pub(super) fn in_words(&self, names: &[(String, String)], degrees: Degrees) -> String {
        let known = names
            .iter()
            .filter_map(|(object, name)| Some((name.clone(), *self.targets.get(object)?)));
        let unknown = self
            .targets
            .iter()
            .filter(|(object, _)| names.iter().all(|(known, _)| known != *object))
            .map(|(object, target)| (display_name(object), *target));

        known
            .chain(unknown)
            .map(|(name, target)| format!("{name} {}", degrees.target(Some(target))))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub(crate) fn question(&self, printer: &Printer) -> Option<Question> {
        if !printer.has_a_job() {
            return None;
        }

        let names = names_of(printer);
        let what = match printer.job().name() {
            "" => "A print",
            name => name,
        };

        Some(Question {
            title: format!("Set {} now?", self.name),
            consequence: format!(
                "{what} is under way, and goes on with {}.",
                self.in_words(&names, printer.units().degrees)
            ),
            yes: "Set".to_owned(),
            no: "Back".to_owned(),
            is_provisional: false,
        })
    }
}

impl PresetRow {
    pub fn change_words(&self) -> String {
        format!("Change {}", self.name)
    }

    pub fn examples() -> Vec<Self> {
        [
            ("PLA", "Extruder 210 °C, Bed 60 °C"),
            ("ABS", "Extruder 245 °C, Bed 100 °C, Chamber 60 °C"),
        ]
        .into_iter()
        .map(|(name, words)| Self {
            id: name.to_lowercase(),
            name: name.to_owned(),
            words: words.to_owned(),
            spoken: format!("Set {name}: {words}"),
            preset: Preset {
                name: name.to_owned(),
                targets: BTreeMap::new(),
            },
            press: Action::Pause,
            deletion: Action::Pause,
        })
        .collect()
    }

    pub fn all(session: &Session) -> Vec<Self> {
        let Some(kept) = session.settings().kept() else {
            return Vec::new();
        };

        let names = names_of_what_is_heated(session);
        let degrees = session.units().degrees;

        let mut rows: Vec<_> = kept
            .presets()
            .iter()
            .map(|(id, preset)| {
                let words = preset.in_words(&names, degrees);

                Self {
                    id: id.clone(),
                    name: preset.name.clone(),
                    spoken: format!("Set {}: {words}", preset.name),
                    words,
                    press: Action::Heat(preset.clone()),
                    deletion: Action::Settings(SettingsDeed::DeletePreset {
                        id: id.clone(),
                        name: preset.name.clone(),
                    }),
                    preset: preset.clone(),
                }
            })
            .collect();

        rows.sort_by(|one, other| natural::by_name(&one.name, &other.name));
        rows
    }
}

pub(super) fn believable(target: f64) -> Option<f64> {
    (0.0..=HOTTEST_KEPT).contains(&target).then_some(target)
}

pub(super) fn names_of_what_is_heated(session: &Session) -> Vec<(String, String)> {
    Thermal::all(session)
        .into_iter()
        .filter(|thermal| thermal.scale.is_some())
        .map(|thermal| (thermal.object, thermal.name))
        .collect()
}

fn names_of(printer: &Printer) -> Vec<(String, String)> {
    printer
        .heaters()
        .iter()
        .map(|heater| (heater.object.clone(), heater.name.clone()))
        .collect()
}
