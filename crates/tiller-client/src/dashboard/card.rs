use super::DashboardColumn;
use crate::{Lamp, MacroList, Output, Session};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum DashboardCard {
    Print,
    Camera,
    ExtrudeAndTune,
    Spool,
    Outputs,
    Lights,
    Temperatures,
    Moves,
    Macros,
}

impl DashboardCard {
    pub const ALL: [Self; 9] = [
        Self::Print,
        Self::Camera,
        Self::ExtrudeAndTune,
        Self::Spool,
        Self::Outputs,
        Self::Lights,
        Self::Temperatures,
        Self::Moves,
        Self::Macros,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Print => "print",
            Self::Camera => "camera",
            Self::ExtrudeAndTune => "extrude-and-tune",
            Self::Spool => "spool",
            Self::Outputs => "outputs",
            Self::Lights => "lights",
            Self::Temperatures => "temperatures",
            Self::Moves => "moves",
            Self::Macros => "macros",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Print => "Print",
            Self::Camera => "Camera",
            Self::ExtrudeAndTune => "Extrude and tune",
            Self::Spool => "Spool",
            Self::Outputs => "Fans and outputs",
            Self::Lights => "Lights",
            Self::Temperatures => "Temperatures",
            Self::Moves => "Move",
            Self::Macros => "Macros",
        }
    }

    pub(super) fn usual_column(self) -> DashboardColumn {
        match self {
            Self::Print
            | Self::Camera
            | Self::ExtrudeAndTune
            | Self::Spool
            | Self::Outputs
            | Self::Lights => DashboardColumn::First,

            Self::Temperatures | Self::Moves | Self::Macros => DashboardColumn::Second,
        }
    }

    pub(super) fn may_be_hidden(self) -> bool {
        self != Self::Print
    }

    pub(super) fn has_something_in_it(self, session: &Session) -> bool {
        match self {
            Self::Camera => session.cameras().has_one_that_is_on(),
            Self::Spool => session.spools().is_served(),
            Self::Outputs => !Output::all(session).is_empty(),
            Self::Lights => !Lamp::all(session).is_empty() || session.lights().has_strips(),
            Self::Macros => !MacroList::all(session).is_empty(),
            Self::Print | Self::ExtrudeAndTune | Self::Temperatures | Self::Moves => true,
        }
    }

    pub(super) fn is_known_here(self, session: &Session) -> bool {
        self != Self::Spool || session.spools().is_served()
    }

    pub(super) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|card| card.name() == name)
    }
}
