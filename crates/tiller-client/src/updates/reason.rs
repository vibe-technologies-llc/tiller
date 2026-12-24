use std::fmt;

use crate::Reason;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateReason {
    NotServed,
    NotReadYet,
    NothingNew,
    NotLookedAt,
    Changed,
    Diverged,
    Detached,
    Damaged,
    Unfit,
    NotUndoneYet,
    NoWayBack,
    UnderWay(String),
    PackagesNotPermitted,
    ComesAsAPackage,
    Unknown(String),
    LossesNotRead,
}

impl fmt::Display for UpdateReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words = match self {
            Self::NotServed => "This server updates nothing",
            Self::NotReadYet => "What there is to update is not known yet",
            Self::NothingNew => "Nothing newer is known",
            Self::NotLookedAt => "Nothing is known of it yet. Look for updates first",
            Self::Changed => "Files of it were changed here",
            Self::Diverged => "It has commits that its remote does not have",
            Self::Detached => "No branch of it is checked out",
            Self::Damaged => "Its repository is damaged",
            Self::Unfit => "The server cannot update it. Its details say why",
            Self::NotUndoneYet => "An update of it is not undone yet",
            Self::NoWayBack => "There is no version it could go back to",
            Self::UnderWay(what) => return write!(formatter, "Not now: {what}"),

            Self::PackagesNotPermitted => {
                "The server may not install packages. Do so in a terminal, while nothing prints"
            }

            Self::ComesAsAPackage => {
                "It is updated with the package it came in, on the computer itself"
            }

            Self::Unknown(name) => {
                return write!(formatter, "The server knows of no {name} to update");
            }

            Self::LossesNotRead => "What would be thrown away is still being read",
        };

        formatter.write_str(words)
    }
}

impl From<UpdateReason> for Reason {
    fn from(reason: UpdateReason) -> Self {
        Self::Update(reason)
    }
}
