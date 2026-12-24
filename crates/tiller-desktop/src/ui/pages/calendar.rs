use std::time::Duration;

use gpui::{Context, Task};
use tiller_client::Day;

use crate::clock::{seconds_east, since_the_epoch};

const BETWEEN_LOOKS_AT_THE_CALENDAR: Duration = Duration::from_secs(60);

pub fn today() -> Day {
    Day::of(since_the_epoch(), seconds_east)
}

pub fn on_every_new_day<V: 'static>(
    cx: &mut Context<V>,
    look_again: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> Task<()> {
    let mut day = today();

    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor()
                .timer(BETWEEN_LOOKS_AT_THE_CALENDAR)
                .await;

            if day == today() {
                continue;
            }

            day = today();

            if this.update(cx, |view, cx| look_again(view, cx)).is_err() {
                return;
            }
        }
    })
}
