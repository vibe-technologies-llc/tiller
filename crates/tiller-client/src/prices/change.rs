use serde_json::json;
use tiller_protocol::calls::database::{DeleteItem, ItemKey, PostItem};

use super::{CURRENCY, Currency, FILAMENT, NAMESPACE, PER_KILOGRAM, Price};

#[derive(Clone, Debug, PartialEq)]
pub enum PriceChange {
    Currency(Currency),
    Price { material: String, price: Price },
    NoPrice { material: String },
}

#[derive(Clone, Debug)]
pub(crate) enum Write {
    Post(PostItem),
    Delete(DeleteItem),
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
        let namespace = NAMESPACE.to_owned();
        let key =
            |parts: &[&str]| ItemKey::Listed(parts.iter().map(|part| (*part).to_owned()).collect());

        match self {
            Self::Currency(currency) => Write::Post(PostItem {
                namespace,
                key: key(&[CURRENCY]),
                value: json!(currency),
            }),

            Self::Price { material, price } => Write::Post(PostItem {
                namespace,
                key: key(&[FILAMENT, material, PER_KILOGRAM]),
                value: json!(price.per_kilogram()),
            }),

            Self::NoPrice { material } => Write::Delete(DeleteItem {
                namespace,
                key: key(&[FILAMENT, material]),
            }),
        }
    }
}
