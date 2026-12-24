use std::fmt;

use crate::Reason;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraReason {
    NoneOfItsOwn,
    NotReadYet,
    NoProgram,
    OnAlready,
    NotThere,
    NotOpen,
    NothingChanged,
    ChangesOpen,
}

impl fmt::Display for CameraReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NoneOfItsOwn => "This server shows no cameras of its own",
            Self::NotReadYet => "Still reading the cameras",
            Self::NoProgram => "The program that reads cameras is missing",
            Self::OnAlready => "It is on already",
            Self::NotThere => "This camera is not there anymore",
            Self::NotOpen => "Its settings are not open",
            Self::NothingChanged => "Nothing was changed",
            Self::ChangesOpen => "Keep the changes or take them back first",
        })
    }
}

impl From<CameraReason> for Reason {
    fn from(reason: CameraReason) -> Self {
        Self::Camera(reason)
    }
}
