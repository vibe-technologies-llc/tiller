use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

use tiller_protocol::calls::{
    files::{FileChange, GcodeMetadata},
    job_queue::{JobQueueChange, JobQueueStatus, QueuePeople, QueueState, QueuedJob},
    server::ServerConfig,
};

use super::Halted;
use crate::{FilePath, reply::Reply};

const MOST_DETAILS_AT_ONCE: usize = 6;
const SECTION: &str = "job_queue";
const GOES_ON_BY_ITSELF: &str = "automatic_transition";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    Status,
    People,
    Settings,
    Details(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Unread,
    Read,
    Stale,
    Absent,
    Failed(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Look {
    #[default]
    Due,
    UnderWay,
    Done,
}

#[derive(Clone, Debug)]
struct LookedUp<T> {
    found: Option<T>,
    look: Look,
}

#[derive(Clone, Copy, Debug)]
struct Awaited {
    is_outdated: bool,
}

#[derive(Debug, Default)]
pub struct PrintQueue {
    is_used: bool,
    stage: Stage,
    awaited: Option<Awaited>,
    jobs: Vec<QueuedJob>,
    places: HashMap<String, usize>,
    rows: Vec<Range<usize>>,
    state: QueueState,
    was_seen_to_change: bool,
    halted: Option<Halted>,
    goes_on_by_itself: LookedUp<bool>,
    people: HashMap<String, String>,
    asked_who: HashSet<String>,
    files: HashMap<String, LookedUp<Arc<GcodeMetadata>>>,
    revision: u64,
}

impl<T> Default for LookedUp<T> {
    fn default() -> Self {
        Self {
            found: None,
            look: Look::Due,
        }
    }
}

impl<T> LookedUp<T> {
    fn begin(&mut self) -> bool {
        let is_due = self.look == Look::Due;

        if is_due {
            self.look = Look::UnderWay;
        }

        is_due
    }

    fn end(&mut self, found: Option<T>) {
        self.found = found;

        if self.look == Look::UnderWay {
            self.look = Look::Done;
        }
    }
}

impl PrintQueue {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn jobs(&self) -> &[QueuedJob] {
        &self.jobs
    }

    pub fn state(&self) -> QueueState {
        self.state
    }

    pub fn is_absent(&self) -> bool {
        self.stage == Stage::Absent
    }

    pub fn is_known(&self) -> bool {
        matches!(self.stage, Stage::Read | Stage::Stale)
    }

    pub fn problem(&self) -> Option<&str> {
        match &self.stage {
            Stage::Failed(words) => Some(words),
            _ => None,
        }
    }

    pub fn goes_on_by_itself(&self) -> Option<bool> {
        self.goes_on_by_itself.found
    }

    pub(crate) fn is_used(&self) -> bool {
        self.is_used
    }

    pub(super) fn rows(&self) -> &[Range<usize>] {
        &self.rows
    }

    pub(super) fn place_of(&self, id: &str) -> Option<usize> {
        self.places.get(id).copied()
    }

    pub(super) fn halted(&self) -> Option<&Halted> {
        self.halted
            .as_ref()
            .filter(|_| self.state == QueueState::Paused)
    }

    pub(super) fn who_queued(&self, id: &str) -> Option<&str> {
        self.people.get(id).map(String::as_str)
    }

    pub(super) fn details(&self, file: &str) -> Option<&GcodeMetadata> {
        self.files.get(file)?.found.as_deref()
    }

    pub(super) fn being_started(&self) -> Option<&QueuedJob> {
        self.jobs
            .first()
            .filter(|_| matches!(self.state, QueueState::Loading | QueueState::Starting))
    }

    pub(crate) fn want(&mut self) {
        self.is_used = true;
        self.look_again();
    }

    pub(crate) fn look_again(&mut self) {
        if self.stage == Stage::Read {
            self.stage = Stage::Stale;
        }

        self.outdate_what_is_on_its_way();
    }

    pub(crate) fn try_again(&mut self) {
        if matches!(self.stage, Stage::Absent | Stage::Failed(_)) {
            self.stage = Stage::Unread;
            self.changed();
        }
    }

    pub(crate) fn lost(&mut self) {
        if self.stage != Stage::Unread {
            self.stage = if self.is_known() {
                Stage::Stale
            } else {
                Stage::Unread
            };
        }

        self.awaited = None;
        self.halted = None;
        self.was_seen_to_change = false;
        self.goes_on_by_itself.look = Look::Due;
        self.asked_who.clear();

        for looked_up in self.files.values_mut() {
            looked_up.look = Look::Due;
        }

        self.changed();
    }

    pub(crate) fn is_not_served(&mut self) {
        if self.stage != Stage::Absent {
            self.stage = Stage::Absent;
            self.changed();
        }
    }

    pub(crate) fn next_reading(&mut self, tells_who: bool) -> Option<Reading> {
        if !self.is_used {
            return None;
        }

        if self.awaited.is_none() && matches!(self.stage, Stage::Unread | Stage::Stale) {
            self.awaited = Some(Awaited { is_outdated: false });

            return Some(Reading::Status);
        }

        if !self.is_known() {
            return None;
        }

        if tells_who && self.is_somebody_not_asked_about() {
            self.asked_who
                .extend(self.jobs.iter().map(|job| job.job_id.clone()));

            return Some(Reading::People);
        }

        if self.goes_on_by_itself.begin() {
            return Some(Reading::Settings);
        }

        self.next_file_to_look_up().map(Reading::Details)
    }

    fn is_somebody_not_asked_about(&self) -> bool {
        self.jobs
            .iter()
            .any(|job| !self.asked_who.contains(&job.job_id))
    }

    fn next_file_to_look_up(&mut self) -> Option<String> {
        let under_way = self
            .files
            .values()
            .filter(|looked_up| looked_up.look == Look::UnderWay)
            .count();

        if under_way >= MOST_DETAILS_AT_ONCE {
            return None;
        }

        let files = &mut self.files;

        self.jobs
            .iter()
            .map(|job| &job.filename)
            .find(|file| files.get_mut(*file).is_some_and(LookedUp::begin))
            .cloned()
    }

    pub(crate) fn took_the_status(&mut self, reply: Reply<JobQueueStatus>) {
        let Some(awaited) = self.awaited.take() else {
            return;
        };

        let is_overtaken_by_what_was_heard = awaited.is_outdated && self.is_known();

        self.stage = match reply {
            Reply::Told(status) => {
                if !is_overtaken_by_what_was_heard {
                    self.hold(status.queued_jobs);
                    self.state = status.queue_state;
                }

                if awaited.is_outdated {
                    Stage::Stale
                } else {
                    Stage::Read
                }
            }

            Reply::NotServed => Stage::Absent,
            Reply::Failed(words) => Stage::Failed(words),
        };
        self.changed();
    }

    pub(crate) fn took_the_people(&mut self, reply: Reply<QueuePeople>) {
        if let Reply::Told(told) = reply {
            self.people.extend(
                told.people
                    .into_iter()
                    .filter(|(id, _)| self.places.contains_key(id)),
            );
            self.changed();
        }
    }

    pub(crate) fn took_the_settings(&mut self, reply: Reply<ServerConfig>) {
        let found = match reply {
            Reply::Told(told) => told
                .config
                .get(SECTION)
                .and_then(|section| section.get(GOES_ON_BY_ITSELF))
                .and_then(serde_json::Value::as_bool),

            Reply::NotServed | Reply::Failed(_) => None,
        };

        self.goes_on_by_itself.end(found);
        self.changed();
    }

    pub(crate) fn took_the_details(&mut self, file: &str, reply: Reply<GcodeMetadata>) {
        if let Some(looked_up) = self.files.get_mut(file) {
            looked_up.end(match reply {
                Reply::Told(metadata) => Some(Arc::new(metadata)),
                Reply::NotServed | Reply::Failed(_) => None,
            });
            self.changed();
        }
    }

    pub(crate) fn heard_of(&mut self, change: JobQueueChange) {
        if !self.is_used {
            return;
        }

        self.outdate_what_is_on_its_way();

        if !self.is_known() {
            return;
        }

        if let Some(jobs) = change.updated_queue {
            self.hold(jobs);
        }

        if self.state != change.queue_state {
            self.state = change.queue_state;
            self.halted = None;
            self.was_seen_to_change = true;
        }

        self.changed();
    }

    pub(crate) fn heard_why(&mut self, halted: Halted) {
        if self.is_used {
            self.halted = Some(halted);
            self.changed();
        }
    }

    pub(crate) fn learn_why(&mut self, halted: impl FnOnce() -> Option<Halted>) {
        let is_not_known =
            self.is_known() && self.halted.is_none() && self.state == QueueState::Paused;

        if is_not_known
            && !self.was_seen_to_change
            && let Some(halted) = halted()
        {
            self.halted = Some(halted);
            self.changed();
        }
    }

    pub(crate) fn follow_a_file(&mut self, change: &FileChange) {
        let places: Vec<_> = [
            Some((&change.item.root, &change.item.path)),
            change
                .source_item
                .as_ref()
                .map(|source| (&source.root, &source.path)),
        ]
        .into_iter()
        .flatten()
        .filter_map(|(root, path)| FilePath::in_root(root, path))
        .collect();

        for (file, looked_up) in &mut self.files {
            let is_touched = FilePath::of_a_gcode(file)
                .is_some_and(|file| places.iter().any(|place| place.covers(&file)));

            if is_touched {
                looked_up.look = Look::Due;
            }
        }
    }

    fn outdate_what_is_on_its_way(&mut self) {
        if let Some(awaited) = &mut self.awaited {
            awaited.is_outdated = true;
        }
    }

    fn hold(&mut self, jobs: Vec<QueuedJob>) {
        let queued: HashSet<_> = jobs.iter().map(|job| job.filename.as_str()).collect();

        self.files.retain(|file, _| queued.contains(file.as_str()));

        for file in queued {
            if !self.files.contains_key(file) {
                self.files.insert(file.to_owned(), LookedUp::default());
            }
        }

        self.places = jobs
            .iter()
            .enumerate()
            .map(|(place, job)| (job.job_id.clone(), place))
            .collect();
        self.people.retain(|id, _| self.places.contains_key(id));
        self.asked_who.retain(|id| self.places.contains_key(id));
        self.jobs = jobs;
    }

    fn changed(&mut self) {
        self.rows = self.jobs_in_rows();
        self.revision += 1;
    }
}
