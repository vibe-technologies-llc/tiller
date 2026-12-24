use leptos::prelude::*;
use wasm_bindgen::{JsCast as _, closure::Closure};
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, js_sys::Array};

const TELLING: [&str; 3] = ["visibilitychange", "pagehide", "pageshow"];

pub fn on_sight(element: &Element, told: impl Fn(bool) + Clone + 'static) {
    let tell = told.clone();
    let seen = Closure::<dyn Fn(Array)>::new(move |entries: Array| {
        if let Ok(last) = entries.pop().dyn_into::<IntersectionObserverEntry>() {
            tell(last.is_intersecting());
        }
    });

    let Ok(observer) = IntersectionObserver::new(seen.as_ref().unchecked_ref()) else {
        told(true);
        return;
    };

    observer.observe(element);

    let watching = StoredValue::new_local((observer, seen));

    on_cleanup(move || {
        watching.try_with_value(|(observer, _)| observer.disconnect());
    });
}

pub fn follow_the_tab() -> ReadSignal<bool> {
    let (is_seen, set_seen) = signal(!document().hidden());

    for event in TELLING {
        let listener = window_event_listener_untyped(event, move |_| {
            set_seen.set(event != "pagehide" && !document().hidden());
        });

        on_cleanup(move || listener.remove());
    }

    is_seen
}
