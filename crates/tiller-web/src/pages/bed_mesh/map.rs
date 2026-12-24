use leptos::{
    ev::{KeyboardEvent, PointerEvent},
    html,
    prelude::*,
};
use tiller_client::{BedShape, DrawnMap, FlatMap, Flatness, MapSide, Neighbour, Probed};

use super::{
    legend::Reading,
    room::{follow_the_width, is_a_finger, place_under},
};

const TALLEST: f64 = 460.0;
const ROUNDING: f64 = 3.0;
const ROUND_FROM: f64 = 12.0;

#[component]
pub fn BedMap(#[prop(into)] shape: Signal<BedShape>) -> impl IntoView {
    let area = NodeRef::<html::Div>::new();
    let width = follow_the_width(area);
    let pointed = RwSignal::new(None::<Probed>);

    let drawn = Memo::new(move |_| {
        let map = FlatMap {
            width: width.get(),
            tallest: TALLEST,
        };

        shape.with(|shape| map.draw(shape))
    });
    let under = Memo::new(move |_| {
        let point = pointed.get()?;

        Some((
            drawn.read().cell_of(point)?.clone(),
            shape.with(|shape| shape.reading(point))?,
        ))
    });

    let point = move |event: PointerEvent| {
        let at = place_under(&event);

        pointed.set(drawn.with_untracked(|drawn| drawn.point_under(at?)));
    };
    let on_key = move |event: KeyboardEvent| {
        let from = pointed.get_untracked();
        let moved = shape.with_untracked(|shape| moved_by(&event.key(), from, shape));
        let is_leaving = event.key() == "Escape" && from.is_some();

        if moved.is_some() || is_leaving {
            event.prevent_default();
            pointed.set(moved);
        }
    };
    let in_words = move || {
        shape
            .with(Flatness::of)
            .map_or_default(|flatness| flatness.in_words())
    };

    view! {
        <figure class="bed-picture">
            <div
                class="bed-map"
                node_ref=area
                tabindex="0"
                role="group"
                aria-label="The bed from above. The arrow keys read its points."
                on:pointermove=point
                on:pointerdown=point
                on:pointerleave=move |event| {
                    if !is_a_finger(&event) {
                        pointed.set(None);
                    }
                }
                on:pointercancel=move |_| pointed.set(None)
                on:focusout=move |_| pointed.set(None)
                on:keydown=on_key
            >
                <svg
                    viewBox=move || format!("0 0 {} {}", width.get(), drawn.read().height)
                    role="img"
                    aria-label=in_words
                >
                    <g inner_html=move || drawn.with(cells)></g>
                    {move || drawn.with(names)}
                    {move || {
                        under
                            .get()
                            .map(|(cell, _)| {
                                view! {
                                    <rect
                                        class="bed-pointed"
                                        x=cell.left
                                        y=cell.top
                                        width=cell.width
                                        height=cell.height
                                        rx=rounding(cell.width)
                                    />
                                }
                            })
                    }}
                </svg>
                {move || {
                    under
                        .get()
                        .map(|(cell, reading)| {
                            let is_to_the_left = cell.width.mul_add(0.5, cell.left) * 2.0
                                > width.get();

                            view! { <Reading reading is_to_the_left /> }
                        })
                }}
                <p class="unseen" aria-live="polite">
                    {move || under.get().map(|(_, reading)| reading.in_words())}
                </p>
            </div>
        </figure>
    }
}

fn moved_by(key: &str, from: Option<Probed>, shape: &BedShape) -> Option<Probed> {
    let way = match key {
        "ArrowLeft" => Neighbour::Left,
        "ArrowRight" => Neighbour::Right,
        "ArrowUp" => Neighbour::Back,
        "ArrowDown" => Neighbour::Front,
        "Home" => Neighbour::First,
        "End" => Neighbour::Last,
        _ => return None,
    };

    shape.stepped(from, way)
}

fn rounding(width: f64) -> f64 {
    if width >= ROUND_FROM { ROUNDING } else { 0.0 }
}

fn cells(drawn: &DrawnMap) -> String {
    drawn
        .cells
        .iter()
        .map(|cell| {
            let frame = format!(
                "x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\"",
                cell.left,
                cell.top,
                cell.width,
                cell.height,
                rounding(cell.width)
            );
            let extreme = if cell.is_extreme {
                " class=\"bed-extreme-cell\""
            } else {
                ""
            };
            let number = cell.number.as_ref().map_or_default(|number| {
                format!(
                    "<text class=\"bed-number\" x=\"{:.1}\" y=\"{:.1}\">{number}</text>",
                    cell.width.mul_add(0.5, cell.left),
                    cell.height.mul_add(0.5, cell.top)
                )
            });

            format!(
                "<rect{extreme} fill=\"var(--height-{})\" {frame}/>{number}",
                cell.shade
            )
        })
        .collect::<Vec<_>>()
        .concat()
}

fn names(drawn: &DrawnMap) -> impl IntoView + use<> {
    drawn
        .names
        .iter()
        .map(|name| {
            let is_beside = name.side == MapSide::Beside;

            view! {
                <text class="bed-side" data-beside=is_beside x=name.at[0] y=name.at[1]>
                    {name.name.clone()}
                </text>
            }
        })
        .collect_view()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lowest_point_is_read_first_and_the_arrows_go_on_from_there() {
        let (_, shape) = BedShape::examples().remove(0);

        let first = moved_by("ArrowUp", None, &shape);
        let behind = moved_by("ArrowUp", first, &shape);

        assert_eq!(first, Some([0, 0]));
        assert_eq!(behind, Some([0, 1]));
        assert_eq!(moved_by("End", behind, &shape), Some([4, 1]));
        assert_eq!(moved_by("Tab", behind, &shape), None);
    }

    #[test]
    fn a_cell_holds_its_number_and_the_lowest_and_highest_are_framed() {
        let (_, shape) = BedShape::examples().remove(0);
        let map = FlatMap {
            width: 640.0,
            tallest: TALLEST,
        };

        let written = cells(&map.draw(&shape));

        assert_eq!(written.matches("<rect").count(), 25);
        assert_eq!(written.matches("bed-extreme-cell").count(), 2);
        assert!(written.contains(">-0.32</text>"), "{written}");
        assert!(written.contains("var(--height-1)"));
    }
}
