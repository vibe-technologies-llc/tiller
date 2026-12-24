use std::{mem, time::Duration};

use tiller_protocol::{KlippyState, objects::JobState};
use tiller_store::{Ending, Job, JobEnd};

use super::{PrintMet, Reading, Sight};
use crate::sensors::{Measurement, Stage, TrackedField, Tracking};

const MOST_SPOOLS_OF_A_JOB: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Begins,
    GoesOn,
    Ends,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub step: Step,
    pub id: Option<u64>,
    pub job: Job,
}

#[derive(Debug)]
struct Open {
    id: Option<u64>,
    job: Job,
    ending_if_unseen: Ending,
    kept_at: Option<f64>,
}

#[derive(Debug)]
pub struct Recorder {
    open: Option<Open>,
    idle: Option<Reading>,
    fed_from: Option<Vec<i64>>,
    tracking: Tracking,
    stage: Option<Stage>,
    keep_every: Duration,
}

impl Recorder {
    pub fn new(left_open: Option<(u64, Job)>, keep_every: Duration) -> Self {
        Self {
            open: left_open.map(|(id, job)| Open {
                id: Some(id),
                job,
                ending_if_unseen: Ending::Interrupted,
                kept_at: None,
            }),
            idle: None,
            fed_from: None,
            tracking: Tracking::default(),
            stage: None,
            keep_every,
        }
    }

    pub fn that_measures(mut self, fields: Vec<TrackedField>) -> Self {
        self.tracking = Tracking::of(fields);

        if let Some(open) = &mut self.open {
            open.job.measured = self.tracking.go_on(&open.job.measured);
        }

        self
    }

    pub fn that_keeps_nothing() -> Self {
        Self::new(None, Duration::MAX)
    }

    pub fn is_in_a_job(&self) -> bool {
        self.open.is_some()
    }

    pub fn hears(&mut self, measurement: &Measurement) {
        let job = self
            .open
            .as_mut()
            .zip(self.stage)
            .map(|(open, stage)| (open.job.measured.as_mut_slice(), stage));

        self.tracking.hear(measurement, job);
    }

    pub fn look(&mut self, sight: &Sight, now: f64) -> Option<Entry> {
        self.stage = stage_in(sight);

        match sight {
            Sight::Unclear => {
                self.lose_sight();

                None
            }

            Sight::LetGo => {
                self.lose_sight();
                self.end_unseen()
            }

            Sight::Printing(reading) => self.follow(reading, now),

            Sight::NotPrinting { klipper, last } => {
                self.look_at_the_end(*klipper, last.as_ref(), now)
            }
        }
    }

    pub fn is_started_by(&mut self, user: Option<String>) {
        if let Some(open) = &mut self.open {
            open.job.user = user;
        }
    }

    pub fn is_fed_from(&mut self, spool: Option<i64>) {
        self.fed_from = Some(spool.into_iter().collect());

        let Some(open) = &mut self.open else {
            return;
        };
        let spools = open.job.spools.get_or_insert_default();

        if let Some(spool) = spool
            && !spools.contains(&spool)
            && spools.len() < MOST_SPOOLS_OF_A_JOB
        {
            spools.push(spool);
        }
    }

    pub fn is_kept(&mut self, id: u64, kept: Job) {
        if let Some(open) = &mut self.open
            && open.job.is_the_same_as(&kept)
        {
            open.id = Some(id);
            open.job.metadata = kept.metadata;
        }
    }

    fn follow(&mut self, reading: &Reading, now: f64) -> Option<Entry> {
        self.idle = None;

        let Some(open) = &mut self.open else {
            return Some(self.begin(reading, now));
        };

        if !open.met().goes_on_in(reading) {
            return self.end_unseen();
        }

        open.job.take_numbers_from(reading);
        open.ending_if_unseen = Ending::Cancelled;

        let is_kept_lately = open.kept_at.is_some_and(|kept_at| {
            (0.0..=self.keep_every.as_secs_f64()).contains(&(now - kept_at))
        });

        if is_kept_lately {
            return None;
        }

        open.kept_at = Some(now);

        Some(open.entry(Step::GoesOn))
    }

    fn look_at_the_end(
        &mut self,
        klipper: KlippyState,
        last: Option<&Reading>,
        now: f64,
    ) -> Option<Entry> {
        let before = mem::replace(&mut self.idle, last.cloned());

        let Some(open) = &mut self.open else {
            let unseen = last.filter(|last| {
                ending_told_by(last).is_some()
                    && before.is_some_and(|before| !is_the_same_end(&before, last))
            })?;

            return Some(self.begin(unseen, now));
        };

        match klipper {
            KlippyState::Ready => {
                let told = last
                    .filter(|last| open.met().ended_in(last))
                    .and_then(|last| Some((last, ending_told_by(last)?)));

                let Some((last, how)) = told else {
                    return self.end_unseen();
                };

                open.job.take_numbers_from(last);
                self.end(how)
            }

            KlippyState::Shutdown => self.end(Ending::KlippyShutdown),

            KlippyState::Startup | KlippyState::Error | KlippyState::Disconnected => {
                self.lose_sight();
                self.end_unseen()
            }
        }
    }

    fn begin(&mut self, reading: &Reading, now: f64) -> Entry {
        let mut job = Job {
            file: reading.file.clone(),
            user: None,
            start: now - reading.stats.total_duration,
            start_by_klippers_clock: reading.start_by_klippers_clock(),
            total_duration: 0.0,
            print_duration: 0.0,
            filament_used: 0.0,
            end: None,
            metadata: serde_json::Map::new(),
            spools: self.fed_from.clone(),
            measured: self.tracking.begin(),
        };

        job.take_numbers_from(reading);

        self.open
            .insert(Open {
                id: None,
                job,
                ending_if_unseen: Ending::Cancelled,
                kept_at: Some(now),
            })
            .entry(Step::Begins)
    }

    fn end_unseen(&mut self) -> Option<Entry> {
        let how = self.open.as_ref()?.ending_if_unseen;

        self.end(how)
    }

    fn end(&mut self, how: Ending) -> Option<Entry> {
        let mut open = self.open.take()?;

        open.job.end = Some(JobEnd {
            how,
            at: (how != Ending::Interrupted).then_some(open.job.start + open.job.total_duration),
        });

        Some(open.entry(Step::Ends))
    }

    fn lose_sight(&mut self) {
        self.idle = None;

        if let Some(open) = &mut self.open
            && open.ending_if_unseen == Ending::Cancelled
        {
            open.ending_if_unseen = Ending::KlippyDisconnect;
        }
    }
}

impl Open {
    fn entry(&self, step: Step) -> Entry {
        Entry {
            step,
            id: self.id,
            job: self.job.clone(),
        }
    }

    fn met(&self) -> PrintMet<'_> {
        PrintMet {
            file: &self.job.file,
            start_by_klippers_clock: self.job.start_by_klippers_clock,
            total_duration: self.job.total_duration,
        }
    }
}

trait TakesNumbers {
    fn take_numbers_from(&mut self, reading: &Reading);
}

impl TakesNumbers for Job {
    fn take_numbers_from(&mut self, reading: &Reading) {
        self.total_duration = reading.stats.total_duration;
        self.print_duration = reading.stats.print_duration;
        self.filament_used = reading.stats.filament_used;
    }
}

fn stage_in(sight: &Sight) -> Option<Stage> {
    match sight {
        Sight::Printing(reading) if reading.stats.state == JobState::Paused => Some(Stage::Paused),
        Sight::Printing(_) => Some(Stage::Printing),
        Sight::NotPrinting { .. } | Sight::LetGo | Sight::Unclear => None,
    }
}

fn ending_told_by(reading: &Reading) -> Option<Ending> {
    match reading.stats.state {
        JobState::Complete => Some(Ending::Completed),
        JobState::Cancelled => Some(Ending::Cancelled),
        JobState::Error => Some(Ending::Error),
        JobState::Standby | JobState::Printing | JobState::Paused => None,
    }
}

fn is_the_same_end(before: &Reading, last: &Reading) -> bool {
    before.file == last.file
        && before.stats.state == last.stats.state
        && before.stats.total_duration.to_bits() == last.stats.total_duration.to_bits()
}

#[cfg(test)]
mod tests;
