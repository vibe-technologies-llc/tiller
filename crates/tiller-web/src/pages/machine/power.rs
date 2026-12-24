use leptos::prelude::*;
use tiller_client::PowerRow;

use crate::{
    controls::{ActionButton, Controls},
    link::{Feed, Outcome, Sent, expect_link},
    parts::{card::Card, switch::Switch, toned},
};

#[component]
pub fn PowerDevices() -> impl IntoView {
    let rows = expect_link().follow(Feed::Printer, PowerRow::all);
    let names = Memo::new(move |_| {
        rows.read()
            .iter()
            .flatten()
            .map(|row| row.name.clone())
            .collect::<Vec<_>>()
    });

    view! {
        <Show when=move || !names.read().is_empty()>
            <Card title=PowerRow::TITLE>
                <ul class="power-rows">
                    <For each=move || names.get() key=Clone::clone let(name)>
                        <Device name rows />
                    </For>
                </ul>
            </Card>
        </Show>
    }
}

#[component]
fn Device(name: String, rows: Memo<Option<Vec<PowerRow>>>) -> impl IntoView {
    let link = expect_link();
    let controls = expect_context::<Controls>();
    let sent = RwSignal::new(None::<Sent>);

    let row = Memo::new(move |_| {
        rows.read()
            .iter()
            .flatten()
            .find(|row| row.name == name)
            .cloned()
    });
    let outcome = link.outcome(sent.into());
    let refused = link.follow(Feed::Printer, move |session| {
        let next = row.read().as_ref()?.next()?.action();

        session.offer(&next).reason().map(ToString::to_string)
    });
    let is_busy = Signal::derive(move || outcome.get() == Outcome::Waiting);

    let turn = move |is_on| {
        let action = row
            .read_untracked()
            .as_ref()
            .map(|row| row.switching(is_on).action());

        if let Some(action) = action.filter(|_| !is_busy.get_untracked()) {
            controls.press(&action, sent);
        }
    };
    let either_way = move || {
        row.get().filter(|row| row.is_on.is_none()).map(|row| {
            [true, false]
                .map(|is_on| {
                    let deed = row.switching(is_on);

                    view! {
                        <ActionButton
                            label=deed.short_label().to_owned()
                            spoken=Some(deed.label())
                            action=deed.action()
                        />
                    }
                })
                .into_iter()
                .collect_view()
        })
    };

    view! {
        <PowerLine row refused is_busy on_turn=turn>
            {either_way}
        </PowerLine>
    }
}

#[component]
pub fn PowerLine(
    #[prop(into)] row: Signal<Option<PowerRow>>,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(optional, into)] is_busy: Signal<bool>,
    #[prop(into)] on_turn: Callback<bool>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let name = Signal::derive(move || row.read().as_ref().map_or_default(|row| row.name.clone()));
    let is_on = Memo::new(move |_| row.read().as_ref().and_then(|row| row.is_on));
    let knows_which = Memo::new(move |_| is_on.read().is_some());

    let about = move || {
        if is_busy.get() {
            PowerRow::SWITCHING.to_owned()
        } else {
            row.read().as_ref().map_or_default(|row| row.about.clone())
        }
    };
    let troubles = move || {
        row.get().map(|row| {
            let trouble = row
                .trouble
                .map(|trouble| view! { <p class="row-words">{trouble}</p> });
            let afterwards = row
                .afterwards
                .map(|afterwards| view! { <p class="power-afterwards">{afterwards}</p> });

            view! {
                {trouble}
                {afterwards}
            }
        })
    };
    let state = move || {
        row.get().map(|row| {
            view! {
                <span class="state" data-tone=toned(row.tone)>
                    {row.state}
                </span>
            }
        })
    };

    view! {
        <li>
            <div class="power-head">
                <Show
                    when=move || knows_which.get()
                    fallback=move || {
                        view! {
                            <span class="machine-row-name">{name}</span>
                            {state}
                        }
                    }
                >
                    <Switch
                        label=name
                        is_on=move || is_on.get().unwrap_or_default()
                        refused
                        on_turn
                    />
                </Show>
            </div>
            <p class="row-words" role="status">
                {about}
            </p>
            {troubles}
            {children.map(|children| view! { <div class="cluster power-either">{children()}</div> })}
        </li>
    }
}
