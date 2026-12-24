use crate::{Phase, Session};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueBlank {
    pub title: &'static str,
    pub words: String,
    pub can_try_again: bool,
    pub can_add: bool,
}

impl QueueBlank {
    pub fn of(session: &Session) -> Option<Self> {
        let queue = session.queue();

        if queue.is_absent() {
            return Some(Self::saying(
                "No queue here",
                "This server keeps none. Moonraker does once its configuration has a [job_queue] \
                 section.",
            ));
        }

        if let Some(problem) = queue.problem() {
            return Some(Self {
                can_try_again: true,
                ..Self::saying("The queue could not be read", problem)
            });
        }

        if !queue.is_known() {
            return Some(match session.phase() {
                Phase::Offline | Phase::Refused => Self::saying(
                    "No queue to show",
                    "It appears here once the printer answers.",
                ),

                Phase::Opening | Phase::Waiting | Phase::Live => {
                    Self::saying("Reading the queue", "")
                }
            });
        }

        queue.jobs().is_empty().then(|| Self {
            can_add: true,
            ..Self::saying(
                "Nothing is lined up",
                "Choose files and add them to the queue, and they are printed one after another.",
            )
        })
    }

    fn saying(title: &'static str, words: &str) -> Self {
        Self {
            title,
            words: words.to_owned(),
            can_try_again: false,
            can_add: false,
        }
    }
}
