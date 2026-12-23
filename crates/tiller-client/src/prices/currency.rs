use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

const LONGEST_SIGN: usize = 5;
const USUAL_DECIMALS: u8 = 2;
const MOST_DECIMALS: u8 = 3;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Currency {
    sign: String,
    #[serde(default)]
    stands_before: bool,
    #[serde(default = "usual_decimals")]
    decimals: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignMisfit {
    Missing,
    TooLong,
    HoldsDigits,
}

impl Currency {
    pub fn with_the_sign(typed: &str) -> Result<Self, SignMisfit> {
        let sign = typed.trim();

        if sign.is_empty() {
            Err(SignMisfit::Missing)
        } else if sign.chars().count() > LONGEST_SIGN {
            Err(SignMisfit::TooLong)
        } else if sign.chars().any(char::is_numeric) {
            Err(SignMisfit::HoldsDigits)
        } else {
            Ok(Self {
                sign: sign.to_owned(),
                stands_before: false,
                decimals: USUAL_DECIMALS,
            })
        }
    }

    #[must_use]
    pub fn standing_before(self, stands_before: bool) -> Self {
        Self {
            stands_before,
            ..self
        }
    }

    #[must_use]
    pub fn in_whole_units(self, is_whole: bool) -> Self {
        let decimals = match (is_whole, self.decimals) {
            (true, _) => 0,
            (false, 0) => USUAL_DECIMALS,
            (false, decimals) => decimals,
        };

        Self { decimals, ..self }
    }

    pub(super) fn kept(value: &Value) -> Option<Self> {
        let kept = Self::deserialize(value).ok()?;
        let checked = Self::with_the_sign(&kept.sign).ok()?;

        Some(Self {
            stands_before: kept.stands_before,
            decimals: kept.decimals.min(MOST_DECIMALS),
            ..checked
        })
    }

    pub fn sign(&self) -> &str {
        &self.sign
    }

    pub fn stands_before(&self) -> bool {
        self.stands_before
    }

    pub fn is_in_whole_units(&self) -> bool {
        self.decimals == 0
    }

    pub fn amount(&self, value: f64) -> String {
        let decimals = usize::from(self.decimals);
        let is_a_word = self
            .sign
            .ends_with(|last: char| last.is_alphabetic() || last == '.');

        match (self.stands_before, is_a_word) {
            (false, _) => format!("{value:.decimals$} {}", self.sign),
            (true, false) => format!("{}{value:.decimals$}", self.sign),
            (true, true) => format!("{} {value:.decimals$}", self.sign),
        }
    }
}

impl fmt::Display for SignMisfit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => formatter.write_str("Type one, like € or PLN"),
            Self::TooLong => write!(formatter, "At most {LONGEST_SIGN} characters"),
            Self::HoldsDigits => formatter.write_str("Without digits"),
        }
    }
}

fn usual_decimals() -> u8 {
    USUAL_DECIMALS
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_amount_is_written_as_the_owner_writes_it() {
        let currency = |sign| Currency::with_the_sign(sign).unwrap();
        let before = |sign| currency(sign).standing_before(true);

        assert_eq!(currency(" € ").amount(24.9), "24.90 €");
        assert_eq!(
            currency("Ft").in_whole_units(true).amount(8_990.4),
            "8990 Ft"
        );
        assert_eq!(before("$").amount(0.126), "$0.13");
        assert_eq!(before("US$").amount(1.0), "US$1.00");
        assert_eq!(before("CHF").amount(1.0), "CHF 1.00");
        assert_eq!(before("Rs.").amount(1.0), "Rs. 1.00");
    }

    #[test]
    fn a_sign_that_could_be_taken_for_a_number_or_is_too_long_is_refused() {
        let problem = |sign| Currency::with_the_sign(sign).unwrap_err();

        assert_eq!(problem("  "), SignMisfit::Missing);
        assert_eq!(problem("€5"), SignMisfit::HoldsDigits);
        assert_eq!(problem("dollars"), SignMisfit::TooLong);
        assert_eq!(Currency::kept(&json!({"sign": "5"})), None);
        assert_eq!(Currency::kept(&json!("€")), None);
    }

    #[test]
    fn three_decimals_are_kept_for_whoever_counts_in_them() {
        let dinar = Currency::kept(&json!({"sign": "KWD", "decimals": 3})).unwrap();
        let absurd = Currency::kept(&json!({"sign": "KWD", "decimals": 200})).unwrap();

        assert_eq!(dinar.clone().in_whole_units(false).amount(1.5), "1.500 KWD");
        assert_eq!(dinar.in_whole_units(true).amount(1.6), "2 KWD");
        assert_eq!(absurd.amount(1.5), "1.500 KWD");
    }
}
