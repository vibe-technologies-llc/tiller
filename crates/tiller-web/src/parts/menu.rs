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

const ROOM_AT_THE_EDGE: f64 = 8.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub label: String,
    pub icon: Option<Icon>,
    pub does: MenuDeed,
    pub is_current: bool,
    pub refused: Option<String>,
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
    opener: StoredValue<Option<HtmlElement>, LocalStorage>,
}

#[derive(Clone, Copy)]
pub struct Popup {
    sheet: Sheet,
    place: RwSignal<(i32, i32)>,
}

impl Sheet {
    fn new() -> Self {
        Self {
            is_open: RwSignal::new(false),
            whole: NodeRef::new(),
            button: NodeRef::new(),
            list: NodeRef::new(),
            opener: StoredValue::new_local(None),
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
        } else if let Some(opener) = self.opener.get_value() {
            let _it_is_only_focus = opener.focus();
        }
    }

    fn holds(self, target: Option<EventTarget>) -> bool {
        let node = target.and_then(|target| target.dyn_into::<Node>().ok());

        self.whole
            .get_untracked()
            .is_some_and(|whole| whole.contains(node.as_ref()))
    }

    fn close_on_a_press_outside(self) {
        let outside = window_event_listener(ev::pointerdown, move |event| {
            if !self.holds(event.target()) {
                self.close();
            }
        });

        on_cleanup(move || outside.remove());
    }

    fn leave(self, event: &FocusEvent) {
        if event.related_target().is_some() && !self.holds(event.related_target()) {
            self.close();
        }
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

impl Default for Popup {
    fn default() -> Self {
        Self {
            sheet: Sheet::new(),
            place: RwSignal::new((0, 0)),
        }
    }
}

impl Popup {
    pub fn open(self, place: (i32, i32), opener: Option<HtmlElement>) {
        self.sheet.opener.set_value(opener);
        self.place.set(place);
        self.sheet.is_open.set(true);
    }

    pub fn is_open(self) -> bool {
        self.sheet.is_open.get()
    }

    fn fit_into_the_window(self) {
        let Some(list) = self.sheet.list.get() else {
            return;
        };
        let size = |value: Result<wasm_bindgen::JsValue, _>| {
            value.ok().and_then(|value| value.as_f64()).unwrap_or(0.0)
        };

        let sheet = list.get_bounding_client_rect();
        let room = (
            size(window().inner_width()) - sheet.width() - ROOM_AT_THE_EDGE,
            size(window().inner_height()) - sheet.height() - ROOM_AT_THE_EDGE,
        );
        let (left, top) = self.place.get();
        let fitting = |wanted: i32, room: f64| f64::from(wanted).min(room).max(ROOM_AT_THE_EDGE);

        let style = format!(
            "left:{}px;top:{}px",
            fitting(left, room.0),
            fitting(top, room.1)
        );

        let _it_stays_where_it_was = list.set_attribute("style", &style);
    }
}

#[component]
pub fn PopupMenu(
    popup: Popup,
    #[prop(into)] label: Signal<String>,
    #[prop(into)] items: Signal<Vec<MenuItem>>,
    #[prop(into)] on_choose: Callback<usize>,
) -> impl IntoView {
    let sheet = popup.sheet;

    Effect::new(move |_| {
        popup.fit_into_the_window();
        sheet.focus_the_first_item();
    });
    sheet.close_on_a_press_outside();

    move || {
        popup.is_open().then(|| {
            let entries = items
                .get()
                .into_iter()
                .map(|item| view! { <Entry item sheet on_choose=Some(on_choose) /> })
                .collect_view();

            view! {
                <div
                    node_ref=sheet.whole
                    on:keydown=move |event| {
                        event.stop_propagation();
                        sheet.take_key(&event);
                    }
                    on:focusout=move |event| sheet.leave(&event)
                >
                    <div
                        class="menu-list popup"
                        role="menu"
                        aria-label=label
                        node_ref=sheet.list
                    >
                        {entries}
                    </div>
                </div>
            }
        })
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

    sheet.close_on_a_press_outside();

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
            on:focusout=move |event| sheet.leave(&event)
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
        <span class="menu-words">
            {item.label}
            {item
                .refused
                .clone()
                .map(|reason| view! { <span class="menu-reason">{reason}</span> })}
        </span>
        {item
            .is_current
            .then(|| view! { <span class="menu-tick"><Glyph icon=Icon::Check /></span> })}
    };
    let is_refused = item.refused.is_some();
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
                aria-disabled=is_refused.then_some("true")
                on:click=move |_| {
                    if is_refused {
                        return;
                    }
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
