mod computer;
mod devices;
mod endstops;
mod load;
mod logs;
mod notes;
mod power;
mod services;
mod updates;

use leptos::prelude::*;
use tiller_client::{Page, SetupHead, Topic};

use self::{
    computer::{ComputerCard, Versions},
    devices::Devices,
    endstops::EndstopsCard,
    load::LoadCard,
    logs::LogsCard,
    notes::Notes,
    power::PowerDevices,
    services::Services,
    updates::UpdatesCard,
};
#[cfg(debug_assertions)]
pub use self::{
    endstops::EndstopList,
    load::Curves,
    notes::NoteList,
    power::PowerLine,
    services::ServiceLine,
    updates::{RunShown, UpdateLine},
};
use crate::{
    link::{Feed, expect_link},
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
    link.read_computer();
    link.read_updates();

    view! {
        <h1>{Page::Machine.title()}</h1>
        <Notes />
        <div class="machine">
            <div class="machine-side">
                <PowerDevices />
                <LoadCard />
                <ComputerCard />
                <Versions />
            </div>
            <div class="machine-side">
                <Show when=move || is_offered.get()>
                    <SettingUp />
                </Show>
                <Services />
                <UpdatesCard />
                <EndstopsCard />
                <LogsCard />
                <Devices />
            </div>
        </div>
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

#[cfg(test)]
mod tests;
