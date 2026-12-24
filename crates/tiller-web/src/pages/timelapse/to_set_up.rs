use leptos::prelude::*;
use tiller_client::ToSetUp;

use crate::{
    link::{Feed, expect_link},
    parts::icon::{Glyph, Icon},
    routes::Route,
};

#[component]
pub fn WhatIsMissing() -> impl IntoView {
    let missing = expect_link().follow(Feed::Printer, ToSetUp::of);

    let words = move |missing: ToSetUp| {
        let way = missing.is_done_in_the_setup.then(|| {
            view! {
                <a class="link" href=Route::path_to_the_setup()>
                    "Set up Klipper"
                </a>
            }
        });

        view! {
            <div class="timelapse-missing">
                <Glyph icon=Icon::Warning />
                <div>
                    <h2>{missing.title}</h2>
                    <p>{missing.words}</p>
                    <pre>{missing.line}</pre>
                    {way}
                </div>
            </div>
        }
    };

    view! { <div role="status">{move || missing.get().map(words)}</div> }
}
