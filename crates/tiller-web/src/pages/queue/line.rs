use leptos::prelude::*;
use tiller_client::{FilePath, QueueDeed, QueueRow};
use web_sys::MouseEvent;

use crate::{
    parts::{
        icon::{Glyph, Icon},
        picture::Picture,
    },
    routes::Route,
};

pub type Refusals = [Option<String>; 2];

fn path_to(file: &str) -> Option<String> {
    FilePath::of_a_gcode(file).map(|file| Route::path_to_file(&file))
}

#[component]
pub fn QueueLine(
    #[prop(into)] row: Signal<QueueRow>,
    #[prop(into)] refused: Signal<Refusals>,
    #[prop(into)] on_count: Callback<QueueDeed>,
    #[prop(into)] on_deeds: Callback<MouseEvent>,
) -> impl IntoView {
    let picture = Memo::new(move |_| row.with(|row| row.picture.clone()));
    let read = move |look: fn(&QueueRow) -> String| Memo::new(move |_| row.with(look));

    let name = read(|row| row.name.clone());
    let beside = read(QueueRow::place);
    let is_named = Memo::new(move |_| row.with(|row| row.by.is_some()));
    let href = move || row.with(|row| path_to(&row.file));
    let note = Memo::new(move |_| row.with(|row| row.note));
    let each = Memo::new(move |_| row.with(|row| row.time_each.clone()));
    let is_being_started = Memo::new(move |_| row.with(|row| row.is_being_started));

    let place = move || {
        match note.get() {
        Some(_) => view! {
            <span class="file-place state" data-tone=if is_being_started.get() { "good" } else { "quiet" }>
                {beside}
            </span>
        }
        .into_any(),
        None => view! { <span class="file-place" data-named=is_named>{beside}</span> }.into_any(),
    }
    };

    view! {
        <span class="queue-grip" data-held=is_being_started aria-hidden="true">
            <Glyph icon=Icon::Grip />
        </span>
        <span class="file-picture">
            <Picture path=picture />
        </span>
        <span class="file-name">
            <a href=href tabindex="-1" draggable="false">
                {name}
            </a>
            {place}
            <span class="file-short">{read(|row| row.in_short.clone())}</span>
        </span>
        <span class="queue-count">
            <CountButton
                deed=QueueDeed::OneLess
                name
                refused=move || refused.read()[0].clone()
                on_count
            />
            <span class="number">{move || format!("×{}", row.read().count)}</span>
            <CountButton
                deed=QueueDeed::OneMore
                name
                refused=move || refused.read()[1].clone()
                on_count
            />
        </span>
        <span class="file-cell queue-time">
            {read(|row| row.time.clone())}
            {move || {
                each.get().map(|each| view! { <span class="queue-each">{each} " each"</span> })
            }}
        </span>
        <span class="file-cell queue-filament">{read(|row| row.filament.clone())}</span>
        <span class="file-cell">{read(|row| row.ends.clone())}</span>
        <button
            type="button"
            class="icon-button file-deeds"
            tabindex="-1"
            aria-haspopup="menu"
            aria-label=move || format!("What can be done with {}", name.read())
            on:click=move |event| on_deeds.run(event)
        >
            <Glyph icon=Icon::Deeds />
        </button>
    }
}

#[component]
fn CountButton(
    deed: QueueDeed,
    name: Memo<String>,
    #[prop(into)] refused: Signal<Option<String>>,
    on_count: Callback<QueueDeed>,
) -> impl IntoView {
    let label = move || format!("{} of {}", deed.label(), name.read());

    view! {
        <button
            type="button"
            class="icon-button"
            tabindex="-1"
            aria-label=label
            title=move || refused.get()
            aria-disabled=move || refused.read().is_some().then_some("true")
            on:click=move |_| on_count.run(deed)
        >
            <Glyph icon=deed.icon() />
        </button>
    }
}
