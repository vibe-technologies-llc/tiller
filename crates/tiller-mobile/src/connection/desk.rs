use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use tiller_client::{Action, CallId, Changes, Hold, LoginWall, Phase, Session, Ticket, Topic};
use tiller_link::Link;
use tiller_protocol::{
    calls::access::{AccessInfo, GetAccessInfo},
    objects::{BED_MESH, CONFIGFILE},
};

use crate::PrinterControl;

#[derive(Default)]
pub struct Desk {
    waiting: HashMap<CallId, Press>,
    awaited: HashSet<CallId>,
    held: HashMap<PrinterControl, Held>,
    ticks: HashMap<Topic, u64>,
    turns: u64,
    wall: LoginWall,
    sources: Option<Ticket<AccessInfo>>,
    reads_the_users: bool,
}

pub struct Press {
    pub label: String,
    pub action: Option<Action>,
    pub tuned: Option<(PrinterControl, f64)>,
}

struct Held {
    hold: Hold,
    by: CallId,
}

impl Desk {
    pub fn heard(&mut self, changes: &Changes) {
        for topic in &changes.topics {
            *self.ticks.entry(*topic).or_default() += 1;
        }

        if changes.touches(BED_MESH) || changes.touches(CONFIGFILE) {
            *self.ticks.entry(Topic::Mesh).or_default() += 1;
        }
    }

    pub fn look_at_the_wall(&mut self, session: &Session) {
        self.wall.look(session, None);
    }

    pub fn read_sources(&mut self, link: &Link) {
        if link.read(Session::phase) == Phase::Offline {
            self.sources = None;
        } else if self.wall.stands() && self.sources.is_none() {
            self.sources = link.call(&GetAccessInfo {}).ok();
        }
    }

    pub fn sources(&self) -> Vec<String> {
        let Some(Ok(info)) = self.sources.as_ref().and_then(Ticket::outcome) else {
            return Vec::new();
        };
        let mut sources = info.available_sources.clone();

        if sources.len() < 2 {
            return Vec::new();
        }

        sources.sort_by_key(|name| name != &info.default_source);
        sources
    }

    pub fn wall(&self) -> LoginWall {
        self.wall
    }

    pub fn users_are_there(&mut self, is_there: bool) -> bool {
        let is_news = is_there && !self.reads_the_users;

        self.reads_the_users = is_there;
        is_news
    }

    pub fn ticks_of(&self, topics: &[Topic]) -> u64 {
        let ticks = topics.iter().filter_map(|topic| self.ticks.get(topic));

        ticks.sum()
    }

    pub fn turns(&self) -> u64 {
        self.turns
    }

    pub fn sent(&mut self, call: CallId, press: Press) {
        self.turns += 1;

        if let Some((control, value)) = press.tuned.clone() {
            let held = Held {
                hold: Hold::Sent(value),
                by: call,
            };

            self.held.insert(control, held);
        }

        self.waiting.insert(call, press);
    }

    pub fn await_the_answer(&mut self, call: CallId) {
        self.awaited.insert(call);
    }

    pub fn answered(&mut self, call: CallId, is_done: bool, now: Duration) -> Option<Press> {
        if self.awaited.remove(&call) {
            self.turns += 1;
        }

        let press = self.waiting.remove(&call)?;

        self.turns += 1;

        if let Some(held) = self.held.values_mut().find(|held| held.by == call) {
            if is_done {
                held.hold.taken(now);
            } else {
                held.hold.refused();
            }
        }

        Some(press)
    }

    pub fn is_waiting_for(&self, action: &Action) -> bool {
        self.waiting
            .values()
            .any(|press| press.action.as_ref() == Some(action))
    }

    pub fn shown(&self, control: &PrinterControl, reported: f64) -> f64 {
        self.held
            .get(control)
            .map_or(reported, |held| held.hold.shown(reported))
    }

    pub fn settle(&mut self, now: Duration) -> Option<Duration> {
        let next = self
            .held
            .values_mut()
            .filter_map(|held| held.hold.settle(now))
            .min();

        self.held.retain(|_, held| held.hold != Hold::Released);
        next
    }
}
