use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    mem,
};

use tiller_config::JobQueueSection;
use tiller_files::{FileVersion, RelativePath};
use tiller_protocol::calls::job_queue::{
    JobQueueAction, JobQueueChange, JobQueueStatus, QueueState, QueuedJob,
};

use super::Halt;
use crate::ApiError;

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub id: String,
    pub file: RelativePath,
    pub version: FileVersion,
    pub user: Option<String>,
    pub added: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Completion,
    Startup,
    Person,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Load {
    pub id: u64,
    pub cause: Cause,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Printer {
    Idle,
    Busy,
    Away,
    PerhapsPrinting,
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Changed(JobQueueChange),
    Halted(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Brake {
    Off,
    AfterTrouble,
    AfterARestart,
    ByAPerson,
}

#[derive(Debug)]
struct Running {
    load: Load,
    given_away: Option<String>,
    is_with_klipper: bool,
}

#[derive(Debug)]
pub struct Queue {
    jobs: VecDeque<Job>,
    state: QueueState,
    brake: Brake,
    running: Option<Running>,
    last_load: u64,
    times_called_off: u64,
    news: Vec<News>,
    is_automatic: bool,
    loads_on_startup: bool,
    most: usize,
}

impl Queue {
    pub fn new(section: &JobQueueSection, most: usize, kept: Vec<Job>) -> Self {
        Self {
            brake: if kept.is_empty() {
                Brake::Off
            } else {
                Brake::AfterARestart
            },
            jobs: kept.into(),
            state: QueueState::Paused,
            running: None,
            last_load: 0,
            times_called_off: 0,
            news: Vec::new(),
            is_automatic: section.automatic_transition,
            loads_on_startup: section.load_on_startup,
            most,
        }
    }

    pub fn status(&self, now: f64) -> JobQueueStatus {
        JobQueueStatus {
            queued_jobs: self.listed(now),
            queue_state: self.state,
        }
    }

    pub fn state(&self) -> QueueState {
        self.state
    }

    pub fn queued_by(&self) -> BTreeMap<String, String> {
        self.jobs
            .iter()
            .filter_map(|job| Some((job.id.clone(), job.user.clone()?)))
            .collect()
    }

    pub fn times_called_off(&self) -> u64 {
        self.times_called_off
    }

    pub fn load(&self) -> Option<Load> {
        self.running.as_ref().map(|running| running.load)
    }

    pub fn jobs_to_keep(&self) -> Vec<Job> {
        let given_away = self
            .running
            .as_ref()
            .and_then(|running| running.given_away.as_deref());

        self.jobs
            .iter()
            .filter(|job| Some(job.id.as_str()) != given_away)
            .cloned()
            .collect()
    }

    pub fn take_news(&mut self) -> Vec<News> {
        mem::take(&mut self.news)
    }

    pub fn add(
        &mut self,
        jobs: Vec<Job>,
        reset: bool,
        a_print_goes_on: bool,
        now: f64,
    ) -> Result<(), ApiError> {
        let kept = if reset { 0 } else { self.jobs.len() };

        if kept + jobs.len() > self.most {
            return Err(ApiError::JobQueueFull(self.most));
        }

        let has_changed = !jobs.is_empty() || (reset && !self.jobs.is_empty());

        if reset {
            self.keep_only(|_| false);
        }

        self.jobs.extend(jobs);

        if has_changed {
            self.tell_jobs(JobQueueAction::JobsAdded, now);
        }

        if self.is_automatic
            && a_print_goes_on
            && self.brake == Brake::Off
            && self.state == QueueState::Paused
        {
            self.enter(QueueState::Ready);
        }

        Ok(())
    }

    pub fn remove(&mut self, is_unwanted: impl Fn(&str) -> bool, now: f64) {
        let before = self.jobs.len();

        self.keep_only(|job| !is_unwanted(&job.id));

        if self.jobs.len() < before {
            self.tell_jobs(JobQueueAction::JobsRemoved, now);
        }
    }

    pub fn jump(&mut self, id: &str, now: f64) -> Result<(), ApiError> {
        let place = self
            .jobs
            .iter()
            .position(|job| job.id == id)
            .ok_or_else(|| ApiError::QueuedJobMissing(id.to_owned()))?;

        if let Some(job) = self.jobs.remove(place) {
            self.jobs.push_front(job);
        }

        if place > 0 {
            self.tell_jobs(JobQueueAction::StateChanged, now);
        }

        Ok(())
    }

    pub fn order(&mut self, seen: &[String], wanted: &[String], now: f64) -> Result<(), ApiError> {
        if !self.jobs.iter().map(|job| &job.id).eq(seen) {
            return Err(ApiError::JobQueueChanged(self.status(now)));
        }

        let places: HashMap<_, _> = wanted
            .iter()
            .enumerate()
            .map(|(place, id)| (id.as_str(), place))
            .collect();
        let is_whole = wanted.len() == self.jobs.len()
            && self
                .jobs
                .iter()
                .all(|job| places.contains_key(job.id.as_str()));

        if !is_whole {
            return Err(ApiError::JobOrderIncomplete);
        }

        if let Some((place, job)) = self.job_with_klipper()
            && places[job.id.as_str()] != place
        {
            return Err(ApiError::QueuedJobStarting(job.file.to_string()));
        }

        self.jobs
            .make_contiguous()
            .sort_by_key(|job| places[job.id.as_str()]);

        if seen != wanted {
            self.tell_jobs(JobQueueAction::StateChanged, now);
        }

        Ok(())
    }

    pub fn pause(&mut self) {
        self.times_called_off += 1;
        self.brake = Brake::ByAPerson;
        self.stop();
    }

    pub fn start(&mut self, printer: Printer, called_off_when_asked: u64) {
        if printer == Printer::PerhapsPrinting || self.times_called_off != called_off_when_asked {
            return;
        }

        self.brake = Brake::Off;

        if matches!(self.state, QueueState::Loading | QueueState::Starting) {
            return;
        }

        match printer {
            Printer::Idle if self.has_a_job_to_load() => self.begin_to_load(Cause::Person),
            Printer::Busy if self.has_a_job_to_come() => self.enter(QueueState::Ready),
            _ => self.enter(QueueState::Paused),
        }
    }

    pub fn halt(&mut self, why: &Halt, a_print_was_on: bool) {
        let is_news = self.state != QueueState::Paused && !self.jobs.is_empty();

        self.times_called_off += 1;

        if self.brake == Brake::Off && (a_print_was_on || !self.jobs.is_empty()) {
            self.brake = Brake::AfterTrouble;
        }

        self.stop();

        if is_news {
            self.news.push(News::Halted(why.to_string()));
        }
    }

    pub fn a_print_begins(&mut self, file: &str) {
        if self.state == QueueState::Loading {
            self.halt(
                &Halt::AnotherPrint {
                    file: file.to_owned(),
                },
                true,
            );
        } else if self.jobs.is_empty()
            && matches!(self.brake, Brake::AfterTrouble | Brake::AfterARestart)
        {
            self.brake = Brake::Off;
        }
    }

    pub fn a_print_is_complete(&mut self) {
        if self.state != QueueState::Ready {
            return;
        }

        if self.is_automatic && self.has_a_job_to_load() {
            self.begin_to_load(Cause::Completion);
        } else {
            self.enter(QueueState::Paused);
        }
    }

    pub fn klipper_started_afresh(&mut self) {
        if self.loads_on_startup && self.brake == Brake::Off && self.has_a_job_to_load() {
            self.begin_to_load(Cause::Startup);
        }
    }

    pub fn say_what_a_restart_left_waiting(&mut self) {
        if self.brake == Brake::AfterARestart && !self.jobs.is_empty() {
            self.brake = Brake::AfterTrouble;
            self.news.push(News::Halted(Halt::StartedAgain.to_string()));
        }
    }

    pub fn due_in(&self, load: Load) -> Option<Job> {
        self.is_loading(load)
            .then(|| self.jobs.front().cloned())
            .flatten()
    }

    pub fn give_away_next(&mut self, load: Load) -> Option<Job> {
        let due = self.due_in(load)?;

        self.running.as_mut()?.given_away = Some(due.id.clone());

        Some(due)
    }

    pub fn may_start(&mut self, load: Load, job: &str) -> bool {
        let is_due = self.due_in(load).is_some_and(|due| due.id == job);

        let Some(running) = self
            .running
            .as_mut()
            .filter(|running| is_due && running.given_away.as_deref() == Some(job))
        else {
            return false;
        };

        running.is_with_klipper = true;
        self.enter(QueueState::Starting);

        true
    }

    pub fn is_started(&mut self, load: Load, job: &str, now: f64) {
        if self.load() != Some(load) {
            return;
        }

        self.running = None;
        self.jobs.retain(|queued| queued.id != job);

        if matches!(self.state, QueueState::Starting | QueueState::Ready) {
            self.state = if self.has_a_job_to_come() {
                QueueState::Ready
            } else {
                QueueState::Paused
            };
        }

        self.tell_jobs(JobQueueAction::JobLoaded, now);
    }

    pub fn is_not_started(&mut self, load: Load, why: &Halt) {
        if self.load() == Some(load) {
            self.running = None;
            self.halt(why, false);
        }
    }

    fn begin_to_load(&mut self, cause: Cause) {
        self.last_load += 1;
        self.running = Some(Running {
            load: Load {
                id: self.last_load,
                cause,
            },
            given_away: None,
            is_with_klipper: false,
        });
        self.enter(QueueState::Loading);
    }

    fn stop(&mut self) {
        self.running.take_if(|running| !running.is_with_klipper);
        self.enter(QueueState::Paused);
    }

    fn job_with_klipper(&self) -> Option<(usize, &Job)> {
        let running = self
            .running
            .as_ref()
            .filter(|running| running.is_with_klipper)?;

        self.jobs
            .iter()
            .enumerate()
            .find(|(_, job)| running.given_away.as_ref() == Some(&job.id))
    }

    fn is_loading(&self, load: Load) -> bool {
        self.state == QueueState::Loading && self.load() == Some(load)
    }

    fn has_a_job_to_load(&self) -> bool {
        self.running.is_none() && !self.jobs.is_empty()
    }

    fn has_a_job_to_come(&self) -> bool {
        self.is_automatic && !self.jobs.is_empty()
    }

    fn keep_only(&mut self, is_kept: impl Fn(&Job) -> bool) {
        let is_the_due_one_deleted =
            self.state == QueueState::Loading && self.jobs.front().is_some_and(|due| !is_kept(due));

        self.jobs.retain(is_kept);

        if is_the_due_one_deleted {
            self.halt(&Halt::JobDeleted, false);
        }
    }

    fn enter(&mut self, state: QueueState) {
        if self.state != state {
            self.state = state;
            self.tell(JobQueueAction::StateChanged, None);
        }
    }

    fn tell_jobs(&mut self, action: JobQueueAction, now: f64) {
        self.tell(action, Some(self.listed(now)));
    }

    fn tell(&mut self, action: JobQueueAction, updated_queue: Option<Vec<QueuedJob>>) {
        self.news.push(News::Changed(JobQueueChange {
            action,
            updated_queue,
            queue_state: self.state,
        }));
    }

    fn listed(&self, now: f64) -> Vec<QueuedJob> {
        self.jobs
            .iter()
            .map(|job| QueuedJob {
                filename: job.file.to_string(),
                job_id: job.id.clone(),
                time_added: job.added,
                time_in_queue: (now - job.added).max(0.0),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
