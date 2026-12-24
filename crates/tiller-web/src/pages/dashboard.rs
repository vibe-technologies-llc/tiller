mod arranger;
mod camera;
mod chart;
mod extrude_and_tune;
mod lights;
mod macros;
mod moves;
mod outputs;
mod print;
mod sensors;
mod setup_hint;
mod spool;
mod strides;
mod temperatures;

use leptos::prelude::*;
use tiller_client::{Arranging, ColumnWidth, DashboardCard, Page, ShownDashboard};

#[cfg(debug_assertions)]
pub use self::arranger::ArrangedCard;
#[cfg(debug_assertions)]
pub use self::sensors::SensorList;
#[cfg(debug_assertions)]
pub use self::spool::{SpoolChoiceList, SpoolFace};
pub use self::temperatures::follow_the_presets;
use self::{
    arranger::ArrangeTheDashboard, camera::CameraCard, extrude_and_tune::ExtrudeAndTuneCard,
    lights::LightsCard, macros::MacrosCard, moves::MoveCard, outputs::OutputsCard,
    print::PrintCard, setup_hint::SetupHintCard, spool::SpoolCardOnDashboard,
    temperatures::TemperaturesCard,
};
use crate::{
    link::{Feed, Link, expect_link},
    pane::Pane,
    parts::{
        button::{Button, Look},
        icon::Icon,
    },
};

#[component]
pub fn Dashboard() -> impl IntoView {
    let pane = expect_context::<Pane>();
    let is_arranged = RwSignal::new(false);

    let turn_to = move |is_arranged_now: bool| {
        is_arranged.set(is_arranged_now);
        pane.scroll_to(0);
        pane.take_the_focus();
    };

    move || {
        if is_arranged.get() {
            view! { <ArrangeTheDashboard on_done=move |()| turn_to(false) /> }.into_any()
        } else {
            view! { <Cards on_arrange=move |()| turn_to(true) /> }.into_any()
        }
    }
}

pub fn follow_the_dashboard(link: Link) -> Memo<ShownDashboard> {
    link.follow(Feed::Printer, ShownDashboard::of)
}

#[component]
fn Cards(#[prop(into)] on_arrange: Callback<()>) -> impl IntoView {
    let link = expect_link();
    let shown = follow_the_dashboard(link);
    let first = Memo::new(move |_| shown.read().first.clone());
    let second = Memo::new(move |_| shown.read().second.clone());

    link.read_cameras();
    link.read_spools();

    view! {
        <div class="page-head">
            <h1>{Page::Dashboard.title()}</h1>
            <Button
                label=Arranging::OPEN
                spoken=Arranging::TITLE.to_owned()
                look=Look::Bare
                icon=Icon::Pencil
                on_press=on_arrange
            />
        </div>
        <SetupHintCard />
        <div
            class="dashboard"
            data-alone=move || !shown.read().is_in_two_columns()
            style=move || columns(shown.read().width)
        >
            <div class="dashboard-column">
                <For each=move || first.get() key=|card| *card let(card)>
                    {the_card(card)}
                </For>
            </div>
            <div class="dashboard-column">
                <For each=move || second.get() key=|card| *card let(card)>
                    {the_card(card)}
                </For>
            </div>
        </div>
    }
}

fn columns(width: ColumnWidth) -> String {
    let first = width.twelfths();
    let second = ColumnWidth::WHOLE - first;

    format!("--first:{first}fr;--second:{second}fr")
}

fn the_card(card: DashboardCard) -> AnyView {
    match card {
        DashboardCard::Print => view! { <PrintCard /> }.into_any(),
        DashboardCard::Camera => view! { <CameraCard /> }.into_any(),
        DashboardCard::ExtrudeAndTune => view! { <ExtrudeAndTuneCard /> }.into_any(),
        DashboardCard::Spool => view! { <SpoolCardOnDashboard /> }.into_any(),
        DashboardCard::Outputs => view! { <OutputsCard /> }.into_any(),
        DashboardCard::Lights => view! { <LightsCard /> }.into_any(),
        DashboardCard::Temperatures => view! { <TemperaturesCard /> }.into_any(),
        DashboardCard::Moves => view! { <MoveCard /> }.into_any(),
        DashboardCard::Macros => view! { <MacrosCard /> }.into_any(),
    }
}

#[component]
pub fn OldTag(is_old: Memo<bool>) -> impl IntoView {
    view! {
        <span class="old-tag" role="status">
            {move || is_old.get().then_some("Not up to date")}
        </span>
    }
}

#[cfg(test)]
mod tests;
