use leptos::prelude::*;
use tiller_client::{Action, ChosenStride, DashboardCard, Dial, Readiness, Strides, Tuning};

use super::{
    OldTag,
    strides::{StepButtons, StrideField},
};
use crate::{
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    parts::{
        button::Look, card::Card, number_field::NumberField, say_once::SayOnce, slider::Slider,
    },
};

#[component]
pub fn ExtrudeAndTuneCard() -> impl IntoView {
    let link = expect_link();
    let is_old = link.is_old();
    let shared = follow_the_tuning_refusal(link);

    view! {
        <Card title=DashboardCard::ExtrudeAndTune.title() tools=move || view! { <OldTag is_old /> }>
            <SayOnce reason=shared>
                <Filament shared />
                <ZOffset />
                <div class="section">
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
fn Filament(shared: Memo<Option<String>>) -> impl IntoView {
    let strides = Strides::of_filament();
    let chosen = RwSignal::new(ChosenStride::usual(strides.clone()));
    let readiness = expect_link().follow(Feed::Printer, |session| {
        Readiness::to_extrude(session).to_string()
    });

    view! {
        <div class="section">
            <StrideField chosen=chosen />
            <div class="steps-both-ways">
                <StepButtons strides chosen />
            </div>
            <Show when=move || shared.read().is_none()>
                <p class="quiet">{readiness}</p>
            </Show>
        </div>
    }
}

#[component]
fn ZOffset() -> impl IntoView {
    let link = expect_link();
    let strides = Strides::of_the_z_offset();
    let chosen = RwSignal::new(ChosenStride::usual(strides.clone()));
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
            <StrideField chosen=chosen />
            <div class="steps-both-ways">
                <StepButtons strides chosen />
            </div>
        </div>
    }
}

#[component]
fn TuningSlider(tuning: Tuning) -> impl IntoView {
    let link = expect_link();
    let dial = follow_the_dial(link, tuning);
    let refused = link.follow(Feed::Printer, move |session| tuning.refusal(session));

    view! {
        <div class="tuning-control">
            <NumberField
                label=tuning.label()
                value=move || dial.get().value
                scale=move || dial.get().scale
                unit=move || dial.get().unit.to_owned()
                refused
                on_change=move |percent| { link.press(&tuning.set_to(percent)); }
            />
            <Slider
                label=tuning.label()
                value=move || dial.get().value
                scale=move || dial.get().scale
                unit=move || dial.get().unit.to_owned()
                refused
                on_release=move |percent| link.press(&tuning.set_to(percent))
            />
        </div>
    }
}
