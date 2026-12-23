use serde::{Deserialize, Serialize};

use crate::ConfigError;

pub type TemperatureStoreSize = StoreSize<21_600>;
pub type GcodeStoreSize = StoreSize<10_000>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "usize", into = "usize")]
pub struct StoreSize<const LARGEST: usize>(usize);

impl<const LARGEST: usize> StoreSize<LARGEST> {
    pub(crate) const fn within_bounds(size: usize) -> Self {
        assert!(size <= LARGEST);

        Self(size)
    }

    pub fn get(self) -> usize {
        self.0
    }
}

impl<const LARGEST: usize> TryFrom<usize> for StoreSize<LARGEST> {
    type Error = ConfigError;

    fn try_from(size: usize) -> Result<Self, Self::Error> {
        if size <= LARGEST {
            Ok(Self(size))
        } else {
            Err(ConfigError::StoreTooLarge {
                size,
                largest: LARGEST,
            })
        }
    }
}

impl<const LARGEST: usize> From<StoreSize<LARGEST>> for usize {
    fn from(size: StoreSize<LARGEST>) -> Self {
        size.0
    }
}
