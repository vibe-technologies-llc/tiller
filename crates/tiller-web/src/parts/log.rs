mod place;

use leptos::{ev::MouseEvent, html, prelude::*};
use tiller_client::{Clock, ConsoleEntry, ConsoleInk, ConsoleKind, Day, Reader};
use wasm_bindgen::JsCast as _;
use web_sys::{Element, HtmlElement};

use self::place::{Place, Rows, Window};
use super::button::Button;
use crate::{
    browser::{on_resize, seconds_east, since_the_epoch},
    link::expect_link,
};

const SERIAL: &str = "data-serial";
const A_COMMAND: &str = "[data-command]";

pub type FindEntry = Callback<u64, Option<ConsoleEntry>>;

fn inked(ink: ConsoleInk) -> &'static str {
    match ink {
        ConsoleInk::Sent => "sent",
        ConsoleInk::Said => "said",
        ConsoleInk::Quiet => "quiet",
        ConsoleInk::Good => "good",
        ConsoleInk::Warning => "warning",
        ConsoleInk::Danger => "danger",
    }
}

impl Rows for HtmlElement {
    fn count(&self) -> u32 {
        self.child_element_count()
    }

    fn serial(&self, index: u32) -> Option<u64> {
        serial_of(&self.children().item(index)?)
    }

    fn top(&self, index: u32) -> f64 {
        row(self, index).map_or(0.0, |row| f64::from(row.offset_top()))
    }

    fn bottom(&self, index: u32) -> f64 {
        row(self, index).map_or(0.0, |row| f64::from(row.offset_top() + row.offset_height()))
    }
}

fn row(rows: &HtmlElement, index: u32) -> Option<HtmlElement> {
    rows.children().item(index)?.dyn_into().ok()
}

fn serial_of(row: &Element) -> Option<u64> {
    row.get_attribute(SERIAL)?.parse().ok()
}

fn window_onto(rows: &HtmlElement) -> Window {
    Window {
        top: f64::from(rows.scroll_top()),
        height: f64::from(rows.client_height()),
        whole: f64::from(rows.scroll_height()),
    }
}

#[derive(Clone, Copy)]
struct Paper {
    rows: NodeRef<html::Div>,
    shown: Signal<Vec<u64>>,
    place: RwSignal<Place>,
    is_settling: StoredValue<bool>,
}

impl Paper {
    fn new(shown: Signal<Vec<u64>>) -> Self {
        Self {
            rows: NodeRef::new(),
            shown,
            place: RwSignal::new(Place::default()),
            is_settling: StoredValue::new(false),
        }
    }

    fn scrolled(self) {
        let Some(rows) = self.rows.get_untracked() else {
            return;
        };
        let newest = self.shown.with_untracked(|shown| shown.last().copied());

        self.place
            .update(|place| place.scrolled(window_onto(&rows), &*rows, newest));
    }

    fn settle_before_it_is_drawn(self) {
        if self.is_settling.get_value() {
            return;
        }

        self.is_settling.set_value(true);
        request_animation_frame(move || self.settle());
    }

    #[allow(clippy::cast_possible_truncation)]
    fn settle(self) {
        self.is_settling.try_set_value(false);

        let Some(rows) = self.rows.try_get_untracked().flatten() else {
            return;
        };
        let oldest = self.shown.with_untracked(|shown| shown.first().copied());
        let window = window_onto(&rows);

        let top = self
            .place
            .try_update(|place| place.settle(window, &*rows, oldest));

        if let Some(top) = top {
            rows.set_scroll_top(top.round() as i32);
        }
    }

    fn go_to_the_end(self) {
        self.place.update(Place::go_to_the_end);
        self.settle();

        if let Some(rows) = self.rows.get_untracked() {
            let _it_is_only_focus = rows.focus();
        }
    }
}

fn pressed_command(event: &MouseEvent) -> Option<u64> {
    let is_marking_text = window()
        .get_selection()
        .ok()
        .flatten()
        .is_some_and(|selection| !selection.is_collapsed());

    if is_marking_text {
        return None;
    }

    let pressed: Element = event.target()?.dyn_into().ok()?;

    serial_of(&pressed.closest(A_COMMAND).ok()??)
}

#[component]
pub fn Log(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] shown: Signal<Vec<u64>>,
    #[prop(into)] entry: FindEntry,
    #[prop(into)] on_reuse: Callback<String>,
) -> impl IntoView {
    let paper = Paper::new(shown);
    let units = expect_link().units();
    let clock = Memo::new(move |_| units.read().clock);

    let today = Memo::new(move |_| {
        shown.track();
        Day::of(since_the_epoch(), seconds_east)
    });
    let unseen = Memo::new(move |_| {
        let reader = paper.place.read().reader;

        Reader::told(shown.with(|shown| reader.unseen(shown.iter().copied())))
    });

    Effect::new(move |_| {
        shown.track();
        paper.settle_before_it_is_drawn();
    });

    Effect::new(move |_| {
        if let Some(rows) = paper.rows.get() {
            on_resize(&rows, move || paper.settle_before_it_is_drawn());
        }
    });

    let reuse = move |event: MouseEvent| {
        let pressed = pressed_command(&event).and_then(|serial| entry.run(serial));

        if let Some(pressed) = pressed {
            on_reuse.run(pressed.text);
        }
    };

    view! {
        <div class="log">
            <div
                class="log-rows"
                role="log"
                tabindex="0"
                aria-label=label
                node_ref=paper.rows
                on:scroll=move |_| paper.scrolled()
                on:click=reuse
            >
                <For
                    each=move || shown.get()
                    key=|serial| *serial
                    children=move |serial| {
                        entry.run(serial).map(|entry| view! { <LogRow entry today clock /> })
                    }
                />
            </div>
            {move || {
                unseen
                    .get()
                    .map(|told| {
                        view! {
                            <div class="log-new">
                                <Button label=told on_press=move |()| paper.go_to_the_end() />
                            </div>
                        }
                    })
            }}
        </div>
    }
}

#[component]
fn LogRow(entry: ConsoleEntry, today: Memo<Day>, clock: Memo<Clock>) -> impl IntoView {
    let serial = entry.serial;
    let is_command = entry.kind == ConsoleKind::Command;
    let ink = inked(entry.ink());
    let mark = entry.kind.mark();
    let spoken = entry.kind.spoken();
    let text = entry.text.clone();
    let time = move || entry.time(today.get(), clock.get(), seconds_east);

    view! {
        <div class="log-row" data-serial=serial data-ink=ink data-command=is_command>
            <span class="log-time">{time}</span>
            " "
            {(!mark.is_empty())
                .then(|| {
                    view! {
                        <span class="log-mark" aria-hidden="true">
                            {mark}
                        </span>
                        <span class="unseen">{spoken}</span>
                        " "
                    }
                })}
            <span class="log-text">{text}</span>
        </div>
    }
}
