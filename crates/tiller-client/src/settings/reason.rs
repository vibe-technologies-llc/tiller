use std::fmt;

use crate::Reason;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsReason {
    NotRead,
    HidesTheStop,
    NoHeater,
}

impl fmt::Display for SettingsReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotRead => "The printer's settings could not be read",
            Self::HidesTheStop => "The emergency stop could hardly be seen in it",
            Self::NoHeater => "It needs a temperature for at least one heater",
        })
    }
}

impl From<SettingsReason> for Reason {
    fn from(reason: SettingsReason) -> Self {
        Self::Settings(reason)
    }
}
