use leptos::prelude::window;
use tiller_client::{FileLayout, Look};
use web_sys::Storage;

const FILE_LAYOUT: &str = "tiller-files";
const LOOK: &str = "tiller-look";
const DASHBOARD: &str = "tiller-dashboard";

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

fn kept_as(name: &str) -> Option<String> {
    kept_for_good()?.get_item(name).ok().flatten()
}

fn keep_as(name: &str, text: &str) {
    if let Some(kept) = kept_for_good() {
        let _a_browser_may_keep_nothing = kept.set_item(name, text);
    }
}

fn forget(name: &str) {
    if let Some(kept) = kept_for_good() {
        let _a_browser_may_keep_nothing = kept.remove_item(name);
    }
}

fn kept_for_good() -> Option<Storage> {
    window().local_storage().ok().flatten()
}
