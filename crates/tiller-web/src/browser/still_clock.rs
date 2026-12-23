use std::time::Duration;

use leptos::prelude::TimeoutHandle;

const TEN_IN_THE_MORNING: Duration = Duration::from_hours(472_210);

pub fn since_the_epoch() -> Duration {
    TEN_IN_THE_MORNING
}

pub fn uptime() -> Duration {
    Duration::ZERO
}

pub fn seconds_east(_: Duration) -> i32 {
    0
}

pub fn wake_after(_: Duration, _: impl FnOnce() + 'static) -> Option<TimeoutHandle> {
    None
}
