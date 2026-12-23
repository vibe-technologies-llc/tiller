use leptos::prelude::*;
use tiller_client::{Action, Dial, Readiness, Strides, Tuning};

use super::{OldTag, strides::StepButtons};
use crate::{
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    parts::{button::Look, card::Card, choice::Choice, slider::Slider},
};

#[component]
pub fn ExtrudeAndTuneCard() -> impl IntoView {
    let is_old = expect_link().is_old();

    view! {
        <Card title="Extrude and tune" tools=move || view! { <OldTag is_old /> }>
            <Filament />
            <ZOffset />
            <div class="section">
                {Tuning::ALL.map(|tuning| view! { <TuningSlider tuning /> })}
            </div>
        </Card>
    }
}

pub fn follow_the_z_offset(link: Link) -> Memo<String> {
    link.follow(Feed::Printer, |session| {
        session.known().printer.shown_z_offset()
    })
}

pub fn follow_the_dial(link: Link, tuning: Tuning) -> Memo<Dial> {
    link.follow(Feed::Printer, move |session| tuning.dial(session))
}

#[component]
fn Filament() -> impl IntoView {
    let strides = Strides::of_filament();
    let chosen = RwSignal::new(strides.usual);
    let readiness = expect_link().follow(Feed::Printer, |session| {
        Readiness::to_extrude(session).to_string()
    });

    view! {
        <div class="section">
            <Choice label=strides.label names=strides.sizes() chosen />
            <div class="steps-both-ways">
                <StepButtons strides chosen />
            </div>
            <p class="quiet">{readiness}</p>
        </div>
    }
}

#[component]
fn ZOffset() -> impl IntoView {
    let link = expect_link();
    let strides = Strides::of_the_z_offset();
    let chosen = RwSignal::new(strides.usual);
    let shown = follow_the_z_offset(link);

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
            </div>
            <Choice label=strides.label names=strides.sizes() chosen />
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
    let refused = link.follow(Feed::Printer, move |session| {
        let as_it_is = tuning.set_to(tuning.dial(session).value);

        session.offer(&as_it_is).reason().map(ToString::to_string)
    });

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
