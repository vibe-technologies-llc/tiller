use leptos::prelude::*;
use tiller_client::{Notice, Notices, Told};

use super::{button::IconButton, icon::Icon};

#[derive(Clone, Copy, Default)]
pub struct Toasts(RwSignal<Notices>);

impl Toasts {
    pub fn show(self, notice: Notice) {
        self.0.update(|notices| notices.tell(notice));
    }

    pub fn show_quietly(self, news: Notice) {
        self.0.update(|notices| notices.tell_quietly(news));
    }

    #[cfg(test)]
    pub fn quiet_ones(self) -> Vec<String> {
        self.0
            .get_untracked()
            .told()
            .iter()
            .filter(|told| told.is_quiet)
            .map(Told::title)
            .collect()
    }
}

#[component]
pub fn ToastPile(toasts: Toasts) -> impl IntoView {
    view! {
        <div class="toasts">
            <div role="status">
                <ThoseTold toasts are_quiet=true />
            </div>
            <div role="alert">
                <ThoseTold toasts are_quiet=false />
            </div>
        </div>
    }
}

#[component]
fn ThoseTold(toasts: Toasts, are_quiet: bool) -> impl IntoView {
    let notices = toasts.0;
    let told = move || {
        notices.with(|notices| {
            notices
                .told()
                .iter()
                .filter(|told| told.is_quiet == are_quiet)
                .cloned()
                .collect::<Vec<_>>()
        })
    };

    view! {
            <For
                each=told
                key=|told| told.id
                children=move |told: Told| {
                    let id = told.id;
                    let count = told
                        .count()
                        .map(|count| view! { <span class="number">" " {count}</span> });

                    view! {
                        <div class="toast" data-quiet=told.is_quiet>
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
    }
}
