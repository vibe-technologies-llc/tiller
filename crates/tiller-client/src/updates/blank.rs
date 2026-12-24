use crate::{Phase, Session};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdatesBlank {
    pub title: &'static str,
    pub words: String,
    pub can_try_again: bool,
}

impl UpdatesBlank {
    pub fn of(session: &Session) -> Option<Self> {
        let status = session.updates().status();

        if status
            .told()
            .is_some_and(|told| !told.version_info.is_empty())
        {
            return None;
        }

        if status.told().is_some() {
            return Some(Self::saying(
                "Nothing to update is known",
                "Look for updates, or name a repository in the server's configuration.",
            ));
        }

        if let Some(problem) = status.problem() {
            return Some(Self {
                can_try_again: true,
                ..Self::saying("The updates could not be read", problem)
            });
        }

        Some(match session.phase() {
            Phase::Offline | Phase::Refused => Self::saying(
                "No updates to show",
                "They appear here once the printer answers.",
            ),

            Phase::Opening | Phase::Waiting | Phase::Live => {
                Self::saying("Reading the updates", "")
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
