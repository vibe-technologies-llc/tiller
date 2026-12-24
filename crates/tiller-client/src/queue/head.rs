use std::time::Duration;

use tiller_protocol::calls::job_queue::QueueState;

use super::{
    PrintQueue, QueueWork,
    estimate::{Needs, duration, ends_at, starts_at},
    work::{printed_now, what_follows},
};
use crate::{Action, Clock, Deed, Fact, Session, Tone, printer::file_name};

#[derive(Clone, Debug, PartialEq)]
pub struct QueueHead {
    pub headline: String,
    pub tone: Tone,
    pub why: Option<String>,
    pub words: String,
    pub facts: Vec<Fact>,
    pub deed: Deed,
    pub clearing: Deed,
}

impl QueueHead {
    pub fn of(
        session: &Session,
        now: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Option<Self> {
        let queue = session.queue();
        let first = file_name(&queue.jobs().first()?.filename);

        let clock = session.units().clock;
        let halted = queue.halted();
        let is_printing = session.printer().has_a_job();

        let (headline, tone) = match queue.state() {
            QueueState::Loading | QueueState::Starting => (format!("Starting {first}"), Tone::Good),
            QueueState::Ready if is_printing => ("Goes on after this print".to_owned(), Tone::Good),
            QueueState::Paused if halted.is_some() => ("Paused".to_owned(), Tone::Warning),
            QueueState::Paused => ("Paused".to_owned(), Tone::Quiet),

            QueueState::Ready | QueueState::Unrecognised => {
                ("Waiting to be started".to_owned(), Tone::Quiet)
            }
        };

        let is_followed = !session.summary().is_trouble;
        let begins = is_followed.then(|| starts_at(session, now)).flatten();

        Some(Self {
            headline,
            tone: if is_followed { tone } else { Tone::Quiet },
            why: halted.map(|halted| halted.in_words(now, clock, &seconds_east)),
            words: words(session, queue, first),
            facts: facts(queue, begins, now, clock, seconds_east),
            deed: deed(queue, is_printing),
            clearing: deed_of(QueueWork::clear(queue)),
        })
    }
}

fn words(session: &Session, queue: &PrintQueue, first: &str) -> String {
    if session.summary().is_trouble {
        return session
            .offer(&Action::Queue(QueueWork::Start))
            .reason()
            .map_or_else(String::new, |reason| format!("{reason}."));
    }

    let is_printing = session.printer().has_a_job();

    match queue.state() {
        QueueState::Loading | QueueState::Starting => what_follows(queue).unwrap_or_default(),

        QueueState::Ready if is_printing => format!(
            "{first} starts by itself once {} is complete. Something has to clear the bed before \
             that.",
            printed_now(session)
        ),

        _ if is_printing && queue.goes_on_by_itself() == Some(false) => {
            "It does not go on by itself. Start it once this print is over.".to_owned()
        }

        _ if is_printing => {
            "Nothing starts after this print until somebody starts the queue.".to_owned()
        }

        _ => match what_follows(queue) {
            Some(follows) => format!("Starting it prints {first}. {follows}"),
            None => format!("Starting it prints {first}."),
        },
    }
}

fn facts(
    queue: &PrintQueue,
    begins: Option<Duration>,
    now: Duration,
    clock: Clock,
    seconds_east: impl Fn(Duration) -> i32,
) -> Vec<Fact> {
    let needs = Needs::of(queue, 0..queue.jobs().len());
    let done = begins
        .zip(needs.whole_time())
        .map(|(begins, takes)| ends_at(begins + takes, now, clock, seconds_east));

    let facts = [
        ("Prints", Some(queue.jobs().len().to_string())),
        ("Time", needs.time.shown(duration)),
        ("Filament", needs.filament()),
        ("Done", done),
    ];

    facts
        .into_iter()
        .filter_map(|(label, value)| value.map(|value| Fact { label, value }))
        .collect()
}

fn deed(queue: &PrintQueue, is_printing: bool) -> Deed {
    let waits_for_a_start = match queue.state() {
        QueueState::Paused => true,
        QueueState::Ready | QueueState::Unrecognised => !is_printing,
        QueueState::Loading | QueueState::Starting => false,
    };

    deed_of(Action::Queue(if waits_for_a_start {
        QueueWork::Start
    } else {
        QueueWork::Pause
    }))
}

fn deed_of(action: Action) -> Deed {
    Deed {
        label: action.label(),
        action,
    }
}
