use std::collections::BTreeSet;

use super::{Currency, Price, PriceChange, Prices, SignMisfit};
use crate::{Misfit, Reason, Session};

const LESS_THAN_TWO: f64 = 1.5;
const TWO: f64 = 2.0;
const STYLES: [Style; 4] = [
    Style {
        stands_before: false,
        is_whole: false,
    },
    Style {
        stands_before: true,
        is_whole: false,
    },
    Style {
        stands_before: false,
        is_whole: true,
    },
    Style {
        stands_before: true,
        is_whole: true,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Style {
    stands_before: bool,
    is_whole: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PriceForm {
    kept: Option<Currency>,
    sign: String,
    style: usize,
    fields: Vec<Field>,
    was_entered: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Field {
    material: String,
    kept: Option<Price>,
    text: String,
}

impl PriceForm {
    pub const OPEN: &str = "Prices";
    pub const TITLE: &str = "What filament costs";
    pub const ABOUT: &str = "Kept with the printer, for every app. Each print counts at the prices \
                             of today, also one long past.";
    pub const SIGN: &str = "Currency";
    pub const SIGN_EXAMPLE: &str = "Like € or PLN";
    pub const WRITTEN: &str = "Written as";
    pub const PER_KILOGRAM: &str = "Price per kilogram";
    pub const NO_PRICE: &str = "No price";
    pub const SAVE: &str = "Save";
    pub const BACK: &str = "Back";

    pub fn why_not(session: &Session) -> Option<String> {
        let reading = session.prints().price_reading();

        if reading.prices().is_none() {
            return Some(match (session.refuses_new_prices(), reading.problem()) {
                (Some(reason), _) => reason.to_string(),
                (None, Some(problem)) => format!("The prices could not be read: {problem}"),
                (None, None) => Reason::StillReading.to_string(),
            });
        }

        materials(session)
            .is_empty()
            .then(|| "No slicer told what was printed".to_owned())
    }

    pub fn of(session: &Session) -> Self {
        let prices = session.prints().prices();
        let kept = prices.and_then(|prices| prices.currency.clone());

        let style = kept.as_ref().and_then(|currency| {
            STYLES.iter().position(|style| {
                style.stands_before == currency.stands_before()
                    && style.is_whole == currency.is_in_whole_units()
            })
        });
        let fields = materials(session)
            .into_iter()
            .map(|material| {
                let kept = prices.and_then(|prices| prices.price_of(&material));

                Field {
                    text: kept.map_or_default(Price::as_typed),
                    material,
                    kept,
                }
            })
            .collect();

        Self {
            sign: kept
                .as_ref()
                .map_or_default(|currency| currency.sign().to_owned()),
            style: style.unwrap_or_default(),
            kept,
            fields,
            was_entered: false,
        }
    }

    pub fn materials(&self) -> impl ExactSizeIterator<Item = &str> {
        self.fields.iter().map(|field| field.material.as_str())
    }

    pub fn price(&self, index: usize) -> &str {
        self.fields
            .get(index)
            .map_or("", |field| field.text.as_str())
    }

    pub fn type_price(&mut self, index: usize, text: String) {
        if let Some(field) = self.fields.get_mut(index) {
            field.text = text;
            self.was_entered = false;
        }
    }

    pub fn price_problem(&self, index: usize) -> Option<String> {
        let field = self.fields.get(index).filter(|_| self.was_entered)?;

        field.read().err().map(Price::explain)
    }

    pub fn sign(&self) -> &str {
        &self.sign
    }

    pub fn type_sign(&mut self, text: String) {
        self.sign = text;
        self.was_entered = false;
    }

    pub fn sign_problem(&self) -> Option<String> {
        self.currency()
            .err()
            .filter(|_| self.was_entered)
            .map(|misfit| misfit.to_string())
    }

    pub fn style(&self) -> usize {
        self.style
    }

    pub fn choose_style(&mut self, style: usize) {
        self.style = style.min(STYLES.len() - 1);
    }

    pub fn styles(&self) -> Vec<String> {
        let Ok(currency) = self.signed() else {
            return Vec::new();
        };

        STYLES
            .into_iter()
            .map(|style| {
                let example = if style.is_whole { TWO } else { LESS_THAN_TWO };

                style.dress(currency.clone()).amount(example)
            })
            .collect()
    }

    pub fn enter(&mut self) -> Option<Vec<PriceChange>> {
        self.was_entered = true;

        let currency = self.currency().ok()?;
        let prices: Vec<_> = self
            .fields
            .iter()
            .map(|field| Some((field, field.read().ok()?)))
            .collect::<Option<_>>()?;

        let new_currency = currency
            .filter(|currency| self.kept.as_ref() != Some(currency))
            .map(PriceChange::Currency);
        let new_prices = prices
            .into_iter()
            .filter(|(field, price)| field.kept != *price)
            .map(|(field, price)| field.change(price));

        Some(new_currency.into_iter().chain(new_prices).collect())
    }

    fn currency(&self) -> Result<Option<Currency>, SignMisfit> {
        let has_a_price = self.fields.iter().any(|field| !field.is_empty());

        match self.signed() {
            Ok(currency) => Ok(Some(STYLES[self.style].dress(currency))),
            Err(SignMisfit::Missing) if !has_a_price => Ok(None),
            Err(misfit) => Err(misfit),
        }
    }

    fn signed(&self) -> Result<Currency, SignMisfit> {
        let typed = Currency::with_the_sign(&self.sign)?;

        Ok(match &self.kept {
            Some(kept) if kept.sign() == typed.sign() => kept.clone(),
            _ => typed,
        })
    }
}

impl Style {
    fn dress(self, currency: Currency) -> Currency {
        currency
            .standing_before(self.stands_before)
            .in_whole_units(self.is_whole)
    }
}

impl Field {
    fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
    }

    fn read(&self) -> Result<Option<Price>, Misfit> {
        if self.is_empty() {
            Ok(None)
        } else {
            Price::read(&self.text).map(Some)
        }
    }

    fn change(&self, price: Option<Price>) -> PriceChange {
        let material = self.material.clone();

        match price {
            Some(price) => PriceChange::Price { material, price },
            None => PriceChange::NoPrice { material },
        }
    }
}

fn materials(session: &Session) -> BTreeSet<String> {
    let history = session.prints();
    let priced = history
        .prices()
        .into_iter()
        .flat_map(|Prices { per_kilogram, .. }| per_kilogram.keys().cloned());

    history
        .prints()
        .iter()
        .flat_map(|print| print.materials().into_keys())
        .chain(priced)
        .collect()
}
