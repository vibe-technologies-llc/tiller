use leptos::prelude::*;
use tiller_client::{Action, Axis, DashboardCard, Homing, Readiness, ShownAxis, Strides};

use super::{OldTag, strides::StepButtons};
use crate::{
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    parts::{card::Card, choice::Choice},
};

#[component]
pub fn MoveCard() -> impl IntoView {
    let link = expect_link();
    let is_old = link.is_old();
    let readiness = link.follow(Feed::Printer, |session| {
        Readiness::to_move(session).to_string()
    });

    let across = Strides::along(Axis::X);
    let up_and_down = Strides::along(Axis::Z);
    let across_the_bed = RwSignal::new(across.usual);
    let along_z = RwSignal::new(up_and_down.usual);

    view! {
        <Card title=DashboardCard::Moves.title() tools=move || view! { <OldTag is_old /> }>
            <Choice
                label=across.label
                names=across.sizes()
                chosen=across_the_bed
                on_choose=move |index| across_the_bed.set(index)
            />
            <AxisRow axis=Axis::X chosen=across_the_bed />
            <AxisRow axis=Axis::Y chosen=across_the_bed />
            <Choice
                label=up_and_down.label
                names=up_and_down.sizes()
                chosen=along_z
                on_choose=move |index| along_z.set(index)
            />
            <AxisRow axis=Axis::Z chosen=along_z />
            <div class="card-foot">
                <p class="quiet">{readiness}</p>
                <ActionButton action=Action::Home(Homing::All) />
            </div>
        </Card>
    }
}

pub fn follow_the_axis(link: Link, axis: Axis) -> Memo<ShownAxis> {
    link.follow(Feed::Printer, move |session| ShownAxis::of(session, axis))
}

#[component]
fn AxisRow(axis: Axis, chosen: RwSignal<usize>) -> impl IntoView {
    let shown = follow_the_axis(expect_link(), axis);
    let position = Memo::new(move |_| shown.read().position.clone());
    let is_homed = Memo::new(move |_| shown.read().is_homed);
    let is_old = Memo::new(move |_| shown.read().is_old);
    let home = Action::Home(Homing::One(axis));

    view! {
        <div class="axis" role="group" aria-label=axis.to_string() data-old=is_old>
            <span class="axis-name">{axis.to_string()}</span>
            <span class="axis-position number" data-homed=is_homed>
                {position}
            </span>
            <StepButtons strides=Strides::along(axis) chosen />
            <ActionButton
                spoken=home.label()
                action=home
                label=Signal::stored("Home".to_owned())
            />
        </div>
    }
}
