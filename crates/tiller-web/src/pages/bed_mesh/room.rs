use leptos::{ev::PointerEvent, html, prelude::*};
use wasm_bindgen::JsCast as _;
use web_sys::{Element, MouseEvent};

use crate::browser::on_resize;

const WIDTH_BEFORE_IT_IS_MEASURED: f64 = 480.0;

pub fn follow_the_width(area: NodeRef<html::Div>) -> Signal<f64> {
    let width = RwSignal::new(WIDTH_BEFORE_IT_IS_MEASURED);

    let measure = move || {
        let measured = area
            .get_untracked()
            .map(|area| f64::from(area.client_width()))
            .filter(|measured| *measured >= 1.0);

        if let Some(measured) = measured
            && (measured - width.get_untracked()).abs() > 0.5
        {
            width.set(measured);
        }
    };

    Effect::new(move |_| {
        if let Some(area) = area.get() {
            measure();
            on_resize(&area, measure);
        }
    });

    width.into()
}

pub fn place_under(event: &MouseEvent) -> Option<[f64; 2]> {
    let area = event
        .current_target()
        .and_then(|target| target.dyn_into::<Element>().ok())?
        .get_bounding_client_rect();

    Some([
        f64::from(event.client_x()) - area.left(),
        f64::from(event.client_y()) - area.top(),
    ])
}

pub fn is_a_finger(event: &PointerEvent) -> bool {
    event.pointer_type() == "touch"
}
