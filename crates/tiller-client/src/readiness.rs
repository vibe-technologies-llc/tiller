use std::fmt;

use crate::{Action, Axis, Homing, Reason, Session, Step};

#[derive(Clone, Debug, PartialEq)]
pub enum Readiness {
    Refused(Reason),
    NotHomed(Vec<Axis>),
    OnlyUp,
    Homed,
    HotEnough,
}

impl Readiness {
    pub fn to_move(session: &Session) -> Self {
        let printer = session.printer();
        let homing = Action::Home(Homing::One(Axis::X));
        let not_homed: Vec<_> = Axis::ALL
            .into_iter()
            .filter(|axis| !axis.is_homed(printer))
            .collect();

        if let Some(reason) = session.offer(&homing).reason() {
            Self::Refused(reason.clone())
        } else if !not_homed.is_empty() {
            Self::NotHomed(not_homed)
        } else if printer.is_paused() {
            Self::OnlyUp
        } else {
            Self::Homed
        }
    }

    pub fn to_extrude(session: &Session) -> Self {
        Step::extruding()
            .first()
            .and_then(|shortest| session.offer(&shortest.action).reason().cloned())
            .map_or(Self::HotEnough, Self::Refused)
    }
}

impl fmt::Display for Readiness {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(reason) => reason.fmt(formatter),

            Self::NotHomed(axes) => match axes.as_slice() {
                [last] => write!(formatter, "Home {last} to move it"),
                [first, second] => write!(formatter, "Home {first} and {second} to move them"),
                _ => formatter.write_str("Home the axes to move them"),
            },

            Self::OnlyUp => formatter.write_str("Paused: Z goes only up"),
            Self::Homed => formatter.write_str("All axes are homed"),
            Self::HotEnough => formatter.write_str("Hot enough to extrude"),
        }
    }
}
