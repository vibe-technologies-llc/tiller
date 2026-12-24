use serde_json::Value;
use tiller_protocol::{
    Call, RpcError,
    calls::{
        printer::Acknowledged,
        spoolman::{ActiveSpool, AskSpoolman, GetSpoolmanStatus, SetActiveSpool, SpoolmanAnswer},
    },
};

use super::{
    Phase, Session,
    pending::{Pending, Step},
    reply_to,
};
use crate::{
    CallError, CallId, SessionError, SpoolDeed, Spools, Ticket, Topic,
    spools::SpoolsReading,
    ticket::{Settle, issue},
};

const SPOOLMAN: &str = "spoolman";
const SPOOLS: &str = "/v1/spool";
const DONE: &str = "ok";

impl Session {
    pub fn spools(&self) -> &Spools {
        &self.spools
    }

    pub fn read_spools(&mut self) {
        self.change_spools(Spools::want);
        self.read_the_spools();
    }

    pub fn read_spools_again(&mut self) {
        self.change_spools(Spools::try_again);
        self.read_the_spools();
    }

    pub fn look_at_the_spools_again(&mut self) {
        self.change_spools(Spools::look_again);
        self.read_the_spools();
    }

    pub fn open_the_spool_list(&mut self) {
        self.change_spools(Spools::open_the_list);
        self.read_the_spools();
    }

    pub fn close_the_spool_list(&mut self) {
        self.change_spools(Spools::close_the_list);
    }

    pub(super) fn change_spools<T>(&mut self, change: impl FnOnce(&mut Spools) -> T) -> T {
        let before = self.spools.revision();
        let result = change(&mut self.spools);

        if self.spools.revision() != before {
            self.changes.note(Topic::Spools);
        }

        result
    }

    pub(super) fn learn_whether_spools_are_served(&mut self) {
        let is_served = self.has_component(SPOOLMAN);

        self.change_spools(|spools| spools.served_by(is_served));
    }

    pub(super) fn read_the_spools(&mut self) {
        if !self.spools.is_used()
            || !self.spools.is_served()
            || self.server.is_none()
            || !matches!(self.phase, Phase::Waiting | Phase::Live)
        {
            return;
        }

        while let Some(reading) = self.spools.next_reading() {
            let step = Step::Spools(reading.clone());

            match reading {
                SpoolsReading::Status => self.ask(&GetSpoolmanStatus {}, step),
                SpoolsReading::Active(id) => self.ask(&of_spoolman(format!("{SPOOLS}/{id}")), step),
                SpoolsReading::List => self.ask(&of_spoolman(SPOOLS.to_owned()), step),
            }
        }
    }

    pub(super) fn took_the_spools(
        &mut self,
        reading: &SpoolsReading,
        answer: Result<Value, RpcError>,
    ) {
        self.change_spools(|spools| match reading {
            SpoolsReading::Status => {
                spools.took_the_status(reply_to::<GetSpoolmanStatus>(answer));
            }

            SpoolsReading::Active(id) => {
                spools.took_the_active(*id, reply_to::<AskSpoolman>(answer).map(told));
            }

            SpoolsReading::List => {
                spools.took_the_list(reply_to::<AskSpoolman>(answer).map(told));
            }
        });
        self.read_the_spools();
    }

    pub(super) fn heard_of_the_active_spool(&mut self, now: ActiveSpool) {
        if self.spools.is_used() {
            self.change_spools(|spools| spools.heard_of_the_active(now.spool_id));
            self.read_the_spools();
        }
    }

    pub(super) fn heard_of_spoolman(&mut self, is_connected: bool) {
        if self.spools.is_used() {
            self.change_spools(|spools| spools.heard_of_the_connection(is_connected));
            self.read_the_spools();
        }
    }

    pub(super) fn follow_the_job_for_the_spools(&mut self) {
        let is_printing = self.printer.has_a_job();
        let now = self.now;

        if self.spools.follow_the_job(is_printing, now) {
            self.read_the_spools();
        }
    }

    pub(super) fn look_at_what_has_settled_in_spoolman(&mut self) {
        let now = self.now;

        if self.spools.look_at_what_has_settled(now) {
            self.read_the_spools();
        }
    }

    pub(super) fn choose_a_spool(
        &mut self,
        deed: &SpoolDeed,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let call = SetActiveSpool {
            spool_id: deed.spool(),
        };
        let number = self.send(&call).map_err(SessionError::Unwritable)?;
        let (ticket, caller) = issue(CallId(number), SetActiveSpool::METHOD);

        self.pending.insert(number, Pending::Spool { caller });

        Ok(ticket)
    }

    pub(super) fn a_spool_was_chosen(
        &mut self,
        id: i64,
        caller: Box<dyn Settle>,
        answer: Result<Value, RpcError>,
    ) {
        match &answer {
            Ok(value) => {
                if let Ok(now) = serde_json::from_value::<ActiveSpool>(value.clone()) {
                    self.heard_of_the_active_spool(now);
                }
            }

            Err(_) => self.look_at_the_spools_again(),
        }

        self.settle(
            id,
            caller,
            answer.map(|_| DONE.into()).map_err(CallError::Refused),
        );
    }
}

fn of_spoolman(path: String) -> AskSpoolman {
    AskSpoolman {
        use_v2_response: true,
        request_method: "GET".to_owned(),
        path,
        query: None,
        body: None,
    }
}

fn told(value: Value) -> SpoolmanAnswer {
    serde_json::from_value(value).unwrap_or(SpoolmanAnswer {
        response: Value::Null,
        response_headers: None,
        error: None,
    })
}
