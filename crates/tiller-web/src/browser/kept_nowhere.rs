use std::cell::RefCell;

use tiller_client::{FileLayout, Look};

thread_local! {
    static DASHBOARD: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn layout_as_kept() -> FileLayout {
    FileLayout::default()
}

pub fn keep_the_layout(_: &FileLayout) {}

pub fn look_as_kept() -> Look {
    Look::default()
}

pub fn keep_the_look(_: &Look) {}

pub fn dashboard_as_kept() -> Option<String> {
    DASHBOARD.with_borrow(Clone::clone)
}

pub fn keep_the_dashboard(dashboard: Option<&str>) {
    DASHBOARD.set(dashboard.map(ToOwned::to_owned));
}
