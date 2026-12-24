use std::ops::RangeInclusive;

use crate::Degrees;

const LONGEST: usize = 12;
const CELSIUS_SIGNS: [&str; 4] = ["°C", "C", "℃", "°c"];
const CELSIUS_WORDS: [&str; 4] = ["celsius", "degc", "deg c", "centigrade"];
const FAHRENHEIT_SIGNS: [&str; 4] = ["°F", "F", "℉", "°f"];
const FAHRENHEIT_WORDS: [&str; 3] = ["fahrenheit", "degf", "deg f"];
const BELIEVABLE: RangeInclusive<f64> = -1e12..=1e12;
const MOST_DECIMALS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Celsius,
    Fahrenheit,
    Named(String),
}

impl Unit {
    pub(crate) fn of(written: &str) -> Self {
        let written = written.trim();
        let is_one_of = |signs: &[&str], words: &[&str]| {
            signs.contains(&written) || words.iter().any(|word| word.eq_ignore_ascii_case(written))
        };

        if is_one_of(&CELSIUS_SIGNS, &CELSIUS_WORDS) {
            Self::Celsius
        } else if is_one_of(&FAHRENHEIT_SIGNS, &FAHRENHEIT_WORDS) {
            Self::Fahrenheit
        } else {
            Self::Named(harmless(written, LONGEST))
        }
    }

    pub(crate) fn is_a_temperature(&self) -> bool {
        matches!(self, Self::Celsius | Self::Fahrenheit)
    }

    pub(crate) fn celsius(&self, told: f64) -> f64 {
        match self {
            Self::Fahrenheit => Degrees::Fahrenheit.to_celsius(told),
            Self::Celsius | Self::Named(_) => told,
        }
    }
}

pub(super) fn believable(value: f64) -> Option<f64> {
    BELIEVABLE.contains(&value).then_some(value)
}

pub(super) fn decimals_of(value: f64) -> usize {
    (0..MOST_DECIMALS)
        .find(|decimals| {
            let step = 10_f64.powi(i32::try_from(*decimals).unwrap_or_default());

            ((value * step).round() / step - value).abs() < 1e-9
        })
        .unwrap_or(MOST_DECIMALS)
}

pub(super) fn harmless(text: &str, longest: usize) -> String {
    let plain: String = text
        .chars()
        .map(|character| {
            if character.is_control()
                || matches!(character, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            {
                ' '
            } else {
                character
            }
        })
        .collect();
    let plain = plain.trim();

    if plain.chars().count() <= longest {
        return plain.to_owned();
    }

    let mut cut: String = plain.chars().take(longest.saturating_sub(1)).collect();

    cut.push('…');
    cut
}
