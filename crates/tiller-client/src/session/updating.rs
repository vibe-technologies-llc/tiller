use serde_json::{Value, json};
use tiller_protocol::{
    Call, RpcError,
    calls::{
        printer::Acknowledged,
        server::GetServerInfo,
        updates::{
            AskAboutRecovery, GetUpdateStatus, RecoverRepository, RefreshUpdates, RollBackUpdate,
            UpdateClient, UpdateEverything, UpdateKlipper, UpdateMoonraker, UpdateResponse,
            UpdateStatus, UpdateSystem,
        },
    },
};

use super::{
    Phase, Session, TILLER,
    pending::{Pending, Step},
    reply_to,
};
use crate::{
    Action, CallError, CallId, Reason, SessionError, Ticket, Topic, UpdateDeed, UpdateReason,
    Updates,
    machine::ComputerReading,
    ticket::{Settle, issue},
    updates::{UpdatesReading, program},
};

const UPDATE_MANAGER: &str = "update_manager";

impl Session {
    pub fn updates(&self) -> &Updates {
        &self.updates
    }

    pub fn serves_updates(&self) -> bool {
        self.server.is_none() || self.has_component(UPDATE_MANAGER)
    }

    pub fn read_updates(&mut self) {
        self.change_updates(Updates::want);
        self.read_the_updates();
    }

    pub fn read_updates_again(&mut self) {
        self.change_updates(Updates::try_again);
        self.read_the_updates();
    }

    pub fn look_at_the_updates_again(&mut self) {
        self.change_updates(Updates::look_again);
        self.read_the_updates();
    }

    pub fn refuses_a_yes(&self, action: &Action) -> Option<Reason> {
        match action {
            Action::Update(deed) if deed.waits_for_the_losses(self) => {
                Some(UpdateReason::LossesNotRead.into())
            }

            _ => self.offer(action).reason().cloned(),
        }
    }

    pub(super) fn change_updates<T>(&mut self, change: impl FnOnce(&mut Updates) -> T) -> T {
        let before = (self.updates.revision(), self.updates.steps());
        let result = change(&mut self.updates);

        if self.updates.revision() != before.0 {
            self.changes.note(Topic::Updates);
        }

        if self.updates.steps() != before.1 {
            self.changes.note(Topic::UpdateSteps);
        }

        result
    }

    pub(super) fn read_the_updates(&mut self) {
        if !matches!(self.phase, Phase::Waiting | Phase::Live) {
            return;
        }

        if !self.serves_updates() {
            if self.updates.is_used() {
                self.change_updates(Updates::is_not_served);
            }

            return;
        }

        while let Some(reading) = self.updates.next_reading() {
            let step = Step::Updates(reading.clone());

            match reading {
                UpdatesReading::Status => self.ask(&GetUpdateStatus {}, step),
                UpdatesReading::Losses { name } => self.ask(&AskAboutRecovery { name }, step),
            }
        }
    }

    pub(super) fn took_the_updates(
        &mut self,
        reading: &UpdatesReading,
        answer: Result<Value, RpcError>,
    ) {
        let now = self.now;

        match reading {
            UpdatesReading::Status => {
                let status = reply_to::<GetUpdateStatus>(answer);

                self.change_updates(|updates| updates.took_the_status(status, now));
            }

            UpdatesReading::Losses { name } => {
                let plan = reply_to::<AskAboutRecovery>(answer);

                self.change_updates(|updates| updates.took_the_losses(name, plan));
                self.changes.note(Topic::Checks);
            }
        }

        self.read_the_updates();
    }

    pub(super) fn ask_what_is_lost(&mut self, action: &Action) {
        if let Action::Update(UpdateDeed::Recover { name, .. }) = action
            && self.has_component(TILLER)
        {
            self.change_updates(|updates| updates.losses_are_asked_about(name));
            self.read_the_updates();
        }
    }

    pub(super) fn work_on_the_updates(
        &mut self,
        deed: UpdateDeed,
    ) -> Result<Ticket<Acknowledged>, SessionError> {
        let (sent, method) = match deed.clone() {
            UpdateDeed::Look => (
                self.send(&RefreshUpdates::default()),
                RefreshUpdates::METHOD,
            ),
            UpdateDeed::Everything => (self.send(&UpdateEverything {}), UpdateEverything::METHOD),

            UpdateDeed::Forward { name } => match name.as_str() {
                program::KLIPPER => (self.send(&UpdateKlipper {}), UpdateKlipper::METHOD),
                program::MOONRAKER => (self.send(&UpdateMoonraker {}), UpdateMoonraker::METHOD),
                program::SYSTEM => (self.send(&UpdateSystem {}), UpdateSystem::METHOD),
                _ => (
                    self.send(&UpdateClient { name: Some(name) }),
                    UpdateClient::METHOD,
                ),
            },

            UpdateDeed::Back { name } => {
                (self.send(&RollBackUpdate { name }), RollBackUpdate::METHOD)
            }

            UpdateDeed::Recover { name, is_hard } => (
                self.send(&RecoverRepository {
                    name,
                    hard: is_hard,
                }),
                RecoverRepository::METHOD,
            ),
        };
        let number = sent.map_err(SessionError::Unwritable)?;

        let (ticket, caller) = issue(CallId(number), method);

        self.change_updates(|updates| updates.was_sent(deed.clone()));
        self.pending
            .insert(number, Pending::Update { deed, caller });

        Ok(ticket)
    }

    pub(super) fn an_update_was_answered(
        &mut self,
        id: i64,
        deed: &UpdateDeed,
        caller: Box<dyn Settle>,
        answer: Result<Value, RpcError>,
    ) {
        let now = self.now;
        let refusal = answer.as_ref().err().map(|refusal| refusal.message.clone());

        let (has_begun, end) =
            self.change_updates(|updates| updates.was_answered(refusal.as_deref()));

        self.changes.told.extend(end);

        let looked = answer
            .as_ref()
            .ok()
            .filter(|_| *deed == UpdateDeed::Look)
            .and_then(|value| serde_json::from_value::<UpdateStatus>(value.clone()).ok());

        match looked {
            Some(status) => {
                let status = crate::reply::Reply::Told(status);

                self.change_updates(|updates| updates.took_the_status(status, now));
            }

            None => self.change_updates(Updates::look_again),
        }

        self.read_the_updates();

        let settled = match answer {
            Err(refusal) if !has_begun => Err(CallError::Refused(refusal)),
            _ => Ok(json!("ok")),
        };

        self.settle(id, caller, settled);
    }

    pub(super) fn heard_of_an_update(&mut self, told: &UpdateResponse) {
        let end = self.change_updates(|updates| updates.heard(told));
        let has_ended = end.is_some();

        self.changes.told.extend(end);

        if has_ended {
            self.look_at_the_updates_again();
        }
    }

    pub(super) fn heard_of_the_updates(&mut self, status: UpdateStatus) {
        let now = self.now;

        if self.updates.is_used() {
            let status = crate::reply::Reply::Told(status);

            self.change_updates(|updates| updates.took_the_status(status, now));
            self.read_the_updates();
        }

        if self.has_component(TILLER) {
            self.ask(&GetServerInfo {}, Step::Computer(ComputerReading::Server));
        }
    }

    pub(super) fn follow_what_is_unknown_about_the_updates(&mut self) {
        if self.updates.next_look().is_some_and(|due| self.now >= due) {
            self.look_at_the_updates_again();
        }
    }
}
