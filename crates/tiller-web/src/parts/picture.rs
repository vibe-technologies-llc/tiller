use leptos::prelude::*;

use super::icon::{Glyph, Icon};
use crate::link::expect_link;

#[component]
pub fn Picture(#[prop(into)] path: Signal<Option<String>>) -> impl IntoView {
    let is_old = expect_link().is_old();
    let missing = RwSignal::new(None::<String>);

    let shown = Memo::new(move |_| {
        path.get()
            .filter(|path| missing.read().as_ref() != Some(path))
    });

    Effect::new(move |_| {
        if !is_old.get() {
            missing.set(None);
        }
    });

    let picture = move || match shown.get() {
        Some(path) => {
            let source = path.clone();

            view! {
                <img
                    src=source
                    alt=""
                    decoding="async"
                    on:error=move |_| missing.set(Some(path.clone()))
                />
            }
            .into_any()
        }

        None => view! { <Glyph icon=Icon::Viewer /> }.into_any(),
    };

    view! { <div class="picture">{picture}</div> }
}
