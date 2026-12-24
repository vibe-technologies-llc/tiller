use leptos::prelude::*;
use wasm_bindgen::{JsCast as _, closure::Closure};
use web_sys::{ScrollIntoViewOptions, ScrollLogicalPosition, VisualViewport};

const PINCHED: f64 = 0.01;
const ROUNDING: f64 = 1.0;
const LOW: f64 = 480.0;

#[derive(Clone, Copy, Debug)]
struct Viewport {
    layout_height: f64,
    height: f64,
    offset_top: f64,
    scale: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Uncovered {
    top: f64,
    height: f64,
}

impl Uncovered {
    fn of(viewport: Viewport) -> Option<Self> {
        let is_pinched = (viewport.scale - 1.0).abs() > PINCHED;
        let is_covered = viewport.layout_height - viewport.height > ROUNDING;

        (is_covered && !is_pinched).then(|| Self {
            top: viewport.offset_top.max(0.0),
            height: viewport.height,
        })
    }

    fn is_another_height_than(self, before: Option<Self>) -> bool {
        before.is_none_or(|before| (before.height - self.height).abs() > ROUNDING)
    }

    pub fn is_low(self) -> bool {
        self.height <= LOW
    }

    pub fn css(self) -> String {
        let Self { top, height } = self;

        format!("--uncovered:{height}px;height:{height}px;top:{top}px;")
    }
}

pub fn follow_the_uncovered() -> ReadSignal<Option<Uncovered>> {
    let (uncovered, set_uncovered) = signal(None);

    if let Some(seen) = window().visual_viewport() {
        let look = {
            let seen = seen.clone();

            move || {
                let now = measure(&seen).and_then(Uncovered::of);

                let before = uncovered.get_untracked();

                if now == before {
                    return;
                }

                set_uncovered.set(now);

                if now.is_some_and(|now| now.is_another_height_than(before)) {
                    request_animation_frame(keep_the_focus_in_sight);
                }
            }
        };

        look();

        let told = Closure::<dyn Fn()>::new(look);

        seen.set_onresize(Some(told.as_ref().unchecked_ref()));
        seen.set_onscroll(Some(told.as_ref().unchecked_ref()));

        let listening = StoredValue::new_local((seen, told));

        on_cleanup(move || {
            listening.try_with_value(|(seen, _)| {
                seen.set_onresize(None);
                seen.set_onscroll(None);
            });
        });
    }

    uncovered
}

fn keep_the_focus_in_sight() {
    if let Some(focused) = document().active_element() {
        let nearest = ScrollIntoViewOptions::new();

        nearest.set_block(ScrollLogicalPosition::Nearest);

        focused.scroll_into_view_with_scroll_into_view_options(&nearest);
    }
}

fn measure(seen: &VisualViewport) -> Option<Viewport> {
    let layout = document().document_element()?;

    Some(Viewport {
        layout_height: f64::from(layout.client_height()),
        height: seen.height(),
        offset_top: seen.offset_top(),
        scale: seen.scale(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYBOARD_CLOSED: Viewport = Viewport {
        layout_height: 664.0,
        height: 664.0,
        offset_top: 0.0,
        scale: 1.0,
    };
    const KEYBOARD_OPEN: Viewport = Viewport {
        height: 372.0,
        ..KEYBOARD_CLOSED
    };

    #[test]
    fn a_page_with_nothing_over_it_keeps_its_own_height() {
        let fraction_off = Viewport {
            height: 663.666_687,
            ..KEYBOARD_CLOSED
        };
        let toolbar_gone = Viewport {
            height: 745.0,
            ..KEYBOARD_CLOSED
        };

        assert_eq!(Uncovered::of(KEYBOARD_CLOSED), None);
        assert_eq!(Uncovered::of(fraction_off), None);
        assert_eq!(Uncovered::of(toolbar_gone), None);
    }

    #[test]
    fn a_keyboard_leaves_the_page_the_height_above_it() {
        let uncovered = Uncovered::of(KEYBOARD_OPEN).unwrap();

        assert_eq!(
            uncovered,
            Uncovered {
                top: 0.0,
                height: 372.0
            }
        );
        assert!(uncovered.is_low());
        assert_eq!(uncovered.css(), "--uncovered:372px;height:372px;top:0px;");
    }

    #[test]
    fn the_page_goes_along_when_safari_scrolls_it_to_the_field() {
        let scrolled = Viewport {
            offset_top: 292.0,
            ..KEYBOARD_OPEN
        };

        assert_eq!(
            Uncovered::of(scrolled),
            Some(Uncovered {
                top: 292.0,
                height: 372.0
            })
        );
    }

    #[test]
    fn a_pinched_page_is_not_squeezed_into_what_is_zoomed_at() {
        let pinched = Viewport {
            height: 332.0,
            offset_top: 120.0,
            scale: 2.0,
            ..KEYBOARD_CLOSED
        };

        assert_eq!(Uncovered::of(pinched), None);
    }

    #[test]
    fn a_tall_phone_keeps_its_navigation_above_the_keyboard() {
        let tall = Viewport {
            layout_height: 832.0,
            height: 496.0,
            ..KEYBOARD_CLOSED
        };

        assert!(!Uncovered::of(tall).unwrap().is_low());
    }

    #[test]
    fn the_stylesheet_calls_the_same_height_low() {
        let rules = include_str!("../../tiller.css");

        assert!(rules.contains(&format!("(max-height: {LOW}px)")));
    }
}
