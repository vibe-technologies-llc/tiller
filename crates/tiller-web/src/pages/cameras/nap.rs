use std::time::Duration;

use leptos::prelude::*;
use tiller_client::Backoff;

use crate::browser::{roll, wake_after};

const FIRST_PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(15);

#[derive(Clone, Copy)]
pub struct Nap {
    timer: StoredValue<Option<TimeoutHandle>, LocalStorage>,
    pauses: StoredValue<Backoff>,
}

impl Nap {
    pub fn new() -> Self {
        let nap = Self {
            timer: StoredValue::new_local(None),
            pauses: StoredValue::new(Backoff::new(FIRST_PAUSE, LONGEST_PAUSE)),
        };

        on_cleanup(move || nap.call_off());

        nap
    }

    pub fn wake_after(self, pause: Duration, wake: impl FnOnce() + 'static) {
        self.call_off();
        self.timer.set_value(wake_after(pause, wake));
    }

    pub fn try_again(self, again: impl FnOnce() + 'static) {
        let pause = self
            .pauses
            .try_update_value(|pauses| pauses.wait(roll()))
            .unwrap_or(LONGEST_PAUSE);

        self.wake_after(pause, again);
    }

    pub fn it_went_well(self) {
        self.pauses.update_value(Backoff::reset);
    }

    fn call_off(self) {
        if let Some(Some(timer)) = self.timer.try_update_value(Option::take) {
            timer.clear();
        }
    }
}
