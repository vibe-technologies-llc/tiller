use leptos::prelude::*;
use tiller_client::QrCode;

#[allow(clippy::needless_pass_by_value)]
#[component]
pub fn QrPicture(code: QrCode, #[prop(into)] label: String) -> impl IntoView {
    let side = code.side().to_string();

    view! {
        <svg
            class="qr"
            role="img"
            aria-label=label
            viewBox=format!("0 0 {side} {side}")
            shape-rendering="crispEdges"
        >
            <rect width=side.clone() height=side.clone() fill="#fff"></rect>
            <path d=code.svg_path() fill="#000"></path>
        </svg>
    }
}
