use leptos::prelude::*;
use tiller_client::{Action, LightsSubject, StripCard, Tint};

use super::{Seen, drawing::StripDrawing, open};
use crate::{
    controls::{ActionButton, Controls},
    link::{Link, Sent, expect_link},
    parts::{
        button::{Button, Look},
        card::Card,
        choice::Choice,
        switch::HeldSwitch,
        text_field::TextField,
    },
};

#[component]
pub fn StripControls(seen: Seen, strip: String) -> impl IntoView {
    let link = expect_link();
    let subject = LightsSubject::Strip(strip.clone());
    let card = follow_a_strip(seen, strip);
    let is_open = RwSignal::new(false);

    let words = move |read: fn(&StripCard) -> String| {
        Memo::new(move |_| card.with(|card| card.as_ref().map_or_default(read)))
    };
    let name = words(|card| card.name.clone());
    let about = words(|card| card.about.clone());
    let says = words(|card| card.says.clone());
    let picture = Memo::new(move |_| card.read().as_ref()?.picture.clone());
    let troubles = Memo::new(move |_| {
        card.with(|card| card.as_ref().map_or_default(|card| card.troubles.clone()))
    });
    let follow = Memo::new(move |_| card.read().as_ref()?.follow.clone());
    let forget = Memo::new(move |_| card.read().as_ref()?.forget.clone());
    let press_refused = Memo::new(move |_| card.read().as_ref()?.press_refused.clone());
    let turn_refused = Memo::new(move |_| card.read().as_ref()?.turn_refused.clone());

    view! {
        <Card title=name>
            <div class="strip">
                <HeldSwitch
                    label=StripCard::SWITCH
                    is_on=move || card.read().as_ref().is_some_and(|card| card.is_used)
                    refused=turn_refused
                    on_turn=move |is_on| turn(link, card, is_on)
                />
                <p class="quiet">{about}</p>
                <Show when=move || picture.read().is_some()>
                    <StripDrawing picture=picture />
                </Show>
                <p>{says}</p>
                <ul class="strip-troubles" hidden=move || troubles.read().is_empty()>
                    <For each=move || troubles.get() key=Clone::clone let(trouble)>
                        <li>{trouble}</li>
                    </For>
                </ul>
                <div class="cluster">
                    {move || {
                        follow.get().map(|follow| {
                            view! { <ActionButton action=follow look=Look::Primary /> }
                        })
                    }}
                    <Button
                        label=StripCard::COLOUR
                        expanded=move || Some(is_open.get())
                        refused=press_refused
                        on_press=move |()| is_open.update(|is_open| *is_open = !*is_open)
                    />
                    <Button
                        label=StripCard::SET_UP
                        spoken=move || Some(format!("{} {}", StripCard::SET_UP, name.get()))
                        on_press=move |()| open(link, &subject)
                    />
                    {move || {
                        forget.get().map(|forget| {
                            view! { <ActionButton action=forget look=Look::Bare /> }
                        })
                    }}
                </div>
                <Show when=move || is_open.get()>
                    <Colours card />
                </Show>
            </div>
        </Card>
    }
}

pub fn follow_a_strip(seen: Seen, strip: String) -> Memo<Option<StripCard>> {
    Memo::new(move |_| {
        seen.with(|seen| {
            seen.as_ref()?
                .strips
                .iter()
                .find(|card| card.strip == strip)
                .cloned()
        })
    })
}

fn turn(link: Link, card: Memo<Option<StripCard>>, is_on: bool) -> Option<Sent> {
    let action = card.with_untracked(|card| Some(card.as_ref()?.turned(is_on)))?;

    link.press(&action)
}

#[component]
fn Colours(card: Memo<Option<StripCard>>) -> impl IntoView {
    let controls = expect_context::<Controls>();
    let sent = RwSignal::new(None);
    let chosen = RwSignal::new(0_usize);
    let typed = RwSignal::new(String::new());
    let problem = RwSignal::new(None::<String>);

    let refused = Memo::new(move |_| card.read().as_ref()?.press_refused.clone());
    let targets = Memo::new(move |_| {
        card.with(|card| {
            card.as_ref().map_or_default(|card| {
                card.targets
                    .iter()
                    .map(|target| target.label.clone())
                    .collect::<Vec<_>>()
            })
        })
    });
    let target = move || {
        let last = targets.read_untracked().len().saturating_sub(1);

        chosen.get_untracked().min(last)
    };

    let press = move |action: Option<Action>| {
        if let Some(action) = action {
            controls.press(&action, sent);
        }
    };
    let show_typed = move || {
        let read = card
            .with_untracked(|card| Some(card.as_ref()?.typed(target(), &typed.read_untracked())));

        match read {
            Some(Ok(action)) => press(Some(action)),
            Some(Err(words)) => problem.set(Some(words.to_owned())),
            None => {}
        }
    };

    view! {
        <div class="strip-colours">
            {move || {
                (targets.read().len() > 1).then(|| {
                    view! {
                        <div class="lights-choice">
                            <span class="choice-label" aria-hidden="true">
                                {StripCard::WHERE}
                            </span>
                            <Choice
                                label=StripCard::WHERE
                                names=targets.get()
                                chosen
                                is_segmented=true
                                on_choose=move |at| chosen.set(at)
                            />
                        </div>
                    }
                })
            }}
            <div class="tints">
                {Tint::ALL
                    .map(|tint| view! {
                        <Button
                            label=tint.label()
                            glow=tint.glow()
                            refused
                            on_press=move |()| press(
                                card.with_untracked(|card| {
                                    Some(card.as_ref()?.tinted(target(), tint))
                                }),
                            )
                        />
                    })
                    .collect_view()}
                <Button
                    label=StripCard::DARK
                    refused
                    on_press=move |()| press(
                        card.with_untracked(|card| Some(card.as_ref()?.darkened(target()))),
                    )
                />
            </div>
            <div class="typed-colour">
                <TextField
                    label=StripCard::TYPED
                    placeholder="#ff8800"
                    value=typed
                    problem
                    on_type=move |text| {
                        problem.set(None);
                        typed.set(text);
                    }
                    on_enter=move |()| show_typed()
                />
                <Button
                    label=StripCard::SHOW_TYPED
                    refused
                    on_press=move |()| show_typed()
                />
            </div>
        </div>
    }
}
