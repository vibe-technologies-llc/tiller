use super::{LookedUp, PrintSearch, Reach};
use crate::{Phase, Session};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryBlank {
    pub title: &'static str,
    pub words: String,
    pub can_try_again: bool,
}

impl HistoryBlank {
    pub fn of(session: &Session, search: &PrintSearch, found: usize) -> Option<Self> {
        let history = session.prints();

        if found > 0 {
            return None;
        }

        if history.is_absent() {
            return Some(Self::without_a_history());
        }

        if let Some(problem) = history.problem() {
            return Some(Self {
                can_try_again: true,
                ..Self::saying("The history could not be read", problem)
            });
        }

        let is_empty = history.prints().is_empty();

        if is_empty && !history.reaches(Reach::newest(1)) {
            return Some(match session.phase() {
                Phase::Offline | Phase::Refused => Self::saying(
                    "No history to show",
                    "It appears here once the printer answers.",
                ),

                Phase::Opening | Phase::Waiting | Phase::Live => {
                    Self::saying("Reading the history", "The newest prints come first.")
                }
            });
        }

        Some(if is_empty {
            Self::saying(
                "Nothing printed yet",
                "Start a file from the slicer. Every print is kept here with its picture, time and \
                 filament.",
            )
        } else if search.is_narrowed() {
            Self::saying(
                "No print like that",
                "Try fewer words, another outcome or a longer time.",
            )
        } else {
            Self::saying("Nothing to show", "")
        })
    }

    pub fn of_one(session: &Session, id: &str) -> Option<Self> {
        let history = session.prints();

        match history.print(id) {
            LookedUp::Found(_) => None,
            LookedUp::Missing if history.is_absent() => Some(Self::without_a_history()),

            LookedUp::Missing => Some(Self::saying(
                "This print is not in the history",
                "Its entry was deleted, or the link is mistyped.",
            )),

            LookedUp::Reading => Some(match session.phase() {
                Phase::Offline | Phase::Refused => Self::saying(
                    "This print cannot be read now",
                    "It appears here once the printer answers.",
                ),

                Phase::Opening | Phase::Waiting | Phase::Live => {
                    Self::saying("Reading the print", "")
                }
            }),
        }
    }

    fn without_a_history() -> Self {
        Self::saying(
            "No history here",
            "This server keeps none. Moonraker does once its configuration has a [history] \
             section.",
        )
    }

    fn saying(title: &'static str, words: &str) -> Self {
        Self {
            title,
            words: words.to_owned(),
            can_try_again: false,
        }
    }
}
