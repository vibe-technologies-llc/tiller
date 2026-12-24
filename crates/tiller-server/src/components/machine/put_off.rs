use std::mem;

use parking_lot::Mutex;
use tiller_machine::PowerAction;
use tiller_protocol::{
    Notification,
    calls::power::{PowerAfterPrint, PowerChange, WaitingPower},
};
use tokio::time::Instant;

use super::after_print::{AfterPrint, Step};
use crate::{App, print::Sight};

#[derive(Debug, Default)]
pub struct PutOff(Mutex<Option<AfterPrint>>);

impl PutOff {
    pub fn is_any(&self) -> bool {
        self.0.lock().is_some()
    }

    pub fn is(&self, action: PowerAction) -> bool {
        self.0
            .lock()
            .as_ref()
            .is_some_and(|wish| wish.action == action)
    }

    pub fn told(&self) -> WaitingPower {
        told_of(self.0.lock().as_ref())
    }

    pub fn until_the_print_is_over(&self, app: &App, wish: AfterPrint) {
        self.replace(app, Some(wish));
    }

    pub fn call_off(&self, app: &App) -> Option<PowerAction> {
        self.replace(app, None).map(|wish| wish.action)
    }

    pub fn look(
        &self,
        app: &App,
        sight: &Sight,
        is_a_print_on: bool,
        now: Instant,
    ) -> Option<(PowerAction, Step)> {
        let mut wish = self.0.lock();

        let waiting = wish.as_mut()?;
        let action = waiting.action;
        let step = waiting.look(sight, is_a_print_on, now);

        if !matches!(step, Step::WaitUntil(_)) {
            *wish = None;
            tell(app, None);
        }

        Some((action, step))
    }

    fn replace(&self, app: &App, next: Option<AfterPrint>) -> Option<AfterPrint> {
        let mut wish = self.0.lock();

        if wish.is_none() && next.is_none() {
            return None;
        }

        tell(app, next.as_ref());

        mem::replace(&mut wish, next)
    }
}

fn tell(app: &App, wish: Option<&AfterPrint>) {
    app.notify(&Notification::WaitingPowerChanged { now: told_of(wish) });
}

fn told_of(wish: Option<&AfterPrint>) -> WaitingPower {
    WaitingPower {
        waiting: wish.map(|wish| PowerAfterPrint {
            change: match wish.action {
                PowerAction::ShutDown => PowerChange::Shutdown,
                PowerAction::Reboot => PowerChange::Reboot,
            },
            filename: wish.file().to_owned(),
        }),
    }
}
