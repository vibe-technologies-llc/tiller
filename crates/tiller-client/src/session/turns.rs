use std::{
    collections::{BTreeMap, VecDeque},
    mem,
};

use tiller_protocol::{ErrorCode, RpcError};

use super::Session;
use crate::{
    CallError, Offer, PriceChange, Question, ReceiverDeed, SettingsDeed, TimelapseDeed,
    lights::LightsWork, ticket::Settle,
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Subject {
    Themes,
    Presets,
    Units,
    Dashboard,
    Checks,
    Prices,
    Receiver(String),
    Timelapse,
    Lights,
}

pub(super) enum Waiting {
    Settings {
        deed: SettingsDeed,
        agreed_to: Option<Question>,
        ticket: i64,
        caller: Box<dyn Settle>,
    },
    Price {
        change: PriceChange,
        ticket: i64,
        caller: Box<dyn Settle>,
    },
    Receiver {
        deed: ReceiverDeed,
        agreed_to: Option<Question>,
        ticket: i64,
        caller: Box<dyn Settle>,
    },
    Timelapse {
        deed: TimelapseDeed,
        agreed_to: Option<Question>,
        ticket: i64,
        caller: Box<dyn Settle>,
    },
    Lights {
        work: LightsWork,
        agreed_to: Option<Question>,
        ticket: i64,
        caller: Box<dyn Settle>,
    },
}

pub(super) struct Turns<K, W> {
    lanes: BTreeMap<K, VecDeque<W>>,
}

impl<K, W> Default for Turns<K, W> {
    fn default() -> Self {
        Self {
            lanes: BTreeMap::new(),
        }
    }
}

impl<K: Ord, W> Turns<K, W> {
    pub fn enter(&mut self, subject: K, item: W) -> Option<W> {
        if let Some(waiting) = self.lanes.get_mut(&subject) {
            waiting.push_back(item);
            None
        } else {
            self.lanes.insert(subject, VecDeque::new());
            Some(item)
        }
    }

    pub fn finish(&mut self, subject: &K) -> Option<W> {
        let next = self.lanes.get_mut(subject)?.pop_front();

        if next.is_none() {
            self.lanes.remove(subject);
        }

        next
    }

    pub fn pop_front_if(&mut self, subject: &K, fits: impl FnOnce(&W) -> bool) -> Option<W> {
        let waiting = self.lanes.get_mut(subject)?;

        waiting
            .front()
            .is_some_and(fits)
            .then(|| waiting.pop_front())
            .flatten()
    }

    pub fn waiting(&self, subject: &K) -> impl Iterator<Item = &W> {
        self.lanes.get(subject).into_iter().flat_map(VecDeque::iter)
    }

    pub fn lose_all(&mut self) -> Vec<W> {
        mem::take(&mut self.lanes).into_values().flatten().collect()
    }
}

pub(super) fn check_again(offer: Offer, agreed_to: Option<&Question>) -> Result<(), RpcError> {
    match offer {
        Offer::Ready => Ok(()),
        Offer::Ask(question) if agreed_to == Some(&question) => Ok(()),

        Offer::Ask(question) => Err(RpcError {
            code: ErrorCode::INVALID_PARAMS,
            message: question.title,
        }),

        Offer::Refused(reason) => Err(RpcError {
            code: ErrorCode::INVALID_PARAMS,
            message: reason.to_string(),
        }),
    }
}

impl Session {
    pub(super) fn finish_a_turn(&mut self, subject: &Subject) {
        while let Some(next) = self.turns.finish(subject) {
            let sent = match next {
                Waiting::Settings {
                    deed,
                    agreed_to,
                    ticket,
                    caller,
                } => self.send_waiting_setting(
                    subject.clone(),
                    &deed,
                    agreed_to.as_ref(),
                    ticket,
                    caller,
                ),

                Waiting::Price {
                    change,
                    ticket,
                    caller,
                } => self.send_waiting_price(&change, ticket, caller),

                Waiting::Receiver {
                    deed,
                    agreed_to,
                    ticket,
                    caller,
                } => self.send_waiting_receiver(
                    subject.clone(),
                    deed,
                    agreed_to.as_ref(),
                    ticket,
                    caller,
                ),

                Waiting::Timelapse {
                    deed,
                    agreed_to,
                    ticket,
                    caller,
                } => self.send_waiting_timelapse(deed, agreed_to.as_ref(), ticket, caller),

                Waiting::Lights {
                    work,
                    agreed_to,
                    ticket,
                    caller,
                } => self.send_waiting_to_the_lights(&work, agreed_to.as_ref(), ticket, caller),
            };

            if sent {
                return;
            }
        }
    }

    pub(super) fn lose_waiting(&mut self) {
        for waiting in self.turns.lose_all() {
            match waiting {
                Waiting::Settings { ticket, caller, .. }
                | Waiting::Price { ticket, caller, .. }
                | Waiting::Timelapse { ticket, caller, .. }
                | Waiting::Lights { ticket, caller, .. } => {
                    self.settle(ticket, caller, Err(CallError::Lost));
                }

                Waiting::Receiver {
                    deed,
                    ticket,
                    caller,
                    ..
                } => {
                    self.a_receiver_deed_was_cut_short(deed);
                    self.settle(ticket, caller, Err(CallError::Lost));
                }
            }
        }
    }
}
