mod console;
mod dashboard;
mod files;
mod history;
mod no_such_page;
mod not_built_yet;
mod queue;

use leptos::prelude::*;
use tiller_client::Page;

use self::{
    console::Console, dashboard::Dashboard, files::Files, history::History,
    not_built_yet::NotBuiltYet, queue::Queue,
};
pub use self::{
    console::Desk,
    files::{FilePage, FilesView, UploadDesk},
    history::{HistoryView, PrintPage},
    no_such_page::NoSuchPage,
};
#[cfg(debug_assertions)]
pub use self::{
    files::{FileLine, SendingList},
    history::PrintLine,
    queue::QueueLine,
};

pub fn view(page: Page) -> AnyView {
    match page {
        Page::Dashboard => view! { <Dashboard /> }.into_any(),
        Page::Files => view! { <Files /> }.into_any(),
        Page::Queue => view! { <Queue /> }.into_any(),
        Page::History => view! { <History /> }.into_any(),
        Page::Console => view! { <Console /> }.into_any(),
        _ => view! { <NotBuiltYet page /> }.into_any(),
    }
}
