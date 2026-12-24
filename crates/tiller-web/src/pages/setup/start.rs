use leptos::prelude::*;
use tiller_client::StartLines;

use super::follow_the_setup;
use crate::{
    browser::copy,
    link::expect_link,
    parts::{button::Button, card::Card, changed_lines::ChangedLines},
};

#[component]
pub fn StartOfAPrint() -> impl IntoView {
    let start = follow_the_setup(expect_link(), StartLines::of);

    move || start.get().map(|start| view! { <Lines start /> })
}

#[component]
fn Lines(start: StartLines) -> impl IntoView {
    let told = RwSignal::new("");
    let has_lines = !start.lines.is_empty();
    let label = start.label();

    let copying = start.copied.map(|copied| {
        view! {
            <div class="cluster">
                <Button
                    label=copied.label
                    on_press=move |()| {
                        told.set(
                            if copy(&copied.text) {
                                StartLines::COPIED
                            } else {
                                StartLines::NOT_COPIED
                            },
                        );
                    }
                />
                <span role="status">{told}</span>
            </div>
            <p class="quiet">{copied.about}</p>
        }
    });

    view! {
        <Card title=start.title>
            <p>{start.words}</p>
            {has_lines.then(|| view! { <ChangedLines label lines=Signal::stored(start.lines) /> })}
            {copying}
        </Card>
    }
}
