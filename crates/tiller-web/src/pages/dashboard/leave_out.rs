use leptos::{html, prelude::*};
use tiller_client::{PartList, PartRow};
use wasm_bindgen::JsCast as _;
use web_sys::{HtmlElement, Node};

use crate::{
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    parts::button::{Button, Look},
};

pub fn follow_the_parts(link: Link) -> Memo<Option<PartList>> {
    link.follow(Feed::Printer, |session| {
        PartList::of(session.known().printer)
    })
}

#[component]
pub fn LeaveOut() -> impl IntoView {
    let list = follow_the_parts(expect_link());

    view! {
        <Show when=move || list.read().is_some()>
            <LeaveOutList list />
        </Show>
    }
}

#[component]
pub fn LeaveOutList(
    #[prop(into)] list: Signal<Option<PartList>>,
    #[prop(optional)] is_open_at_first: bool,
) -> impl IntoView {
    let is_open = RwSignal::new(is_open_at_first);
    let heading = Memo::new(move |_| list.read().as_ref().map_or("", |list| list.heading));
    let summary = Memo::new(move |_| {
        list.read()
            .as_ref()
            .map_or_default(|list| list.summary.clone())
    });
    let names = Memo::new(move |_| {
        list.read()
            .iter()
            .flat_map(|list| &list.rows)
            .map(|row| row.name.clone())
            .collect::<Vec<_>>()
    });

    view! {
        <div class="leave-out">
            <Button
                label=summary
                look=Look::Bare
                expanded=move || Some(is_open.get())
                on_press=move |()| is_open.update(|is_open| *is_open = !*is_open)
            />
            <Show when=move || is_open.get()>
                <ul class="leave-out-rows" aria-label=heading>
                    <For
                        each=move || names.get()
                        key=Clone::clone
                        children=move |name| view! { <Row list name /> }
                    />
                </ul>
            </Show>
        </div>
    }
}

#[component]
fn Row(list: Signal<Option<PartList>>, name: String) -> impl IntoView {
    let sought = name.clone();
    let row = Memo::new(move |_| {
        list.read()
            .as_ref()?
            .rows
            .iter()
            .find(|row| row.name == sought)
            .cloned()
    });
    let is_current = move || row.read().as_ref().is_some_and(|row| row.is_current);
    let is_left_out = Memo::new(move |_| row.read().as_ref().is_some_and(|row| row.is_left_out));
    let state = move || row.read().as_ref().and_then(|row| row.state);
    let offered = Memo::new(move |_| {
        row.read().as_ref().filter(|row| !row.is_left_out).map(
            |PartRow {
                 leave_out, spoken, ..
             }| (leave_out.clone(), spoken.clone()),
        )
    });

    let line = NodeRef::<html::Li>::new();

    view! {
        <li node_ref=line data-current=is_current data-left-out=is_left_out>
            <div class="leave-out-part">
                <span class="leave-out-name">{name}</span>
                <span class="leave-out-state">{state}</span>
            </div>
            {move || {
                let offered = offered.get();

                if offered.is_none() && is_left_out.get_untracked() {
                    hand_the_focus_to_the_summary(line);
                }

                offered
                    .map(|(action, spoken)| {
                        view! { <ActionButton action spoken=Signal::stored(Some(spoken)) /> }
                    })
            }}
        </li>
    }
}

fn hand_the_focus_to_the_summary(line: NodeRef<html::Li>) {
    let Some(line) = line.get_untracked() else {
        return;
    };

    let focused = document().active_element();

    if !line.contains(focused.as_ref().map(AsRef::<Node>::as_ref)) {
        return;
    }

    let summary = line
        .closest(".leave-out")
        .ok()
        .flatten()
        .and_then(|list| list.query_selector("button").ok().flatten())
        .and_then(|button| button.dyn_into::<HtmlElement>().ok());

    if let Some(summary) = summary {
        let _it_is_only_focus = summary.focus();
    }
}
