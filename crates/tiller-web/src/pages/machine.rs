use leptos::prelude::*;
use tiller_client::{Page, SetupHead, Topic};

use crate::{
    link::{Feed, expect_link},
    pages::not_built_yet::NotBuiltYet,
    parts::{
        button::{Button, Look},
        card::Card,
        toned,
    },
    routes::{Route, Router},
};

#[component]
pub fn Machine() -> impl IntoView {
    let link = expect_link();
    let is_offered = link.follow(Feed::Printer, SetupHead::is_offered);

    link.read_setup();

    view! {
        <NotBuiltYet page=Page::Machine>
            <Show when=move || is_offered.get()>
                <SettingUp />
            </Show>
        </NotBuiltYet>
    }
}

#[component]
fn SettingUp() -> impl IntoView {
    let router = expect_context::<Router>();
    let head = expect_link().follow(Feed::Topic(Topic::Setup), SetupHead::of);

    let state = move || {
        head.get().map(|head| {
            view! {
                <p class="state" data-tone=toned(head.tone)>
                    {head.headline}
                </p>
            }
        })
    };

    view! {
        <Card title=SetupHead::TITLE>
            <p>{SetupHead::ABOUT}</p>
            {state}
            <div class="cluster">
                <Button
                    label=SetupHead::OPEN
                    look=Look::Primary
                    on_press=move |()| router.go(&Route::path_to_the_setup())
                />
            </div>
        </Card>
    }
}
