use leptos::prelude::*;
use tiller_client::{BedShape, HeightScale, PointReading};

#[component]
pub fn Legend(shape: Signal<BedShape>) -> impl IntoView {
    let scale = Memo::new(move |_| shape.with(HeightScale::of));
    let shades = (0..HeightScale::SHADES)
        .map(|shade| view! { <span style=format!("background:var(--height-{shade})")></span> })
        .collect_view();

    let marks = move || {
        scale
            .get()
            .marks()
            .map(|mark| view! { <span>{mark.label}</span> })
            .collect_view()
    };

    view! {
        <div class="heights-legend">
            <div class="heights-shades" aria-hidden="true">
                {shades}
            </div>
            <div class="heights-marks figures">{marks}</div>
        </div>
    }
}

#[component]
pub fn Reading(reading: PointReading, is_to_the_left: bool) -> impl IntoView {
    view! {
        <div class="readout" aria-hidden="true" data-left=is_to_the_left>
            <p>{reading.place}</p>
            <p class="readout-value number">{reading.height}</p>
            <p>{reading.raw}</p>
        </div>
    }
}
