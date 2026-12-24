use std::sync::Arc;

use parking_lot::Mutex;
use tiller_client::{Action, Notice, Ticket};
use tiller_protocol::calls::printer::Acknowledged;

use super::core::Core;
use crate::Pressed;

#[derive(Default)]
pub struct Sending(Mutex<Option<Ticket<Acknowledged>>>);

impl Sending {
    pub fn is_waiting(&self) -> bool {
        self.0.lock().as_ref().is_some_and(Ticket::is_waiting)
    }

    pub fn is_kept(&self) -> bool {
        self.0
            .lock()
            .as_ref()
            .is_some_and(|ticket| matches!(ticket.outcome(), Some(Ok(_))))
    }

    pub fn problem(&self, label: &str) -> Option<String> {
        let sent = self.0.lock();
        let error = sent.as_ref()?.outcome()?.as_ref().err()?;

        Some(Notice::of_a_problem(label, error).words)
    }

    pub fn forget(&self) {
        *self.0.lock() = None;
    }

    pub fn hold(&self, ticket: Option<Ticket<Acknowledged>>) {
        *self.0.lock() = ticket;
    }

    pub fn save(
        &self,
        core: &Arc<Core>,
        enter: impl FnOnce() -> Option<Action>,
    ) -> Option<Pressed> {
        self.save_by(core, enter, |action| core.press_made_here(action))
    }

    pub fn save_a_secret(
        &self,
        core: &Arc<Core>,
        enter: impl FnOnce() -> Option<Action>,
    ) -> Option<Pressed> {
        self.save_by(core, enter, |action| core.press_without_keeping(action))
    }

    fn save_by(
        &self,
        core: &Arc<Core>,
        enter: impl FnOnce() -> Option<Action>,
        press: impl FnOnce(Action) -> (Pressed, Option<Ticket<Acknowledged>>),
    ) -> Option<Pressed> {
        if self.is_waiting() {
            return Some(Pressed::Sent);
        }

        let Some(action) = enter() else {
            core.bell.nudge();
            return None;
        };

        let (pressed, ticket) = press(action);

        self.hold(ticket);
        Some(pressed)
    }
}
