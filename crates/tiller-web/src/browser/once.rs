use leptos::prelude::window;
use web_sys::Storage;

const LOADED_AGAIN: &str = "tiller-loaded-again";
const YES: &str = "yes";

pub fn has_loaded_again() -> bool {
    kept_until_the_tab_closes().is_none_or(|kept| !matches!(kept.get_item(LOADED_AGAIN), Ok(None)))
}

pub fn remember_loading_again() -> bool {
    kept_until_the_tab_closes().is_some_and(|kept| kept.set_item(LOADED_AGAIN, YES).is_ok())
}

pub fn forget_loading_again() {
    if let Some(kept) = kept_until_the_tab_closes() {
        let _it_may_not_be_there = kept.remove_item(LOADED_AGAIN);
    }
}

fn kept_until_the_tab_closes() -> Option<Storage> {
    window().session_storage().ok().flatten()
}
