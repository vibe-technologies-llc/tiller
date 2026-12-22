use std::{collections::VecDeque, mem};

use tiller_protocol::{Call, Id, Incoming, KlippyState, Notification, Request};

use crate::{Printer, SessionError};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Offline,
    Connected,
}

#[derive(Debug, Default)]
pub struct Session {
    phase: Phase,
    printer: Printer,
    outgoing: VecDeque<String>,
    last_id: i64,
}

impl Session {
    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn printer(&self) -> &Printer {
        &self.printer
    }

    pub fn opened(&mut self) {
        self.phase = Phase::Connected;
    }

    pub fn closed(&mut self) {
        self.phase = Phase::Offline;
        self.outgoing.clear();
        self.printer.set_klippy(KlippyState::Disconnected);
    }

    pub fn call<C: Call>(&mut self, call: &C) -> Result<Id, SessionError> {
        if self.phase == Phase::Offline {
            return Err(SessionError::NotConnected);
        }

        self.last_id += 1;

        let id = Id::Number(self.last_id);
        let request = Request::of(call, id.clone()).map_err(SessionError::Unwritable)?;
        let frame = serde_json::to_string(&request).map_err(SessionError::Unwritable)?;

        self.outgoing.push_back(frame);

        Ok(id)
    }

    pub fn take_outgoing(&mut self) -> VecDeque<String> {
        mem::take(&mut self.outgoing)
    }

    pub fn received(&mut self, text: &str) -> Result<(), SessionError> {
        match Incoming::parse(text)? {
            Incoming::Notification(notification) => self.notified(notification),
            Incoming::Response(_) => {}
        }

        Ok(())
    }

    fn notified(&mut self, notification: Notification) {
        match notification {
            Notification::KlippyReady => self.printer.set_klippy(KlippyState::Ready),
            Notification::KlippyShutdown => self.printer.set_klippy(KlippyState::Shutdown),
            Notification::KlippyDisconnected => self.printer.set_klippy(KlippyState::Disconnected),
            Notification::StatusUpdate { status, .. } => self.printer.merge(status),
            Notification::GcodeResponse { .. } | Notification::Unrecognised { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use tiller_protocol::{calls::printer::RunGcode, objects};

    use super::*;

    fn home() -> RunGcode {
        RunGcode {
            script: "G28".to_owned(),
        }
    }

    #[test]
    fn a_command_waiting_when_the_link_drops_is_never_sent_later() {
        let mut session = Session::default();

        session.opened();
        session.call(&home()).unwrap();
        session.closed();
        session.opened();

        assert!(session.take_outgoing().is_empty());
    }

    #[test]
    fn a_command_is_refused_while_offline() {
        let mut session = Session::default();

        assert!(matches!(
            session.call(&home()),
            Err(SessionError::NotConnected)
        ));
    }

    #[test]
    fn a_status_update_reaches_the_printer() {
        let mut session = Session::default();

        session.opened();
        session
            .received(
                r#"{"jsonrpc":"2.0","method":"notify_status_update","params":[{"extruder":{"temperature":214.8,"target":215.0}},3.5]}"#,
            )
            .unwrap();

        let extruder = session.printer().heater(objects::EXTRUDER).unwrap();

        assert!((extruder.temperature - 214.8).abs() < f64::EPSILON);
        assert!(extruder.is_heating());
    }
}
