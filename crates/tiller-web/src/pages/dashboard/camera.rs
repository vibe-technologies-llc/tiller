use leptos::prelude::*;
use tiller_client::{CameraSetup, Page};

use crate::{
    link::expect_link,
    pages::cameras::{CameraFace, Eyes, InFull, TileButtons},
    parts::card::Card,
    routes::Route,
};

#[component]
pub fn CameraCard() -> impl IntoView {
    let camera = expect_context::<Eyes>().follow_the_first(expect_link());
    let name = move || camera.with(|camera| camera.as_ref().map_or_default(|now| now.name.clone()));

    view! {
        <Card
            title=Signal::derive(name)
            tools=|| {
                view! {
                    <a class="button bare" href=Route::path_to(Page::Cameras)>
                        {CameraSetup::BACK}
                    </a>
                }
            }
        >
            <CameraFace camera />
            <TileButtons camera />
            <InFull />
        </Card>
    }
}
