use std::time::Duration;

use leptos::{ev, html, portal::Portal, prelude::*};
use wasm_bindgen::JsCast as _;
use web_sys::HtmlElement;

use super::fresh_id;

pub const LAYER_ID: &str = "dialogs";
pub const PAGE_ID: &str = "page";

#[derive(Clone, Copy)]
pub struct OpenDialogs(RwSignal<usize>);

impl Default for OpenDialogs {
    fn default() -> Self {
        Self(RwSignal::new(0))
    }
}

impl OpenDialogs {
    #[cfg(test)]
    pub fn with_a_question() -> Self {
        Self(RwSignal::new(1))
    }

    pub fn cover_the_page(self) -> bool {
        self.0.get() > 0
    }

    pub fn has_one_open(self) -> bool {
        self.0.get_untracked() > 0
    }

    fn enter(self) {
        self.0.update(|count| *count += 1);
    }

    fn leave(self) {
        self.0.update(|count| *count = count.saturating_sub(1));
    }
}

fn focused() -> Option<HtmlElement> {
    document()
        .active_element()
        .and_then(|element| element.dyn_into().ok())
}

fn give_focus_back(opener: Option<HtmlElement>) {
    let still_there = opener.filter(|opener| opener.is_connected());
    let page = || {
        document()
            .get_element_by_id(PAGE_ID)
            .and_then(|page| page.dyn_into().ok())
    };

    if let Some(element) = still_there.or_else(page) {
        let _it_is_only_focus = element.focus();
    }
}

fn first_to_focus(dialog: &HtmlElement) -> HtmlElement {
    dialog
        .query_selector("[data-focus-first], input")
        .ok()
        .flatten()
        .and_then(|first| first.dyn_into().ok())
        .unwrap_or_else(|| dialog.clone())
}

#[component]
pub fn Dialog(
    #[prop(into)] title: Signal<String>,
    #[prop(into)] on_close: Callback<()>,
    #[prop(optional)] kind: &'static str,
    children: ChildrenFn,
) -> impl IntoView {
    let printers = use_context::<crate::overview::Printers>();
    let title = move || {
        let title = title.get();

        if let Some(printers) = printers
            && printers.several()
            && title.ends_with('?')
        {
            format!("{} · {title}", printers.name.get())
        } else {
            title
        }
    };
    let open_dialogs = expect_context::<OpenDialogs>();
    let opener = StoredValue::new_local(focused());
    let title_id = StoredValue::new(fresh_id("dialog"));
    let panel = NodeRef::<html::Div>::new();
    let layer = document().get_element_by_id(LAYER_ID);

    open_dialogs.enter();

    panel.on_load(|panel| {
        let _it_is_only_focus = first_to_focus(&panel).focus();
    });

    let escape = window_event_listener(ev::keydown, move |event| {
        if event.key() == "Escape" && !event.default_prevented() {
            event.prevent_default();
            on_close.run(());
        }
    });

    on_cleanup(move || {
        let opener = opener.try_get_value().flatten();

        escape.remove();
        open_dialogs.leave();
        set_timeout(move || give_focus_back(opener), Duration::ZERO);
    });

    let body = move || {
        view! {
            <div class="backdrop" on:pointerdown=move |_| on_close.run(())></div>
            <div
                class=format!("dialog {kind}")
                role="dialog"
                tabindex="-1"
                aria-labelledby=title_id.get_value()
                node_ref=panel
            >
                <h2 id=title_id.get_value()>{title}</h2>
                {children()}
            </div>
        }
    };

    match layer {
        Some(layer) => view! { <Portal mount=layer>{body()}</Portal> }.into_any(),
        None => body().into_any(),
    }
}
