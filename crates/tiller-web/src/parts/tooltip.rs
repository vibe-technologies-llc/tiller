use leptos::{
    ev::{FocusEvent, KeyboardEvent, PointerEvent},
    html,
    prelude::*,
};
use wasm_bindgen::JsCast as _;
use web_sys::Element;

const ROOM_ABOVE: f64 = 96.0;
const HALF_OF_THE_WIDEST: f64 = 128.0;
const GAP: f64 = 8.0;
const MOUSE: &str = "mouse";

#[derive(Clone, Copy)]
pub struct Tip {
    text: Signal<Option<String>>,
    place: RwSignal<Option<Place>>,
    around: NodeRef<html::Span>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    centre: f64,
    edge: f64,
    is_above: bool,
}

impl Place {
    fn beside(left: f64, width: f64, top: f64, bottom: f64, screen: (f64, f64)) -> Self {
        let (screen_width, screen_height) = screen;
        let is_above = top >= ROOM_ABOVE;
        let middle = left + width / 2.0;
        let rightmost = (screen_width - HALF_OF_THE_WIDEST).max(HALF_OF_THE_WIDEST);

        Self {
            centre: middle.clamp(HALF_OF_THE_WIDEST, rightmost),
            edge: if is_above {
                screen_height - top + GAP
            } else {
                bottom + GAP
            },
            is_above,
        }
    }

    fn style(self) -> String {
        let side = if self.is_above { "bottom" } else { "top" };

        format!("left:{}px;{side}:{}px", self.centre, self.edge)
    }
}

impl Tip {
    pub fn show(self) {
        let Some(around) = self.around.get_untracked() else {
            return;
        };

        let bounds = around.get_bounding_client_rect();
        let side = |length: Result<_, _>| {
            length
                .ok()
                .and_then(|length: wasm_bindgen::JsValue| length.as_f64())
                .unwrap_or_default()
        };
        let screen = (side(window().inner_width()), side(window().inner_height()));

        self.place.set(Some(Place::beside(
            bounds.left(),
            bounds.width(),
            bounds.top(),
            bounds.bottom(),
            screen,
        )));
    }

    fn hide(self) {
        if self.place.try_get_untracked().flatten().is_some() {
            self.place.set(None);
        }
    }
}

#[component]
pub fn Tipped<C>(
    #[prop(into)] text: Signal<Option<String>>,
    #[prop(into)] id: String,
    children: C,
) -> impl IntoView
where
    C: FnOnce(Tip) -> AnyView + 'static,
{
    let tip = Tip {
        text,
        place: RwSignal::new(None),
        around: NodeRef::new(),
    };

    let on_enter = move |event: PointerEvent| {
        if event.pointer_type() == MOUSE {
            tip.show();
        }
    };
    let on_focus = move |event: FocusEvent| {
        let is_by_keyboard = event
            .target()
            .and_then(|target| target.dyn_into::<Element>().ok())
            .is_some_and(|element| element.matches(":focus-visible").unwrap_or(false));

        if is_by_keyboard {
            tip.show();
        }
    };
    let on_key = move |event: KeyboardEvent| {
        if event.key() == "Escape" {
            tip.hide();
        }
    };

    let bubble = move || {
        let place = tip.place.get();
        let text = tip.text.get();

        place.zip(text).map(|(place, text)| {
            view! {
                <span class="tip" style=place.style() aria-hidden="true">
                    {text}
                </span>
            }
        })
    };

    view! {
        <span
            class="tipped"
            node_ref=tip.around
            on:pointerenter=on_enter
            on:pointerleave=move |_| tip.hide()
            on:focusin=on_focus
            on:focusout=move |_| tip.hide()
            on:keydown=on_key
        >
            {children(tip)}
            <span class="unseen" id=id>
                {move || text.get()}
            </span>
            {bubble}
        </span>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE: (f64, f64) = (360.0, 800.0);

    #[test]
    fn a_tip_stays_on_the_screen_and_moves_below_what_is_at_the_top() {
        let at_the_edge = Place::beside(320.0, 32.0, 400.0, 444.0, PHONE);
        let at_the_top = Place::beside(100.0, 40.0, 10.0, 54.0, PHONE);

        assert_eq!(at_the_edge.style(), "left:232px;bottom:408px");
        assert_eq!(at_the_top.style(), "left:128px;top:62px");
    }
}
