use leptos::prelude::*;
use tiller_client::{FileCell, FileKind, FileRow};

use super::icon_of;
use crate::parts::{
    icon::{Glyph, Icon},
    picture::Picture,
    toned,
};

#[component]
pub fn FileLine(row: FileRow, href: String) -> impl IntoView {
    let picture = if row.kind == FileKind::Gcode {
        view! { <Picture path=row.picture /> }.into_any()
    } else {
        view! {
            <div class="picture">
                <Glyph icon=icon_of(row.kind) />
            </div>
        }
        .into_any()
    };
    let place = if row.is_being_printed {
        view! {
            <span class="file-place state" data-tone="good">
                {FileRow::BEING_PRINTED}
            </span>
        }
        .into_any()
    } else {
        view! { <span class="file-place">{row.folder}</span> }.into_any()
    };

    view! {
        <span class="file-picture">{picture}</span>
        <span class="file-name">
            <a href=href tabindex="-1" draggable="false">
                {row.name}
            </a>
            {place}
            <span class="file-short">{row.in_short}</span>
        </span>
        {row.cells.into_iter().map(cell).collect_view()}
    }
}

fn cell(cell: FileCell) -> AnyView {
    match cell.outcome {
        Some((outcome, tone)) => view! {
            <span class="file-cell state" data-tone=toned(tone) title=outcome>
                {cell.text}
            </span>
        }
        .into_any(),

        None => view! { <span class="file-cell">{cell.text}</span> }.into_any(),
    }
}

#[component]
pub fn DeedsButton(
    #[prop(into)] label: String,
    #[prop(into)] on_press: Callback<web_sys::MouseEvent>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="icon-button file-deeds"
            tabindex="-1"
            aria-haspopup="menu"
            aria-label=label
            on:click=move |event| on_press.run(event)
        >
            <Glyph icon=Icon::Deeds />
        </button>
    }
}
