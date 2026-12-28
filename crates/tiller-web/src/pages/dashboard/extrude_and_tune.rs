use leptos::prelude::*;
use tiller_client::{Action, ChosenStride, DashboardCard, Dial, Readiness, Strides, Tuning};

use super::{
    OldTag,
    strides::{ReadySizes, SizeField, SizeProblem, StepButton, Way},
};
use crate::{
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    parts::{button::Look, card::Card, fresh_id, say_once::SayOnce, slider::Slider},
};

#[component]
pub fn ExtrudeAndTuneCard() -> impl IntoView {
    let link = expect_link();
    let is_old = link.is_old();
    let shared = follow_the_tuning_refusal(link);
    let readiness = link.follow(Feed::Printer, |session| {
        Readiness::to_extrude(session).to_string()
    });

    let tools = move || {
        view! {
            <Show when=move || shared.read().is_none()>
                <p class="card-note">{readiness}</p>
            </Show>
            <OldTag is_old />
        }
    };

    view! {
        <Card title=DashboardCard::ExtrudeAndTune.title() tools>
            <SayOnce reason=shared>
                <Filament />
                <ZOffset />
                <div class="section tunings">
                    {Tuning::ALL.map(|tuning| view! { <TuningSlider tuning /> })}
                </div>
            </SayOnce>
        </Card>
    }
}

pub fn follow_the_tuning_refusal(link: Link) -> Memo<Option<String>> {
    link.follow(Feed::Printer, Tuning::shared_refusal)
}

pub fn follow_the_z_offset(link: Link) -> Memo<String> {
    link.follow(Feed::Printer, |session| {
        session.known().printer.shown_z_offset()
    })
}

pub fn follow_whether_the_z_offset_can_be_kept(link: Link) -> Memo<bool> {
    link.follow(Feed::Printer, |session| {
        session.known().printer.has_an_offset_to_keep()
    })
}

pub fn follow_the_dial(link: Link, tuning: Tuning) -> Memo<Dial> {
    link.follow(Feed::Printer, move |session| tuning.dial(session))
}

#[component]
fn Stepper(strides: Strides) -> impl IntoView {
    let chosen = RwSignal::new(ChosenStride::usual(strides.clone()));
    let problem_id = fresh_id("problem");

    view! {
        <div class="stepper">
            <div class="stepper-line">
                <StepButton strides=strides.clone() chosen way=Way::Back />
                <SizeField chosen problem_id=problem_id.clone() with_unit=true />
                <StepButton strides chosen way=Way::Forth />
            </div>
            <ReadySizes chosen />
            <SizeProblem chosen id=problem_id />
        </div>
    }
}

#[component]
fn Filament() -> impl IntoView {
    view! {
        <div class="section">
            <Stepper strides=Strides::of_filament() />
        </div>
    }
}

#[component]
fn ZOffset() -> impl IntoView {
    let link = expect_link();
    let shown = follow_the_z_offset(link);
    let can_be_kept = follow_whether_the_z_offset_can_be_kept(link);

    view! {
        <div class="section">
            <div class="z-offset" data-old=link.is_old()>
                <h3>"Z offset"</h3>
                <span class="number">{shown}</span>
                <ActionButton
                    action=Action::SetZOffset(0.0)
                    label=Signal::stored("Clear".to_owned())
                    spoken="Clear the Z offset".to_owned()
                    look=Look::Bare
                />
                <Show when=move || can_be_kept.get()>
                    <ActionButton
                        action=Action::KeepZOffset
                        label=Signal::stored("Keep".to_owned())
                        spoken="Keep the Z offset".to_owned()
                        look=Look::Bare
                    />
                </Show>
            </div>
            <Stepper strides=Strides::of_the_z_offset() />
        </div>
    }
}

#[component]
fn TuningSlider(tuning: Tuning) -> impl IntoView {
    let link = expect_link();
    let dial = follow_the_dial(link, tuning);
    let refused = link.follow(Feed::Printer, move |session| tuning.refusal(session));

    view! {
        <Slider
            label=tuning.label()
            value=move || dial.get().value
            scale=move || dial.get().scale
            unit=move || dial.get().unit.to_owned()
            refused
            on_release=move |percent| link.press(&tuning.set_to(percent))
        />
    }
}
