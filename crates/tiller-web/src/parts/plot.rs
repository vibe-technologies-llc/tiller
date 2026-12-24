use leptos::{ev::PointerEvent, prelude::*};
use tiller_client::{Mark, Stroke};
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

pub fn path_along(strokes: &[Stroke]) -> String {
    strokes
        .iter()
        .flat_map(|stroke| {
            let last = stroke.last().copied();
            let points = stroke.iter().copied().enumerate().map(|(at, [x, y])| {
                let command = if at == 0 { 'M' } else { 'L' };

                format!("{command}{x} {y}")
            });

            points.chain(last.map(|[x, y]| format!("L{x} {y}")))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_is_drawn_stroke_by_stroke_and_a_single_point_is_a_dot() {
        let strokes = [vec![[0.0, 10.0], [20.0, 12.5]], vec![[40.0, 8.0]]];

        assert_eq!(path_along(&strokes), "M0 10L20 12.5L20 12.5M40 8L40 8");
    }
}
