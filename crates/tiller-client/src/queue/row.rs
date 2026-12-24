use std::{ops::Range, time::Duration};

use super::{
    PrintQueue,
    estimate::{Needs, duration, ends_at, starts_at},
    work::TILLER,
};
use crate::{Session, format::UNKNOWN, picture, printer::file_name};

const BETWEEN_FACTS: &str = " · ";
const BEING_STARTED: &str = "Being started";
const NEXT: &str = "Next";
const TAKEN_OUT: &str = "It is out of the queue";

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct QueueRow {
    pub id: String,
    pub file: String,
    pub name: String,
    pub folder: String,
    pub picture: Option<String>,
    pub count: usize,
    pub time: String,
    pub time_each: Option<String>,
    pub filament: String,
    pub ends: String,
    pub note: Option<&'static str>,
    pub by: Option<String>,
    pub is_being_started: bool,
    pub in_short: String,
    pub in_words: String,
}

impl QueueRow {
    pub fn place_making_way(row: usize, from: usize, gap: usize) -> usize {
        if row == from {
            if gap > from { gap - 1 } else { gap }
        } else if (gap..from).contains(&row) {
            row + 1
        } else if row > from && row < gap {
            row - 1
        } else {
            row
        }
    }

    pub fn how_many(session: &Session) -> usize {
        session.queue().rows().len()
    }

    pub fn of_those(
        session: &Session,
        wanted: Range<usize>,
        pixels: u32,
        now: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Vec<Self> {
        let queue = session.queue();
        let clock = session.units().clock;
        let mut begins = starts_at(session, now);

        queue
            .rows()
            .iter()
            .take(wanted.end)
            .cloned()
            .enumerate()
            .filter_map(|(at, jobs)| {
                let needs = Needs::of(queue, jobs.clone());
                let end = begins
                    .zip(needs.whole_time())
                    .map(|(begins, takes)| begins + takes);

                begins = end;

                wanted.contains(&at).then(|| {
                    let ends = end.map(|end| ends_at(end, now, clock, &seconds_east));

                    Self::of(queue, at, &jobs, &needs, ends, pixels)
                })
            })
            .collect()
    }

    fn of(
        queue: &PrintQueue,
        at: usize,
        jobs: &Range<usize>,
        needs: &Needs,
        ends: Option<String>,
        pixels: u32,
    ) -> Self {
        let first = &queue.jobs()[jobs.start];
        let file = &first.filename;
        let name = file_name(file).to_owned();
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
        let count = jobs.len();

        let is_being_started = at == 0 && queue.being_started().is_some();
        let note = match at {
            0 if is_being_started => Some(BEING_STARTED),
            0 => Some(NEXT),
            _ => None,
        };

        let by = queued_by(queue, jobs.clone());

        let time = needs.time.shown(duration);
        let filament = needs.filament();
        let time_each = (count > 1)
            .then(|| {
                Needs::of(queue, jobs.start..jobs.start + 1)
                    .time
                    .shown(duration)
            })
            .flatten();

        let short = [
            (count > 1).then(|| format!("×{count}")),
            time.clone(),
            ends.as_ref().map(|ends| format!("done {ends}")),
            filament.clone(),
        ];
        let told = [
            note.map(str::to_owned),
            by.clone(),
            (count > 1).then(|| format!("{count} times")),
            time.as_ref().map(|time| format!("takes {time}")),
            filament.clone(),
            ends.as_ref()
                .map(|ends| format!("done about {}", ends.trim_start_matches(['≈', ' ']))),
        ];
        let place = if folder.is_empty() {
            String::new()
        } else {
            format!(", in {folder}")
        };
        let told = told.into_iter().flatten().collect::<Vec<_>>().join(", ");

        Self {
            in_short: short
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(BETWEEN_FACTS),
            in_words: if told.is_empty() {
                format!("{name}{place}")
            } else {
                format!("{name}{place}. {told}")
            },
            picture: queue.details(file).and_then(|told| {
                picture::choose(
                    &told.details.thumbnails,
                    Some(told.modified),
                    folder,
                    pixels,
                )
            }),
            id: first.job_id.clone(),
            file: file.clone(),
            folder: folder.to_owned(),
            time: time.unwrap_or_else(|| UNKNOWN.to_owned()),
            filament: filament.unwrap_or_else(|| UNKNOWN.to_owned()),
            ends: ends.unwrap_or_else(|| UNKNOWN.to_owned()),
            name,
            count,
            time_each,
            note,
            by,
            is_being_started,
        }
    }

    pub fn place(&self) -> String {
        let folder = Some(self.folder.as_str()).filter(|folder| !folder.is_empty());

        let parts = match self.note {
            Some(note) => [Some(note), self.by.as_deref()],
            None => [self.by.as_deref(), folder],
        };

        parts
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(BETWEEN_FACTS)
    }
}

fn queued_by(queue: &PrintQueue, jobs: Range<usize>) -> Option<String> {
    let count = jobs.len();
    let mut people: Vec<(&str, usize)> = Vec::new();

    for job in &queue.jobs()[jobs] {
        let Some(name) = queue.who_queued(&job.job_id) else {
            continue;
        };

        match people.iter_mut().find(|(there, _)| *there == name) {
            Some((_, times)) => *times += 1,
            None => people.push((name, 1)),
        }
    }

    match people[..] {
        [] => None,
        [(name, times)] if times == count => Some(format!("by {name}")),
        _ => Some(
            people
                .iter()
                .map(|(name, times)| format!("{times} by {name}"))
                .collect::<Vec<_>>()
                .join(", "),
        ),
    }
}

impl PrintQueue {
    pub fn place_in_words(&self, id: &str) -> String {
        match self.row_of(id).zip(self.row_with(id)) {
            Some((at, jobs)) => format!(
                "{} is number {} of {} now",
                file_name(&self.jobs()[jobs.start].filename),
                at + 1,
                self.count_of_rows()
            ),

            None => TAKEN_OUT.to_owned(),
        }
    }

    pub fn count_in_words(&self, id: &str) -> String {
        match self.row_with(id) {
            Some(jobs) => format!(
                "{} is lined up {} now",
                file_name(&self.jobs()[jobs.start].filename),
                match jobs.len() {
                    1 => "once".to_owned(),
                    count => format!("{count} times"),
                }
            ),

            None => TAKEN_OUT.to_owned(),
        }
    }
}

impl QueueRow {
    pub fn hint(session: &Session, has_keys: bool) -> String {
        let moving = if !session.has_component(TILLER) {
            "Drag a print to the front to bring it there. This server knows no other move."
        } else if has_keys {
            "Drag a print to move it, or press Alt and an arrow key."
        } else {
            "Drag a print by its dots to move it."
        };
        let keys = if has_keys {
            " Plus and minus change how often it is printed, Delete takes it out."
        } else {
            ""
        };

        format!("{moving}{keys}")
    }
}
