use leptos::prelude::*;

const WHILE_A_SOCKET_STILL_WRITES: &str = "beforeunload";
const WHERE_NOTHING_WARNS: &str = "pagehide";

pub fn on_closing(told: impl Fn() + Clone + 'static) {
    for event in [WHILE_A_SOCKET_STILL_WRITES, WHERE_NOTHING_WARNS] {
        let told = told.clone();
        let listener = window_event_listener_untyped(event, move |_| told());

        on_cleanup(move || listener.remove());
    }
}
