use std::{cell::RefCell, collections::HashMap};

use tiller_client::{FileLayout, Look};

use crate::link::Lasts;

thread_local! {
    static DASHBOARD: RefCell<Option<String>> = const { RefCell::new(None) };
    static PASSES: RefCell<HashMap<bool, String>> = RefCell::default();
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

pub fn pass_as_kept(lasts: Lasts) -> Option<String> {
    PASSES.with_borrow(|passes| passes.get(&(lasts == Lasts::OnThisDevice)).cloned())
}

pub fn keep_the_pass(lasts: Lasts, pass: Option<&str>) {
    let place = lasts == Lasts::OnThisDevice;

    PASSES.with_borrow_mut(|passes| match pass {
        Some(pass) => passes.insert(place, pass.to_owned()),
        None => passes.remove(&place),
    });
}
