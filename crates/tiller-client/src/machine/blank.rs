use crate::{Phase, Session};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineBlank {
    pub title: &'static str,
    pub words: String,
    pub can_try_again: bool,
}

impl MachineBlank {
    pub fn of(session: &Session) -> Option<Self> {
        let system = session.computer().system();

        if system.told().is_some() {
            return None;
        }

        if system.is_absent() {
            return Some(Self::saying(
                "Nothing to tell about the computer",
                "This server says nothing of the computer it runs on.",
            ));
        }

        if let Some(problem) = system.problem() {
            return Some(Self {
                can_try_again: true,
                ..Self::saying("The computer could not be read", problem)
            });
        }

        Some(match session.phase() {
            Phase::Offline | Phase::Refused => Self::saying(
                "No computer to show",
                "It appears here once the printer answers.",
            ),

            Phase::Opening | Phase::Waiting | Phase::Live => {
                Self::saying("Reading the computer", "")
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
