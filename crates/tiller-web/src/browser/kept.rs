use leptos::prelude::window;
use tiller_client::{FileLayout, Look};
use web_sys::Storage;

use crate::link::Lasts;

const FILE_LAYOUT: &str = "tiller-files";
const LOOK: &str = "tiller-look";
const DASHBOARD: &str = "tiller-dashboard";
const PASS: &str = "tiller-pass";

pub fn layout_as_kept() -> FileLayout {
    kept_as(FILE_LAYOUT).map_or_default(|text| FileLayout::read(&text))
}

pub fn keep_the_layout(layout: &FileLayout) {
    keep_as(FILE_LAYOUT, &layout.written());
}

pub fn look_as_kept() -> Look {
    kept_as(LOOK).map_or_default(|text| Look::read(&text))
}

pub fn keep_the_look(look: &Look) {
    keep_as(LOOK, &look.written());
}

pub fn dashboard_as_kept() -> Option<String> {
    kept_as(DASHBOARD)
}

pub fn keep_the_dashboard(dashboard: Option<&str>) {
    match dashboard {
        Some(dashboard) => keep_as(DASHBOARD, dashboard),
        None => forget(DASHBOARD),
    }
}

pub fn pass_as_kept(lasts: Lasts) -> Option<String> {
    store_for(lasts)?.get_item(PASS).ok().flatten()
}

pub fn keep_the_pass(lasts: Lasts, pass: Option<&str>) {
    let Some(kept) = store_for(lasts) else {
        return;
    };

    let _a_browser_may_keep_nothing = match pass {
        Some(pass) => kept.set_item(PASS, pass),
        None => kept.remove_item(PASS),
    };
}

fn store_for(lasts: Lasts) -> Option<Storage> {
    match lasts {
        Lasts::OnThisDevice => kept_for_good(),
        Lasts::UntilTheTabCloses => window().session_storage().ok().flatten(),
    }
}

pub fn kept_as(name: &str) -> Option<String> {
    kept_for_good()?.get_item(name).ok().flatten()
}

pub fn keep_as(name: &str, text: &str) {
    if let Some(kept) = kept_for_good() {
        let _a_browser_may_keep_nothing = kept.set_item(name, text);
    }
}

pub fn forget(name: &str) {
    if let Some(kept) = kept_for_good() {
        let _a_browser_may_keep_nothing = kept.remove_item(name);
    }
}

fn kept_for_good() -> Option<Storage> {
    window().local_storage().ok().flatten()
}
