use leptos::{ev::PointerEvent, prelude::*};
use tiller_client::Mark;
use wasm_bindgen::JsCast as _;
use web_sys::Element;

pub fn labels(marks: &[Mark], side: &str, whole: f64) -> impl IntoView + use<> {
    marks
        .iter()
        .map(|mark| {
            let place = format!("{side}:{:.2}%", mark.at / whole * 100.0);

            view! { <span style=place>{mark.label.clone()}</span> }
        })
        .collect_view()
}

pub fn share_under(event: &PointerEvent) -> Option<f64> {
    let area = event
        .current_target()
        .and_then(|target| target.dyn_into::<Element>().ok())?
        .get_bounding_client_rect();
    let share = (f64::from(event.client_x()) - area.left()) / area.width();

    share.is_finite().then(|| share.clamp(0.0, 1.0))
}
