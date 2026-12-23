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

    pub fn without_lines(session: &Session) -> Self {
        if session.console().entries().len() > 0 {
            Self {
                title: "Nothing left to show",
                words: "The filters hide every line.",
            }
        } else if session.phase() == Phase::Live {
            Self {
                title: "Nothing was said yet",
                words: "What is sent to Klipper, and what it answers, appears here.",
            }
        } else {
            Self {
                title: "No lines to show",
                words: "They appear here once the printer answers.",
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
