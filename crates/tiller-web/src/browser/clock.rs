use std::time::Duration;

use leptos::prelude::*;
use web_sys::js_sys::Date;

const MILLISECONDS: f64 = 1000.0;
const SECONDS_A_MINUTE: f64 = 60.0;

pub fn since_the_epoch() -> Duration {
    milliseconds(Date::now())
}

pub fn uptime() -> Duration {
    milliseconds(
        window()
            .performance()
            .map_or_else(Date::now, |clock| clock.now()),
    )
}

pub fn wake_after(nap: Duration, wake: impl FnOnce() + 'static) -> Option<TimeoutHandle> {
    set_timeout_with_handle(wake, nap).ok()
}

#[allow(clippy::cast_possible_truncation)]
pub fn seconds_east(moment: Duration) -> i32 {
    let there = Date::new(&(moment.as_secs_f64() * MILLISECONDS).into());

    (-there.get_timezone_offset() * SECONDS_A_MINUTE) as i32
}

fn milliseconds(count: f64) -> Duration {
    Duration::try_from_secs_f64(count / MILLISECONDS).unwrap_or_default()
}
