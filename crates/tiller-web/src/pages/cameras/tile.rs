use leptos::prelude::*;
use tiller_client::{CameraPlace, ShownCamera};

use super::{eyes::Eyes, live::LivePicture};
use crate::{
    browser::{seconds_east, since_the_epoch},
    link::expect_link,
    pages::files::Fetch,
    parts::{
        button::{Button, Look},
        card::Card,
        icon::{Glyph, Icon},
        toned,
    },
    routes::Route,
};

#[component]
pub fn Tile(uid: String) -> impl IntoView {
    let camera = expect_context::<Eyes>().follow(uid, expect_link());
    let name = move || camera.with(|camera| camera.as_ref().map_or_default(|now| now.name.clone()));

    view! {
        <Card title=Signal::derive(name)>
            <CameraFace camera />
            <TileButtons camera />
        </Card>
    }
}

#[component]
pub fn CameraFace(
    #[prop(into)] camera: Signal<Option<ShownCamera>>,
    #[prop(optional)] is_in_full: bool,
) -> impl IntoView {
    view! {
        <LivePicture camera is_in_full />
        <Standing camera />
    }
}

#[component]
pub fn Standing(#[prop(into)] camera: Signal<Option<ShownCamera>>) -> impl IntoView {
    let state =
        Memo::new(move |_| camera.with(|now| now.as_ref().map_or_default(|now| now.state.clone())));
    let tone = Memo::new(move |_| camera.with(|now| now.as_ref().map(|now| toned(now.tone))));
    let trouble = Memo::new(move |_| camera.with(|now| now.as_ref()?.trouble.clone()));

    view! {
        <div class="camera-stands">
            <p class="state number" data-tone=tone>
                {state}
            </p>
            <p class="camera-trouble" role="status">{trouble}</p>
        </div>
    }
}

#[component]
pub fn TileButtons(
    #[prop(into)] camera: Signal<Option<ShownCamera>>,
    #[prop(optional)] is_in_full: bool,
) -> impl IntoView {
    let eyes = expect_context::<Eyes>();

    let is_seen = Memo::new(move |_| {
        camera.with(|camera| camera.as_ref().is_some_and(ShownCamera::shows_something))
    });
    let settings = Memo::new(move |_| {
        camera.with(|camera| {
            let camera = camera.as_ref().filter(|camera| camera.is_ours)?;

            Some((
                Route::path_to_camera(&camera.uid),
                camera.settings_in_words(),
            ))
        })
    });

    let show_in_full = move |()| {
        if let Some(camera) = camera.read_untracked().as_ref() {
            eyes.show_in_full(&camera.uid);
        }
    };

    view! {
        <div class="cluster">
            {move || (is_seen.get() && !is_in_full).then(|| view! {
                <Button
                    label=ShownCamera::FULL_SIZE
                    icon=Icon::Maximise
                    on_press=show_in_full
                />
            })}
            <Snapshot camera />
            {move || settings.get().filter(|_| !is_in_full).map(|(path, spoken)| view! {
                <a class="button bare" href=path aria-label=spoken>
                    <Glyph icon=Icon::Settings />
                    <span>{ShownCamera::SETTINGS}</span>
                </a>
            })}
        </div>
    }
}

#[component]
fn Snapshot(camera: Signal<Option<ShownCamera>>) -> impl IntoView {
    let link = expect_link();
    let fetch = Fetch::new();
    let place = Memo::new(move |_| camera.with(|camera| camera.as_ref()?.snapshot.clone()));

    fetch.finish_once_let_in(link);

    let take = move |()| {
        if let Some(camera) = camera.read_untracked().as_ref()
            && let Some(place) = &camera.snapshot
        {
            let name = camera.name_of_a_snapshot(since_the_epoch(), seconds_east);

            fetch.start_at(place.address().to_owned(), name, link);
        }
    };

    move || {
        place.get().map(|place| match place {
            CameraPlace::AtTheServer(_) => view! {
                <Button
                    label=ShownCamera::SNAPSHOT
                    icon=Icon::Download
                    look=Look::Plain
                    on_press=take
                />
            }
            .into_any(),

            CameraPlace::Elsewhere(address) => view! {
                <a class="button" href=address target="_blank" rel="noopener noreferrer">
                    <span>{ShownCamera::OPEN_THE_PICTURE}</span>
                </a>
            }
            .into_any(),
        })
    }
}
