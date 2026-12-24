use std::fmt::Write as _;

use leptos::{
    ev::{KeyboardEvent, PointerEvent},
    html,
    prelude::*,
};
use tiller_client::{BedShape, DrawnSurface, Flatness, Nudge, Piece, Probed, SurfaceView, Turn};

use super::{
    legend::Reading,
    room::{follow_the_width, is_a_finger, place_under},
};
use crate::parts::{
    button::{Button, IconButton, Look},
    choice::Choice,
    icon::Icon,
};

const TALLER_BY: f64 = 0.72;
const LOWEST: f64 = 260.0;
const HIGHEST: f64 = 420.0;
const A_DRAG_BEGINS_AFTER: f64 = 4.0;

#[derive(Clone, Copy)]
struct Drag {
    last: [f64; 2],
    has_begun: bool,
}

#[derive(Clone, Copy)]
struct Hand {
    area: NodeRef<html::Div>,
    drawn: Memo<DrawnSurface>,
    looked_at: RwSignal<SurfaceView>,
    pointed: RwSignal<Option<Probed>>,
    drag: RwSignal<Option<Drag>>,
}

impl Hand {
    fn point_at(self, at: [f64; 2]) {
        self.pointed
            .set(self.drawn.with_untracked(|drawn| drawn.point_under(at)));
    }

    fn take(self, event: &PointerEvent) {
        let Some(at) = place_under(event).filter(|_| event.button() == 0) else {
            return;
        };

        if let Some(area) = self.area.get_untracked() {
            let _without_it_the_drag_ends_at_the_edge =
                area.set_pointer_capture(event.pointer_id());
        }

        self.drag.set(Some(Drag {
            last: at,
            has_begun: false,
        }));
        self.point_at(at);
    }

    fn move_on(self, event: &PointerEvent) {
        let Some(at) = place_under(event) else {
            return;
        };

        let Some(held) = self.drag.get_untracked() else {
            self.point_at(at);
            return;
        };

        let by = [at[0] - held.last[0], at[1] - held.last[1]];

        if held.has_begun || by[0].hypot(by[1]) >= A_DRAG_BEGINS_AFTER {
            self.pointed.set(None);
            self.looked_at.update(|view| *view = view.dragged(by));
            self.drag.set(Some(Drag {
                last: at,
                has_begun: true,
            }));
        }
    }

    fn let_go(self) {
        self.drag.set(None);
    }

    fn lose(self) {
        self.let_go();
        self.pointed.set(None);
    }

    fn leave(self, event: &PointerEvent) {
        if self.drag.get_untracked().is_none() && !is_a_finger(event) {
            self.pointed.set(None);
        }
    }

    fn press_key(self, event: &KeyboardEvent) {
        if let Some(turned) = turned_by(&event.key(), self.looked_at.get_untracked()) {
            event.prevent_default();
            self.looked_at.set(turned);
        }
    }
}

#[component]
pub fn BedSurface(
    #[prop(into)] shape: Signal<BedShape>,
    looked_at: RwSignal<SurfaceView>,
) -> impl IntoView {
    let area = NodeRef::<html::Div>::new();
    let width = follow_the_width(area);

    let height = Memo::new(move |_| (width.get() * TALLER_BY).clamp(LOWEST, HIGHEST).round());
    let drawn = Memo::new(move |_| {
        shape.with(|shape| shape.surface(looked_at.get(), width.get(), height.get()))
    });
    let hand = Hand {
        area,
        drawn,
        looked_at,
        pointed: RwSignal::new(None),
        drag: RwSignal::new(None),
    };

    let under = Memo::new(move |_| {
        let point = hand.pointed.get()?;
        let place = drawn.read().place_of(point)?;

        Some((place, shape.with(|shape| shape.reading(point))?))
    });
    let is_turning = Memo::new(move |_| hand.drag.get().is_some_and(|drag| drag.has_begun));

    let spoken = move || {
        format!(
            "{}. {}. The arrow keys turn it.",
            BedShape::TITLE,
            looked_at.read().turn.in_words()
        )
    };
    let in_words = move || {
        shape
            .with(Flatness::of)
            .map_or_default(|flatness| flatness.in_words())
    };
    let ring = move || {
        under
            .get()
            .map(|([x, y], _)| view! { <circle class="bed-pointed" cx=x cy=y r="6" /> })
    };
    let reading = move || {
        under.get().map(|([x, _], reading)| {
            let is_to_the_left = x * 2.0 > width.get();

            view! { <Reading reading is_to_the_left /> }
        })
    };

    view! {
        <figure class="bed-picture">
            <div
                class="bed-surface"
                data-turning=is_turning
                node_ref=area
                tabindex="0"
                role="group"
                aria-label=spoken
                style=move || format!("height:{}px", height.get())
                on:pointerdown=move |event| hand.take(&event)
                on:pointermove=move |event| hand.move_on(&event)
                on:pointerup=move |_| hand.let_go()
                on:pointercancel=move |_| hand.lose()
                on:pointerleave=move |event| hand.leave(&event)
                on:focusout=move |_| hand.lose()
                on:keydown=move |event| hand.press_key(&event)
            >
                <svg
                    viewBox=move || format!("0 0 {} {}", width.get(), height.get())
                    role="img"
                    aria-label=in_words
                >
                    <g inner_html=move || drawn.with(below)></g>
                    {move || drawn.with(side_names)}
                    <g inner_html=move || drawn.with(|drawn| painted(&drawn.pieces))></g>
                    {move || drawn.with(extremes)}
                    {ring}
                </svg>
                {reading}
            </div>
        </figure>
        <SurfaceControls looked_at />
        <p class="unseen" aria-live="polite">
            {move || looked_at.read().turn.in_words()}
        </p>
    }
}

#[component]
fn SurfaceControls(looked_at: RwSignal<SurfaceView>) -> impl IntoView {
    let nudges = Nudge::ALL
        .map(|nudge| {
            view! {
                <IconButton
                    label=nudge.label()
                    icon=Icon::from(nudge)
                    on_press=move |()| looked_at.update(|view| *view = view.nudged(nudge))
                />
            }
        })
        .collect_view();
    let exaggerations = SurfaceView::EXAGGERATIONS.map(str::to_owned).to_vec();

    view! {
        <div class="surface-controls">
            <div class="cluster surface-turns">
                {nudges}
                <Button
                    label=Turn::BACK
                    look=Look::Bare
                    on_press=move |()| looked_at.update(|view| *view = view.turned_back())
                />
            </div>
            <Choice
                label=SurfaceView::EXAGGERATED
                names=exaggerations
                chosen=Signal::derive(move || looked_at.read().exaggeration)
                on_choose=move |index| looked_at.update(|view| *view = view.exaggerated(index))
            />
        </div>
    }
}

fn turned_by(key: &str, view: SurfaceView) -> Option<SurfaceView> {
    let nudge = match key {
        "ArrowLeft" => Nudge::Left,
        "ArrowRight" => Nudge::Right,
        "ArrowUp" => Nudge::Higher,
        "ArrowDown" => Nudge::Lower,
        "Home" => return Some(view.turned_back()),
        _ => return None,
    };

    Some(view.nudged(nudge))
}

fn path(corners: &[[f64; 2]]) -> String {
    let mut path = String::new();

    for (index, [x, y]) in corners.iter().enumerate() {
        let step = if index == 0 { 'M' } else { 'L' };
        let _a_string_takes_everything = write!(path, "{step}{x} {y}");
    }

    path
}

fn below(drawn: &DrawnSurface) -> String {
    let posts: String = drawn.posts.iter().map(|post| path(post)).collect();

    format!(
        "<path class=\"bed-floor\" d=\"{}\"/><path class=\"bed-posts\" d=\"{posts}\"/>",
        path(&drawn.floor)
    )
}

fn painted(pieces: &[Piece]) -> String {
    pieces
        .iter()
        .map(|piece| match piece {
            Piece::Patch { corners, shade } => format!(
                "<path fill=\"var(--height-{shade})\" d=\"{}z\"/>",
                path(corners)
            ),

            Piece::Line { from, to } => {
                format!("<path class=\"bed-line\" d=\"{}\"/>", path(&[*from, *to]))
            }
        })
        .collect()
}

fn side_names(drawn: &DrawnSurface) -> impl IntoView + use<> {
    drawn
        .sides
        .iter()
        .map(|side| {
            view! {
                <text class="bed-side" x=side.at[0] y=side.at[1]>
                    {side.name}
                </text>
            }
        })
        .collect_view()
}

fn extremes(drawn: &DrawnSurface) -> impl IntoView + use<> {
    drawn
        .extremes
        .iter()
        .map(|extreme| {
            view! {
                <circle class="bed-extreme" cx=extreme.at[0] cy=extreme.at[1] r="4" />
                <text class="bed-extreme-name" x=extreme.name_at[0] y=extreme.name_at[1]>
                    {extreme.name.clone()}
                </text>
            }
        })
        .collect_view()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_turn_the_bed_and_other_keys_stay_with_the_page() {
        let first = SurfaceView::default();

        let turned = turned_by("ArrowLeft", first).unwrap();

        assert_ne!(turned, first);
        assert_eq!(turned_by("ArrowRight", turned), Some(first));
        assert_eq!(turned_by("Home", turned), Some(first));
        assert_eq!(turned_by("Tab", first), None);
    }

    #[test]
    fn patches_are_painted_in_the_shades_of_the_theme_from_the_back_to_the_front() {
        let pieces = [
            Piece::Patch {
                corners: vec![[0.0, 0.0], [10.5, 0.0], [5.0, 8.0]],
                shade: 3,
            },
            Piece::Line {
                from: [0.0, 0.0],
                to: [10.5, 0.0],
            },
        ];

        assert_eq!(
            painted(&pieces),
            "<path fill=\"var(--height-3)\" d=\"M0 0L10.5 0L5 8z\"/><path class=\"bed-line\" \
             d=\"M0 0L10.5 0\"/>"
        );
    }
}
