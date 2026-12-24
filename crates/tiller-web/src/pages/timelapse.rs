mod films;
mod head;
mod measuring;
mod player;
mod settings;
mod to_set_up;

use leptos::prelude::*;
use tiller_client::{Depth, Films, Page, TimelapseBlank};

#[cfg(debug_assertions)]
pub use self::{films::FilmCard, head::HeadFace, settings::SettingLine};
use self::{films::FilmShelf, head::Head, settings::Settings, to_set_up::WhatIsMissing};
use crate::{
    link::{Feed, expect_link},
    parts::{button::Button, empty::Empty, icon::Icon},
};

#[component]
pub fn Timelapse() -> impl IntoView {
    let link = expect_link();
    let blank = link.follow(Feed::Printer, TimelapseBlank::of);

    link.read_timelapse();
    link.read_files(&Films::folder(), Depth::Here);

    let inside = move || match blank.get() {
        Some(blank) => {
            view! { <NothingToShow blank on_try_again=move |()| link.read_timelapse_again() /> }
                .into_any()
        }

        None => view! {
            <WhatIsMissing />
            <div class="timelapse-first">
                <Head />
                <Settings />
            </div>
            <FilmShelf />
        }
        .into_any(),
    };

    view! {
        <div class="timelapse">
            <h1>{Page::Timelapse.title()}</h1>
            {inside}
        </div>
    }
}

#[component]
fn NothingToShow(blank: TimelapseBlank, #[prop(into)] on_try_again: Callback<()>) -> impl IntoView {
    view! {
        <Empty icon=Icon::Timelapse title=blank.title words=blank.words>
            {blank
                .can_try_again
                .then(|| view! { <Button label="Try again" on_press=on_try_again /> })}
        </Empty>
    }
}

#[cfg(test)]
mod tests;
