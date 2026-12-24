use crate::{Phase, Session};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelapseBlank {
    pub title: &'static str,
    pub words: String,
    pub can_try_again: bool,
}

impl TimelapseBlank {
    pub fn of(session: &Session) -> Option<Self> {
        let timelapse = session.timelapse();

        if timelapse.is_known() {
            return None;
        }

        Some(if timelapse.is_absent() {
            Self::saying(
                "No time-lapse here",
                "This server makes none. tillerd does by itself, and Moonraker with the plugin \
                 moonraker-timelapse.",
            )
        } else if let Some(problem) = timelapse.problem() {
            Self {
                can_try_again: true,
                ..Self::saying("The time-lapse could not be read", problem)
            }
        } else {
            match session.phase() {
                Phase::Offline | Phase::Refused => Self::saying(
                    "No time-lapse to show",
                    "It appears here once the printer answers.",
                ),

                Phase::Opening | Phase::Waiting | Phase::Live => {
                    Self::saying("Reading the time-lapse", "")
                }
            }
        })
    }

    fn saying(title: &'static str, words: &str) -> Self {
        Self {
            title,
            words: words.to_owned(),
            can_try_again: false,
        }
    }
}
