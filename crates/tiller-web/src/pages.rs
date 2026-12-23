mod console;
mod dashboard;
mod history;
mod no_such_page;
mod not_built_yet;

use leptos::prelude::*;
use tiller_client::Page;

#[cfg(debug_assertions)]
pub use self::history::PrintLine;
use self::{console::Console, dashboard::Dashboard, history::History, not_built_yet::NotBuiltYet};
pub use self::{
    console::Desk,
    history::{HistoryView, PrintPage},
    no_such_page::NoSuchPage,
};

pub fn view(page: Page) -> AnyView {
    match page {
        Page::Dashboard => view! { <Dashboard /> }.into_any(),
        Page::History => view! { <History /> }.into_any(),
        Page::Console => view! { <Console /> }.into_any(),
        _ => view! { <NotBuiltYet page /> }.into_any(),
    }
}
