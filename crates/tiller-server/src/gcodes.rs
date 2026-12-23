pub mod record;

use tokio::sync::{Notify, watch};

use crate::{Limits, turns::Turns};

pub struct GcodeWork {
    pub(crate) turns: Turns,
    pub(crate) at_once: usize,
    look_over: Notify,
    were_looked_over: watch::Sender<bool>,
}

impl GcodeWork {
    pub(crate) fn new(limits: &Limits) -> Self {
        Self {
            turns: Turns::new(limits.gcode_readers, limits.waiting_for_a_reader),
            at_once: limits.gcode_readers,
            look_over: Notify::new(),
            were_looked_over: watch::Sender::new(false),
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
}
