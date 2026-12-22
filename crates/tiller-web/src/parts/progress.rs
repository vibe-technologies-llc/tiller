use leptos::prelude::*;
use tiller_client::Tone;

use super::toned;

#[component]
pub fn Progress(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] fraction: Signal<f64>,
    #[prop(into)] shown: Signal<String>,
    #[prop(optional, into)] tone: Option<Signal<Tone>>,
) -> impl IntoView {
    let percent = move || fraction.get().clamp(0.0, 1.0) * 100.0;
    let tone = move || toned(tone.map_or(Tone::Good, |tone| tone.get()));

    view! {
        <div
            class="progress"
            data-tone=tone
            role="progressbar"
            aria-label=label
            aria-valuemin="0"
            aria-valuemax="100"
            aria-valuenow=move || format!("{:.0}", percent().floor())
            aria-valuetext=shown
        >
            <div class="progress-done" style=move || format!("width:{:.2}%", percent())></div>
        </div>
    }
}
