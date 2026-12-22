use leptos::{
    ev::{self, FocusEvent, KeyboardEvent},
    html,
    prelude::*,
};
use wasm_bindgen::JsCast as _;
use web_sys::{Element, EventTarget, HtmlElement, Node};

use super::{
    fresh_id,
    icon::{Glyph, Icon},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub label: String,
    pub icon: Option<Icon>,
    pub does: MenuDeed,
    pub is_current: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuDeed {
    Go(String),
    Choose(usize),
}

fn moved_to(key: &str, from: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;

    match key {
        "ArrowDown" => Some(from.map_or(0, |from| if from >= last { 0 } else { from + 1 })),
        "ArrowUp" => Some(from.and_then(|from| from.checked_sub(1)).unwrap_or(last)),
        "Home" => Some(0),
        "End" => Some(last),
        _ => None,
    }
}

fn items_of(list: &Element) -> Vec<HtmlElement> {
    let items = list.children();

    (0..items.length())
        .filter_map(|index| items.item(index)?.dyn_into().ok())
        .collect()
}

#[derive(Clone, Copy)]
struct Sheet {
    is_open: RwSignal<bool>,
    whole: NodeRef<html::Div>,
    button: NodeRef<html::Button>,
    list: NodeRef<html::Div>,
}

impl Sheet {
    fn new() -> Self {
        Self {
            is_open: RwSignal::new(false),
            whole: NodeRef::new(),
            button: NodeRef::new(),
            list: NodeRef::new(),
        }
    }

    fn close(self) {
        if self.is_open.get_untracked() {
            self.is_open.set(false);
        }
    }

    fn close_and_return(self) {
        self.close();

        if let Some(button) = self.button.get_untracked() {
            let _it_is_only_focus = button.focus();
        }
    }

    fn holds(self, target: Option<EventTarget>) -> bool {
        let node = target.and_then(|target| target.dyn_into::<Node>().ok());

        self.whole
            .get_untracked()
            .is_some_and(|whole| whole.contains(node.as_ref()))
    }

    fn focus_the_first_item(self) {
        let first = self
            .list
            .get()
            .and_then(|list| items_of(&list).into_iter().next());

        if let Some(first) = first {
            let _it_is_only_focus = first.focus();
        }
    }

    fn take_key(self, event: &KeyboardEvent) {
        let Some(list) = self.list.get_untracked() else {
            return;
        };

        if event.key() == "Escape" {
            event.prevent_default();
            self.close_and_return();
            return;
        }

        let items = items_of(&list);
        let focused = document().active_element();

        let from = items
            .iter()
            .position(|item| focused.as_ref() == Some(item.as_ref()));

        if let Some(item) =
            moved_to(&event.key(), from, items.len()).and_then(|next| items.get(next))
        {
            event.prevent_default();

            let _it_is_only_focus = item.focus();
        }
    }
}

#[component]
pub fn Menu(
    #[prop(into)] label: Signal<String>,
    #[prop(optional, into)] class: String,
    #[prop(into)] items: Signal<Vec<MenuItem>>,
    #[prop(optional, into)] on_choose: Option<Callback<usize>>,
    children: Children,
) -> impl IntoView {
    let sheet = Sheet::new();
    let is_open = sheet.is_open;
    let list_id = fresh_id("menu");
    let controls = list_id.clone();

    Effect::new(move |_| sheet.focus_the_first_item());

    let outside = window_event_listener(ev::pointerdown, move |event| {
        if !sheet.holds(event.target()) {
            sheet.close();
        }
    });

    on_cleanup(move || outside.remove());

    let on_leave = move |event: FocusEvent| {
        if event.related_target().is_some() && !sheet.holds(event.related_target()) {
            sheet.close();
        }
    };

    let list = move || {
        is_open.get().then(|| {
            let entries = items
                .get()
                .into_iter()
                .map(|item| view! { <Entry item sheet on_choose /> })
                .collect_view();

            view! {
                <div
                    class="menu-list"
                    role="menu"
                    id=list_id.clone()
                    aria-label=label
                    node_ref=sheet.list
                >
                    {entries}
                </div>
            }
        })
    };

    view! {
        <div
            class="menu"
            node_ref=sheet.whole
            on:keydown=move |event| sheet.take_key(&event)
            on:focusout=on_leave
        >
            <button
                type="button"
                class=class
                node_ref=sheet.button
                aria-haspopup="menu"
                aria-expanded=move || if is_open.get() { "true" } else { "false" }
                aria-controls=controls
                on:click=move |_| is_open.update(|is_open| *is_open = !*is_open)
            >
                {children()}
            </button>
            {list}
        </div>
    }
}

#[component]
fn Entry(item: MenuItem, sheet: Sheet, on_choose: Option<Callback<usize>>) -> impl IntoView {
    let inside = view! {
        {item.icon.map(|icon| view! { <Glyph icon /> })}
        <span>{item.label}</span>
    };
    let current = item.is_current.then_some("true");

    match item.does {
        MenuDeed::Go(path) => view! {
            <a
                class="menu-item"
                role="menuitem"
                tabindex="-1"
                href=path
                aria-current=current
                on:click=move |_| sheet.close_and_return()
            >
                {inside}
            </a>
        }
        .into_any(),

        MenuDeed::Choose(index) => view! {
            <button
                type="button"
                class="menu-item"
                role="menuitem"
                tabindex="-1"
                aria-current=current
                on:click=move |_| {
                    sheet.close_and_return();
                    if let Some(on_choose) = on_choose {
                        on_choose.run(index);
                    }
                }
            >
                {inside}
            </button>
        }
        .into_any(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_go_round_the_menu_and_begin_at_its_near_end() {
        assert_eq!(moved_to("ArrowDown", None, 3), Some(0));
        assert_eq!(moved_to("ArrowUp", None, 3), Some(2));
        assert_eq!(moved_to("ArrowDown", Some(2), 3), Some(0));
        assert_eq!(moved_to("ArrowUp", Some(0), 3), Some(2));
        assert_eq!(moved_to("Enter", Some(0), 3), None);
    }
}
