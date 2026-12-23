use leptos::prelude::*;
use tiller_client::Page;

use crate::{
    parts::{empty::Empty, icon::Icon},
    routes::Route,
};

pub fn view(page: Page) -> impl IntoView {
    view! {
        <h1>{page.title()}</h1>
        <Empty icon=Icon::from(page) title=Page::NOT_BUILT_YET words=page.will_hold() />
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
