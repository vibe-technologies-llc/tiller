use serde_json::{Value, json};
use tiller_protocol::{
    Call, ErrorCode, RpcError,
    calls::{
        database::{GetItem, PostItem},
        files::FileChange,
        macros::{LookAtMacros, MacrosSetUp, SetUpMacros, SetupStep},
        printer::Acknowledged,
    },
};

use super::{
    Phase, Session, TILLER, UNKNOWN_SHAPE,
    pending::{Pending, Step},
    reply_to,
};
use crate::{
    CallError, CallId, KlipperSetup, Reason, SessionError, SetupWork, Ticket, Topic,
    action::server_listens,
    reply::Reply,
    setup::{SetupReading, putting_aside},
    ticket::issue,
};

impl Session {
    pub fn setup(&self) -> &KlipperSetup {
        &self.setup
    }

    pub fn read_setup(&mut self) {
        self.change_setup(KlipperSetup::want);
        self.read_the_setup();
    }

    pub fn read_setup_again(&mut self) {
        self.change_setup(KlipperSetup::try_again);
        self.read_the_setup();
    }

    pub fn look_at_the_setup_again(&mut self) {
        self.change_setup(KlipperSetup::look_again);
        self.read_the_setup();
    }

    pub fn tick_a_step(&mut self, step: &SetupStep, is_on: bool) {
        self.change_setup(|setup| setup.tick(step, is_on));
        self.read_the_setup();
    }

    pub fn refuses_to_put_the_setup_aside(&self) -> Option<Reason> {
        server_listens(self.phase).err()
    }

    pub fn put_the_setup_aside(&mut self) -> Result<Ticket<Acknowledged>, SessionError> {
        if let Some(reason) = self.refuses_to_put_the_setup_aside() {
            return Err(SessionError::NotOffered(reason));
        }

        let number = self
            .send(&putting_aside())
            .map_err(SessionError::Unwritable)?;
        let (ticket, caller) = issue(CallId(number), PostItem::METHOD);

        self.pending.insert(number, Pending::PutAside { caller });

        Ok(ticket)
    }

    pub(super) fn set_up_klipper(
        &mut self,
        work: SetupWork,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let number = self.send(&work.call()).map_err(SessionError::Unwritable)?;
        let (ticket, caller) = issue(CallId(number), SetUpMacros::METHOD);

        self.pending.insert(number, Pending::SetUp { caller });

        Ok(ticket)
    }

    pub(super) fn klipper_was_set_up(
        &mut self,
        answer: Result<Value, RpcError>,
    ) -> Result<Value, CallError> {
        let told = answer.and_then(|value| {
            serde_json::from_value::<MacrosSetUp>(value).map_err(|_| refusal(UNKNOWN_SHAPE))
        });

        let settled = match told {
            Ok(told) => {
                let nothing_was_changed = (!told.is_done).then(|| refusal(&told.words));

                self.change_setup(|setup| setup.was_carried_out(told));
                nothing_was_changed.map_or_else(|| Ok(json!("ok")), Err)
            }

            Err(refusal) => {
                self.change_setup(KlipperSetup::look_again);
                Err(refusal)
            }
        };

        self.read_the_setup();
        settled.map_err(CallError::Refused)
    }

    pub(super) fn setup_was_put_aside(
        &mut self,
        answer: Result<Value, RpcError>,
    ) -> Result<Value, CallError> {
        answer.map_err(CallError::Refused)?;
        self.change_setup(KlipperSetup::was_put_aside);

        Ok(json!("ok"))
    }

    pub(super) fn change_setup(&mut self, change: impl FnOnce(&mut KlipperSetup)) {
        let before = self.setup.revision();

        change(&mut self.setup);

        if self.setup.revision() != before {
            self.changes.note(Topic::Setup);
        }
    }

    pub(super) fn read_the_setup(&mut self) {
        if !self.setup.is_used() || !matches!(self.phase, Phase::Waiting | Phase::Live) {
            return;
        }

        if self.server.is_some() && !self.has_component(TILLER) {
            self.change_setup(KlipperSetup::is_not_served);
            return;
        }

        while let Some(reading) = self.setup.next_reading() {
            let step = Step::Setup(reading);

            match reading {
                SetupReading::Look => self.ask(&self.setup.call_to_look(), step),
                SetupReading::Aside => self.ask(&KlipperSetup::call_for_the_aside(), step),
            }
        }
    }

    pub(super) fn took_the_setup(
        &mut self,
        reading: SetupReading,
        answer: Result<Value, RpcError>,
    ) {
        self.change_setup(|setup| match reading {
            SetupReading::Look => setup.took_the_look(reply_to::<LookAtMacros>(answer)),

            SetupReading::Aside => setup.took_the_aside(match reply_to::<GetItem>(answer) {
                Reply::Told(item) => Reply::Told(item.value),
                Reply::NotServed => Reply::NotServed,
                Reply::Failed(words) => Reply::Failed(words),
            }),
        });
        self.read_the_setup();
    }

    pub(super) fn the_setup_follows_a_file(&mut self, change: &FileChange) {
        self.change_setup(|setup| setup.follow_a_file(change));
        self.read_the_setup();
    }

    pub(super) fn the_setup_follows_klipper(&mut self) {
        self.change_setup(KlipperSetup::klipper_answers_anew);
        self.read_the_setup();
    }
}

fn refusal(words: &str) -> RpcError {
    RpcError {
        code: ErrorCode::INTERNAL,
        message: words.to_owned(),
    }
}
