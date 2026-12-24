use std::collections::BTreeMap;

use serde_json::{Value, json};
use tiller_gcode::check::{Check, OwnTest, Tests};

use super::{KeptSettings, SettingsDeed};
use crate::{Action, Misfit, Scale, Session, kept::Write, readable::readable};

const LONGEST_INSTRUCTION: usize = 60;

const HEAT: Scale = Scale {
    lowest: 1.0,
    highest: 2000.0,
    step: 5.0,
    decimals: 0,
};
const SPEED: Scale = Scale {
    lowest: 1.0,
    highest: 10_000.0,
    step: 10.0,
    decimals: 0,
};
const HEIGHT: Scale = Scale {
    lowest: -10.0,
    highest: 1000.0,
    step: 0.05,
    decimals: 2,
};

#[derive(Clone, Debug, PartialEq)]
pub struct CheckRow {
    pub check: Check,
    pub title: &'static str,
    pub about: &'static str,
    pub is_on: bool,
    pub press: Action,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OwnTestRow {
    pub title: String,
    pub deletion: Action,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum OwnTestKind {
    #[default]
    NozzleAtMost,
    BedAtMost,
    SpeedAtMost,
    HeightAtLeast,
    Never,
    Always,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnTestForm {
    kind: OwnTestKind,
    text: String,
    was_entered: bool,
}

impl CheckRow {
    pub const TITLE: &str = "What is checked";
    pub const ABOUT: &str = "In the editor of every app. What is switched off is not told there.";

    pub fn all(session: &Session) -> Vec<Self> {
        let tests = session.settings().tests();

        Check::ALL
            .into_iter()
            .map(|check| {
                let is_on = tests.is_on(check);

                Self {
                    check,
                    title: check.title(),
                    about: check.summary(),
                    is_on,
                    press: SettingsDeed::SwitchCheck { check, on: !is_on }.action(),
                }
            })
            .collect()
    }
}

impl OwnTestRow {
    pub const TITLE: &str = "Tests of your own";
    pub const NONE: &str = "None yet. A test of your own tells what this printer should never do.";

    pub fn all(session: &Session) -> Vec<Self> {
        session
            .settings()
            .tests()
            .own
            .into_iter()
            .map(|test| Self {
                title: test.title(),
                deletion: SettingsDeed::DeleteTest(test).action(),
            })
            .collect()
    }
}

impl OwnTestKind {
    pub const ALL: [Self; 6] = [
        Self::NozzleAtMost,
        Self::BedAtMost,
        Self::SpeedAtMost,
        Self::HeightAtLeast,
        Self::Never,
        Self::Always,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::NozzleAtMost => "Nozzle at most",
            Self::BedAtMost => "Bed at most",
            Self::SpeedAtMost => "Speed at most",
            Self::HeightAtLeast => "Nozzle never lower than",
            Self::Never => "Never this instruction",
            Self::Always => "Always this instruction",
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Self::NozzleAtMost | Self::BedAtMost => "°C",
            Self::SpeedAtMost => "mm/s",
            Self::HeightAtLeast => "mm",
            Self::Never | Self::Always => "",
        }
    }

    pub fn example(self) -> &'static str {
        match self {
            Self::NozzleAtMost => "Like 260",
            Self::BedAtMost => "Like 100",
            Self::SpeedAtMost => "Like 300",
            Self::HeightAtLeast => "Like 0.1",
            Self::Never => "Like SAVE_CONFIG",
            Self::Always => "Like PRINT_END",
        }
    }

    fn read(self, text: &str) -> Result<OwnTest, String> {
        let number = |scale: Scale| {
            scale.read(text).map_err(|misfit| match misfit {
                Misfit::NotANumber => misfit.to_string(),
                _ => format!("{} {}", scale.explain(misfit), self.unit()),
            })
        };

        Ok(match self {
            Self::NozzleAtMost => OwnTest::NozzleAtMost(number(HEAT)?),
            Self::BedAtMost => OwnTest::BedAtMost(number(HEAT)?),
            Self::SpeedAtMost => OwnTest::SpeedAtMost(number(SPEED)?),
            Self::HeightAtLeast => OwnTest::HeightAtLeast(number(HEIGHT)?),
            Self::Never => OwnTest::Never(instruction(text)?),
            Self::Always => OwnTest::Always(instruction(text)?),
        })
    }
}

fn instruction(text: &str) -> Result<String, String> {
    let name = readable(text, LONGEST_INSTRUCTION).to_uppercase();

    if name.is_empty() {
        Err("It needs the name of an instruction".to_owned())
    } else if name.contains([' ', ';', '#', '=']) {
        Err("Only the name, without what follows it".to_owned())
    } else {
        Ok(name)
    }
}

impl OwnTestForm {
    pub const NEW: &str = "New test";
    pub const KIND: &str = "What it is about";
    pub const SAVE: &str = "Save";
    pub const BACK: &str = "Back";

    pub fn kind(&self) -> OwnTestKind {
        self.kind
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn choose(&mut self, kind: OwnTestKind) {
        self.kind = kind;
        self.was_entered = false;
    }

    pub fn type_text(&mut self, text: String) {
        self.text = text;
        self.was_entered = false;
    }

    pub fn problem(&self, session: &Session) -> Option<String> {
        if !self.was_entered {
            return None;
        }

        match self.kind.read(&self.text) {
            Err(problem) => Some(problem),

            Ok(test) => session
                .offer(&SettingsDeed::KeepTest(test).action())
                .reason()
                .map(ToString::to_string),
        }
    }

    pub fn enter(&mut self, session: &Session) -> Option<Action> {
        self.was_entered = true;

        let action = SettingsDeed::KeepTest(self.kind.read(&self.text).ok()?).action();

        session.offer(&action).is_offered().then_some(action)
    }
}

pub(super) fn id_of_a_test(test: &OwnTest) -> String {
    match test {
        OwnTest::NozzleAtMost(_) => "nozzle_at_most".to_owned(),
        OwnTest::BedAtMost(_) => "bed_at_most".to_owned(),
        OwnTest::SpeedAtMost(_) => "speed_at_most".to_owned(),
        OwnTest::HeightAtLeast(_) => "height_at_least".to_owned(),
        OwnTest::Never(name) => format!("never {}", name.to_lowercase()),
        OwnTest::Always(name) => format!("always {}", name.to_lowercase()),
    }
}

pub(super) fn switch(check: Check, on: bool) -> Option<Write> {
    let name = json!(check);
    let name = name.as_str()?;

    Some(if on {
        KeptSettings::switch_on(name)
    } else {
        KeptSettings::switch_off(name)
    })
}

pub(super) fn kept_tests(checks: &Value) -> Tests {
    let entries = |name: &str| checks[name].as_object().into_iter().flatten();

    let own: BTreeMap<_, _> = entries("own")
        .filter_map(|(id, test)| Some((id, serde_json::from_value(test.clone()).ok()?)))
        .collect();

    Tests {
        own: own.into_values().collect(),
        switched_off: entries("switched_off")
            .filter(|(_, is_off)| **is_off == json!(true))
            .filter_map(|(check, _)| serde_json::from_value(json!(check)).ok())
            .collect(),
    }
}
