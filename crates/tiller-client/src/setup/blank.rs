use super::as_a_sentence;
use crate::{Phase, Session};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupBlank {
    pub title: &'static str,
    pub words: String,
    pub can_try_again: bool,
}

impl SetupBlank {
    pub fn of(session: &Session) -> Option<Self> {
        let setup = session.setup();

        if setup.is_absent() {
            return Some(Self::saying(
                "Not on this server",
                "Only tillerd looks into Klipper's configuration and changes it. This is another \
                 server.",
            ));
        }

        if let Some(problem) = setup.problem() {
            return Some(Self {
                can_try_again: true,
                ..Self::saying("Klipper's configuration could not be read", problem)
            });
        }

        if let Some(shown) = setup.shown() {
            return shown.trouble.as_deref().map(|trouble| Self {
                can_try_again: true,
                ..Self::saying(
                    "Klipper cannot be set up from here",
                    &as_a_sentence(trouble),
                )
            });
        }

        Some(match session.phase() {
            Phase::Offline | Phase::Refused => Self::saying(
                "No configuration to show",
                "It appears here once the printer answers.",
            ),

            Phase::Opening | Phase::Waiting | Phase::Live => {
                Self::saying("Reading Klipper's configuration", "")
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
