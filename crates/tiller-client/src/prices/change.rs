use serde_json::json;

use super::{CURRENCY, Currency, FILAMENT, PER_KILOGRAM, Price};
use crate::kept::{Drawer, Write};

#[derive(Clone, Debug, PartialEq)]
pub enum PriceChange {
    Currency(Currency),
    Price { material: String, price: Price },
    NoPrice { material: String },
}

impl PriceChange {
    pub fn label(&self) -> String {
        match self {
            Self::Currency(_) => "The currency".to_owned(),

            Self::Price { material, .. } | Self::NoPrice { material } => {
                format!("The price of {material}")
            }
        }
    }

    pub(crate) fn write(&self) -> Write {
        let drawer = Drawer::Prices;

        match self {
            Self::Currency(currency) => drawer.put(&[CURRENCY], json!(currency)),

            Self::Price { material, price } => drawer.put(
                &[FILAMENT, material, PER_KILOGRAM],
                json!(price.per_kilogram()),
            ),

            Self::NoPrice { material } => drawer.clear(&[FILAMENT, material]),
        }
    }
}
