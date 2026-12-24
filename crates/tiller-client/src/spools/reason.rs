use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpoolReason {
    NoSpoolman,
    NotReadYet,
    Away,
    ChosenAlready,
    NoneChosenAlready,
}

impl SpoolReason {
    pub(super) fn of_the_connection(connected: Option<bool>) -> Option<Self> {
        match connected {
            Some(true) => None,
            Some(false) => Some(Self::Away),
            None => Some(Self::NotReadYet),
        }
    }
}

impl fmt::Display for SpoolReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoSpoolman => "This server has no Spoolman",
            Self::NotReadYet => "Still reading the spool",
            Self::Away => "Spoolman is away",
            Self::ChosenAlready => "That spool is chosen already",
            Self::NoneChosenAlready => "No spool is chosen already",
        })
    }
}
