pub mod owed;
pub mod printed;
pub mod record;
pub mod short_of_room;

use std::time::Duration;

use parking_lot::{Mutex, MutexGuard};
use tokio::{
    sync::{Notify, watch},
    time::Instant,
};

use self::{
    owed::{Debt, Owed},
    short_of_room::{Package, ShortOfRoom},
};
use crate::{Limits, turns::Turns, until::until};

pub struct GcodeWork {
    pub(crate) turns: Turns,
    pub(crate) at_once: usize,
    look_over: Notify,
    were_looked_over: watch::Sender<bool>,
    owed: Mutex<Owed>,
    owes_more: Notify,
    short_of_room: Mutex<ShortOfRoom>,
    wants_room: Notify,
    save_again_after: Duration,
}

impl GcodeWork {
    pub(crate) fn new(limits: &Limits) -> Self {
        Self {
            turns: Turns::new(limits.gcode_readers, limits.waiting_for_a_reader),
            at_once: limits.gcode_readers,
            look_over: Notify::new(),
            were_looked_over: watch::Sender::new(false),
            owed: Mutex::default(),
            owes_more: Notify::new(),
            short_of_room: Mutex::default(),
            wants_room: Notify::new(),
            save_again_after: limits.save_again_after,
        }
    }

    pub async fn until_looked_over(&self) {
        let mut were_looked_over = self.were_looked_over.subscribe();

        let _said = were_looked_over.wait_for(|were| *were).await;
    }

    pub(crate) fn say_they_were_looked_over(&self) {
        self.were_looked_over.send_replace(true);
    }

    pub(crate) fn look_over(&self) {
        self.look_over.notify_one();
    }

    pub(crate) async fn asked_to_look_over(&self) {
        self.look_over.notified().await;
    }

    pub(crate) fn owe(&self, debt: Debt) {
        let not_before = Instant::now() + self.save_again_after;

        self.owed.lock().add(debt, not_before);
        self.owes_more.notify_one();
    }

    pub(crate) fn is_in_debt(&self) -> bool {
        self.owed.lock().is_anything()
    }

    pub(crate) fn next_debt(&self, now: Instant) -> Option<Debt> {
        self.owed.lock().next(now)
    }

    pub(crate) fn want_room(&self) {
        self.wants_room.notify_one();
    }

    pub(crate) async fn until_room_is_wanted(&self) {
        self.wants_room.notified().await;
    }

    pub(crate) fn short_of_room(&self) -> MutexGuard<'_, ShortOfRoom> {
        self.short_of_room.lock()
    }

    pub(crate) fn want_room_for(&self, package: Package) {
        self.short_of_room
            .lock()
            .add(package, self.save_again_after, Instant::now());
        self.want_room();
    }

    pub(crate) async fn until_a_debt_is_due(&self) {
        loop {
            let due_at = self.owed.lock().due_at();

            tokio::select! {
                () = until(due_at) => return,
                () = self.owes_more.notified() => {}
            }
        }
    }
}
