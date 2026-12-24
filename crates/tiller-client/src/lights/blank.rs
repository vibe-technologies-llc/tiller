use crate::{Phase, Session};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LightsBlank {
    pub title: &'static str,
    pub words: String,
    pub can_try_again: bool,
}

impl LightsBlank {
    pub const TRY_AGAIN: &str = "Try again";

    pub fn of(session: &Session) -> Option<Self> {
        let lights = session.lights();

        if lights.has_strips() {
            return None;
        }

        if lights.is_served() == Some(false) {
            return Some(Self::saying(
                "This server drives no lights",
                "Strips that follow a print need a current tillerd on the printer.",
            ));
        }

        if lights.status().is_some() {
            return Some(Self::saying(
                "No strips of lights yet",
                "A [neopixel] or [dotstar] in Klipper's configuration appears here by itself. A \
                 WLED is named in tiller.toml.",
            ));
        }

        if let Some(problem) = lights.problem() {
            return Some(Self {
                can_try_again: true,
                ..Self::saying("The lights could not be read", problem)
            });
        }

        Some(match session.phase() {
            Phase::Offline | Phase::Refused => Self::saying(
                "No lights to show",
                "They appear here once the printer answers.",
            ),

            Phase::Opening | Phase::Waiting | Phase::Live => Self::saying("Reading the lights", ""),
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
