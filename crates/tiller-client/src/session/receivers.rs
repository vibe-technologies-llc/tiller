use serde_json::Value;
use tiller_protocol::{
    Call, ErrorCode, RpcError,
    calls::{
        notices::{
            AddReceiver, ChangeReceiver, ListReceivers, ReceiverTest, RemoveReceiver,
            SavedReceiver, TestReceiver,
        },
        printer::Acknowledged,
    },
};

use super::{
    Phase, Session, TILLER,
    pending::{Pending, Step},
    reply_to,
    turns::{Subject, Waiting, check_again},
};
use crate::{
    CallError, CallId, Question, ReceiverDeed, Receivers, SessionError, Ticket, Topic,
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
        deed: ReceiverDeed,
        agreed_to: Option<Question>,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        if matches!(deed, ReceiverDeed::Add(_) | ReceiverDeed::Change(_)) {
            self.change_receivers(Receivers::wants_the_code);
        }

        let id = self.pending.next_id();
        let (ticket, caller) = issue(CallId(id), method_of(&deed));

        let Some(subject) = subject_of(&deed) else {
            self.send_receiver(None, deed, id, caller)
                .map_err(|(problem, _)| problem)?;
            return Ok(ticket);
        };

        let waiting = Waiting::Receiver {
            deed,
            agreed_to,
            ticket: id,
            caller,
        };

        if let Some(Waiting::Receiver {
            deed,
            ticket: id,
            caller,
            ..
        }) = self.turns.enter(subject.clone(), waiting)
            && let Err((problem, _)) = self.send_receiver(Some(subject.clone()), deed, id, caller)
        {
            self.turns.finish(&subject);
            return Err(problem);
        }

        Ok(ticket)
    }

    pub(super) fn send_waiting_receiver(
        &mut self,
        subject: Subject,
        deed: ReceiverDeed,
        agreed_to: Option<&Question>,
        ticket: i64,
        caller: Box<dyn Settle>,
    ) -> bool {
        if let Err(refusal) = check_again(deed.offer(self), agreed_to) {
            self.settle(ticket, caller, Err(CallError::Refused(refusal)));
            return false;
        }

        if let Err((problem, caller)) = self.send_receiver(Some(subject), deed, ticket, caller) {
            self.settle(
                ticket,
                caller,
                Err(CallError::Refused(RpcError {
                    code: ErrorCode::INTERNAL,
                    message: problem.to_string(),
                })),
            );
            return false;
        }

        true
    }

    fn send_receiver(
        &mut self,
        subject: Option<Subject>,
        deed: ReceiverDeed,
        ticket: i64,
        caller: Box<dyn Settle>,
    ) -> Result<(), (SessionError, Box<dyn Settle>)> {
        let sent = match &deed {
            ReceiverDeed::Add(call) => self.send(call.as_ref()),
            ReceiverDeed::Change(call) => self.send(call.as_ref()),

            ReceiverDeed::Switch { id, is_on } => self.send(&ChangeReceiver {
                id: id.clone(),
                enabled: Some(*is_on),
                ..ChangeReceiver::default()
            }),

            ReceiverDeed::Test { id } => self.send(&TestReceiver { id: id.clone() }),
            ReceiverDeed::Remove { id, .. } => self.send(&RemoveReceiver { id: id.clone() }),
        };

        let number = match sent {
            Ok(number) => number,
            Err(problem) => return Err((SessionError::Unwritable(problem), caller)),
        };

        if let ReceiverDeed::Test { id } = &deed {
            let id = id.clone();

            self.change_receivers(|receivers| receivers.test_is_under_way(id));
        }

        self.pending.insert(
            number,
            Pending::Receiver {
                ticket,
                deed,
                caller,
                subject,
            },
        );

        Ok(())
    }

    pub(super) fn a_receiver_deed_was_answered(
        &mut self,
        ticket: i64,
        deed: ReceiverDeed,
        caller: Box<dyn Settle>,
        subject: Option<Subject>,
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

        self.settle(ticket, caller, settled);

        if let Some(subject) = subject {
            self.finish_a_turn(&subject);
        }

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

fn subject_of(deed: &ReceiverDeed) -> Option<Subject> {
    match deed {
        ReceiverDeed::Add(_) => None,
        ReceiverDeed::Change(call) => Some(Subject::Receiver(call.id.clone())),

        ReceiverDeed::Switch { id, .. }
        | ReceiverDeed::Test { id }
        | ReceiverDeed::Remove { id, .. } => Some(Subject::Receiver(id.clone())),
    }
}

fn method_of(deed: &ReceiverDeed) -> &'static str {
    match deed {
        ReceiverDeed::Add(_) => AddReceiver::METHOD,
        ReceiverDeed::Change(_) | ReceiverDeed::Switch { .. } => ChangeReceiver::METHOD,
        ReceiverDeed::Test { .. } => TestReceiver::METHOD,
        ReceiverDeed::Remove { .. } => RemoveReceiver::METHOD,
    }
}
