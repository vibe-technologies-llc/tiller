use leptos::prelude::*;
use tiller_client::{
    LightsDeed, LightsDesk, LightsEdit, LightsItem, LightsItems, LightsSetting, TitledPicture,
};

use super::{drawing::StripDrawing, setting::LightsLine, show_from_the_top};
use crate::{
    controls::ActionButton,
    link::expect_link,
    parts::{
        button::{Button, Look},
        card::Card,
        choice::Choice,
        slider::Slider,
    },
};

type Opened = Memo<Option<LightsDesk>>;

#[component]
pub fn Desk(desk: Opened) -> impl IntoView {
    let link = expect_link();

    let title = Memo::new(move |_| {
        desk.with(|desk| desk.as_ref().map_or_default(|desk| desk.title.clone()))
    });
    let is_changed = move || desk.read().as_ref().is_some_and(|desk| desk.is_changed);
    let first = Memo::new(move |_| {
        desk.with(|desk| desk.as_ref().map_or_default(|desk| desk.first.clone()))
    });

    let leave = move |()| {
        link.close_the_lights();
        show_from_the_top();
    };

    view! {
        <div class="cluster">
            <Button
                label=move || {
                    if is_changed() { LightsDesk::DISCARD } else { LightsDesk::BACK }.to_owned()
                }
                on_press=leave
            />
        </div>
        <h1>{title}</h1>
        <Preview desk />
        <Card title=LightsDesk::SETTINGS>
            <Settings settings=first />
            <Items desk />
        </Card>
        <Groups desk />
    }
}

#[component]
fn Preview(desk: Opened) -> impl IntoView {
    let stage = Memo::new(move |_| desk.read().as_ref()?.stage);
    let progress = Memo::new(move |_| desk.read().as_ref()?.progress);
    let pictures = Memo::new(move |_| {
        desk.with(|desk| desk.as_ref().map_or_default(|desk| desk.pictures.len()))
    });
    let preview = Memo::new(move |_| {
        desk.with(|desk| desk.as_ref().map(LightsDesk::preview))
            .unwrap_or_else(|| LightsDeed::Preview.into())
    });
    let news = Memo::new(move |_| {
        desk.with(|desk| desk.as_ref().map_or_default(|desk| desk.news.clone()))
    });
    let problem = Memo::new(move |_| desk.read().as_ref()?.problem.clone());

    view! {
        <Card title=LightsDesk::PICTURE>
            <Show when=move || stage.read().is_some()>
                <StagePicker stage progress />
            </Show>
            <For each=move || 0..pictures.get() key=|at| *at let(at)>
                <Pictured desk at />
            </For>
            <p class="lights-problem" role="alert">
                {problem}
            </p>
            <p class="quiet" role="status">
                {news}
            </p>
            <div class="cluster">
                <ActionButton action=LightsDesk::keep() look=Look::Primary />
                <ActionButton action=preview />
            </div>
        </Card>
    }
}

#[component]
fn StagePicker(stage: Memo<Option<usize>>, progress: Memo<Option<f64>>) -> impl IntoView {
    let link = expect_link();

    view! {
        <div class="lights-choice">
            <span class="choice-label" aria-hidden="true">
                {LightsDesk::STAGE}
            </span>
            <Choice
                label=LightsDesk::STAGE
                names=LightsDesk::stages()
                chosen=move || stage.get().unwrap_or_default()
                is_segmented=true
                on_choose=move |at| {
                    if let Some(edit) = LightsDesk::stage_at(at) {
                        link.edit_the_lights(edit);
                    }
                }
            />
        </div>
        <Show when=move || progress.read().is_some()>
            <Slider
                label=LightsDesk::PROGRESS
                value=move || progress.get().unwrap_or_default()
                scale=LightsDesk::PROGRESS_SCALE
                unit="%"
                on_release=move |percent| {
                    link.edit_the_lights(LightsEdit::Progress(percent));
                    None
                }
            />
        </Show>
    }
}

#[component]
fn Pictured(desk: Opened, at: usize) -> impl IntoView {
    let titled = Memo::new(move |_| desk.read().as_ref()?.pictures.get(at).cloned());
    let has_title = Memo::new(move |_| {
        desk.with(|desk| desk.as_ref().is_some_and(|desk| desk.pictures.len() > 1))
    });
    let picture = Signal::derive(move || {
        titled.with(|titled| titled.as_ref().and_then(|titled| titled.picture.clone()))
    });
    let title = move || {
        titled
            .with(|titled| {
                titled
                    .as_ref()
                    .map(|titled: &TitledPicture| titled.title.clone())
            })
            .filter(|_| has_title.get())
    };

    view! {
        <div class="strip-pictured">
            {move || title().map(|title| view! { <p>{title}</p> })} <StripDrawing picture />
        </div>
    }
}

#[component]
fn Items(desk: Opened) -> impl IntoView {
    let items = Memo::new(move |_| desk.read().as_ref()?.items.clone());
    let has_items = Memo::new(move |_| items.read().is_some());

    view! {
        <Show when=move || has_items.get()>
            <Rows items />
        </Show>
    }
}

#[component]
fn Rows(items: Memo<Option<LightsItems>>) -> impl IntoView {
    let link = expect_link();

    let title = move || items.with(|items| items.as_ref().map_or_default(|items| items.title));
    let words = Memo::new(move |_| items.read().as_ref()?.words);
    let picked =
        Memo::new(move |_| items.with(|items| items.as_ref().map_or_default(|items| items.picked)));
    let names = Memo::new(move |_| {
        items.with(|items| {
            items.as_ref().map_or_default(|items| {
                items
                    .rows
                    .iter()
                    .map(LightsItem::in_words)
                    .collect::<Vec<_>>()
            })
        })
    });
    let has_any = Memo::new(move |_| !names.read().is_empty());
    let can_change = Memo::new(move |_| {
        items.with(|items| items.as_ref().is_some_and(|items| items.can_change))
    });
    let add_refused = Memo::new(move |_| items.read().as_ref()?.add_refused.clone());

    view! {
        <div class="lights-items">
            <h3>{title}</h3>
            {move || words.get().map(|words| view! { <p class="quiet">{words}</p> })}
            {move || {
                has_any.get().then(|| {
                    view! {
                        <Choice
                            label=Signal::derive(move || title().to_owned())
                            names=names.get()
                            chosen=picked
                            is_segmented=true
                            on_choose=move |at| link.edit_the_lights(LightsEdit::Pick(at))
                        />
                    }
                })
            }}
            <Show when=move || can_change.get()>
                <div class="cluster">
                    <Button
                        label=LightsDesk::ADD
                        refused=add_refused
                        on_press=move |()| link.edit_the_lights(LightsEdit::Add)
                    />
                    <Show when=move || has_any.get()>
                        <Button
                            label=LightsDesk::REMOVE
                            look=Look::Bare
                            on_press=move |()| link.edit_the_lights(LightsEdit::Remove)
                        />
                    </Show>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn Groups(desk: Opened) -> impl IntoView {
    let count = Memo::new(move |_| {
        desk.with(|desk| desk.as_ref().map_or_default(|desk| desk.groups.len()))
    });

    view! {
        <For each=move || 0..count.get() key=|at| *at let(at)>
            <Group desk at />
        </For>
    }
}

#[component]
fn Group(desk: Opened, at: usize) -> impl IntoView {
    let title = Memo::new(move |_| {
        desk.with(|desk| {
            desk.as_ref()
                .and_then(|desk| Some(desk.groups.get(at)?.title.clone()))
                .unwrap_or_default()
        })
    });
    let settings = Memo::new(move |_| {
        desk.with(|desk| {
            desk.as_ref()
                .and_then(|desk| Some(desk.groups.get(at)?.settings.clone()))
                .unwrap_or_default()
        })
    });

    view! {
        <Card title>
            <Settings settings />
        </Card>
    }
}

#[component]
fn Settings(settings: Memo<Vec<LightsSetting>>) -> impl IntoView {
    let link = expect_link();
    let keys = move || {
        settings.with(|settings| {
            settings
                .iter()
                .map(|setting| setting.key)
                .collect::<Vec<_>>()
        })
    };

    view! {
        <div class="lights-settings">
            <For each=keys key=|key| *key let(key)>
                <LightsLine
                    setting=Memo::new(move |_| {
                        settings
                            .with(|settings| {
                                settings.iter().find(|setting| setting.key == key).cloned()
                            })
                    })
                    on_change=move |edit| link.edit_the_lights(edit)
                />
            </For>
        </div>
    }
}
