use leptos::{
    ev::{KeyboardEvent, PointerEvent, WheelEvent},
    html,
    prelude::*,
};
use tiller_client::{
    Hue, Nudge, PaintedArea, Viewer, ViewerFace, ViewerGrip, ViewerInks, ViewerScene, ViewerStep,
};
use web_sys::Element;

use super::{Seen, studio::Studio};
use crate::{
    browser::{every_second, pixels_for_one},
    pages::bed_mesh::{follow_the_width, place_under},
};

const TALLER_BY: f64 = 0.74;
const LOWEST: f64 = 260.0;
const HIGHEST: f64 = 600.0;
const A_TURN_OF_THE_WHEEL: f64 = 0.002;
const GLACIER: [Hue; 4] = [
    Hue(0x0013_1313),
    Hue(0x002e_2e2e),
    Hue(0x00a3_a3a3),
    Hue(0x00ed_eded),
];

#[derive(Clone, Copy)]
struct Hand {
    seen: Seen,
    area: Memo<PaintedArea>,
    grip: RwSignal<ViewerGrip>,
}

impl Hand {
    fn take(self, event: &PointerEvent) {
        let Some(at) = place_under(event) else {
            return;
        };

        if let Some(area) = event
            .current_target()
            .and_then(|area| wasm_bindgen::JsCast::dyn_into::<Element>(area).ok())
        {
            let _without_it_the_drag_ends_at_the_edge =
                area.set_pointer_capture(event.pointer_id());
        }

        self.grip.update(|grip| grip.take(event.pointer_id(), at));
    }

    fn move_on(self, event: &PointerEvent) {
        let Some(at) = place_under(event) else {
            return;
        };
        let mut grip = self.grip.get_untracked();

        let is_aside = event.shift_key() || event.buttons() > 1;
        let camera = self.seen.viewer.read_untracked().camera();

        let moved = grip.move_on(
            event.pointer_id(),
            at,
            is_aside,
            camera,
            self.area.get_untracked(),
        );

        if let Some(camera) = moved {
            self.grip.set(grip);
            self.seen.change(|viewer| viewer.look_from(camera));
        }
    }

    fn let_go(self, event: &PointerEvent) {
        self.grip.update(|grip| grip.let_go(event.pointer_id()));
    }

    fn roll(self, event: &WheelEvent) {
        if !(event.ctrl_key() || event.meta_key()) {
            return;
        }

        event.prevent_default();

        let times = (-event.delta_y() * A_TURN_OF_THE_WHEEL)
            .clamp(-0.5, 0.5)
            .exp();
        let area = self.area.get_untracked();

        if let Some(at) = place_under(event) {
            self.seen
                .change(|viewer| viewer.look_from(viewer.camera().closer_to(times, at, area)));
        }
    }

    fn press_key(self, event: &KeyboardEvent) {
        let is_for_the_browser = event.ctrl_key() || event.meta_key() || event.alt_key();

        if let Some(step) = step_by(&event.key()).filter(|_| !is_for_the_browser) {
            event.prevent_default();
            self.seen.change(|viewer| viewer.step(step));
        }
    }
}

pub fn follow_the_scene(
    seen: Seen,
    inks: Memo<ViewerInks>,
    area: Memo<PaintedArea>,
    pixels_for_one: f64,
) -> Memo<Option<ViewerScene>> {
    seen.follow(move |_, viewer| viewer.scene(inks.get(), area.get(), pixels_for_one))
}

#[component]
pub fn ViewerCanvas(
    seen: Seen,
    #[prop(into)] in_words: Signal<String>,
    #[prop(into)] keys: Signal<String>,
) -> impl IntoView {
    let frame = NodeRef::<html::Div>::new();
    let canvas = NodeRef::<html::Canvas>::new();
    let width = follow_the_width(frame);
    let area = Memo::new(move |_| {
        let width = width.get();

        PaintedArea {
            width,
            height: (width * TALLER_BY).clamp(LOWEST, HIGHEST).round(),
        }
    });

    let second = every_second();
    let inks = Memo::new(move |_| {
        second.track();
        frame.get().map_or_else(usual_inks, |frame| inks_on(&frame))
    });
    let scene = follow_the_scene(seen, inks, area, pixels_for_one());
    let studio = Studio::with(canvas);
    let hand = Hand {
        seen,
        area,
        grip: RwSignal::default(),
    };

    Effect::new(move |_| studio.show(scene.get()));

    let is_dragging = Memo::new(move |_| hand.grip.read().is_dragging());
    let face = Memo::new(move |_| match seen.viewer.read().camera().face {
        ViewerFace::FromAbove => "above",
        ViewerFace::InSpace => "space",
    });

    view! {
        <div
            class="viewer-picture"
            data-dragging=is_dragging
            data-face=face
            node_ref=frame
            tabindex="0"
            role="group"
            aria-label=move || format!("{}. {}", Viewer::PICTURE, keys.get())
            style=move || format!("height:{}px", area.read().height)
            on:pointerdown=move |event| hand.take(&event)
            on:pointermove=move |event| hand.move_on(&event)
            on:pointerup=move |event| hand.let_go(&event)
            on:pointercancel=move |event| hand.let_go(&event)
            on:contextmenu=move |event| {
                if hand.grip.read_untracked().is_dragging() {
                    event.prevent_default();
                }
            }
            on:wheel=move |event| hand.roll(&event)
            on:keydown=move |event| hand.press_key(&event)
        >
            <canvas node_ref=canvas role="img" aria-label=in_words></canvas>
        </div>
    }
}

fn step_by(key: &str) -> Option<ViewerStep> {
    Some(match key {
        "ArrowLeft" => ViewerStep::Aside(Nudge::Left),
        "ArrowRight" => ViewerStep::Aside(Nudge::Right),
        "ArrowUp" => ViewerStep::Aside(Nudge::Higher),
        "ArrowDown" => ViewerStep::Aside(Nudge::Lower),
        "+" | "=" => ViewerStep::Closer,
        "-" => ViewerStep::Farther,
        "Home" | "0" => ViewerStep::Whole,
        "PageUp" => ViewerStep::LayerUp,
        "PageDown" => ViewerStep::LayerDown,
        _ => return None,
    })
}

fn usual_inks() -> ViewerInks {
    let [paper, border, muted, text] = GLACIER;

    ViewerInks::on(paper, border, muted, text)
}

fn inks_on(frame: &Element) -> ViewerInks {
    let style = window().get_computed_style(frame).ok().flatten();
    let hue = |name: &str| {
        style
            .as_ref()
            .and_then(|style| style.get_property_value(name).ok())
            .and_then(|words| Hue::from_css(&words))
    };
    let told = (
        hue("--panel"),
        hue("--border"),
        hue("--muted"),
        hue("--text"),
    );

    match told {
        (Some(paper), Some(border), Some(muted), Some(text)) => {
            ViewerInks::on(paper, border, muted, text)
        }

        _ => usual_inks(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_move_the_picture_and_the_others_stay_with_the_page() {
        assert_eq!(step_by("ArrowLeft"), Some(ViewerStep::Aside(Nudge::Left)));
        assert_eq!(step_by("PageUp"), Some(ViewerStep::LayerUp));
        assert_eq!(step_by("Tab"), None);
        assert_eq!(step_by("Escape"), None);
    }
}
