use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use tiller_firmware::{
    Answer, Events, Firmware, FirmwareError, RemoteMethod, Request, Slot, Snapshot, Subscription,
};
use tiller_protocol::calls::printer::{ObjectSelection, ObjectStatus};
use tokio::sync::watch;

use crate::{Klippy, board::NoParams, calls::Priority, klippy::Query, remote_methods::TakenName};

#[derive(Debug, Serialize)]
struct Script<'a> {
    script: &'a str,
}

#[derive(Debug)]
struct Membership {
    klippy: Klippy,
    subscriber: u64,
}

impl Drop for Membership {
    fn drop(&mut self) {
        self.klippy.link.leave(self.subscriber);
    }
}

impl Firmware for Klippy {
    fn snapshot(&self) -> watch::Ref<'_, Snapshot> {
        self.link.snapshot.borrow()
    }

    fn watch(&self) -> watch::Receiver<Snapshot> {
        self.watch()
    }

    fn ask(&self, request: Request<'_>) -> Answer<Value> {
        let endpoint = match request {
            Request::Info => "info",
            Request::ListObjects => "objects/list",
            Request::GcodeHelp => "gcode/help",
            Request::QueryEndstops => "query_endstops/status",
            Request::Pause => "pause_resume/pause",
            Request::Resume => "pause_resume/resume",
            Request::Cancel => "pause_resume/cancel",

            Request::RunScript(script) => {
                return Box::pin(self.send("gcode/script", &Script { script }, Priority::InTurn));
            }
        };

        Box::pin(self.send(endpoint, &NoParams {}, Priority::InTurn))
    }

    fn query(&self, objects: ObjectSelection) -> Answer<ObjectStatus> {
        let query = Query {
            objects: self.link.within_reach(objects),
        };
        let status = self.send("objects/query", &query, Priority::InTurn);

        Box::pin(async move { Ok(serde_json::from_value(status.await?)?) })
    }

    fn emergency_stop(&self) -> Answer<Value> {
        Box::pin(self.send("emergency_stop", &NoParams {}, Priority::EmergencyStop))
    }

    fn follow(&self, objects: ObjectSelection) -> Subscription {
        let slot = Arc::<Slot>::default();
        let subscriber = self.link.enter(objects, Arc::clone(&slot));

        Subscription::new(
            slot,
            Membership {
                klippy: self.clone(),
                subscriber,
            },
        )
    }

    fn events(&self) -> Events {
        Events::new(self.link.events.subscribe(), self.clone())
    }

    fn register_remote_method(&self, name: &str) -> Result<RemoteMethod, FirmwareError> {
        let calls = self.link.remote_methods.add(name)?;

        self.link.ask_for_remote_method(name);

        Ok(RemoteMethod::new(
            name.to_owned(),
            calls,
            TakenName {
                klippy: self.clone(),
                name: name.to_owned(),
            },
        ))
    }
}
