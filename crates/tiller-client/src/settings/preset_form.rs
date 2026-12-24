use std::collections::BTreeMap;

use super::{LONGEST_NAME, Preset, SettingsDeed, preset::believable};
use crate::{Action, Degrees, Scale, Session, Thermal, readable::readable};

const ANY_HEATER: Scale = Scale {
    lowest: 0.0,
    highest: 2000.0,
    step: 1.0,
    decimals: 0,
};

#[derive(Clone, Debug, PartialEq)]
pub struct PresetForm {
    id: Option<String>,
    name: String,
    fields: Vec<Field>,
    elsewhere: BTreeMap<String, f64>,
    degrees: Degrees,
    was_entered: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Field {
    object: String,
    name: String,
    scale: Scale,
    kept: Option<f64>,
    text: String,
    is_typed: bool,
}

impl PresetForm {
    pub const NEW: &str = "New preset";
    pub const ABOUT: &str = "A heater left empty stays as it is when the preset is pressed. 0 \
                             switches it off.";
    pub const NAME: &str = "Name";
    pub const NAME_EXAMPLE: &str = "Like PLA";
    pub const LEFT_ALONE: &str = "As it is";
    pub const SAVE: &str = "Save";
    pub const BACK: &str = "Back";

    pub fn new(session: &Session) -> Self {
        let printer = session.known().printer;
        let set_now = |thermal: &Thermal| {
            let of_a_heater = printer.heater(&thermal.object).map(|heater| heater.target);
            let of_a_fan = || printer.sensor(&thermal.object)?.target;

            of_a_heater.or_else(of_a_fan).filter(|target| *target > 0.0)
        };

        Self::with(session, None, String::new(), &BTreeMap::new(), set_now)
    }

    pub fn of(session: &Session, id: &str, preset: &Preset) -> Self {
        let kept = |thermal: &Thermal| preset.targets.get(&thermal.object).copied();

        Self::with(
            session,
            Some(id.to_owned()),
            preset.name.clone(),
            &preset.targets,
            kept,
        )
    }

    fn with(
        session: &Session,
        id: Option<String>,
        name: String,
        targets: &BTreeMap<String, f64>,
        target_of: impl Fn(&Thermal) -> Option<f64>,
    ) -> Self {
        let degrees = session.units().degrees;
        let fields: Vec<_> = Thermal::all(session)
            .into_iter()
            .filter_map(|thermal| {
                let kept = target_of(&thermal);

                Some(Field {
                    scale: thermal.scale?,
                    text: kept.map_or_default(|target| as_typed(target, degrees)),
                    object: thermal.object,
                    name: thermal.name,
                    kept,
                    is_typed: false,
                })
            })
            .collect();
        let elsewhere = targets
            .iter()
            .filter(|(object, _)| fields.iter().all(|field| field.object != **object))
            .map(|(object, target)| (object.clone(), *target))
            .collect();

        Self {
            id,
            name,
            fields,
            elsewhere,
            degrees,
            was_entered: false,
        }
    }

    pub fn title(&self) -> &'static str {
        if self.id.is_some() {
            "Change the preset"
        } else {
            Self::NEW
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn type_name(&mut self, name: String) {
        self.name = name;
        self.was_entered = false;
    }

    pub fn heaters(&self) -> impl ExactSizeIterator<Item = &str> {
        self.fields.iter().map(|field| field.name.as_str())
    }

    pub fn unit(&self) -> &'static str {
        self.degrees.sign()
    }

    pub fn label_of_heater(&self, index: usize) -> String {
        self.fields
            .get(index)
            .map_or_default(|field| format!("{}, {}", field.name, self.degrees.sign()))
    }

    pub fn target(&self, index: usize) -> &str {
        self.fields
            .get(index)
            .map_or("", |field| field.text.as_str())
    }

    pub fn type_target(&mut self, index: usize, text: String) {
        if let Some(field) = self.fields.get_mut(index) {
            field.text = text;
            field.is_typed = true;
            self.was_entered = false;
        }
    }

    pub fn target_problem(&self, index: usize) -> Option<String> {
        self.fields
            .get(index)
            .filter(|_| self.was_entered)?
            .read(self.degrees)
            .err()
    }

    pub fn problem(&self, session: &Session) -> Option<String> {
        if !self.was_entered || self.preset().is_none() {
            return None;
        }

        let offer = session.offer(&self.action()?);

        offer.reason().map(ToString::to_string)
    }

    pub fn enter(&mut self, session: &Session) -> Option<Action> {
        self.was_entered = true;

        self.action()
            .filter(|action| session.offer(action).is_offered())
    }

    fn action(&self) -> Option<Action> {
        let deed = SettingsDeed::KeepPreset {
            id: self.id.clone(),
            preset: self.preset()?,
        };

        Some(deed.action())
    }

    fn preset(&self) -> Option<Preset> {
        let set: Vec<_> = self
            .fields
            .iter()
            .map(|field| Some((field, field.read(self.degrees).ok()?)))
            .collect::<Option<_>>()?;
        let targets = set
            .into_iter()
            .filter_map(|(field, target)| Some((field.object.clone(), target?)))
            .chain(self.elsewhere.clone())
            .collect();

        Some(Preset {
            name: readable(&self.name, LONGEST_NAME),
            targets,
        })
    }

    pub fn why_not(session: &Session) -> Option<String> {
        if let Some(reason) = session.refuses_new_settings() {
            return Some(reason.to_string());
        }

        Thermal::all(session)
            .iter()
            .all(|thermal| thermal.scale.is_none())
            .then(|| "The printer told of no heater yet".to_owned())
    }
}

impl Field {
    fn read(&self, degrees: Degrees) -> Result<Option<f64>, String> {
        if !self.is_typed {
            return Ok(self.kept);
        }

        if self.text.trim().is_empty() {
            return Ok(None);
        }

        let scale = Scale {
            highest: self.scale.highest.min(ANY_HEATER.highest),
            ..self.scale
        };

        degrees
            .read_a_target(&self.text, scale)
            .map(believable)
            .map_err(|misfit| degrees.scale(scale).explain(misfit))
    }
}

fn as_typed(target: f64, degrees: Degrees) -> String {
    if target > 0.0 {
        ANY_HEATER.show(degrees.of(target))
    } else {
        "0".to_owned()
    }
}
