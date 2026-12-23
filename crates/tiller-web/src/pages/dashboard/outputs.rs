use leptos::prelude::*;
use tiller_client::{Knob, Output, ShownOutput};

use super::OldTag;
use crate::{
    link::{Feed, Link, expect_link},
    parts::{card::Card, say_once::SayOnce, slider::Slider, switch::HeldSwitch},
};

#[component]
pub fn OutputsCard() -> impl IntoView {
    let link = expect_link();
    let outputs = link.follow(Feed::Printer, Output::all);
    let shared = follow_the_outputs_refusal(link);
    let is_old = link.is_old();
    let has_any = Memo::new(move |_| !outputs.read().is_empty());

    view! {
        <Show when=move || has_any.get()>
            <Card
                title=move || Output::title(&outputs.read()).to_owned()
                tools=move || view! { <OldTag is_old /> }
            >
                <SayOnce reason=shared>
                    <ul class="outputs" data-old=is_old>
                        <For
                            each=move || outputs.get()
                            key=|output| format!("{output:?}")
                            let(output)
                        >
                            <OutputRow output />
                        </For>
                    </ul>
                </SayOnce>
            </Card>
        </Show>
    }
}

pub fn follow_the_outputs_refusal(link: Link) -> Memo<Option<String>> {
    link.follow(Feed::Printer, Output::shared_refusal)
}

pub fn follow_the_output(link: Link, object: String) -> Memo<ShownOutput> {
    link.follow(Feed::Object(object.clone()), move |session| {
        ShownOutput::of(session, &object)
    })
}

#[component]
fn OutputRow(output: Output) -> impl IntoView {
    let link = expect_link();
    let shown = follow_the_output(link, output.object.clone());
    let name = output.name.clone();
    let turns = Memo::new(move |_| shown.read().turns.clone());

    let asked = output.clone();
    let refused = link.follow(Feed::Printer, move |session| asked.refusal(session));

    let knob = match output.knob {
        Knob::Dialled { scale, unit } => view! {
            <Slider
                label=name
                value=move || shown.read().value
                scale
                unit
                aside=turns
                refused
                on_release=move |value| link.press(&output.set_to(value))
            />
        }
        .into_any(),

        Knob::Switched => view! {
            <HeldSwitch
                label=name
                is_on=move || shown.read().is_on()
                refused
                on_turn=move |is_on| link.press(&output.turned(is_on))
            />
        }
        .into_any(),

        Knob::KlippersOwn => view! {
            <div class="output-shown">
                <span class="output-name">{name}</span>
                <span class="slider-aside number">{turns}</span>
                <span class="number">{move || shown.read().words.clone()}</span>
            </div>
        }
        .into_any(),
    };

    view! { <li>{knob}</li> }
}
