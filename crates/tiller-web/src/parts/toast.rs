use leptos::prelude::*;
use tiller_client::{Notice, Notices, Told};

use super::{button::IconButton, icon::Icon};

#[derive(Clone, Copy, Default)]
pub struct Toasts(RwSignal<Notices>);

impl Toasts {
    pub fn show(self, notice: Notice) {
        self.0.update(|notices| notices.tell(notice));
    }
}

#[component]
pub fn ToastPile(toasts: Toasts) -> impl IntoView {
    let notices = toasts.0;

    view! {
        <div class="toasts" role="alert">
            <For
                each=move || notices.with(|notices| notices.told().to_vec())
                key=|told| told.id
                children=move |told: Told| {
                    let id = told.id;
                    let count = told
                        .count()
                        .map(|count| view! { <span class="number">" " {count}</span> });

                    view! {
                        <div class="toast">
                            <div class="toast-text">
                                <p class="toast-title">{told.notice.title} {count}</p>
                                <p class="toast-words">{told.notice.words}</p>
                            </div>
                            <IconButton
                                label="Dismiss"
                                icon=Icon::Close
                                on_press=move |()| notices.update(|notices| notices.dismiss(id))
                            />
                        </div>
                    }
                }
            />
        </div>
    }
}
