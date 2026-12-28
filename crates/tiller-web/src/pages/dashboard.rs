mod arranger;
mod camera;
mod chart;
mod extrude_and_tune;
mod filament;
mod leave_out;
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
pub use self::filament::FilamentLine;
#[cfg(debug_assertions)]
pub use self::leave_out::LeaveOutList;
#[cfg(debug_assertions)]
pub use self::sensors::SensorList;
#[cfg(debug_assertions)]
pub use self::spool::{SpoolChoiceList, SpoolFace};
pub use self::temperatures::follow_the_presets;
use self::{
    arranger::ArrangeTheDashboard,
    camera::CameraCard,
    extrude_and_tune::ExtrudeAndTuneCard,
    lights::LightsCard,
    macros::MacrosCard,
    moves::MoveCard,
    outputs::OutputsCard,
    print::{LeadingPrint, PrintCard},
    setup_hint::SetupHintCard,
    spool::SpoolCardOnDashboard,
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
    let laid_out = Memo::new(move |_| Layout::of(&shown.read()));
    let is_led_by_the_print = Memo::new(move |_| laid_out.read().is_led_by_the_print);
    let first = Memo::new(move |_| laid_out.read().first.clone());
    let second = Memo::new(move |_| laid_out.read().second.clone());

    link.read_cameras();
    link.read_spools();

    view! {
        <h1 class="unseen">{Page::Dashboard.title()}</h1>
        <SetupHintCard />
        <Show when=move || is_led_by_the_print.get()>
            <LeadingPrint />
        </Show>
        <div
            class="dashboard"
            data-alone=move || laid_out.read().is_alone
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
        <div class="dashboard-end">
            <Button
                label=Arranging::OPEN
                spoken=Arranging::TITLE.to_owned()
                look=Look::Bare
                icon=Icon::Pencil
                on_press=on_arrange
            />
        </div>
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Layout {
    is_led_by_the_print: bool,
    first: Vec<DashboardCard>,
    second: Vec<DashboardCard>,
    is_alone: bool,
}

impl Layout {
    fn of(shown: &ShownDashboard) -> Self {
        let (is_led_by_the_print, first) = match shown.first.split_first() {
            Some((DashboardCard::Print, rest)) => (true, rest.to_vec()),
            _ => (false, shown.first.clone()),
        };
        let is_alone = first.is_empty() || shown.second.is_empty();

        Self {
            is_led_by_the_print,
            first,
            second: shown.second.clone(),
            is_alone,
        }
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
