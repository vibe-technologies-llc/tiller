use leptos::prelude::*;
use tiller_client::{MachineDeed, ServiceRow};

use crate::{
    controls::ActionButton,
    link::{Feed, expect_link},
    parts::{card::Card, toned},
};

#[component]
pub fn Services() -> impl IntoView {
    let rows = expect_link().follow(Feed::Printer, ServiceRow::all);
    let is_known = Memo::new(move |_| rows.read().is_some());
    let names = Memo::new(move |_| {
        rows.read()
            .iter()
            .flatten()
            .map(|row| row.name.clone())
            .collect::<Vec<_>>()
    });

    view! {
        <Show when=move || is_known.get()>
            <Card title=ServiceRow::TITLE>
                <Show
                    when=move || !names.read().is_empty()
                    fallback=|| view! { <p class="quiet">{ServiceRow::NONE}</p> }
                >
                    <ul class="machine-rows">
                        <For each=move || names.get() key=Clone::clone let(name)>
                            <Service name rows />
                        </For>
                    </ul>
                </Show>
            </Card>
        </Show>
    }
}

#[component]
fn Service(name: String, rows: Memo<Option<Vec<ServiceRow>>>) -> impl IntoView {
    let row = Memo::new(move |_| {
        rows.read()
            .iter()
            .flatten()
            .find(|row| row.name == name)
            .cloned()
    });
    let deeds = Memo::new(move |_| {
        row.read()
            .as_ref()
            .map_or_else(Vec::new, |row| row.deeds.clone())
    });

    view! {
        <ServiceLine row>
            <For each=move || deeds.get() key=MachineDeed::label let(deed)>
                <ActionButton
                    label=deed.short_label().to_owned()
                    spoken=Some(deed.label())
                    action=deed.action()
                />
            </For>
        </ServiceLine>
    }
}

#[component]
pub fn ServiceLine(
    #[prop(into)] row: Signal<Option<ServiceRow>>,
    children: Children,
) -> impl IntoView {
    let state = move || {
        row.get().map(|row| {
            view! {
                <span class="state" data-tone=toned(row.tone)>
                    {row.headline}
                </span>
            }
        })
    };

    view! {
        <li>
            <span class="machine-row-text">
                <span class="machine-row-name">
                    {move || row.read().as_ref().map(|row| row.name.clone())}
                </span>
                <span class="row-words">{move || row.read().as_ref().map(|row| row.about)}</span>
            </span>
            {state}
            <span class="machine-row-deeds">{children()}</span>
        </li>
    }
}
