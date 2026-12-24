use leptos::prelude::*;
use tiller_theme::Theme;
use wasm_bindgen::{JsCast as _, closure::Closure};
use web_sys::{HtmlElement, MediaQueryListEvent};

const DARK: &str = "(prefers-color-scheme: dark)";
const BAR_AROUND_THE_PAGE: &str = "meta[name=\"theme-color\"]";

pub fn goes_dark() -> ReadSignal<bool> {
    let query = window().match_media(DARK).ok().flatten();
    let (is_dark, set_dark) = signal(query.as_ref().is_none_or(web_sys::MediaQueryList::matches));

    if let Some(query) = query {
        let told =
            Closure::<dyn Fn(MediaQueryListEvent)>::new(move |event: MediaQueryListEvent| {
                set_dark.set(event.matches());
            });

        query.set_onchange(Some(told.as_ref().unchecked_ref()));

        let listening = StoredValue::new_local((query, told));

        on_cleanup(move || {
            listening.try_with_value(|(query, _)| query.set_onchange(None));
        });
    }

    is_dark
}

pub fn dress_the_page(theme: &Theme) {
    let bar = document()
        .query_selector(BAR_AROUND_THE_PAGE)
        .ok()
        .flatten();

    if let Some(bar) = bar {
        let _the_bar_stays_as_it_was =
            bar.set_attribute("content", &theme.palette.panel.to_string());
    }

    if let Some(body) = document().body() {
        let _it_is_hardly_seen = AsRef::<HtmlElement>::as_ref(&body)
            .style()
            .set_property("background", &theme.palette.ground.to_string());
    }
}
