use leptos::prelude::*;
use tiller_client::{MachineNote, Tone};

use crate::{
    link::{Feed, expect_link},
    parts::{
        icon::{Glyph, Icon},
        toned,
    },
};

#[component]
pub fn Notes() -> impl IntoView {
    let notes = expect_link().follow(Feed::Printer, MachineNote::all);

    view! { <NoteList notes /> }
}

#[component]
pub fn NoteList(#[prop(into)] notes: Signal<Vec<MachineNote>>) -> impl IntoView {
    let list = move || {
        notes
            .get()
            .into_iter()
            .map(|note| {
                let icon = if note.tone == Tone::Quiet {
                    Icon::Waiting
                } else {
                    Icon::Warning
                };

                view! {
                    <li class="banner" data-tone=toned(note.tone)>
                        <Glyph icon />
                        <h2>{note.title}</h2>
                        <p>{note.words}</p>
                    </li>
                }
            })
            .collect_view()
    };

    move || {
        (!notes.read().is_empty()).then(|| {
            view! {
                <ul class="machine-notes" aria-label=MachineNote::TITLE>
                    {list}
                </ul>
            }
        })
    }
}
