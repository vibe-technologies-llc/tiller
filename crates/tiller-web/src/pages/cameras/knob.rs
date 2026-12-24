use leptos::prelude::*;
use tiller_client::{Action, CameraKnob, CameraOption, CameraSetting, Scale};

use crate::{
    link::Sent,
    parts::{
        choice::Choice,
        icon::{Glyph, Icon},
        menu::{Menu, MenuDeed, MenuItem},
        number_field::NumberField,
        option_list::{ListedOption, OptionList},
        slider::Slider,
        switch::Switch,
        text_field::TextField,
    },
};

type Shown = Signal<Option<CameraSetting>>;
type Change = Callback<Action, Option<Sent>>;

#[component]
pub fn KnobLine(#[prop(into)] setting: Shown, #[prop(into)] on_change: Change) -> impl IntoView {
    let read = move |look: fn(&CameraSetting) -> Option<String>| {
        Memo::new(move |_| setting.with(|setting| look(setting.as_ref()?)))
    };

    let label = Memo::new(move |_| {
        setting.with(|setting| setting.as_ref().map_or_default(|now| now.label.clone()))
    });
    let help = read(|setting| setting.help.clone());
    let refused = read(|setting| setting.refused.clone());

    let change = move |action: Option<Action>| on_change.run(action?);
    let choose = move |at: usize| {
        change(setting.with_untracked(|setting| setting.as_ref()?.choosing(at)));
    };
    let put_at =
        move |value: f64| change(setting.with_untracked(|setting| setting.as_ref()?.at(value)));

    let knob = match setting.with_untracked(|setting| Some(setting.as_ref()?.knob.clone())) {
        Some(CameraKnob::Text(_)) => view! { <TextLine setting label on_change /> }.into_any(),

        Some(CameraKnob::Switch(_)) => view! {
            <Switch
                label
                is_on=move || setting.with(|setting| {
                    setting.as_ref().is_some_and(CameraSetting::is_on)
                })
                refused
                on_turn=move |is_on| {
                    change(setting.with_untracked(|setting| setting.as_ref()?.turned(is_on)));
                }
            />
        }
        .into_any(),

        Some(CameraKnob::Number { scale, unit, .. }) => view! {
            <NumberField
                label
                value=move || number_in(setting.read().as_ref()).map_or(0.0, |(value, _)| value)
                scale=move || number_in(setting.read().as_ref()).map_or(scale, |(_, scale)| scale)
                unit
                refused
                on_change=move |value| {
                    put_at(value);
                }
            />
        }
        .into_any(),

        Some(CameraKnob::Slider { scale, unit, .. }) => view! {
            <Slider
                label
                value=move || number_in(setting.read().as_ref()).map_or(0.0, |(value, _)| value)
                scale=move || number_in(setting.read().as_ref()).map_or(scale, |(_, scale)| scale)
                unit
                refused
                on_release=put_at
            />
        }
        .into_any(),

        Some(CameraKnob::Choice(options)) => {
            let names: Vec<_> = options.into_iter().map(|option| option.label).collect();

            view! { <ChoiceLine setting label names on_choose=choose /> }.into_any()
        }

        Some(CameraKnob::Menu(_)) => {
            view! { <MenuLine setting label refused on_choose=choose /> }.into_any()
        }

        Some(CameraKnob::List(_)) => view! {
            <OptionList
                label
                options=Signal::derive(move || listed(setting.read().as_ref()))
                chosen=move || chosen_in(setting.read().as_ref())
                on_choose=choose
            />
        }
        .into_any(),

        None => ().into_any(),
    };

    view! {
        <div class="timelapse-setting">
            {knob} {move || help.get().map(|help| view! { <p class="timelapse-help">{help}</p> })}
        </div>
    }
}

#[component]
fn TextLine(setting: Shown, label: Memo<String>, on_change: Change) -> impl IntoView {
    let typed = RwSignal::new(None::<String>);
    let problem = RwSignal::new(None::<String>);

    let kept = move || {
        setting.with(|setting| match setting.as_ref().map(|now| &now.knob) {
            Some(CameraKnob::Text(text)) => text.clone(),
            _ => String::new(),
        })
    };

    let enter = move || {
        let Some(text) = typed.get_untracked() else {
            return;
        };

        match setting.with_untracked(|setting| Some(setting.as_ref()?.typed(&text))) {
            Some(Ok(action)) => {
                typed.set(None);
                on_change.run(action);
            }

            Some(Err(words)) => problem.set(Some(words)),
            None => {}
        }
    };

    view! {
        <div on:focusout=move |_| enter()>
            <TextField
                label
                value=Signal::derive(move || typed.get().unwrap_or_else(kept))
                problem
                on_type=move |text| {
                    problem.set(None);
                    typed.set(Some(text));
                }
                on_enter=move |()| enter()
            />
        </div>
    }
}

#[component]
fn ChoiceLine(
    setting: Shown,
    label: Memo<String>,
    names: Vec<String>,
    #[prop(into)] on_choose: Callback<usize>,
) -> impl IntoView {
    let refusals = Memo::new(move |_| {
        setting.with(|setting| {
            options_of(setting.as_ref())
                .iter()
                .enumerate()
                .filter_map(|(at, option)| {
                    Some((
                        at,
                        format!("{}: {}", option.label, option.refused.as_ref()?),
                    ))
                })
                .collect::<Vec<_>>()
        })
    });
    let refused_ones = Signal::derive(move || {
        refusals
            .read()
            .iter()
            .map(|(at, _)| *at)
            .collect::<Vec<_>>()
    });

    view! {
        <div class="timelapse-choice">
            <span class="choice-label" aria-hidden="true">
                {label}
            </span>
            <Choice
                label
                names
                chosen=move || chosen_in(setting.read().as_ref()).unwrap_or(usize::MAX)
                refused_ones
                is_segmented=true
                on_choose
            />
            {move || {
                refusals
                    .get()
                    .into_iter()
                    .map(|(_, words)| view! { <p class="timelapse-help">{words}</p> })
                    .collect_view()
            }}
        </div>
    }
}

#[component]
fn MenuLine(
    setting: Shown,
    label: Memo<String>,
    refused: Memo<Option<String>>,
    #[prop(into)] on_choose: Callback<usize>,
) -> impl IntoView {
    let chosen = move || {
        setting.with(|setting| {
            options_of(setting.as_ref())
                .iter()
                .find(|option| option.is_chosen)
                .map_or_else(|| "Choose one".to_owned(), |option| option.label.clone())
        })
    };
    let items = Signal::derive(move || {
        setting.with(|setting| {
            options_of(setting.as_ref())
                .iter()
                .enumerate()
                .map(|(at, option)| MenuItem {
                    label: option.label.clone(),
                    icon: None,
                    does: MenuDeed::Choose(at),
                    is_current: option.is_chosen,
                    refused: refused.get().or_else(|| option.refused.clone()),
                })
                .collect::<Vec<_>>()
        })
    });

    view! {
        <div class="field">
            <span class="choice-label" aria-hidden="true">
                {label}
            </span>
            <Menu label class="button timelapse-menu" items on_choose>
                <span class="unseen">{label} ": "</span>
                <span>{chosen}</span>
                <Glyph icon=Icon::Down />
            </Menu>
            {move || refused.get().map(|reason| view! {
                <p class="field-problem">{reason}</p>
            })}
        </div>
    }
}

fn number_in(setting: Option<&CameraSetting>) -> Option<(f64, Scale)> {
    match setting?.knob {
        CameraKnob::Number { value, scale, .. } | CameraKnob::Slider { value, scale, .. } => {
            Some((value, scale))
        }

        _ => None,
    }
}

fn options_of(setting: Option<&CameraSetting>) -> &[CameraOption] {
    setting.map_or(&[], CameraSetting::options)
}

fn chosen_in(setting: Option<&CameraSetting>) -> Option<usize> {
    setting.and_then(CameraSetting::chosen)
}

fn listed(setting: Option<&CameraSetting>) -> Vec<ListedOption> {
    options_of(setting)
        .iter()
        .map(|option| ListedOption {
            label: option.label.clone(),
            note: option.note.clone(),
            refused: option.refused.clone(),
        })
        .collect()
}
