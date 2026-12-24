mod chart;
mod extrude_and_tune;
mod lights;
mod macros;
mod moves;
mod outputs;
mod print;
mod setup_hint;
mod strides;
mod temperatures;

use leptos::prelude::*;
use tiller_client::Page;

pub use self::temperatures::follow_the_presets;
use self::{
    extrude_and_tune::ExtrudeAndTuneCard, lights::LightsCard, macros::MacrosCard, moves::MoveCard,
    outputs::OutputsCard, print::PrintCard, setup_hint::SetupHintCard,
    temperatures::TemperaturesCard,
};

#[component]
pub fn Dashboard() -> impl IntoView {
    view! {
        <h1>{Page::Dashboard.title()}</h1>
        <SetupHintCard />
        <div class="dashboard">
            <div class="dashboard-column">
                <PrintCard />
                <ExtrudeAndTuneCard />
                <OutputsCard />
                <LightsCard />
            </div>
            <div class="dashboard-column">
                <TemperaturesCard />
                <MoveCard />
                <MacrosCard />
            </div>
        </div>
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
