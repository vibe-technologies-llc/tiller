use tiller_protocol::KlippyState;

use crate::{Phase, Session};

const NOT_YET: &str = "It appears here once Klipper answers.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blank {
    pub title: &'static str,
    pub words: &'static str,
}

impl Blank {
    pub fn without_a_print(session: &Session) -> Self {
        if is_ready(session) {
            Self {
                title: "Nothing is printing",
                words: "Start a file from the slicer, and its print appears here.",
            }
        } else {
            Self {
                title: "No print to show",
                words: NOT_YET,
            }
        }
    }

    pub fn without_temperatures(session: &Session) -> Self {
        Self {
            title: "No temperatures",
            words: if is_ready(session) {
                "Klipper's configuration has no heater and no sensor."
            } else {
                "They appear here once Klipper answers."
            },
        }
    }
}

fn is_ready(session: &Session) -> bool {
    session.phase() == Phase::Live && session.printer().klippy().state == KlippyState::Ready
}
