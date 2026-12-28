mod calling;
#[cfg(not(test))]
mod clock;
#[cfg(test)]
#[path = "browser/still_clock.rs"]
mod clock;
#[cfg(not(test))]
mod closing;
#[cfg(test)]
#[path = "browser/never_closing.rs"]
mod closing;
mod door;
#[cfg(not(test))]
mod errand;
#[cfg(test)]
#[path = "browser/errand_at_once.rs"]
mod errand;
mod film;
mod in_sight;
#[cfg(not(test))]
mod kept;
#[cfg(test)]
#[path = "browser/kept_nowhere.rs"]
mod kept;
mod once;
#[cfg(not(test))]
mod post;
#[cfg(test)]
#[path = "browser/pretend_post.rs"]
mod post;
mod screen;
mod slice;
mod small_file;
#[cfg(not(test))]
mod stream;
#[cfg(test)]
#[path = "browser/pretend_stream.rs"]
mod stream;
mod surroundings;
mod uncovered;
mod what_it_plays;

use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::{JsCast as _, closure::Closure};
use web_sys::{
    CanvasRenderingContext2d, Element, HtmlAnchorElement, HtmlCanvasElement, HtmlDocument,
    HtmlElement, HtmlImageElement, HtmlTextAreaElement, ResizeObserver, js_sys::Math,
};

pub use self::{
    calling::{Called, WebRtcCall, plays_webrtc},
    clock::{seconds_east, since_the_epoch, uptime, wake_after},
    closing::on_closing,
    door::ask_at_the_door,
    errand::begin,
    film::{FilmAddress, read_a_part, whole_film},
    in_sight::{follow_the_tab, on_sight},
    kept::{
        dashboard_as_kept, forget, keep_as, keep_the_dashboard, keep_the_layout, keep_the_look,
        keep_the_pass, kept_as, layout_as_kept, look_as_kept, pass_as_kept,
    },
    once::{forget_loading_again, has_loaded_again, remember_loading_again},
    post::{Parcel, Posting},
    screen::{Screen, ScreenNews},
    slice::Slice,
    small_file::{read_a_small_file, save_as_a_file},
    stream::{CallOff, Stream, let_the_page_live},
    surroundings::{dress_the_page, goes_dark},
    uncovered::{Uncovered, follow_the_uncovered},
    what_it_plays::{is_protected, plays_playlists, plays_video},
};
#[cfg(test)]
pub use self::{errand::at_once, post::Answered};

const SECOND: Duration = Duration::from_secs(1);
const SIDE_READ: u32 = 64;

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

pub fn is_protected_on_the_way() -> bool {
    is_protected() || is_this_computer(&hostname())
}

fn is_this_computer(hostname: &str) -> bool {
    hostname == "localhost" || hostname == "[::1]" || hostname.starts_with("127.")
}

pub fn load_again() {
    let _the_browser_decides = location().reload();
}

pub fn download(address: &str, name: &str) {
    let link = document()
        .create_element("a")
        .ok()
        .and_then(|link| link.dyn_into::<HtmlAnchorElement>().ok());

    if let Some(link) = link {
        link.set_href(address);
        link.set_download(name);
        link.click();
    }
}

pub fn copy(text: &str) -> bool {
    let document = document();
    let holder = document
        .create_element("textarea")
        .ok()
        .and_then(|holder| holder.dyn_into::<HtmlTextAreaElement>().ok());

    let (Some(holder), Some(body), Some(page)) =
        (holder, document.body(), document.dyn_ref::<HtmlDocument>())
    else {
        return false;
    };

    let focused = document
        .active_element()
        .and_then(|focused| focused.dyn_into::<HtmlElement>().ok());

    holder.set_value(text);
    holder.set_class_name("unseen");

    if body.append_child(&holder).is_err() {
        return false;
    }

    holder.select();

    let is_copied = page.exec_command("copy").unwrap_or(false);

    holder.remove();

    if let Some(focused) = focused {
        let _it_is_only_focus = focused.focus();
    }

    is_copied
}

pub fn socket_url(path: &str) -> String {
    let scheme = if is_protected() { "wss" } else { "ws" };

    format!("{scheme}://{}{path}", host())
}

pub fn pixels_of(picture: &HtmlImageElement) -> Option<Vec<u8>> {
    let canvas = document()
        .create_element("canvas")
        .ok()?
        .dyn_into::<HtmlCanvasElement>()
        .ok()?;

    canvas.set_width(SIDE_READ);
    canvas.set_height(SIDE_READ);

    let paper = canvas
        .get_context("2d")
        .ok()??
        .dyn_into::<CanvasRenderingContext2d>()
        .ok()?;
    let side = f64::from(SIDE_READ);

    paper
        .draw_image_with_html_image_element_and_dw_and_dh(picture, 0.0, 0.0, side, side)
        .ok()?;

    let read = paper.get_image_data(0.0, 0.0, side, side).ok()?;

    Some(read.data().0)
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

pub fn is_held_in_a_hand() -> bool {
    window()
        .match_media("(pointer: coarse)")
        .ok()
        .flatten()
        .is_some_and(|coarse| coarse.matches())
}

pub fn is_a_mac() -> bool {
    window()
        .navigator()
        .platform()
        .is_ok_and(|platform| platform.starts_with("Mac") || platform.starts_with("iP"))
}

pub fn leave_for_another_site(address: &str) {
    let link = document()
        .create_element("a")
        .ok()
        .and_then(|link| link.dyn_into::<HtmlElement>().ok());

    if let Some(link) = link {
        let _an_address_is_text = link.set_attribute("href", address);
        let _the_other_site_is_not_told = link.set_attribute("rel", "noreferrer");

        link.click();
    }
}

pub fn pixels_for_one() -> f64 {
    window().device_pixel_ratio()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_is_reached_without_a_way_through_others() {
        let local = [
            "localhost",
            "127.0.0.1",
            "[::1]",
            "printer.local",
            "192.168.1.5",
        ]
        .map(is_this_computer);

        assert_eq!(local, [true, true, true, false, false]);
    }
}
