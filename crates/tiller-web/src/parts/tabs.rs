use leptos::{ev::KeyboardEvent, html, prelude::*};
use wasm_bindgen::JsCast as _;
use web_sys::HtmlElement;

use super::fresh_id;

fn moved_to(key: &str, from: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;

    match key {
        "ArrowRight" => Some(if from >= last { 0 } else { from + 1 }),
        "ArrowLeft" => Some(from.checked_sub(1).unwrap_or(last)),
        "Home" => Some(0),
        "End" => Some(last),
        _ => None,
    }
}

#[component]
pub fn Tabs(
    #[prop(into)] label: Signal<String>,
    names: Vec<String>,
    selected: RwSignal<usize>,
    #[prop(into)] panel: Callback<usize, AnyView>,
) -> impl IntoView {
    let strip = NodeRef::<html::Div>::new();
    let panel_id = fresh_id("panel");
    let controls = panel_id.clone();
    let count = names.len();

    let on_key = move |event: KeyboardEvent| {
        let Some(next) = moved_to(&event.key(), selected.get_untracked(), count) else {
            return;
        };

        event.prevent_default();
        selected.set(next);

        let tab = strip
            .get_untracked()
            .and_then(|strip| {
                strip
                    .children()
                    .item(u32::try_from(next).unwrap_or_default())
            })
            .and_then(|tab| tab.dyn_into::<HtmlElement>().ok());

        if let Some(tab) = tab {
            let _it_is_only_focus = tab.focus();
        }
    };

    let tabs = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let is_selected = move || selected.get() == index;

            view! {
                <button
                    type="button"
                    role="tab"
                    class="tab"
                    aria-selected=move || if is_selected() { "true" } else { "false" }
                    aria-controls=controls.clone()
                    tabindex=move || if is_selected() { "0" } else { "-1" }
                    on:click=move |_| selected.set(index)
                >
                    {name}
                </button>
            }
        })
        .collect_view();

    view! {
        <div class="tabs" role="tablist" aria-label=label node_ref=strip on:keydown=on_key>
            {tabs}
        </div>
        <div class="tab-panel" role="tabpanel" id=panel_id>
            {move || panel.run(selected.get())}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_go_round_and_other_keys_stay_with_the_page() {
        assert_eq!(moved_to("ArrowRight", 2, 3), Some(0));
        assert_eq!(moved_to("ArrowLeft", 0, 3), Some(2));
        assert_eq!(moved_to("End", 0, 3), Some(2));
        assert_eq!(moved_to("Tab", 0, 3), None);
        assert_eq!(moved_to("Home", 0, 0), None);
    }
}
