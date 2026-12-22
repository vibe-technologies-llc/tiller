use leptos::prelude::*;
use tiller_client::Page;

use crate::{
    parts::{empty::Empty, icon::Icon},
    routes::Route,
};

pub fn view(page: Page) -> impl IntoView {
    view! {
        <h1>{page.title()}</h1>
        <Empty icon=Icon::from(page) title="Not built yet" words=will_hold(page) />
    }
}

#[component]
pub fn NoSuchPage() -> impl IntoView {
    view! {
        <h1>"No such page"</h1>
        <Empty
            icon=Icon::Unplugged
            title="Nothing lives at this address"
            words="The link may be old, or mistyped."
        >
            <a class="link" href=Route::path_to(Page::default())>
                "Go to the dashboard"
            </a>
        </Empty>
    }
}

fn will_hold(page: Page) -> &'static str {
    match page {
        Page::Dashboard => "The print, temperatures and movement will be here.",
        Page::Files => "G-code files and Klipper's configuration will be here.",
        Page::Queue => "Prints lined up to run one after another will be here.",
        Page::History => "Finished prints, with time and filament, will be here.",
        Page::Console => "What is sent to Klipper, and what it answers, will be here.",
        Page::BedMesh => "The measured shape of the bed will be here.",
        Page::Viewer => "The toolpaths of a file, layer by layer, will be here.",
        Page::Cameras => "The printer's cameras will be here.",
        Page::Machine => "The host's load, services and updates will be here.",
        Page::Settings => "Themes, units and presets will be here.",
    }
}
