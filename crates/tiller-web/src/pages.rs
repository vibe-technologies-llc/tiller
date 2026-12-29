mod bed_mesh;
mod cameras;
mod console;
mod dashboard;
mod editor;
mod files;
mod history;
mod lights;
mod machine;
mod no_such_page;
mod queue;
mod settings;
mod setup;
mod sign_in;
mod timelapse;
mod viewer;

use leptos::prelude::*;
use tiller_client::Page;

use self::{
    bed_mesh::BedMesh, cameras::Cameras, console::Console, dashboard::Dashboard, files::Files,
    history::History, lights::Lights, machine::Machine, queue::Queue, settings::Settings,
    timelapse::Timelapse, viewer::ViewerPage,
};
#[cfg(debug_assertions)]
pub use self::{
    bed_mesh::{BedMap, BedSurface, ByHandSample},
    cameras::{CameraFace, KnobLine},
    console::Filters,
    dashboard::{ArrangedCard, FilamentLine, LeaveOutList, SensorList, SpoolChoiceList, SpoolFace},
    editor::{Blank, Inside, Paper, SavingLine},
    files::{CheckShown, FileLine, SendingList},
    history::PrintLine,
    lights::{LightsLine, StripDrawing},
    machine::{Curves, EndstopList, NoteList, PowerLine, RunShown, ServiceLine, UpdateLine},
    queue::QueueLine,
    settings::{
        CheckLine, OfferedLine, OwnTestLine, PresetLine, ReceiverLine, ThemeList, ThemeSample,
    },
    timelapse::{FilmCard, HeadFace, SettingLine},
    viewer::{Faces, LayerControls, LegendList, NothingOpen, Seen, ViewerCanvas},
};
pub use self::{
    cameras::{CameraPage, Eyes},
    console::Desk,
    editor::{EditorDesk, EditorPage},
    files::{FilePage, FilesView, SendingPanel, UploadDesk},
    history::{HistoryView, PrintPage},
    no_such_page::NoSuchPage,
    setup::SetupPage,
    sign_in::SignInPage,
    viewer::ViewerDesk,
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
        Page::Lights => view! { <Lights /> }.into_any(),
        Page::Timelapse => view! { <Timelapse /> }.into_any(),
        Page::Settings => view! { <Settings /> }.into_any(),
        Page::Viewer => view! { <ViewerPage /> }.into_any(),
        Page::Cameras => view! { <Cameras /> }.into_any(),
    }
}
