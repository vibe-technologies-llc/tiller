use std::collections::VecDeque;

use tiller_protocol::{
    Call,
    calls::job_queue::{
        JobQueueStatus, JumpJobQueue, OrderJobQueue, PauseJobQueue, QueueJobs, QueueState,
        StartJobQueue, UnqueueJobs,
    },
};

use super::PrintQueue;
use crate::{
    Action, Effect, Offer, Question, QueueReason, Reason, Session, action::server_listens, format,
    printer::file_name,
};

pub(super) const TILLER: &str = "tiller";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueueWork {
    Order {
        name: String,
        seen: Vec<String>,
        wanted: Vec<String>,
        moved: Vec<String>,
    },
    Another {
        file: String,
        behind: String,
    },
    Fewer {
        id: String,
    },
    Remove {
        name: String,
        ids: Vec<String>,
    },
    Clear {
        ids: Vec<String>,
    },
    Pause,
    Start,
}

#[derive(Clone, Debug)]
pub(crate) enum QueueTask {
    Order(OrderJobQueue),
    Jump(JumpJobQueue),
    Add(QueueJobs),
    Remove(UnqueueJobs),
    Pause,
    Start,
}

#[derive(Clone, Debug)]
pub(crate) struct QueueErrand {
    left: VecDeque<QueueTask>,
    goes_behind: Option<String>,
}

impl QueueTask {
    pub fn method(&self) -> &'static str {
        match self {
            Self::Order(_) => OrderJobQueue::METHOD,
            Self::Jump(_) => JumpJobQueue::METHOD,
            Self::Add(_) => QueueJobs::METHOD,
            Self::Remove(_) => UnqueueJobs::METHOD,
            Self::Pause => PauseJobQueue::METHOD,
            Self::Start => StartJobQueue::METHOD,
        }
    }
}

impl QueueErrand {
    pub fn next(&mut self) -> Option<QueueTask> {
        self.left.pop_front()
    }

    pub fn was_done(&mut self, now: Option<&JobQueueStatus>) {
        if let Some(behind) = self.goes_behind.take()
            && let Some(order) = now.and_then(|now| with_the_last_behind(now, &behind))
        {
            self.left.push_back(QueueTask::Order(order));
        }
    }
}

impl QueueWork {
    pub fn before(queue: &PrintQueue, id: &str, next: Option<&str>) -> Option<Action> {
        let row = queue.row_with(id)?;
        let to = match next {
            Some(next) => queue.row_with(next)?.start,
            None => queue.jobs().len(),
        };

        let to = if row.contains(&to) { row.start } else { to };

        let seen = queue.all_ids();
        let moved = seen[row.clone()].to_vec();
        let mut wanted = Vec::with_capacity(seen.len());

        for place in 0..=seen.len() {
            if place == to {
                wanted.extend_from_slice(&moved);
            }

            if place < seen.len() && !row.contains(&place) {
                wanted.push(seen[place].clone());
            }
        }

        Some(Action::Queue(Self::Order {
            name: name_of(queue, row.start),
            seen,
            wanted,
            moved,
        }))
    }

    pub fn into_gap(queue: &PrintQueue, id: &str, gap: usize) -> Option<Action> {
        let row = queue.row_of(id)?;
        let goes_nowhere = gap == row || gap == row + 1;

        if goes_nowhere {
            None
        } else {
            Self::before(queue, id, queue.id_of_row(gap))
        }
    }

    pub fn one_more(queue: &PrintQueue, id: &str) -> Option<Action> {
        let last = queue.row_with(id)?.end - 1;
        let job = &queue.jobs()[last];

        Some(Action::Queue(Self::Another {
            file: job.filename.clone(),
            behind: job.job_id.clone(),
        }))
    }

    pub fn one_less(queue: &PrintQueue, id: &str) -> Option<Action> {
        let row = queue.row_with(id)?;

        if row.len() == 1 {
            return Self::remove(queue, id);
        }

        Some(Action::Queue(Self::Fewer {
            id: queue.jobs()[row.end - 1].job_id.clone(),
        }))
    }

    pub fn remove(queue: &PrintQueue, id: &str) -> Option<Action> {
        let row = queue.row_with(id)?;

        Some(Action::Queue(Self::Remove {
            name: name_of(queue, row.start),
            ids: queue.ids(row),
        }))
    }

    pub fn clear(queue: &PrintQueue) -> Action {
        Action::Queue(Self::Clear {
            ids: queue.ids(queue.first_free_place()..queue.jobs().len()),
        })
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Order { .. } => "Move",
            Self::Another { .. } => "One more",
            Self::Fewer { .. } => "One less",
            Self::Remove { .. } => "Take out",
            Self::Clear { .. } => "Empty queue",
            Self::Pause => "Pause queue",
            Self::Start => "Start queue",
        }
    }

    pub(crate) fn offer(&self, session: &Session) -> Offer {
        match (self.tasks(session), self.question(session)) {
            (Err(reason), _) => Offer::Refused(reason),
            (Ok(_), Some(question)) => Offer::Ask(question),
            (Ok(_), None) => Offer::Ready,
        }
    }

    pub(crate) fn effect(&self, session: &Session) -> Result<Effect, Reason> {
        self.tasks(session)?;

        let (title, words) = match self.question(session) {
            Some(question) => (question.title, question.consequence),
            None => (format!("{}?", self.label()), String::new()),
        };

        Ok(Effect {
            title,
            words,
            script: None,
        })
    }

    pub(crate) fn errand(&self, session: &Session) -> Result<QueueErrand, Reason> {
        let left = self.tasks(session)?.into();
        let goes_behind = match self {
            Self::Another { behind, .. } if !is_last(session.queue(), behind) => {
                Some(behind.clone())
            }

            _ => None,
        };

        Ok(QueueErrand { left, goes_behind })
    }

    fn tasks(&self, session: &Session) -> Result<Vec<QueueTask>, Reason> {
        server_listens(session.phase())?;

        let queue = session.queue();

        if queue.is_absent() {
            return Err(Reason::NoQueue);
        }

        let takes_any_order = session.has_component(TILLER);

        match self {
            Self::Order {
                name,
                seen,
                wanted,
                moved,
            } => {
                if !queue.jobs().iter().map(|job| &job.job_id).eq(seen) {
                    return Err(QueueReason::Changed.into());
                }

                keeps_who_is_started(queue, moved)?;

                if seen == wanted {
                    return Err(Reason::AlreadyThere(name.clone()));
                }

                if let Some(started) = queue.being_started()
                    && (!takes_any_order || wanted.first() != Some(&started.job_id))
                {
                    return Err(being_started(&started.filename));
                }

                if takes_any_order {
                    return Ok(vec![QueueTask::Order(OrderJobQueue {
                        seen: seen.clone(),
                        wanted: wanted.clone(),
                    })]);
                }

                if !wanted.starts_with(moved) {
                    return Err(QueueReason::OnlyToTheFront.into());
                }

                Ok(moved
                    .iter()
                    .rev()
                    .map(|id| QueueTask::Jump(JumpJobQueue { job_id: id.clone() }))
                    .collect())
            }

            Self::Another { file, behind } => {
                are_all_there(queue, std::slice::from_ref(behind))?;

                if !takes_any_order && !is_last(queue, behind) {
                    return Err(QueueReason::OnlyAtTheEnd.into());
                }

                Ok(vec![QueueTask::Add(QueueJobs {
                    filenames: vec![file.clone()],
                    reset: false,
                })])
            }

            Self::Fewer { id } => taking_out(queue, std::slice::from_ref(id)),
            Self::Clear { ids } if ids.is_empty() => Err(QueueReason::Empty.into()),
            Self::Clear { ids } | Self::Remove { ids, .. } => taking_out(queue, ids),

            Self::Pause if queue.state() == QueueState::Paused => {
                Err(QueueReason::PausedAlready.into())
            }

            Self::Pause => Ok(vec![QueueTask::Pause]),

            Self::Start => {
                if let Some(started) = queue.being_started() {
                    return Err(being_started(&started.filename));
                }

                let first = starting_the_first(queue).ok_or(QueueReason::Empty)?;

                match session.offer(&first) {
                    Offer::Refused(Reason::Printing)
                        if queue.goes_on_by_itself() == Some(false) =>
                    {
                        Err(QueueReason::NeverByItself.into())
                    }

                    Offer::Refused(reason) if reason != Reason::Printing => Err(reason),
                    _ => Ok(vec![QueueTask::Start]),
                }
            }
        }
    }

    fn question(&self, session: &Session) -> Option<Question> {
        let queue = session.queue();

        let (title, consequence, yes, no) = match self {
            Self::Remove { name, ids } => (
                format!("Take {name} out of the queue?"),
                match ids.len() {
                    0 | 1 => "Its file stays.".to_owned(),
                    2 => "Both prints of it go. Its file stays.".to_owned(),
                    count => format!("All {count} prints of it go. Its file stays."),
                },
                "Take out",
                "Keep",
            ),

            Self::Clear { ids } => (
                "Empty the queue?".to_owned(),
                match ids.len() {
                    0 | 1 => "The one print in it goes. Its file stays.".to_owned(),
                    count => format!("All {count} prints in it go. Their files stay."),
                },
                "Empty queue",
                "Keep",
            ),

            Self::Start => {
                let first = starting_the_first(queue)?;
                let name = name_of(queue, 0);

                match session.offer(&first) {
                    Offer::Ask(question) => {
                        return Some(Question {
                            consequence: match what_follows(queue) {
                                Some(follows) => format!("{}\n\n{follows}", question.consequence),
                                None => question.consequence,
                            },
                            ..question
                        });
                    }

                    _ => (
                        format!("Print {name} after this print?"),
                        format!(
                            "It starts by itself once {} is complete. Something has to clear the \
                             bed before that.",
                            printed_now(session)
                        ),
                        "Start queue",
                        "Back",
                    ),
                }
            }

            Self::Order { .. } | Self::Another { .. } | Self::Fewer { .. } | Self::Pause => {
                return None;
            }
        };

        Some(Question {
            title,
            consequence,
            yes: yes.to_owned(),
            no: no.to_owned(),
            is_provisional: false,
        })
    }
}

pub(super) fn what_follows(queue: &PrintQueue) -> Option<String> {
    let others = queue.jobs().len().saturating_sub(1);

    let (is_one, others) = match others {
        0 => return None,
        1 => (true, "The other one".to_owned()),
        others => (
            false,
            format!("The other {}", format::counted(others, "print")),
        ),
    };

    Some(match (queue.goes_on_by_itself()?, is_one) {
        (true, true) => {
            format!(
                "{others} follows by itself once that is complete, so something has to clear the bed."
            )
        }

        (true, false) => format!(
            "{others} follow by themselves, each once the one before is complete, so something has \
             to clear the bed in between."
        ),

        (false, true) => format!("{others} waits until somebody starts the queue again."),
        (false, false) => format!("{others} wait until somebody starts the queue again."),
    })
}

pub(super) fn printed_now(session: &Session) -> &str {
    match session.printer().job().name() {
        "" => "this print",
        name => name,
    }
}

fn starting_the_first(queue: &PrintQueue) -> Option<Action> {
    queue.jobs().first().map(|job| Action::Start {
        file: job.filename.clone(),
    })
}

fn with_the_last_behind(now: &JobQueueStatus, behind: &str) -> Option<OrderJobQueue> {
    let seen: Vec<_> = now
        .queued_jobs
        .iter()
        .map(|job| job.job_id.clone())
        .collect();
    let place = seen.iter().position(|id| id == behind)? + 1;

    let mut wanted = seen.clone();

    let added = wanted.pop()?;

    if place > wanted.len() {
        return None;
    }

    wanted.insert(place, added);
    Some(OrderJobQueue { seen, wanted })
}

fn taking_out(queue: &PrintQueue, ids: &[String]) -> Result<Vec<QueueTask>, Reason> {
    are_all_there(queue, ids)?;
    keeps_who_is_started(queue, ids)?;

    Ok(vec![QueueTask::Remove(UnqueueJobs {
        job_ids: Some(ids.to_vec()),
        all: false,
    })])
}

fn are_all_there(queue: &PrintQueue, ids: &[String]) -> Result<(), Reason> {
    let there = queue
        .jobs()
        .iter()
        .filter(|job| ids.contains(&job.job_id))
        .count();

    if there == ids.len() {
        Ok(())
    } else {
        Err(QueueReason::Changed.into())
    }
}

fn keeps_who_is_started(queue: &PrintQueue, ids: &[String]) -> Result<(), Reason> {
    match queue.being_started() {
        Some(started) if ids.contains(&started.job_id) => Err(being_started(&started.filename)),
        _ => Ok(()),
    }
}

fn being_started(file: &str) -> Reason {
    QueueReason::BeingStarted(file_name(file).to_owned()).into()
}

fn is_last(queue: &PrintQueue, id: &str) -> bool {
    queue.jobs().last().is_some_and(|job| job.job_id == id)
}

fn name_of(queue: &PrintQueue, place: usize) -> String {
    queue
        .jobs()
        .get(place)
        .map_or_else(String::new, |job| file_name(&job.filename).to_owned())
}
