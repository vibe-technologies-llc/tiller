use serde_json::json;

use super::kept::{CLOCK, KeptSettings, TEMPERATURE, WEEK};
use crate::{Clock, Degrees, FirstDay, kept::Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitChoice {
    Degrees(Degrees),
    Clock(Clock),
    Week(FirstDay),
}

impl UnitChoice {
    pub const TITLE: &str = "Units";
    pub const ABOUT: &str = "Kept with the printer, for every app. Klipper itself, G-code and what \
                             is checked in it stay in °C.";
    pub const DEGREES: &str = "Temperatures";
    pub const CLOCK: &str = "Time of day";
    pub const WEEK: &str = "The week begins on";

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Degrees(_) => Self::DEGREES,
            Self::Clock(_) => Self::CLOCK,
            Self::Week(_) => "First day of the week",
        }
    }

    pub(super) fn write(self) -> Write {
        let (name, value) = match self {
            Self::Degrees(degrees) => (TEMPERATURE, json!(degrees)),
            Self::Clock(clock) => (CLOCK, json!(clock)),
            Self::Week(day) => (WEEK, json!(day)),
        };

        KeptSettings::put_unit(name, value)
    }
}
