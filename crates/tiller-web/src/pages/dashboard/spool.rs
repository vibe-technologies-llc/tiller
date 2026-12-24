use leptos::prelude::*;
use tiller_client::{DashboardCard, ShownSpool, SpoolCard, SpoolChoice, SpoolChoices, SpoolPicker};

use super::OldTag;
use crate::{
    controls::Controls,
    link::{Feed, Link, Sent, expect_link},
    parts::{
        button::{Button, Look},
        card::Card,
        dialog::Dialog,
        progress::Progress,
        text_field::TextField,
    },
};

pub fn follow_the_spool(link: Link) -> Memo<SpoolCard> {
    link.follow(Feed::Printer, SpoolCard::of)
}

pub fn follow_the_spools(link: Link, search: RwSignal<String>) -> Memo<SpoolChoices> {
    link.follow(Feed::Printer, move |session| {
        let mut picker = SpoolPicker::default();

        picker.search_for(search.get());
        picker.choices(session)
    })
}

pub fn choose(controls: Controls, choice: &SpoolChoice, sent: RwSignal<Option<Sent>>) {
    if !choice.is_active {
        controls.press(&choice.action, sent);
    }
}

#[component]
pub fn SpoolCardOnDashboard() -> impl IntoView {
    let link = expect_link();
    let card = follow_the_spool(link);
    let is_old = link.is_old();
    let is_choosing = RwSignal::new(false);
    let sent = RwSignal::new(None);

    let change = move |()| {
        link.open_the_spool_list();
        is_choosing.set(true);
    };

    view! {
        <Card
            title=DashboardCard::Spool.title()
            tools=move || {
                view! {
                    <OldTag is_old />
                    <Button
                        label=SpoolCard::CHANGE
                        spoken=SpoolCard::CHANGE_SPOKEN.to_owned()
                        look=Look::Bare
                        refused=Signal::derive(move || card.read().change_refused.clone())
                        on_press=change
                    />
                }
            }
        >
            <SpoolFace card on_try_again=move |()| link.read_spools_again() />
        </Card>
        <Show when=move || is_choosing.get()>
            <Picker is_choosing sent />
        </Show>
    }
}

#[component]
pub fn SpoolFace(
    #[prop(into)] card: Signal<SpoolCard>,
    #[prop(into)] on_try_again: Callback<()>,
) -> impl IntoView {
    let spool = Memo::new(move |_| card.read().spool.clone());
    let words = Memo::new(move |_| card.read().words.clone());
    let away = Memo::new(move |_| card.read().away);
    let unreported = Memo::new(move |_| card.read().unreported.clone());
    let can_try_again = Memo::new(move |_| card.read().can_try_again);

    view! {
        <p class="spool-away" role="status">
            {move || away.get()}
        </p>
        {move || {
            spool
                .get()
                .map(|spool| {
                    let left = spool.left.clone();
                    let share = spool.share;
                    view! {
                        <SpoolName spool />
                        {left
                            .map(|left| {
                                view! {
                                    <div class="spool-left">
                                        <span class="number">{left.clone()}</span>
                                        {share
                                            .map(|share| {
                                                view! {
                                                    <Progress
                                                        label="Filament left on the spool"
                                                        fraction=share
                                                        shown=left
                                                    />
                                                }
                                            })}
                                    </div>
                                }
                            })}
                    }
                })
        }}
        {move || words.get().map(|words| view! { <p class="quiet">{words}</p> })}
        {move || unreported.get().map(|words| view! { <p class="quiet number">{words}</p> })}
        <Show when=move || can_try_again.get()>
            <div class="fold">
                <Button label=SpoolCard::TRY_AGAIN look=Look::Bare on_press=on_try_again />
            </div>
        </Show>
    }
}

#[component]
fn SpoolName(spool: ShownSpool) -> impl IntoView {
    let about = spool.about();

    view! {
        <div class="spool-name">
            <Swatch spool=spool.clone() />
            <span class="spool-words">
                <span>{spool.title}</span>
                <span class="listed-note">{about}</span>
            </span>
        </div>
    }
}

#[component]
fn Swatch(spool: ShownSpool) -> impl IntoView {
    let band = 100.0 / f64::from(u32::try_from(spool.colours.len().max(1)).unwrap_or(1));
    let stops: Vec<_> = spool
        .colours
        .iter()
        .zip((0_u32..).map(f64::from))
        .map(|(colour, at)| format!("{colour} {}% {}%", at * band, (at + 1.0) * band))
        .collect();
    let paint = (!stops.is_empty())
        .then(|| format!("background:linear-gradient(90deg,{})", stops.join(",")));
    let is_unknown = paint.is_none();

    view! {
        <span
            class="spool-swatch"
            style=paint
            data-unknown=is_unknown.then_some("true")
            aria-hidden="true"
        ></span>
    }
}

#[component]
fn Picker(is_choosing: RwSignal<bool>, sent: RwSignal<Option<Sent>>) -> impl IntoView {
    let link = expect_link();
    let controls = expect_context::<Controls>();
    let search = RwSignal::new(String::new());

    let choices = follow_the_spools(link, search);

    let close = move || {
        is_choosing.set(false);
        link.close_the_spool_list();
    };

    view! {
        <Dialog title=SpoolPicker::TITLE on_close=move |()| close()>
            <TextField
                label=SpoolPicker::SEARCH
                value=search
                on_type=move |text| search.set(text)
            />
            <SpoolChoiceList
                choices
                on_choose=move |choice: SpoolChoice| {
                    close();
                    choose(controls, &choice, sent);
                }
                on_try_again=move |()| link.read_spools_again()
            />
        </Dialog>
    }
}

#[component]
pub fn SpoolChoiceList(
    #[prop(into)] choices: Signal<SpoolChoices>,
    #[prop(into)] on_choose: Callback<SpoolChoice>,
    #[prop(into)] on_try_again: Callback<()>,
) -> impl IntoView {
    let words = Memo::new(move |_| choices.read().words.clone());
    let refused = Memo::new(move |_| choices.read().refused.clone());
    let can_try_again = Memo::new(move |_| choices.read().can_try_again);
    let rows = Memo::new(move |_| choices.read().rows.clone());

    view! {
        <p class="spool-away" role="status">
            {move || refused.get()}
        </p>
        <ul class="spool-choices">
            <For each=move || rows.get() key=|choice| format!("{choice:?}") let(choice)>
                <SpoolRow choice refused on_choose />
            </For>
        </ul>
        <p class="quiet" role="status">
            {move || words.get()}
        </p>
        <Show when=move || can_try_again.get()>
            <div class="fold">
                <Button label=SpoolCard::TRY_AGAIN look=Look::Bare on_press=on_try_again />
            </div>
        </Show>
    }
}

#[component]
fn SpoolRow(
    choice: SpoolChoice,
    refused: Memo<Option<String>>,
    on_choose: Callback<SpoolChoice>,
) -> impl IntoView {
    let is_active = choice.is_active;
    let is_refused = move || !is_active && refused.read().is_some();
    let pressed = choice.clone();
    let face = choice.spool.clone().map_or_else(
        || view! { <span class="spool-none">{SpoolPicker::NONE}</span> }.into_any(),
        |spool| {
            let left = spool.left.clone();

            view! {
                <SpoolName spool />
                <span class="number spool-amount">{left}</span>
            }
            .into_any()
        },
    );

    view! {
        <li>
            <button
                type="button"
                class="spool-choice"
                aria-current=is_active.then_some("true")
                aria-disabled=move || is_refused().then_some("true")
                on:click=move |_| {
                    if !is_refused() {
                        on_choose.run(pressed.clone());
                    }
                }
            >
                {face}
                <span class="spool-chosen">{is_active.then_some(SpoolPicker::CHOSEN)}</span>
            </button>
        </li>
    }
}
