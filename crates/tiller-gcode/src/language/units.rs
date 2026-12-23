use std::borrow::Cow;

const SIGNIFICANT_DECIMALS: usize = 5;
const SHORTENED_DECIMALS: usize = 2;
const MILLISECONDS: f64 = 1000.0;
const SECONDS_IN_A_MINUTE: f64 = 60.0;
const FULL_FAN: f64 = 255.0;
const PERCENT: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Millimetres,
    MillimetresOfFilament,
    MillimetresPerMinute,
    MillimetresPerSecond,
    MillimetresPerSecondSquared,
    Celsius,
    Target,
    Milliseconds,
    Seconds,
    Percent,
    Of255,
    OfOne,
    Degrees,
    Hertz,
    Amperes,
    Ohms,
    Grams,
    Bytes,
    Number,
    Count,
    Switch,
    Given,
    Text,
}

impl Unit {
    pub fn is_a_number(self) -> bool {
        !matches!(self, Self::Text | Self::Given)
    }

    pub fn is_whole(self) -> bool {
        matches!(self, Self::Count | Self::Switch | Self::Bytes)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Millimetres | Self::MillimetresOfFilament => "mm",
            Self::MillimetresPerMinute => "mm a minute",
            Self::MillimetresPerSecond => "mm a second",
            Self::MillimetresPerSecondSquared => "mm/s²",
            Self::Celsius | Self::Target => "°C",
            Self::Milliseconds => "ms",
            Self::Seconds => "s",
            Self::Percent => "%",
            Self::Of255 => "0 to 255",
            Self::OfOne => "0 to 1",
            Self::Degrees => "°",
            Self::Hertz => "Hz",
            Self::Amperes => "A",
            Self::Ohms => "Ω",
            Self::Grams => "g",
            Self::Bytes => "bytes",
            Self::Switch => "0 or 1",
            Self::Number | Self::Count | Self::Given | Self::Text => "",
        }
    }

    pub fn accepts(self, value: &str) -> bool {
        if !self.is_a_number() {
            return true;
        }

        if self.is_whole() {
            return whole(value).is_some();
        }

        number(value).is_some()
    }

    pub fn in_words(self, value: &str) -> String {
        if self == Self::Given {
            return String::new();
        }

        let Some(number) = number(value).filter(|number| number.is_finite()) else {
            return value.to_owned();
        };

        match self {
            Self::Target if number <= 0.0 => "off".to_owned(),
            Self::Milliseconds => with_label(number / MILLISECONDS, Self::Seconds),

            Self::MillimetresPerMinute => with_label(
                rounded(number / SECONDS_IN_A_MINUTE),
                Self::MillimetresPerSecond,
            ),

            Self::Of255 => with_label(
                (number / FULL_FAN * PERCENT).min(PERCENT).round(),
                Self::Percent,
            ),

            Self::OfOne => with_label(rounded(number * PERCENT), Self::Percent),
            Self::Text | Self::Given => value.to_owned(),

            Self::Switch => match whole(value) {
                Some(0) => "off".to_owned(),
                Some(1) => "on".to_owned(),
                _ => plain(number),
            },

            Self::Number | Self::Count => plain(number),
            _ => with_label(number, self),
        }
    }
}

fn with_label(number: f64, unit: Unit) -> String {
    let gap = if matches!(unit, Unit::Percent | Unit::Degrees) {
        ""
    } else {
        " "
    };

    format!("{}{gap}{}", plain(number), unit.label())
}

fn rounded(number: f64) -> f64 {
    let shown = format!("{number:.SHORTENED_DECIMALS$}");

    shown.parse().unwrap_or(number)
}

pub fn plain(number: f64) -> String {
    let shown = format!("{number:.SIGNIFICANT_DECIMALS$}");
    let short = shown.trim_end_matches('0').trim_end_matches('.');

    if short == "-0" { "0" } else { short }.to_owned()
}

pub fn number(value: &str) -> Option<f64> {
    without_separators(value).parse().ok()
}

fn whole(value: &str) -> Option<i64> {
    without_separators(value).parse().ok()
}

fn without_separators(value: &str) -> Cow<'_, str> {
    let value = value.trim();

    if value.contains('_') {
        Cow::Owned(value.replace('_', ""))
    } else {
        Cow::Borrowed(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_said_the_way_people_think_of_them() {
        let said = [
            (Unit::MillimetresPerMinute, "750", "12.5 mm a second"),
            (Unit::MillimetresPerMinute, "1000", "16.67 mm a second"),
            (Unit::Millimetres, ".20", "0.2 mm"),
            (Unit::Millimetres, "-0.8000", "-0.8 mm"),
            (Unit::Target, "60.00", "60 °C"),
            (Unit::Target, "0", "off"),
            (Unit::Milliseconds, "500", "0.5 s"),
            (Unit::Of255, "127.5", "50%"),
            (Unit::Of255, "300", "100%"),
            (Unit::OfOne, "0.5", "50%"),
            (Unit::Switch, "1", "on"),
            (Unit::Text, "chamber", "chamber"),
            (Unit::Millimetres, "-0", "0 mm"),
        ];

        for (unit, value, words) in said {
            assert_eq!(unit.in_words(value), words, "{unit:?} {value}");
        }
    }

    #[test]
    fn what_klipper_cannot_read_as_a_number_is_none() {
        assert!(Unit::Millimetres.accepts("1e3"));
        assert!(Unit::Millimetres.accepts(" +.5 "));
        assert!(Unit::Text.accepts("anything"));

        for value in ["", "1..2", "=10", "1 0", "0x10"] {
            assert!(!Unit::Millimetres.accepts(value), "{value}");
        }

        assert!(!Unit::Count.accepts("5.0"));
    }
}
