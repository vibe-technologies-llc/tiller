use std::collections::VecDeque;

use serde_json::{Value, json};
use tiller_protocol::{
    Call, ErrorCode, RpcError,
    calls::{
        database::{DeleteItem, GetItem, PostItem},
        printer::Acknowledged,
    },
};

use super::{
    Phase, Session,
    pending::{Pending, Step},
    reply_to,
};
use crate::{
    CallError, CallId, Reason, SessionError, Settings, SettingsReason, Ticket, Topic, Units,
    action::server_listens,
    kept::{Drawer, Write},
    reply::Reply,
    settings::{KeptSettings, OtherApp},
    ticket::{Settle, issue},
};

pub(super) struct Keeping {
    ticket: i64,
    drawer: Drawer,
    current: Write,
    wrote_something: bool,
    rest: VecDeque<Write>,
    caller: Box<dyn Settle>,
}

impl Keeping {
    pub fn cut_short(self) -> (i64, Box<dyn Settle>) {
        (self.ticket, self.caller)
    }
}

impl Session {
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn units(&self) -> Units {
        self.printer.units()
    }

    pub fn refuses_new_settings(&self) -> Option<Reason> {
        self.settings_to_change().err()
    }

    pub(crate) fn settings_to_change(&self) -> Result<&KeptSettings, Reason> {
        server_listens(self.phase)?;

        match (self.settings.kept(), self.settings.problem()) {
            (Some(kept), _) => Ok(kept),
            (None, Some(_)) => Err(SettingsReason::NotRead.into()),
            (None, None) => Err(Reason::StillReading),
        }
    }

    pub fn read_settings(&mut self) {
        self.settings.reading.may_have_changed_since_asked();
        self.read_the_settings();
    }

    pub(super) fn heard_of_new_writing(&mut self, namespace: &str) {
        if !self.options.reads_the_settings {
            return;
        }

        match Drawer::of(namespace) {
            Some(Drawer::Settings) => self.read_settings(),

            Some(Drawer::Prices) => {
                self.prints.prices_may_have_changed();
                self.read_the_history();
            }

            None => {}
        }
    }

    pub fn look_for_presets_elsewhere(&mut self) {
        self.settings.elsewhere.want();
        self.read_the_settings();
    }

    pub(super) fn read_the_settings(&mut self) {
        if !self.options.reads_the_settings || !matches!(self.phase, Phase::Waiting | Phase::Live) {
            return;
        }

        if self.settings.reading.asks() {
            self.ask(&Drawer::Settings.everything_on_it(), Step::Settings);
        }

        if self.settings.elsewhere.asks() {
            for app in OtherApp::ALL {
                self.ask(&app.call(), Step::PresetsOf(app));
            }
        }
    }

    pub(super) fn took_the_settings(&mut self, answer: Result<Value, RpcError>) {
        let kept = match reply_to::<GetItem>(answer) {
            Reply::Told(item) => Ok(KeptSettings::read(item.value)),
            Reply::NotServed => Ok(KeptSettings::default()),
            Reply::Failed(words) => Err(words),
        };

        if self.settings.reading.took(kept) {
            self.tell_of_new_settings();
        }

        self.read_the_settings();
    }

    fn know_what_was_written(&mut self, drawer: Drawer, write: &Write) {
        let is_new = drawer == Drawer::Settings
            && self
                .settings
                .reading
                .become_as_written(|kept| kept.after(write));

        if is_new {
            self.tell_of_new_settings();
        }
    }

    fn tell_of_new_settings(&mut self) {
        self.changes.note(Topic::Settings);

        if self.printer.measure_in(self.settings.units()) {
            self.changes.note(Topic::Units);
        }
    }

    pub(super) fn took_presets_of(&mut self, app: OtherApp, answer: Result<Value, RpcError>) {
        let kept = reply_to::<GetItem>(answer).map(|item| item.value);

        if self.settings.elsewhere.took(app, kept) {
            self.changes.note(Topic::Settings);
        }
    }

    pub(super) fn keep(
        &mut self,
        drawer: Drawer,
        writes: Vec<Write>,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let mut rest = VecDeque::from(writes);

        let first = rest
            .pop_front()
            .ok_or(SessionError::NotOffered(Reason::NothingChosen))?;
        let number = self.send_a_write(&first)?;

        let (ticket, caller) = issue(CallId(number), PostItem::METHOD);

        self.pending.insert(
            number,
            Pending::Keeping(Keeping {
                ticket: number,
                drawer,
                current: first,
                wrote_something: false,
                rest,
                caller,
            }),
        );

        Ok(ticket)
    }

    pub(super) fn a_write_was_answered(
        &mut self,
        mut keeping: Keeping,
        answer: Result<Value, RpcError>,
    ) {
        let answer = match answer {
            Err(refusal)
                if !(keeping.current.takes_away()
                    && refusal.code == ErrorCode::METHOD_NOT_FOUND) =>
            {
                Err(CallError::Refused(refusal))
            }

            Ok(_) | Err(_) => {
                keeping.wrote_something = true;
                self.know_what_was_written(keeping.drawer, &keeping.current);

                match keeping.rest.pop_front() {
                    None => Ok(json!("ok")),

                    Some(next) => match self.send_a_write(&next) {
                        Ok(number) => {
                            keeping.current = next;
                            self.pending.insert(number, Pending::Keeping(keeping));
                            return;
                        }

                        Err(problem) => Err(CallError::Refused(RpcError {
                            code: ErrorCode::INTERNAL,
                            message: problem.to_string(),
                        })),
                    },
                }
            }
        };

        if keeping.wrote_something {
            self.look_into_it_again(keeping.drawer);
        }

        self.settle(keeping.ticket, keeping.caller, answer);
    }

    fn look_into_it_again(&mut self, drawer: Drawer) {
        match drawer {
            Drawer::Prices => {
                self.prints.prices_were_changed();
                self.read_the_history();
            }

            Drawer::Settings => {
                self.settings.reading.were_changed();
                self.read_the_settings();
            }
        }
    }

    fn send_a_write(&mut self, write: &Write) -> Result<i64, SessionError> {
        match write {
            Write::Post(call) => self.send::<PostItem>(call),
            Write::Delete(call) => self.send::<DeleteItem>(call),
        }
        .map_err(SessionError::Unwritable)
    }
}
