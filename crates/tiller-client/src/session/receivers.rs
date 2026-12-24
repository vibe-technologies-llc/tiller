use serde_json::Value;
use tiller_protocol::{
    Call, RpcError,
    calls::{
        notices::{
            ChangeReceiver, ListReceivers, ReceiverTest, RemoveReceiver, SavedReceiver,
            TestReceiver,
        },
        printer::Acknowledged,
    },
};

use super::{
    Phase, Session, TILLER,
    pending::{Pending, Step},
    reply_to,
};
use crate::{
    CallError, CallId, ReceiverDeed, Receivers, SessionError, Ticket, Topic,
    receivers::ReceiversReading,
    ticket::{Settle, issue},
};

const DONE: &str = "ok";
const NOT_UNDERSTOOD: &str = "The server answered in a shape this app does not know.";

impl Session {
    pub fn receivers(&self) -> &Receivers {
        &self.receivers
    }

    pub fn read_receivers(&mut self) {
        self.change_receivers(Receivers::want);
        self.read_the_receivers();
    }

    pub fn read_receivers_again(&mut self) {
        self.change_receivers(Receivers::try_again);
        self.read_the_receivers();
    }

    pub fn forget_the_code(&mut self) {
        self.change_receivers(Receivers::forget_the_code);
    }

    pub(super) fn change_receivers<T>(&mut self, change: impl FnOnce(&mut Receivers) -> T) -> T {
        let before = self.receivers.revision();
        let result = change(&mut self.receivers);

        if self.receivers.revision() != before {
            self.changes.note(Topic::Receivers);
        }

        result
    }

    pub(super) fn read_the_receivers(&mut self) {
        if !self.receivers.is_used()
            || self.server.is_none()
            || !matches!(self.phase, Phase::Waiting | Phase::Live)
        {
            return;
        }

        let is_served = self.has_component(TILLER);

        self.change_receivers(|receivers| receivers.served_by(is_served));

        if is_served && let Some(ReceiversReading::List) = self.receivers.next_reading() {
            self.ask(&ListReceivers {}, Step::Receivers);
        }
    }

    pub(super) fn took_the_receivers(&mut self, answer: Result<Value, RpcError>) {
        self.change_receivers(|receivers| {
            receivers.took_the_list(reply_to::<ListReceivers>(answer));
        });
        self.read_the_receivers();
    }

    pub(super) fn work_on_the_receivers(
        &mut self,
        deed: &ReceiverDeed,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        match deed {
            ReceiverDeed::Add(call) => self.do_with_a_receiver(call.as_ref(), deed.clone()),
            ReceiverDeed::Change(call) => self.do_with_a_receiver(call.as_ref(), deed.clone()),

            ReceiverDeed::Switch { id, is_on } => {
                let call = ChangeReceiver {
                    id: id.clone(),
                    enabled: Some(*is_on),
                    ..ChangeReceiver::default()
                };

                self.do_with_a_receiver(&call, deed.clone())
            }

            ReceiverDeed::Test { id } => {
                let call = TestReceiver { id: id.clone() };
                let ticket = self.do_with_a_receiver(&call, deed.clone())?;

                self.change_receivers(|receivers| receivers.test_is_under_way(call.id));

                Ok(ticket)
            }

            ReceiverDeed::Remove { id, .. } => {
                self.do_with_a_receiver(&RemoveReceiver { id: id.clone() }, deed.clone())
            }
        }
    }

    fn do_with_a_receiver<C: Call>(
        &mut self,
        call: &C,
        deed: ReceiverDeed,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let number = self.send(call).map_err(SessionError::Unwritable)?;
        let (ticket, caller) = issue(CallId(number), C::METHOD);

        if matches!(deed, ReceiverDeed::Add(_) | ReceiverDeed::Change(_)) {
            self.change_receivers(Receivers::wants_the_code);
        }

        self.pending
            .insert(number, Pending::Receiver { deed, caller });

        Ok(ticket)
    }

    pub(super) fn a_receiver_deed_was_answered(
        &mut self,
        id: i64,
        deed: ReceiverDeed,
        caller: Box<dyn Settle>,
        answer: Result<Value, RpcError>,
    ) {
        let settled = match answer {
            Ok(value) => {
                self.take_what_was_done(deed, value);
                Ok(DONE.into())
            }

            Err(refusal) => {
                let words = refusal.message.clone();

                match deed {
                    ReceiverDeed::Test { id } => {
                        self.change_receivers(|receivers| receivers.was_tested(id, Err(words)));
                    }

                    _ => self.change_receivers(Receivers::refused_a_change),
                }

                Err(CallError::Refused(refusal))
            }
        };

        self.settle(id, caller, settled);
        self.read_the_receivers();
    }

    pub(super) fn a_receiver_deed_was_cut_short(&mut self, deed: ReceiverDeed) {
        if let ReceiverDeed::Test { id } = deed {
            let words = CallError::Lost.to_string();

            self.change_receivers(|receivers| receivers.was_tested(id, Err(words)));
        }
    }

    fn take_what_was_done(&mut self, deed: ReceiverDeed, value: Value) {
        match deed {
            ReceiverDeed::Test { id } => {
                let test = serde_json::from_value::<ReceiverTest>(value)
                    .map_err(|_| NOT_UNDERSTOOD.to_owned());

                self.change_receivers(|receivers| receivers.was_tested(id, test));
            }

            ReceiverDeed::Remove { id, .. } => {
                self.change_receivers(|receivers| receivers.removed(&id));
            }

            ReceiverDeed::Add(_) | ReceiverDeed::Change(_) | ReceiverDeed::Switch { .. } => {
                match serde_json::from_value::<SavedReceiver>(value) {
                    Ok(saved) => self.change_receivers(|receivers| receivers.saved(saved)),
                    Err(_) => self.change_receivers(Receivers::refused_a_change),
                }
            }
        }
    }
}
