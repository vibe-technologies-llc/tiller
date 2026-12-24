use std::fmt;

use crate::Reason;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupReason {
    NotServed,
    BeingWorkedOut,
    Changed,
    NothingToChange,
}

impl fmt::Display for SetupReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotServed => "This server does not change Klipper's configuration",
            Self::BeingWorkedOut => "What this changes is still being worked out",
            Self::Changed => "What it changes is not what was shown any more",
            Self::NothingToChange => "Nothing is chosen that changes a file",
        })
    }
}

impl From<SetupReason> for Reason {
    fn from(reason: SetupReason) -> Self {
        Self::Setup(reason)
    }
}
