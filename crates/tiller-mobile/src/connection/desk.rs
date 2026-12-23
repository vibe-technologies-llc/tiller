use std::{collections::HashMap, time::Duration};

use tiller_client::{Action, CallId, Hold};

use crate::PrinterControl;

#[derive(Default)]
pub struct Desk {
    waiting: HashMap<CallId, Press>,
    held: HashMap<PrinterControl, Held>,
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
    pub fn sent(&mut self, call: CallId, press: Press) {
        if let Some((control, value)) = press.tuned.clone() {
            let held = Held {
                hold: Hold::Sent(value),
                by: call,
            };

            self.held.insert(control, held);
        }

        self.waiting.insert(call, press);
    }

    pub fn answered(&mut self, call: CallId, is_done: bool, now: Duration) -> Option<Press> {
        let press = self.waiting.remove(&call)?;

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
