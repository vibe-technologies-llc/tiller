mod adding;
mod eyes;
mod feeds;
mod full;
mod knob;
mod live;
mod nap;
mod setup;
mod talked;
mod tile;

use leptos::prelude::*;
use tiller_client::{CamerasBlank, Page};

#[cfg(debug_assertions)]
pub use self::knob::KnobLine;
use self::{adding::Adding, tile::Tile};
pub use self::{
    eyes::Eyes,
    full::InFull,
    setup::CameraPage,
    tile::{CameraFace, TileButtons},
};
use crate::{
    link::{Feed, expect_link},
    parts::{button::Button, empty::Empty, icon::Icon},
};

#[component]
pub fn Cameras() -> impl IntoView {
    let link = expect_link();
    let eyes = expect_context::<Eyes>();
    let blank = link.follow(Feed::Printer, CamerasBlank::of);

    let cameras = eyes.follow_all(link);

    eyes.try_every_video_again();
    link.read_cameras();

    let uids = Memo::new(move |_| {
        cameras.with(|cameras| {
            cameras
                .iter()
                .map(|camera| camera.uid.clone())
                .collect::<Vec<_>>()
        })
    });

    view! {
        <div class="cameras">
            <h1>{Page::Cameras.title()}</h1>
            {move || blank.get().map(|blank| view! { <NothingToShow blank /> })}
            <div class="camera-tiles">
                <For each=move || uids.get() key=Clone::clone let(uid)>
                    <Tile uid />
                </For>
            </div>
            <Adding />
            <InFull />
        </div>
    }
}

#[component]
pub fn NothingToShow(blank: CamerasBlank) -> impl IntoView {
    let link = expect_link();

    view! {
        <Empty icon=Icon::Cameras title=blank.title words=blank.words>
            {blank
                .can_try_again
                .then(|| {
                    view! {
                        <Button
                            label="Try again"
                            on_press=move |()| link.read_cameras_again()
                        />
                    }
                })}
        </Empty>
    }
}

#[cfg(test)]
mod tests;
