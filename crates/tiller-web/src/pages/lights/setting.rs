use leptos::prelude::*;
use tiller_client::{ColourKnob, LightsEdit, LightsKnob, LightsSetting, Scale, Tint};
use tiller_protocol::lights::Rgbw;

use crate::parts::{
    button::Button, choice::Choice, glow::Glow, number_field::NumberField, slider::Slider,
    switch::Switch, text_field::TextField,
};

type Shown = Signal<Option<LightsSetting>>;

#[component]
pub fn LightsLine(
    #[prop(into)] setting: Shown,
    #[prop(into)] on_change: Callback<LightsEdit>,
) -> impl IntoView {
    let Some(LightsSetting {
        key,
        label,
        knob: first,
        ..
    }) = setting.get_untracked()
    else {
        return ().into_any();
    };
    let help = Memo::new(move |_| setting.read().as_ref()?.help);

    let number = move || number_in(setting.read().as_ref()).map_or(0.0, |(value, _)| value);
    let scale_now =
        move |first| number_in(setting.read().as_ref()).map_or(first, |(_, scale)| scale);

    let knob = match first {
        LightsKnob::Text { .. } => view! {
            <TextField
                label
                value=Signal::derive(move || {
                    setting
                        .with(|setting| match setting.as_ref().map(|now| &now.knob) {
                            Some(LightsKnob::Text { text, .. }) => text.clone(),
                            _ => String::new(),
                        })
                })
                on_type=move |text| on_change.run(LightsEdit::Write(key, text))
            />
        }
        .into_any(),

        LightsKnob::Switch(_) => view! {
            <Switch
                label
                is_on=move || {
                    setting.with(|setting| {
                        matches!(
                            setting.as_ref().map(|now| &now.knob),
                            Some(LightsKnob::Switch(true))
                        )
                    })
                }
                on_turn=move |is_on| on_change.run(LightsEdit::Turn(key, is_on))
            />
        }
        .into_any(),

        LightsKnob::Number { scale, unit, .. } => view! {
            <NumberField
                label
                value=number
                scale=move || scale_now(scale)
                unit
                on_change=move |value| on_change.run(LightsEdit::Put(key, value))
            />
        }
        .into_any(),

        LightsKnob::Slider { scale, unit, .. } => view! {
            <Slider
                label
                value=number
                scale=move || scale_now(scale)
                unit
                on_release=move |value| {
                    on_change.run(LightsEdit::Put(key, value));
                    None
                }
            />
        }
        .into_any(),

        LightsKnob::Choice { options, .. } => view! {
            <ChoiceLine
                label
                options
                setting
                on_choose=move |at| on_change.run(LightsEdit::Choose(key, at))
            />
        }
        .into_any(),

        LightsKnob::Colour(first) => {
            let knob = Memo::new(move |_| {
                setting.with(|setting| match setting.as_ref().map(|now| &now.knob) {
                    Some(LightsKnob::Colour(knob)) => knob.clone(),
                    _ => first.clone(),
                })
            });

            view! {
                <Colour
                    label
                    knob
                    on_paint=move |colour| on_change.run(LightsEdit::Paint(key, colour))
                    on_write=move |text| on_change.run(LightsEdit::Write(key, text))
                />
            }
            .into_any()
        }
    };

    view! {
        <div class="lights-setting">
            {knob} {move || help.get().map(|help| view! { <p class="quiet">{help}</p> })}
        </div>
    }
    .into_any()
}

fn number_in(setting: Option<&LightsSetting>) -> Option<(f64, Scale)> {
    match setting?.knob {
        LightsKnob::Number { value, scale, .. } | LightsKnob::Slider { value, scale, .. } => {
            Some((value, scale))
        }

        _ => None,
    }
}

#[component]
fn ChoiceLine(
    label: &'static str,
    options: Vec<String>,
    setting: Shown,
    #[prop(into)] on_choose: Callback<usize>,
) -> impl IntoView {
    let chosen = move || {
        setting.with(|setting| match setting.as_ref().map(|now| &now.knob) {
            Some(LightsKnob::Choice { chosen, .. }) => *chosen,
            _ => 0,
        })
    };

    view! {
        <div class="lights-choice">
            <span class="choice-label" aria-hidden="true">
                {label}
            </span>
            <Choice label names=options chosen is_segmented=true on_choose />
        </div>
    }
}

#[component]
fn Colour(
    label: &'static str,
    knob: Memo<ColourKnob>,
    #[prop(into)] on_paint: Callback<Rgbw>,
    #[prop(into)] on_write: Callback<String>,
) -> impl IntoView {
    let channels = Memo::new(move |_| knob.read().channels());

    view! {
        <div class="lights-colour" role="group" aria-label=label>
            <p class="lights-colour-head">
                <Glow glow=move || knob.read().glow() />
                <span>{label}</span>
                <span class="quiet">{move || knob.read().in_words()}</span>
            </p>
            <div class="tints">
                {Tint::ALL
                    .map(|tint| view! {
                        <Button
                            label=tint.label()
                            glow=tint.glow()
                            on_press=move |()| on_paint.run(knob.read_untracked().tinted(tint))
                        />
                    })
                    .collect_view()}
            </div>
            <div class="channels">
                <For
                    each=move || channels.get()
                    key=|channel| channel.index()
                    let(channel)
                >
                    <Slider
                        label=channel.label()
                        value=move || knob.read().level_of(*channel)
                        scale=ColourKnob::SCALE
                        on_release=move |level| {
                            on_paint.run(knob.read_untracked().with(*channel, level));
                            None
                        }
                    />
                </For>
            </div>
            <TextField
                label=ColourKnob::HEXADECIMAL
                value=Signal::derive(move || knob.read().typed.text.clone())
                problem=Signal::derive(move || knob.read().typed.problem.map(str::to_owned))
                on_type=on_write
            />
        </div>
    }
}
