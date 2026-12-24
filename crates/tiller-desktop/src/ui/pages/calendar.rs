use std::time::Duration;

use gpui::{Context, Task};
use tiller_client::Day;

use crate::clock::{seconds_east, since_the_epoch};

const MINUTE: Duration = Duration::from_mins(1);

pub fn today() -> Day {
    Day::of(since_the_epoch(), seconds_east)
}

pub fn on_every_new_day<V: 'static>(
    cx: &mut Context<V>,
    look_again: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> Task<()> {
    let mut day = today();

    on_every_minute(cx, move |view, cx| {
        if day != today() {
            day = today();
            look_again(view, cx);
        }
    })
}

pub fn on_every_minute<V: 'static>(
    cx: &mut Context<V>,
    mut look_again: impl FnMut(&mut V, &mut Context<V>) + 'static,
) -> Task<()> {
    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(MINUTE).await;

            if this.update(cx, |view, cx| look_again(view, cx)).is_err() {
                return;
            }
        }
    })
}
