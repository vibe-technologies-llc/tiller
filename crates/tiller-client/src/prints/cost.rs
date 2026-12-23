use std::collections::{BTreeMap, BTreeSet};

use super::{
    Outcome, PastPrint,
    weight::{Scales, Weight},
};
use crate::{
    Session,
    format::UNKNOWN,
    prices::{Currency, Prices},
};

const GRAMS_A_KILOGRAM: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cost {
    Exact(f64),
    About(f64),
    AtLeast(f64),
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    NoPrice,
    TooLittleTold,
    UnknownShares,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PrintCost {
    pub cost: Cost,
    pub gap: Option<Gap>,
    pub without_a_price: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct Till<'a> {
    prices: &'a Prices,
    currency: &'a Currency,
    scales: Scales,
}

#[derive(Clone, Debug, Default)]
pub struct CostSum {
    amount: f64,
    prints: usize,
    pub whole: usize,
    worked_out: usize,
    pub told_too_little: usize,
    pub unknown_shares: usize,
    pub without_a_price: BTreeSet<String>,
}

impl Cost {
    pub fn words(self, currency: &Currency) -> String {
        match self {
            Self::Exact(amount) => currency.amount(amount),
            Self::About(amount) => format!("≈ {}", currency.amount(amount)),
            Self::AtLeast(amount) => format!("≥ {}", currency.amount(amount)),
            Self::Unknown => UNKNOWN.to_owned(),
        }
    }

    pub fn told(self, currency: &Currency) -> String {
        match self {
            Self::AtLeast(amount) => format!("At least {}", currency.amount(amount)),
            _ => self.words(currency),
        }
    }

    fn amount(self) -> f64 {
        match self {
            Self::Exact(amount) | Self::About(amount) | Self::AtLeast(amount) => amount,
            Self::Unknown => 0.0,
        }
    }

    fn at_least(amount: f64) -> Self {
        if amount > 0.0 {
            Self::AtLeast(amount)
        } else {
            Self::Unknown
        }
    }
}

impl<'a> Till<'a> {
    pub fn of(session: &'a Session) -> Option<Self> {
        let prices = session.prints().prices()?;

        Some(Self {
            prices,
            currency: prices.currency_in_use()?,
            scales: Scales::of(session),
        })
    }

    pub fn currency(self) -> &'a Currency {
        self.currency
    }

    pub fn cost(self, print: &PastPrint) -> PrintCost {
        let materials = print.materials();
        let (cost, gap) = self.reckon(print, &materials);

        let without_a_price = materials
            .into_keys()
            .filter(|material| gap.is_some() && self.per_gram(material).is_none())
            .collect();

        PrintCost {
            cost,
            gap,
            without_a_price,
        }
    }

    fn reckon(
        self,
        print: &PastPrint,
        materials: &BTreeMap<String, Option<f64>>,
    ) -> (Cost, Option<Gap>) {
        let weight = self.scales.weigh(print);
        let Some(grams) = weight.grams() else {
            return (Cost::Unknown, Some(Gap::TooLittleTold));
        };

        if grams <= 0.0 {
            return (Cost::Exact(0.0), None);
        }

        let priced: Vec<_> = materials
            .keys()
            .filter_map(|material| self.per_gram(material))
            .collect();
        let (Some(cheapest), Some(dearest)) = (
            priced.iter().copied().reduce(f64::min),
            priced.iter().copied().reduce(f64::max),
        ) else {
            let gap = if materials.is_empty() {
                Gap::TooLittleTold
            } else {
                Gap::NoPrice
            };

            return (Cost::Unknown, Some(gap));
        };
        let is_all_priced = priced.len() == materials.len();

        if is_all_priced && cheapest.total_cmp(&dearest).is_eq() {
            return (weight.at(cheapest), None);
        }

        let has_used_every_share = print.outcome == Outcome::Finished;
        let by_shares = materials
            .iter()
            .map(|(material, share)| {
                let share = share.filter(|_| has_used_every_share)?;

                Some(grams * share * self.per_gram(material).unwrap_or_default())
            })
            .sum::<Option<f64>>();

        match (by_shares, is_all_priced) {
            (Some(amount), true) => (weight.at(amount / grams), None),
            (Some(amount), false) => (Cost::at_least(amount), Some(Gap::NoPrice)),
            (None, true) => (Cost::at_least(grams * cheapest), Some(Gap::UnknownShares)),
            (None, false) => (Cost::Unknown, Some(Gap::NoPrice)),
        }
    }

    fn per_gram(self, material: &str) -> Option<f64> {
        self.prices
            .price_of(material)
            .map(|price| price.per_kilogram() / GRAMS_A_KILOGRAM)
    }
}

impl Weight {
    fn at(self, per_gram: f64) -> Cost {
        match self {
            Self::BySlicer(grams) => Cost::Exact(grams * per_gram),
            Self::WorkedOut(grams) => Cost::About(grams * per_gram),
            Self::Unknown => Cost::Unknown,
        }
    }
}

impl CostSum {
    pub fn add(&mut self, print: PrintCost) {
        self.prints += 1;
        self.amount += print.cost.amount();
        self.whole += usize::from(print.gap.is_none());
        self.worked_out += usize::from(matches!(print.cost, Cost::About(_)));
        self.told_too_little += usize::from(print.gap == Some(Gap::TooLittleTold));
        self.unknown_shares += usize::from(print.gap == Some(Gap::UnknownShares));
        self.without_a_price.extend(print.without_a_price);
    }

    pub fn join(&mut self, other: Self) {
        self.prints += other.prints;
        self.amount += other.amount;
        self.whole += other.whole;
        self.worked_out += other.worked_out;
        self.told_too_little += other.told_too_little;
        self.unknown_shares += other.unknown_shares;
        self.without_a_price.extend(other.without_a_price);
    }

    pub fn total(&self) -> Cost {
        if self.whole < self.prints {
            Cost::at_least(self.amount)
        } else if self.worked_out > 0 {
            Cost::About(self.amount)
        } else {
            Cost::Exact(self.amount)
        }
    }
}
