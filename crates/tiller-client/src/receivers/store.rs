use std::collections::BTreeMap;

use tiller_protocol::calls::notices::{NoticeReceiver, ReceiverList, ReceiverTest, SavedReceiver};

use super::{ReceiverCode, ReceiverReason};
use crate::{reading_look::ReadingLook, reply::Reply};

const NOT_SERVED: &str = "The server does not send notices.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReceiversReading {
    List,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TestState {
    UnderWay,
    Arrived(String),
    NotArrived(String),
}

#[derive(Debug, Default)]
pub struct Receivers {
    is_used: bool,
    is_served: bool,
    list: Option<ReceiverList>,
    problem: Option<String>,
    look: ReadingLook,
    tests: BTreeMap<String, TestState>,
    code: Option<ReceiverCode>,
    wants_the_code: bool,
    revision: u64,
}

impl Receivers {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn is_served(&self) -> bool {
        self.is_served
    }

    pub fn is_known(&self) -> bool {
        self.list.is_some()
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn code(&self) -> Option<&ReceiverCode> {
        self.code.as_ref()
    }

    pub(crate) fn listed(&self) -> &[NoticeReceiver] {
        self.list
            .as_ref()
            .map_or(&[], |list| list.receivers.as_slice())
    }

    pub(crate) fn found(&self, id: &str) -> Option<&NoticeReceiver> {
        self.listed().iter().find(|receiver| receiver.id == id)
    }

    pub(crate) fn opens_unless_chosen(&self) -> Option<&str> {
        self.list.as_ref()?.opens_unless_chosen.as_deref()
    }

    pub(super) fn missing(&self, id: &str) -> Option<ReceiverReason> {
        self.found(id).is_none().then_some(ReceiverReason::NotThere)
    }

    pub(super) fn tested(&self, id: &str) -> Option<&TestState> {
        self.tests.get(id)
    }

    pub(crate) fn is_used(&self) -> bool {
        self.is_used
    }

    pub(crate) fn served_by(&mut self, is_served: bool) {
        if self.is_served != is_served {
            self.is_served = is_served;

            if !is_served {
                self.list = None;
                self.problem = None;
                self.tests.clear();
            }

            self.changed();
        }
    }

    pub(crate) fn want(&mut self) {
        self.is_used = true;
        self.look.again();
    }

    pub(crate) fn try_again(&mut self) {
        self.problem = None;
        self.want();
        self.changed();
    }

    pub(crate) fn lost(&mut self) {
        self.look = ReadingLook::Due;
        self.changed();
    }

    pub(crate) fn next_reading(&mut self) -> Option<ReceiversReading> {
        self.look.begin().then_some(ReceiversReading::List)
    }

    pub(crate) fn took_the_list(&mut self, reply: Reply<ReceiverList>) {
        self.look.end();

        match reply {
            Reply::Told(list) => {
                self.tests
                    .retain(|id, _| list.receivers.iter().any(|receiver| receiver.id == *id));
                self.list = Some(list);
                self.problem = None;
            }

            Reply::NotServed => self.problem = Some(NOT_SERVED.to_owned()),
            Reply::Failed(words) => self.problem = Some(words),
        }

        self.changed();
    }

    pub(crate) fn wants_the_code(&mut self) {
        self.wants_the_code = true;
    }

    pub(crate) fn forget_the_code(&mut self) {
        self.wants_the_code = false;

        if self.code.take().is_some() {
            self.changed();
        }
    }

    pub(crate) fn saved(&mut self, saved: SavedReceiver) {
        let SavedReceiver {
            receiver,
            subscription,
        } = saved;

        self.tests.remove(&receiver.id);

        if let Some(subscription) = subscription.filter(|_| self.wants_the_code) {
            self.code = Some(ReceiverCode::of(receiver.id.clone(), &subscription));
        }

        if let Some(list) = &mut self.list {
            match list
                .receivers
                .iter_mut()
                .find(|known| known.id == receiver.id)
            {
                Some(known) => *known = receiver,
                None => list.receivers.push(receiver),
            }
        }

        self.look.again();
        self.changed();
    }

    pub(crate) fn removed(&mut self, id: &str) {
        self.tests.remove(id);

        if let Some(list) = &mut self.list {
            list.receivers.retain(|receiver| receiver.id != id);
        }

        self.look.again();
        self.changed();
    }

    pub(crate) fn refused_a_change(&mut self) {
        self.look.again();
        self.changed();
    }

    pub(crate) fn test_is_under_way(&mut self, id: String) {
        self.tests.insert(id, TestState::UnderWay);
        self.changed();
    }

    pub(crate) fn was_tested(&mut self, id: String, answer: Result<ReceiverTest, String>) {
        let state = match answer {
            Ok(test) if test.arrived => TestState::Arrived(test.outcome),
            Ok(test) => TestState::NotArrived(test.outcome),
            Err(words) => TestState::NotArrived(words),
        };

        self.tests.insert(id, state);
        self.changed();
    }

    fn changed(&mut self) {
        self.revision += 1;
    }
}
