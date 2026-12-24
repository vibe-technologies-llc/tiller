use leptos::prelude::*;
use tiller_client::{Action, Scale, SettingGroup, SettingKnob, ShownSetting, TimelapseChoices};

use crate::{
    controls::Controls,
    link::{Feed, Link, Sent, expect_link},
    parts::{
        button::{Button, Look},
        card::Card,
        choice::Choice,
        icon::{Glyph, Icon},
        menu::{Menu, MenuDeed, MenuItem},
        number_field::NumberField,
        switch::Switch,
    },
};

type Shown = Memo<Vec<ShownSetting>>;

pub fn press(
    link: Link,
    controls: Controls,
    sent: RwSignal<Option<Sent>>,
    action: impl FnOnce(&TimelapseChoices) -> Option<Action>,
) {
    let action = link
        .read(TimelapseChoices::of)
        .and_then(|choices| action(&choices));

    if let Some(action) = action {
        controls.press(&action, sent);
    }
}

#[component]
pub fn Settings() -> impl IntoView {
    let choices = expect_link().follow(Feed::Printer, TimelapseChoices::of);

    let first = Memo::new(move |_| {
        choices.with(|choices| {
            choices
                .as_ref()
                .map_or_default(|choices| choices.first.clone())
        })
    });
    let folds = Memo::new(move |_| {
        choices.with(|choices| choices.as_ref().map_or(0, |choices| choices.folds.len()))
    });

    let fold = move |at: usize| {
        let group =
            Memo::new(move |_| choices.with(|choices| choices.as_ref()?.folds.get(at).cloned()));

        view! { <Fold group /> }
    };

    view! {
        <Card title="How it is made">
            <SettingLines shown=first />
            {move || (0..folds.get()).map(fold).collect_view()}
        </Card>
    }
}

#[component]
fn Fold(group: Memo<Option<SettingGroup>>) -> impl IntoView {
    let is_open = RwSignal::new(false);

    let title = move || group.with(|group| group.as_ref().map_or("", |group| group.title));
    let words = Memo::new(move |_| {
        group.with(|group| group.as_ref().map_or_default(|group| group.words.clone()))
    });
    let shown = Memo::new(move |_| {
        group.with(|group| {
            group
                .as_ref()
                .map_or_default(|group| group.settings.clone())
        })
    });

    view! {
        <div class="timelapse-fold">
            <Button
                label=Signal::derive(move || title().to_owned())
                look=Look::Bare
                expanded=move || Some(is_open.get())
                on_press=move |()| is_open.update(|is_open| *is_open = !*is_open)
            />
            <Show when=move || is_open.get()>
                <div class="timelapse-lines">
                    {move || {
                        words
                            .get()
                            .into_iter()
                            .map(|words| view! { <p class="quiet">{words}</p> })
                            .collect_view()
                    }}
                    <SettingLines shown />
                </div>
            </Show>
        </div>
    }
}

#[component]
fn SettingLines(shown: Shown) -> impl IntoView {
    let controls = expect_context::<Controls>();
    let sent = RwSignal::new(None::<Sent>);

    let names = move || {
        shown.with(|shown| {
            shown
                .iter()
                .map(|setting| setting.setting)
                .collect::<Vec<_>>()
        })
    };

    let line = move |name: &'static str| {
        let setting = Memo::new(move |last: Option<&Option<ShownSetting>>| {
            shown
                .with(|shown| {
                    shown
                        .iter()
                        .find(|setting| setting.setting == name)
                        .cloned()
                })
                .or_else(|| last.cloned().flatten())
        });

        view! {
            <SettingLine setting on_change=move |action| controls.press(&action, sent) />
        }
    };

    view! { <For each=names key=|name| *name children=line /> }
}

#[component]
pub fn SettingLine(
    #[prop(into)] setting: Signal<Option<ShownSetting>>,
    #[prop(into)] on_change: Callback<Action>,
) -> impl IntoView {
    let label = Memo::new(move |_| {
        setting.with(|setting| {
            setting
                .as_ref()
                .map_or_default(|setting| setting.label.to_owned())
        })
    });
    let help = Memo::new(move |_| setting.with(|setting| setting.as_ref()?.help.clone()));
    let refused = Memo::new(move |_| setting.with(|setting| setting.as_ref()?.refused.clone()));

    let change = move |action: Option<Action>| {
        if let Some(action) = action {
            on_change.run(action);
        }
    };

    let knob = match setting.with_untracked(|setting| Some(setting.as_ref()?.knob.clone())) {
        Some(SettingKnob::Switch(_)) => view! {
            <Switch
                label
                is_on=move || setting.with(|setting| {
                    setting.as_ref().is_some_and(ShownSetting::is_on)
                })
                refused
                on_turn=move |is_on| change(setting.with_untracked(|setting| {
                    Some(setting.as_ref()?.turned(is_on))
                }))
            />
        }
        .into_any(),

        Some(SettingKnob::Number { scale, unit, .. }) => view! {
            <NumberField
                label
                value=move || number_in(setting.read().as_ref()).map_or(0.0, |(value, _)| value)
                scale=move || number_in(setting.read().as_ref()).map_or(scale, |(_, scale)| scale)
                unit
                refused
                on_change=move |value| change(setting.with_untracked(|setting| {
                    Some(setting.as_ref()?.at(value))
                }))
            />
        }
        .into_any(),

        Some(SettingKnob::Choice { options, .. }) => view! {
            <div class="timelapse-choice">
                <span class="choice-label" aria-hidden="true">
                    {label}
                </span>
                <Choice
                    label
                    names=options
                    chosen=move || options_in(setting.read().as_ref()).1.unwrap_or(usize::MAX)
                    refused
                    is_segmented=true
                    on_choose=move |at| change(setting.with_untracked(|setting| {
                        setting.as_ref()?.choosing(at)
                    }))
                />
                {move || refused.get().map(|reason| view! {
                    <p class="timelapse-help">{reason}</p>
                })}
            </div>
        }
        .into_any(),

        Some(SettingKnob::Menu { .. }) => view! {
            <MenuLine
                setting
                label
                refused
                on_choose=move |at| change(setting.with_untracked(|setting| {
                    setting.as_ref()?.choosing(at)
                }))
            />
        }
        .into_any(),

        None => ().into_any(),
    };

    view! {
        <div class="timelapse-setting">
            {knob}
            {move || help.get().map(|help| view! { <p class="timelapse-help">{help}</p> })}
        </div>
    }
}

#[component]
fn MenuLine(
    setting: Signal<Option<ShownSetting>>,
    label: Memo<String>,
    refused: Memo<Option<String>>,
    #[prop(into)] on_choose: Callback<usize>,
) -> impl IntoView {
    let chosen = move || {
        let (options, chosen) = options_in(setting.read().as_ref());

        chosen
            .and_then(|chosen| options.get(chosen).cloned())
            .unwrap_or_else(|| "Choose one".to_owned())
    };

    let items = Signal::derive(move || {
        let (options, chosen) = options_in(setting.read().as_ref());

        options
            .into_iter()
            .enumerate()
            .map(|(at, label)| MenuItem {
                label,
                icon: None,
                does: MenuDeed::Choose(at),
                is_current: chosen == Some(at),
                refused: refused.get(),
            })
            .collect::<Vec<_>>()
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
        </div>
    }
}

fn number_in(setting: Option<&ShownSetting>) -> Option<(f64, Scale)> {
    match setting?.knob {
        SettingKnob::Number { value, scale, .. } => Some((value, scale)),
        _ => None,
    }
}

fn options_in(setting: Option<&ShownSetting>) -> (Vec<String>, Option<usize>) {
    match setting.map(|setting| &setting.knob) {
        Some(SettingKnob::Choice { options, chosen } | SettingKnob::Menu { options, chosen }) => {
            (options.clone(), *chosen)
        }

        _ => (Vec::new(), None),
    }
}
