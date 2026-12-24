use super::OfferedCamera;
use crate::{Phase, Session};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CamerasBlank {
    pub title: &'static str,
    pub words: String,
    pub can_try_again: bool,
}

impl CamerasBlank {
    pub fn of(session: &Session) -> Option<Self> {
        let cameras = session.cameras();

        if cameras.is_known() {
            let has_one = !cameras.ours().is_empty() || cameras.of_others().next().is_some();

            return (!has_one).then(|| Self::without_one(session));
        }

        Some(Self::before_they_are_known(session))
    }

    pub(super) fn gone() -> Self {
        Self::saying(
            "This camera is not here",
            "It was removed, or is one of another streamer, which has its settings there.",
        )
    }

    pub(super) fn before_they_are_known(session: &Session) -> Self {
        if let Some(problem) = session.cameras().problem() {
            return Self {
                can_try_again: true,
                ..Self::saying("The cameras could not be read", problem)
            };
        }

        match session.phase() {
            Phase::Offline | Phase::Refused => Self::saying(
                "No cameras to show",
                "They appear here once the printer answers.",
            ),

            Phase::Opening | Phase::Waiting | Phase::Live => {
                Self::saying("Reading the cameras", "")
            }
        }
    }

    fn without_one(session: &Session) -> Self {
        let words = if !session.cameras().serves_its_own() {
            "This server shows none itself. One that was set up in Mainsail or Fluidd appears here."
        } else if OfferedCamera::all(session).is_empty() {
            "Plug one into the printer's computer, or add one that is on the network."
        } else {
            "One is plugged in already. Put it on below."
        };

        Self::saying("No camera is on yet", words)
    }

    fn saying(title: &'static str, words: &str) -> Self {
        Self {
            title,
            words: words.to_owned(),
            can_try_again: false,
        }
    }
}
