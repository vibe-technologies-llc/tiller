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
    turns::{Subject, Waiting, check_again},
};
use crate::{
    CallError, CallId, PriceChange, Question, Reason, SessionError, Settings, SettingsDeed,
    SettingsReason, Ticket, Topic, Units,
    action::server_listens,
    kept::{Drawer, Write},
    reply::Reply,
    settings::{KeptSettings, OtherApp},
    ticket::{Settle, issue},
};

pub(super) struct Keeping {
    subject: Subject,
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

            if crate::mesh::Probe::of(&self.printer) == crate::mesh::Probe::Cartographer {
                self.changes.note(Topic::Mesh);
            }
        }
    }

    pub(super) fn took_presets_of(&mut self, app: OtherApp, answer: Result<Value, RpcError>) {
        let kept = reply_to::<GetItem>(answer).map(|item| item.value);

        if self.settings.elsewhere.took(app, kept) {
            self.changes.note(Topic::Settings);
        }
    }

    pub(super) fn keep_a_setting(
        &mut self,
        deed: SettingsDeed,
        agreed_to: Option<Question>,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let subject = subject_of(&deed);
        let id = self.pending.next_id();
        let (ticket, caller) = issue(CallId(id), PostItem::METHOD);

        let waiting = Waiting::Settings {
            deed,
            agreed_to,
            ticket: id,
            caller,
        };

        if let Some(Waiting::Settings {
            deed,
            ticket: id,
            caller,
            ..
        }) = self.turns.enter(subject.clone(), waiting)
        {
            let writes = match deed.writes(self) {
                Ok(writes) => writes,

                Err(reason) => {
                    self.turns.finish(&subject);
                    return Err(SessionError::NotOffered(reason));
                }
            };

            if let Err(problem) =
                self.begin_keeping(subject.clone(), Drawer::Settings, writes, id, caller)
            {
                self.turns.finish(&subject);
                return Err(problem);
            }
        }

        Ok(ticket)
    }

    pub(super) fn keep_a_price(
        &mut self,
        change: PriceChange,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let id = self.pending.next_id();
        let (ticket, caller) = issue(CallId(id), PostItem::METHOD);

        let waiting = Waiting::Price {
            change,
            ticket: id,
            caller,
        };

        if let Some(Waiting::Price {
            change,
            ticket: id,
            caller,
        }) = self.turns.enter(Subject::Prices, waiting)
            && let Err(problem) = self.begin_keeping(
                Subject::Prices,
                Drawer::Prices,
                vec![change.write()],
                id,
                caller,
            )
        {
            self.turns.finish(&Subject::Prices);
            return Err(problem);
        }

        Ok(ticket)
    }

    pub(super) fn send_waiting_setting(
        &mut self,
        subject: Subject,
        deed: &SettingsDeed,
        agreed_to: Option<&Question>,
        ticket: i64,
        caller: Box<dyn Settle>,
    ) -> bool {
        if let Err(refusal) = check_again(deed.offer(self), agreed_to) {
            self.settle(ticket, caller, Err(CallError::Refused(refusal)));
            return false;
        }

        let writes = match deed.writes(self) {
            Ok(writes) => writes,

            Err(reason) => {
                self.settle(
                    ticket,
                    caller,
                    Err(CallError::Refused(RpcError {
                        code: ErrorCode::INVALID_PARAMS,
                        message: reason.to_string(),
                    })),
                );
                return false;
            }
        };

        if let Err((problem, caller)) =
            self.begin_keeping_or_return(subject, Drawer::Settings, writes, ticket, caller)
        {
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

    pub(super) fn send_waiting_price(
        &mut self,
        change: &PriceChange,
        ticket: i64,
        caller: Box<dyn Settle>,
    ) -> bool {
        if self.phase == Phase::Offline {
            self.settle(
                ticket,
                caller,
                Err(CallError::Refused(RpcError {
                    code: ErrorCode::INVALID_PARAMS,
                    message: Reason::NotConnected.to_string(),
                })),
            );
            return false;
        }

        if let Err((problem, caller)) = self.begin_keeping_or_return(
            Subject::Prices,
            Drawer::Prices,
            vec![change.write()],
            ticket,
            caller,
        ) {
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

    fn begin_keeping(
        &mut self,
        subject: Subject,
        drawer: Drawer,
        writes: Vec<Write>,
        ticket: i64,
        caller: Box<dyn Settle>,
    ) -> Result<(), SessionError> {
        self.begin_keeping_or_return(subject, drawer, writes, ticket, caller)
            .map_err(|(problem, _)| problem)
    }

    fn begin_keeping_or_return(
        &mut self,
        subject: Subject,
        drawer: Drawer,
        writes: Vec<Write>,
        ticket: i64,
        caller: Box<dyn Settle>,
    ) -> Result<(), (SessionError, Box<dyn Settle>)> {
        let mut rest = VecDeque::from(writes);

        let Some(first) = rest.pop_front() else {
            return Err((SessionError::NotOffered(Reason::NothingChosen), caller));
        };

        let number = match self.send_a_write(&first) {
            Ok(number) => number,
            Err(problem) => return Err((problem, caller)),
        };

        self.pending.insert(
            number,
            Pending::Keeping(Keeping {
                subject,
                ticket,
                drawer,
                current: first,
                wrote_something: false,
                rest,
                caller,
            }),
        );

        Ok(())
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
            match keeping.drawer {
                Drawer::Prices => self.prints.prices_were_changed(),
                Drawer::Settings => self.settings.reading.were_changed(),
            }
        }

        self.settle(keeping.ticket, keeping.caller, answer);
        self.finish_a_turn(&keeping.subject);

        if keeping.wrote_something {
            self.look_into_it_again(keeping.drawer);
        }
    }

    fn look_into_it_again(&mut self, drawer: Drawer) {
        match drawer {
            Drawer::Prices => self.read_the_history(),
            Drawer::Settings => self.read_the_settings(),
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

fn subject_of(deed: &SettingsDeed) -> Subject {
    match deed {
        SettingsDeed::KeepTheme { .. }
        | SettingsDeed::DeleteTheme { .. }
        | SettingsDeed::ThemeForAll { .. } => Subject::Themes,

        SettingsDeed::KeepPreset { .. }
        | SettingsDeed::DeletePreset { .. }
        | SettingsDeed::TakeOver(_) => Subject::Presets,

        SettingsDeed::Measure(_) => Subject::Units,
        SettingsDeed::Arrange(_) => Subject::Dashboard,

        SettingsDeed::SwitchCheck { .. }
        | SettingsDeed::KeepTest(_)
        | SettingsDeed::DeleteTest(_) => Subject::Checks,
    }
}
