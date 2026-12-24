mod bed_mesh;
mod console;
mod dashboard;
mod files;
mod history;
mod machine;
mod no_such_page;
mod not_built_yet;
mod queue;
mod setup;

use leptos::prelude::*;
use tiller_client::Page;

use self::{
    bed_mesh::BedMesh, console::Console, dashboard::Dashboard, files::Files, history::History,
    machine::Machine, not_built_yet::NotBuiltYet, queue::Queue,
};
#[cfg(debug_assertions)]
pub use self::{
    bed_mesh::{BedMap, BedSurface},
    files::{FileLine, SendingList},
    history::PrintLine,
    machine::{Curves, EndstopList, NoteList, PowerLine, ServiceLine},
    queue::QueueLine,
};
pub use self::{
    console::Desk,
    files::{FilePage, FilesView, UploadDesk},
    history::{HistoryView, PrintPage},
    no_such_page::NoSuchPage,
    setup::SetupPage,
};

pub fn view(page: Page) -> AnyView {
    match page {
        Page::Dashboard => view! { <Dashboard /> }.into_any(),
        Page::Files => view! { <Files /> }.into_any(),
        Page::Queue => view! { <Queue /> }.into_any(),
        Page::History => view! { <History /> }.into_any(),
        Page::Console => view! { <Console /> }.into_any(),
        Page::BedMesh => view! { <BedMesh /> }.into_any(),
        Page::Machine => view! { <Machine /> }.into_any(),
        _ => view! { <NotBuiltYet page /> }.into_any(),
    }
}
