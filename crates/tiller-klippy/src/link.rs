use std::{path::PathBuf, sync::Arc};

use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tiller_firmware::{FirmwareEvent, Peer, Slot, Snapshot};
use tiller_protocol::{
    KlippyState,
    calls::printer::{ObjectList, ObjectSelection, ObjectStatus, PrinterInfo},
    objects::{WEBHOOKS, Webhooks},
};
use tokio::sync::{broadcast, watch};

use crate::{
    KlippyError,
    board::{Board, NoParams},
    calls::{Asker, Calls, Step},
    message::{Message, Template, Update},
    remote_methods::RemoteMethods,
    selection::{Reach, Selection},
};

const EVENTS_KEPT: usize = 1024;

#[derive(Debug, Deserialize)]
struct EndpointList {
    endpoints: Vec<String>,
}

#[derive(Debug)]
pub struct Link {
    pub path: PathBuf,
    pub calls: Calls,
    pub remote_methods: RemoteMethods,
    pub events: broadcast::Sender<FirmwareEvent>,
    pub snapshot: watch::Sender<Snapshot>,
    board: Mutex<Board>,
}

impl Link {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            calls: Calls::default(),
            remote_methods: RemoteMethods::default(),
            events: broadcast::Sender::new(EVENTS_KEPT),
            snapshot: watch::Sender::default(),
            board: Mutex::default(),
        }
    }

    pub fn enter(&self, objects: ObjectSelection, slot: Arc<Slot>) -> u64 {
        let snapshot = self.snapshot.borrow();

        self.board
            .lock()
            .add(Selection::from(objects), slot, &snapshot, &self.calls)
    }

    pub fn within_reach(&self, objects: ObjectSelection) -> Selection {
        Selection::from(objects).within(self.board.lock().reach())
    }

    pub fn leave(&self, subscriber: u64) {
        self.board.lock().remove(subscriber, &self.calls);
    }

    pub fn ask_for_remote_method(&self, name: &str) {
        self.calls.ask(
            Step::Register,
            "register_remote_method",
            &json!({
                "remote_method": name,
                "response_template": Template {
                    update: Update::RemoteMethod(name.to_owned())
                }
            }),
        );
    }

    pub fn is_settled(&self) -> bool {
        self.snapshot.borrow().state != KlippyState::Disconnected
    }

    pub fn opened(&self, peer: Option<Peer>) {
        self.snapshot.send_modify(|snapshot| snapshot.peer = peer);
        self.calls.open();
        self.calls.ask(
            Step::Identify,
            "info",
            &json!({
                "client_info": {"program": "tiller", "version": env!("CARGO_PKG_VERSION")}
            }),
        );
    }

    pub fn closed(&self, reason: &KlippyError) {
        self.calls.close();
        self.snapshot.send_modify(|snapshot| {
            let mut last = std::mem::replace(
                snapshot,
                Snapshot {
                    reason: reason.with_causes(),
                    ..Snapshot::default()
                },
            );

            let known_before = last.before_the_link_went.take();

            self.board.lock().hang_up(last.status.clone());

            if last.state == KlippyState::Disconnected {
                snapshot.before_the_link_went = known_before;
            } else {
                snapshot.before_the_link_went = Some(Arc::new(last));
                self.announce_state(snapshot);
            }
        });
    }

    pub fn receive(&self, message: &[u8]) -> Result<(), KlippyError> {
        match Message::read(message)? {
            Message::Reply { id, outcome } => match self.calls.answered(id) {
                Some(Asker::Link(step)) => self.proceed(step, outcome?)?,

                Some(Asker::Caller(caller)) => {
                    let _ = caller.send(outcome);
                }

                None => {}
            },

            Message::Update { update, params } => self.take_update(update, params)?,
            Message::Unknown => {}
        }

        Ok(())
    }

    fn proceed(&self, step: Step, result: Value) -> Result<(), KlippyError> {
        match step {
            Step::Identify => self.identify(serde_json::from_value(without_nulls(result))?),

            Step::ListEndpoints => {
                let EndpointList { endpoints } = serde_json::from_value(result)?;

                self.snapshot
                    .send_modify(|snapshot| snapshot.endpoints = endpoints);
                self.calls
                    .ask(Step::ListObjects, "objects/list", &NoParams {});
            }

            Step::ListObjects => {
                let ObjectList { objects } = serde_json::from_value(result)?;

                self.snapshot
                    .send_modify(|snapshot| snapshot.objects = objects);
                self.board.lock().has_listed(&self.calls);
            }

            Step::Subscribe => self.replace_status(serde_json::from_value(result)?),
            Step::Register => {}
        }

        Ok(())
    }

    fn identify(&self, info: PrinterInfo) {
        let reach = Reach::on_connecting(info.state);

        self.snapshot
            .send_modify(|snapshot| snapshot.info = Some(info));
        self.calls.ask(
            Step::Register,
            "gcode/subscribe_output",
            &json!({"response_template": Template { update: Update::Output }}),
        );

        for name in self.remote_methods.names() {
            self.ask_for_remote_method(&name);
        }

        self.board.lock().begin(reach, &self.calls);
    }

    fn take_update(
        &self,
        update: Update,
        mut params: Map<String, Value>,
    ) -> Result<(), KlippyError> {
        match update {
            Update::Status => self.merge_status(&serde_json::from_value(Value::Object(params))?),

            Update::Output => {
                if let Some(Value::String(line)) = params.remove("response") {
                    let _ = self.events.send(FirmwareEvent::Output { line });
                }
            }

            Update::RemoteMethod(name) => self.remote_methods.deliver(&name, params),
        }

        Ok(())
    }

    fn merge_status(&self, update: &ObjectStatus) {
        self.snapshot.send_modify(|snapshot| {
            let mut board = self.board.lock();

            if board.becomes_ready_with(&update.status) {
                if !board.is_subscribing() {
                    board.begin(Reach::Everything, &self.calls);
                }

                return;
            }

            snapshot.eventtime = update.eventtime;
            snapshot.status.merge(update.status.clone());

            if adopt_state_from_status(snapshot) {
                self.announce_state(snapshot);
            }

            board.deliver(update.eventtime, &update.status);
        });
    }

    fn replace_status(&self, full: ObjectStatus) {
        self.snapshot.send_modify(|snapshot| {
            let mut board = self.board.lock();

            if board.becomes_ready_with(&full.status) {
                board.begin(Reach::Everything, &self.calls);
                return;
            }

            let known = std::mem::replace(&mut snapshot.status, full.status);

            snapshot.eventtime = full.eventtime;

            if adopt_state_from_status(snapshot) {
                self.announce_state(snapshot);
            }

            board.has_subscribed();

            let changes = board.changes_between(&known, &snapshot.status);

            board.deliver(snapshot.eventtime, &changes);
            board.serve_initials(snapshot);
            board.refresh(&self.calls);
        });
    }

    fn announce_state(&self, snapshot: &Snapshot) {
        let _ = self.events.send(FirmwareEvent::State {
            state: snapshot.state,
            reason: snapshot.reason.clone(),
        });
    }
}

fn adopt_state_from_status(snapshot: &mut Snapshot) -> bool {
    let Some(webhooks) = snapshot.status.read::<Webhooks>(WEBHOOKS) else {
        return false;
    };
    let has_changed = snapshot.state != webhooks.state;

    snapshot.state = webhooks.state;
    snapshot.reason.clone_from(&webhooks.state_message);

    if let Some(info) = &mut snapshot.info {
        info.state = webhooks.state;
        info.state_message = webhooks.state_message;
    }

    has_changed
}

pub fn without_nulls(mut value: Value) -> Value {
    if let Value::Object(fields) = &mut value {
        fields.retain(|_, field| !field.is_null());
    }

    value
}

#[cfg(test)]
mod tests;
