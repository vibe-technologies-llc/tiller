use std::time::Duration;

use tiller_protocol::calls::spoolman::{PendingReport, SpoolmanAnswer, SpoolmanStatus};

use super::spool::Spool;
use crate::{reading_look::ReadingLook, reply::Reply};

const SETTLES_AFTER: Duration = Duration::from_secs(10);
const NOT_FOUND: u16 = 404;
const UNKNOWN_LIST: &str = "Spoolman answered in a shape this app does not know.";
const NOT_SERVED: &str = "The server does not answer for Spoolman.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    Status,
    Active(i64),
    List,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Held {
    Unread,
    Spool(Box<Spool>),
    Gone,
    Failed(String),
}

#[derive(Default)]
struct Told {
    active: Option<i64>,
    pending: Vec<PendingReport>,
}

#[derive(Default)]
struct OpenList {
    spools: Option<Vec<Spool>>,
    problem: Option<String>,
    look: ReadingLook,
}

#[derive(Default)]
pub struct Spools {
    is_served: bool,
    is_used: bool,
    connected: Option<bool>,
    told: Option<Told>,
    held: Option<Held>,
    status_problem: Option<String>,
    list: Option<OpenList>,
    status_look: ReadingLook,
    active_look: ReadingLook,
    settles_at: Option<Duration>,
    was_printing: bool,
    revision: u64,
}

impl Spools {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_served(&self) -> bool {
        self.is_served
    }

    pub(super) fn is_known(&self) -> bool {
        self.told.is_some()
    }

    pub(super) fn connected(&self) -> Option<bool> {
        self.connected
    }

    pub(super) fn active(&self) -> Option<i64> {
        self.told.as_ref().and_then(|told| told.active)
    }

    pub(super) fn held(&self) -> &Held {
        self.held.as_ref().unwrap_or(&Held::Unread)
    }

    pub(super) fn pending_of(&self, spool: i64) -> f64 {
        self.told
            .iter()
            .flat_map(|told| &told.pending)
            .filter(|report| report.spool_id == spool)
            .map(|report| report.filament_used)
            .sum()
    }

    pub(super) fn status_problem(&self) -> Option<&str> {
        self.status_problem.as_deref()
    }

    pub(super) fn list(&self) -> Option<&[Spool]> {
        self.list.as_ref()?.spools.as_deref()
    }

    pub(super) fn list_problem(&self) -> Option<&str> {
        self.list.as_ref()?.problem.as_deref()
    }

    pub(crate) fn is_used(&self) -> bool {
        self.is_used
    }

    pub(crate) fn served_by(&mut self, is_served: bool) {
        if self.is_served != is_served {
            self.is_served = is_served;
            self.changed();
        }
    }

    pub(crate) fn want(&mut self) {
        self.is_used = true;
    }

    pub(crate) fn open_the_list(&mut self) {
        let list = self.list.get_or_insert_default();

        self.is_used = true;
        list.problem = None;
        list.look.again();
        self.changed();
    }

    pub(crate) fn close_the_list(&mut self) {
        self.list = None;
        self.changed();
    }

    pub(crate) fn look_again(&mut self) {
        self.status_look.again();
        self.active_look.again();
        self.look_at_the_list_again();
    }

    pub(crate) fn lost(&mut self) {
        self.connected = None;
        self.settles_at = None;
        self.status_look = ReadingLook::Due;
        self.active_look = ReadingLook::Due;

        if let Some(list) = &mut self.list {
            list.look = ReadingLook::Due;
        }

        self.changed();
    }

    pub(crate) fn try_again(&mut self) {
        self.status_problem = None;

        if let Some(list) = &mut self.list {
            list.problem = None;
        }

        if matches!(self.held, Some(Held::Failed(_))) {
            self.held = None;
        }

        self.look_again();
        self.changed();
    }

    pub(crate) fn next_reading(&mut self) -> Option<Reading> {
        if self.status_look.begin() {
            return Some(Reading::Status);
        }

        if self.connected != Some(true) {
            return None;
        }

        if let Some(spool) = self.active()
            && self.active_look.begin()
        {
            return Some(Reading::Active(spool));
        }

        self.list
            .as_mut()
            .is_some_and(|list| list.look.begin())
            .then_some(Reading::List)
    }

    pub(crate) fn took_the_status(&mut self, reply: Reply<SpoolmanStatus>) {
        self.status_look.end();

        match reply {
            Reply::Told(status) => {
                self.status_problem = None;
                self.is_connected_now(status.spoolman_connected);
                self.has_the_active(status.spool_id);
                self.told.get_or_insert_default().pending = status.pending_reports;
            }

            Reply::NotServed => self.status_problem = Some(NOT_SERVED.to_owned()),
            Reply::Failed(words) => self.status_problem = Some(words),
        }

        self.changed();
    }

    pub(crate) fn took_the_active(&mut self, spool: i64, reply: Reply<SpoolmanAnswer>) {
        self.active_look.end();

        if self.active() != Some(spool) {
            self.active_look.again();
            return;
        }

        let held = match reply {
            Reply::Told(SpoolmanAnswer {
                error: Some(refusal),
                ..
            }) if refusal.status_code == NOT_FOUND => Held::Gone,

            Reply::Told(SpoolmanAnswer {
                error: Some(refusal),
                ..
            }) => Held::Failed(refusal.message),

            Reply::Told(answer) => Spool::read(&answer.response).map_or_else(
                || Held::Failed(UNKNOWN_LIST.to_owned()),
                |spool| Held::Spool(Box::new(spool)),
            ),

            Reply::NotServed => Held::Failed(NOT_SERVED.to_owned()),
            Reply::Failed(words) => Held::Failed(words),
        };

        let keeps_what_was_read =
            matches!(held, Held::Failed(_)) && matches!(self.held, Some(Held::Spool(_)));

        if !keeps_what_was_read {
            self.held = Some(held);
        }

        self.changed();
    }

    pub(crate) fn took_the_list(&mut self, reply: Reply<SpoolmanAnswer>) {
        let Some(list) = &mut self.list else {
            return;
        };

        list.look.end();

        let read = match reply {
            Reply::Told(SpoolmanAnswer {
                error: Some(refusal),
                ..
            }) => Err(refusal.message),

            Reply::Told(answer) => answer.response.as_array().map_or_else(
                || Err(UNKNOWN_LIST.to_owned()),
                |rows| {
                    Ok(rows
                        .iter()
                        .filter_map(Spool::read)
                        .filter(|spool| !spool.is_archived)
                        .collect::<Vec<_>>())
                },
            ),

            Reply::NotServed => Err(NOT_SERVED.to_owned()),
            Reply::Failed(words) => Err(words),
        };

        match read {
            Ok(mut spools) => {
                spools.sort_by_key(|spool| spool.id);
                list.spools = Some(spools);
                list.problem = None;
            }

            Err(words) => list.problem = Some(words),
        }

        self.changed();
    }

    pub(crate) fn heard_of_the_active(&mut self, spool: Option<i64>) {
        self.has_the_active(spool);
        self.active_look.again();
        self.look_at_the_list_again();
        self.changed();
    }

    pub(crate) fn heard_of_the_connection(&mut self, is_connected: bool) {
        self.is_connected_now(is_connected);
        self.status_look.again();
        self.changed();
    }

    pub(crate) fn follow_the_job(&mut self, is_printing: bool, now: Duration) -> bool {
        let has_ended = self.was_printing && !is_printing;

        self.was_printing = is_printing;

        if has_ended {
            self.look_again();
            self.settles_at = Some(now + SETTLES_AFTER);
        }

        has_ended
    }

    pub(crate) fn next_look(&self) -> Option<Duration> {
        self.settles_at
    }

    pub(crate) fn look_at_what_has_settled(&mut self, now: Duration) -> bool {
        let has_settled = self.settles_at.is_some_and(|at| now >= at);

        if has_settled {
            self.settles_at = None;
            self.status_look.again();
            self.active_look.again();
        }

        has_settled
    }

    fn is_connected_now(&mut self, is_connected: bool) {
        if is_connected && self.connected != Some(true) {
            self.active_look.again();
            self.look_at_the_list_again();
        }

        self.connected = Some(is_connected);
    }

    fn has_the_active(&mut self, spool: Option<i64>) {
        if self.told.is_some() && self.active() == spool {
            return;
        }

        self.held = spool.and_then(|spool| {
            self.list()
                .into_iter()
                .flatten()
                .find(|listed| listed.id == spool)
                .map(|listed| Held::Spool(Box::new(listed.clone())))
        });
        self.told.get_or_insert_default().active = spool;
        self.active_look.again();
    }

    fn look_at_the_list_again(&mut self) {
        if let Some(list) = &mut self.list {
            list.look.again();
        }
    }

    fn changed(&mut self) {
        self.revision += 1;
    }
}
