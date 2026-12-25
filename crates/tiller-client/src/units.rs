use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Misfit, Scale, format};

const FAHRENHEIT_FOR_EACH_CELSIUS: f64 = 1.8;
const FREEZING_IN_FAHRENHEIT: f64 = 32.0;
const NOUGHT: &str = "0";
const NO_MORE_THAN_ROUNDING: f64 = 1e-6;

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub struct Units {
    pub degrees: Degrees,
    pub clock: Clock,
    pub week: FirstDay,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Degrees {
    #[default]
    Celsius,
    Fahrenheit,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, Deserialize, Serialize)]
pub enum Clock {
    #[default]
    #[serde(rename = "24")]
    TwentyFourHours,
    #[serde(rename = "12")]
    TwelveHours,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FirstDay {
    #[default]
    Monday,
    Saturday,
    Sunday,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warmth {
    shown: f64,
    degrees: Degrees,
}

impl Degrees {
    pub const ALL: [Self; 2] = [Self::Celsius, Self::Fahrenheit];

    pub fn label(self) -> &'static str {
        self.sign()
    }

    pub fn sign(self) -> &'static str {
        match self {
            Self::Celsius => "°C",
            Self::Fahrenheit => "°F",
        }
    }

    pub fn of(self, celsius: f64) -> f64 {
        match self {
            Self::Celsius => celsius,

            Self::Fahrenheit => {
                celsius.mul_add(FAHRENHEIT_FOR_EACH_CELSIUS, FREEZING_IN_FAHRENHEIT)
            }
        }
    }

    pub fn to_celsius(self, shown: f64) -> f64 {
        match self {
            Self::Celsius => shown,
            Self::Fahrenheit => (shown - FREEZING_IN_FAHRENHEIT) / FAHRENHEIT_FOR_EACH_CELSIUS,
        }
    }

    pub fn of_a_target(self, celsius: f64) -> f64 {
        if celsius <= 0.0 {
            0.0
        } else {
            self.of(celsius)
        }
    }

    pub fn celsius_of_a_target(self, shown: f64) -> f64 {
        if shown == 0.0 {
            0.0
        } else {
            self.to_celsius(shown)
        }
    }

    pub fn temperature(self, celsius: Option<f64>) -> String {
        format::with_unit(celsius.map(|celsius| self.of(celsius)), 1, self.sign())
    }

    pub fn target(self, celsius: Option<f64>) -> String {
        match celsius {
            Some(celsius) if celsius <= 0.0 => format::OFF.to_owned(),
            celsius => format::with_unit(celsius.map(|celsius| self.of(celsius)), 0, self.sign()),
        }
    }

    pub(crate) fn read_a_target(self, text: &str, scale: Scale) -> Result<f64, Misfit> {
        if self == Self::Fahrenheit && scale.lowest <= 0.0 && text.trim() == NOUGHT {
            return Ok(0.0);
        }

        self.scale(scale)
            .read(text)
            .map(|shown| self.to_celsius(shown).clamp(scale.lowest, scale.highest))
    }

    pub fn scale(self, celsius: Scale) -> Scale {
        match self {
            Self::Celsius => celsius,

            Self::Fahrenheit => Scale {
                lowest: self.at_least(celsius.lowest),
                highest: self.at_most(celsius.highest),
                ..celsius
            },
        }
    }

    fn at_least(self, celsius: f64) -> f64 {
        match self {
            Self::Celsius => celsius,
            Self::Fahrenheit => (self.of(celsius) - NO_MORE_THAN_ROUNDING).ceil(),
        }
    }

    fn at_most(self, celsius: f64) -> f64 {
        match self {
            Self::Celsius => celsius,
            Self::Fahrenheit => (self.of(celsius) + NO_MORE_THAN_ROUNDING).floor(),
        }
    }
}

impl Clock {
    pub const ALL: [Self; 2] = [Self::TwentyFourHours, Self::TwelveHours];

    pub fn label(self) -> &'static str {
        match self {
            Self::TwentyFourHours => "24 hours",
            Self::TwelveHours => "12 hours",
        }
    }

    pub(crate) fn time(self, minutes_since_midnight: i64, seconds: Option<u64>) -> String {
        let (hour, minute) = (minutes_since_midnight / 60, minutes_since_midnight % 60);
        let seconds = seconds.map_or_default(|seconds| format!(":{seconds:02}"));

        match self {
            Self::TwentyFourHours => format!("{hour:02}:{minute:02}{seconds}"),

            Self::TwelveHours => {
                let half = if hour < 12 { "am" } else { "pm" };

                format!("{}:{minute:02}{seconds} {half}", (hour + 11) % 12 + 1)
            }
        }
    }
}

impl FirstDay {
    pub const ALL: [Self; 3] = [Self::Monday, Self::Saturday, Self::Sunday];

    pub fn label(self) -> &'static str {
        match self {
            Self::Monday => "Monday",
            Self::Saturday => "Saturday",
            Self::Sunday => "Sunday",
        }
    }

    pub(crate) fn days_after_monday(self) -> i64 {
        match self {
            Self::Monday => 0,
            Self::Saturday => 5,
            Self::Sunday => 6,
        }
    }
}

impl Warmth {
    pub(crate) fn at_least(celsius: f64, degrees: Degrees) -> Self {
        Self {
            shown: degrees.at_least(celsius),
            degrees,
        }
    }

    pub(crate) fn at_most(celsius: f64, degrees: Degrees) -> Self {
        Self {
            shown: degrees.at_most(celsius),
            degrees,
        }
    }
}

impl fmt::Display for Warmth {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&format::with_unit(Some(self.shown), 0, self.degrees.sign()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEATER: Scale = Scale {
        lowest: 0.0,
        highest: 281.0,
        step: 1.0,
        decimals: 0,
    };

    #[test]
    fn a_temperature_reads_in_the_unit_that_was_chosen_and_off_is_off_in_both() {
        let shown = |degrees: Degrees| {
            [
                degrees.temperature(Some(214.96)),
                degrees.temperature(None),
                degrees.target(Some(210.0)),
                degrees.target(Some(0.0)),
            ]
        };

        assert_eq!(shown(Degrees::Celsius), ["215.0 °C", "–", "210 °C", "off"]);
        assert_eq!(
            shown(Degrees::Fahrenheit),
            ["418.9 °F", "–", "410 °F", "off"]
        );
        assert!((Degrees::Fahrenheit.to_celsius(410.0) - 210.0).abs() < 1e-9);
    }

    #[test]
    fn a_limit_told_in_fahrenheit_is_one_the_printer_takes() {
        let scale = Degrees::Fahrenheit.scale(HEATER);

        assert_eq!(scale.show(scale.highest), "537");
        assert_eq!(scale.show(scale.lowest), "32");
        assert!(Degrees::Fahrenheit.to_celsius(scale.highest) <= HEATER.highest);
        assert_eq!(Degrees::Celsius.scale(HEATER), HEATER);

        assert_eq!(
            Warmth::at_most(281.0, Degrees::Fahrenheit).to_string(),
            "537 °F"
        );
        assert_eq!(
            Warmth::at_least(170.5, Degrees::Fahrenheit).to_string(),
            "339 °F"
        );
        assert_eq!(
            Warmth::at_most(281.0, Degrees::Celsius).to_string(),
            "281 °C"
        );
    }

    #[test]
    fn noon_and_midnight_are_twelve_on_a_clock_of_twelve_hours() {
        let shown = |hour: i64| Clock::TwelveHours.time(hour * 60 + 5, None);

        assert_eq!(shown(0), "12:05 am");
        assert_eq!(shown(1), "1:05 am");
        assert_eq!(shown(12), "12:05 pm");
        assert_eq!(shown(23), "11:05 pm");
        assert_eq!(Clock::TwelveHours.time(13 * 60, Some(7)), "1:00:07 pm");
        assert_eq!(Clock::TwentyFourHours.time(425, Some(7)), "07:05:07");
    }
}
