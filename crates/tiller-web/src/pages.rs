mod dashboard;
mod no_such_page;
mod not_built_yet;

use leptos::prelude::*;
use tiller_client::Page;

pub use self::no_such_page::NoSuchPage;
use self::{dashboard::Dashboard, not_built_yet::NotBuiltYet};

pub fn view(page: Page) -> AnyView {
    match page {
        Page::Dashboard => view! { <Dashboard /> }.into_any(),
        _ => view! { <NotBuiltYet page /> }.into_any(),
    }
}
