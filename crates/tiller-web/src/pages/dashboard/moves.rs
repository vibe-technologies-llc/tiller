use leptos::prelude::*;
use tiller_client::{
    Action, Axis, ChosenStride, DashboardCard, Homing, Readiness, ShownAxis, Strides,
};

use super::{
    OldTag,
    strides::{ReadySizes, SizeField, SizeProblem, StepButton, Way},
};
use crate::{
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    parts::{card::Card, fresh_id, icon::Icon},
};

#[component]
pub fn MoveCard() -> impl IntoView {
    let link = expect_link();
    let is_old = link.is_old();
    let readiness = link.follow(Feed::Printer, |session| {
        Readiness::to_move(session).to_string()
    });

    let tools = move || {
        view! {
            <p class="card-note">{readiness}</p>
            <OldTag is_old />
        }
    };

    view! {
        <Card title=DashboardCard::Moves.title() tools>
            <Movers />
        </Card>
    }
}

pub fn follow_the_axis(link: Link, axis: Axis) -> Memo<ShownAxis> {
    link.follow(Feed::Printer, move |session| ShownAxis::of(session, axis))
}

#[component]
fn Movers() -> impl IntoView {
    let across_the_bed = RwSignal::new(ChosenStride::usual(Strides::along(Axis::X)));
    let along_z = RwSignal::new(ChosenStride::usual(Strides::along(Axis::Z)));
    let across_problem = fresh_id("problem");
    let along_problem = fresh_id("problem");

    let key = |axis, chosen, way, icon| {
        view! { <StepButton strides=Strides::along(axis) chosen way icon=icon /> }
    };

    view! {
        <div class="movers">
            <div class="pads">
                <div class="pad">
                    <div class="jog jog-across">
                        {key(Axis::Y, across_the_bed, Way::Forth, Icon::Up)}
                        {key(Axis::X, across_the_bed, Way::Back, Icon::TurnLeft)}
                        <SizeField chosen=across_the_bed problem_id=across_problem.clone() />
                        {key(Axis::X, across_the_bed, Way::Forth, Icon::TurnRight)}
                        {key(Axis::Y, across_the_bed, Way::Back, Icon::Down)}
                    </div>
                    <ReadySizes chosen=across_the_bed />
                    <p class="pad-name" aria-hidden="true">
                        "X and Y, mm"
                    </p>
                </div>
                <div class="pad">
                    <div class="jog jog-along">
                        {key(Axis::Z, along_z, Way::Forth, Icon::Up)}
                        <SizeField chosen=along_z problem_id=along_problem.clone() />
                        {key(Axis::Z, along_z, Way::Back, Icon::Down)}
                    </div>
                    <ReadySizes chosen=along_z />
                    <p class="pad-name" aria-hidden="true">
                        "Z, mm"
                    </p>
                </div>
            </div>
            <div class="axes">
                {Axis::ALL.map(|axis| view! { <AxisRow axis /> })}
                <ActionButton action=Action::Home(Homing::All) />
            </div>
        </div>
        <SizeProblem chosen=across_the_bed id=across_problem />
        <SizeProblem chosen=along_z id=along_problem />
    }
}

#[component]
fn AxisRow(axis: Axis) -> impl IntoView {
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
            <ActionButton
                spoken=home.label()
                action=home
                label=Signal::stored("Home".to_owned())
            />
        </div>
    }
}
