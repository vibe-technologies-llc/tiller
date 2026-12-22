use std::time::Duration;

use leptos::prelude::*;
use web_sys::js_sys::{Date, Math};

const MILLISECONDS: f64 = 1000.0;
const SECOND: Duration = Duration::from_secs(1);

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

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn roll() -> u32 {
    (Math::random() * f64::from(u32::MAX)) as u32
}

pub fn host() -> String {
    location().host().unwrap_or_default()
}

pub fn socket_url(path: &str) -> String {
    let is_encrypted = location()
        .protocol()
        .is_ok_and(|protocol| protocol == "https:");
    let scheme = if is_encrypted { "wss" } else { "ws" };

    format!("{scheme}://{}{path}", host())
}

pub fn every_second() -> ReadSignal<u32> {
    let (count, set_count) = signal(0_u32);
    let ticking = set_interval_with_handle(
        move || set_count.update(|count| *count = count.wrapping_add(1)),
        SECOND,
    );

    on_cleanup(move || {
        if let Ok(ticking) = ticking {
            ticking.clear();
        }
    });

    count
}

fn milliseconds(count: f64) -> Duration {
    Duration::try_from_secs_f64(count / MILLISECONDS).unwrap_or_default()
}
