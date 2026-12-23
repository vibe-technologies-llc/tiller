mod change;
mod currency;
mod form;
mod reading;

use std::collections::BTreeMap;

use serde_json::Value;

pub use self::{
    change::PriceChange,
    currency::{Currency, SignMisfit},
    form::PriceForm,
};
pub(crate) use self::{change::Write, reading::PriceReading};
use crate::{Misfit, Scale};

pub(crate) const NAMESPACE: &str = "tiller_prices";

const CURRENCY: &str = "currency";
const FILAMENT: &str = "filament";
const PER_KILOGRAM: &str = "per_kilogram";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prices {
    currency: Option<Currency>,
    per_kilogram: BTreeMap<String, Price>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Price(f64);

impl Price {
    const SCALE: Scale = Scale {
        lowest: 0.0,
        highest: 100_000_000.0,
        step: 1.0,
        decimals: 0,
    };

    pub fn read(text: &str) -> Result<Self, Misfit> {
        Self::SCALE.read(text).map(|value| Self(value.abs()))
    }

    pub fn explain(misfit: Misfit) -> String {
        Self::SCALE.explain(misfit)
    }

    pub fn per_kilogram(self) -> f64 {
        self.0
    }

    pub fn as_typed(self) -> String {
        self.0.to_string()
    }

    fn kept(value: &Value) -> Option<Self> {
        Self::read(&value.as_f64()?.to_string()).ok()
    }
}

impl Prices {
    pub(crate) fn kept(value: &Value) -> Self {
        let per_kilogram = value[FILAMENT]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(material, told)| {
                Some((key_of(material), Price::kept(&told[PER_KILOGRAM])?))
            })
            .collect();

        Self {
            currency: Currency::kept(&value[CURRENCY]),
            per_kilogram,
        }
    }

    pub fn currency_in_use(&self) -> Option<&Currency> {
        self.currency
            .as_ref()
            .filter(|_| !self.per_kilogram.is_empty())
    }

    pub(crate) fn price_of(&self, key: &str) -> Option<Price> {
        self.per_kilogram.get(key).copied()
    }
}

pub(crate) fn key_of(material: &str) -> String {
    material
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_is_kept_wrongly_is_no_price_and_what_a_newer_app_adds_is_passed_over() {
        let kept = Prices::kept(&json!({
            "currency": {"sign": "€", "since": 2027},
            "filament": {
                "pla": {"per_kilogram": 24.9, "spool": 1000},
                "PETG": {"per_kilogram": -3.0},
                "ABS": {"per_kilogram": "20"},
                "ASA": 20.0,
                "TPU": {}
            },
            "resin": {"STANDARD": {"per_litre": 30.0}}
        }));

        assert_eq!(kept.currency_in_use().unwrap().sign(), "€");
        assert_eq!(kept.price_of("PLA"), Some(Price(24.9)));

        for material in ["PETG", "ABS", "ASA", "TPU"] {
            assert_eq!(kept.price_of(material), None, "{material}");
        }

        for nothing in [json!(null), json!([]), json!({"filament": 3})] {
            assert_eq!(Prices::kept(&nothing), Prices::default());
        }
    }

    #[test]
    fn a_price_is_typed_with_a_comma_or_a_point_and_shown_as_it_was_typed() {
        let typed = |text| Price::read(text).map(Price::as_typed);

        assert_eq!(typed(" 24,95 ").unwrap(), "24.95");
        assert_eq!(typed("350000").unwrap(), "350000");
        assert_eq!(typed("-0").unwrap(), "0");
        assert_eq!(typed("-1"), Err(Misfit::TooLow));
        assert_eq!(typed("100000001"), Err(Misfit::TooHigh));

        for text in ["", "NaN", "inf", "cheap"] {
            assert_eq!(typed(text), Err(Misfit::NotANumber), "{text:?}");
        }
    }
}
