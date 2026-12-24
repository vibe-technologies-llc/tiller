use std::fmt::Write as _;

use leptos::{html, prelude::*};
use tiller_client::{DrawnMark, DrawnStrip, StripPicture};

use crate::pages::bed_mesh::follow_the_width;

const ROUNDING: f64 = 0.25;

#[component]
pub fn StripDrawing(#[prop(into)] picture: Signal<Option<StripPicture>>) -> impl IntoView {
    let area = NodeRef::<html::Div>::new();
    let width = follow_the_width(area);

    let drawn = Memo::new(move |_| {
        picture.with(|picture| {
            picture
                .as_ref()
                .map_or_default(|picture| picture.laid_out(width.get()))
        })
    });
    let parts = Memo::new(move |_| {
        picture.with(|picture| {
            picture
                .as_ref()
                .map_or_default(|picture| picture.parts.clone())
        })
    });
    let note = Memo::new(move |_| picture.read().as_ref()?.note.clone());

    view! {
        <div class="strip-drawing">
            <div
                class="strip-area"
                node_ref=area
                role="img"
                aria-label=move || {
                    picture.with(|picture| Some(picture.as_ref()?.in_words.clone()))
                }
            >
                <svg
                    class="strip-lights"
                    height=move || drawn.read().height
                    aria-hidden="true"
                    inner_html=move || lights_of(&drawn.read())
                ></svg>
                {move || drawn.read().marks.iter().map(mark).collect_view()}
            </div>
            <Show when=move || !parts.read().is_empty()>
                <ol class="strip-parts">
                    <For each=move || parts.get() key=|part| format!("{part:?}") let(part)>
                        <li>
                            <span class="strip-part-number">{part.number}</span>
                            <span>{part.name}</span>
                            <span class="quiet">{format!("{}: {}", part.range, part.shows)}</span>
                        </li>
                    </For>
                </ol>
            </Show>
            {move || note.get().map(|note| view! { <p class="quiet">{note}</p> })}
        </div>
    }
}

fn mark(mark: &DrawnMark) -> impl IntoView + use<> {
    let place = format!("left:{}px;top:{}px;width:{}px", mark.x, mark.y, mark.width);

    view! {
        <span class="strip-mark" style=place aria-hidden="true">
            {mark.label.clone()}
        </span>
    }
}

pub fn lights_of(drawn: &DrawnStrip) -> String {
    let mut lights = String::new();
    let side = drawn.side;
    let corner = side * ROUNDING;

    for cell in &drawn.cells {
        let [red, green, blue] = cell.colour;

        let _writing_to_a_string_does_not_fail = write!(
            lights,
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{side:.2}\" height=\"{side:.2}\" \
             rx=\"{corner:.2}\" fill=\"rgb({red} {green} {blue})\"/>",
            cell.x, cell.y,
        );
    }

    lights
}
