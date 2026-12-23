#[cfg(not(test))]
mod clock;
#[cfg(test)]
#[path = "browser/still_clock.rs"]
mod clock;
mod door;
mod once;

use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::{JsCast as _, closure::Closure};
use web_sys::{Element, ResizeObserver, js_sys::Math};

pub use self::{
    clock::{seconds_east, since_the_epoch, uptime, wake_after},
    door::ask_at_the_door,
    once::{forget_loading_again, has_loaded_again, remember_loading_again},
};

const SECOND: Duration = Duration::from_secs(1);

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn roll() -> u32 {
    (Math::random() * f64::from(u32::MAX)) as u32
}

pub fn host() -> String {
    location().host().unwrap_or_default()
}

pub fn hostname() -> String {
    location().hostname().unwrap_or_default()
}

pub fn load_again() {
    let _the_browser_decides = location().reload();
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

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn screen_pixels(side: u32) -> u32 {
    (f64::from(side) * window().device_pixel_ratio().clamp(1.0, 4.0)).ceil() as u32
}

pub fn on_resize(element: &Element, told: impl Fn() + 'static) {
    let told = Closure::<dyn Fn()>::new(told);
    let Ok(observer) = ResizeObserver::new(told.as_ref().unchecked_ref()) else {
        return;
    };

    observer.observe(element);

    let watching = StoredValue::new_local((observer, told));

    on_cleanup(move || {
        watching.try_with_value(|(observer, _)| observer.disconnect());
    });
}
