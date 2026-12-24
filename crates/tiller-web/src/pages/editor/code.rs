use leptos::{ev, html, prelude::*};
use tiller_client::{Caret, Editor, ShownRow, Tone, pull_at_an_edge};
use wasm_bindgen::JsCast as _;
use web_sys::{Element, HtmlElement, Node, PointerEvent, Range, WheelEvent};

use super::{
    desk::EditorDesk,
    drawn::{DrawnRow, Part, Words},
    field::{Menu, Typing, TypingField},
    pointer::{Chosen, Finger, Grip, Presses, Spot, asks_for_the_menu, coast},
};
use crate::{
    browser::{is_a_mac, on_resize, uptime},
    parts::{
        completions::{CompletionList, id_of},
        fresh_id, toned,
    },
};

const FINGER: &str = "touch";
const LINES: u32 = 1;
const PAGES: u32 = 2;
const LEAST_BESIDE_THE_CARET: f64 = 24.0;
const ROOM_FOR_SUGGESTIONS: f64 = 240.0;

#[derive(Clone, Copy)]
struct CodeView {
    typing: Typing,
    area: NodeRef<html::Div>,
    sheet: NodeRef<html::Div>,
    rows: NodeRef<html::Div>,
    probe: NodeRef<html::Div>,
    hand: StoredValue<Hand>,
    widest: RwSignal<f64>,
    place: RwSignal<Place>,
}

#[derive(Clone, Copy, Default)]
struct Hand {
    grip: Grip,
    presses: Presses,
    turn: u64,
    brought: Option<Caret>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Place {
    left: f64,
    top: f64,
    height: f64,
    left_in_sight: f64,
    room_below: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hit {
    row: usize,
    byte: usize,
}

impl CodeView {
    fn new(typing: Typing) -> Self {
        Self {
            typing,
            area: NodeRef::new(),
            sheet: NodeRef::new(),
            rows: NodeRef::new(),
            probe: NodeRef::new(),
            hand: StoredValue::default(),
            widest: RwSignal::new(0.0),
            place: RwSignal::default(),
        }
    }

    fn desk(self) -> EditorDesk {
        self.typing.desk
    }

    fn change_the_hand<T: Default>(self, change: impl FnOnce(&mut Hand) -> T) -> T {
        self.hand.try_update_value(change).unwrap_or_default()
    }

    fn grips(self, grip: Grip) {
        self.change_the_hand(|hand| hand.grip = grip);
    }

    fn stop_moving(self) -> u64 {
        self.change_the_hand(|hand| {
            hand.turn += 1;
            hand.turn
        })
    }

    fn hand_in_turn(self, turn: u64) -> Option<Hand> {
        self.hand.try_get_value().filter(|hand| hand.turn == turn)
    }

    fn row_height(self) -> Option<f64> {
        let height = self
            .probe
            .get_untracked()?
            .get_bounding_client_rect()
            .height();

        (height > 0.0).then_some(height)
    }

    fn take_its_size(self) {
        let Some((area, row)) = self.area.get_untracked().zip(self.row_height()) else {
            return;
        };

        let rows = f64::from(area.client_height()) / row;
        let is_new = self
            .desk()
            .read(|editor| (editor.scroll().rows() - rows).abs() > f64::EPSILON);

        if is_new && rows > 0.0 {
            self.desk().turn(|editor| editor.has_room_for(rows));
        }
    }

    fn scroll_by_pixels(self, by: f64) {
        if let Some(row) = self.row_height() {
            self.desk().turn(|editor| editor.scroll_by(by / row));
        }
    }

    fn hit(self, at: Spot) -> Option<Hit> {
        let area = self.area.get_untracked()?.get_bounding_client_rect();
        let row_height = self.row_height()?;
        let lines = self.rows.get_untracked()?.children();

        self.desk()
            .look(|_, editor| {
                let top = editor.scroll().top();
                let shown = editor.rows();
                let first = shown.first()?.index;

                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let wanted = ((at.y - area.top()) / row_height + top).max(0.0) as usize;
                let last = first + shown.len() - 1;

                let index = wanted.clamp(first, last) - first;

                let byte = u32::try_from(index)
                    .ok()
                    .and_then(|index| lines.item(index))
                    .map_or(0, |line| byte_under(&line, at.x, &shown[index]));

                Some(Some(Hit {
                    row: first + index,
                    byte,
                }))
            })
            .flatten()
    }

    fn press(self, at: Spot, chosen: Chosen, selects: bool) {
        let Some(hit) = self.hit(at) else {
            return;
        };

        self.desk().turn(|editor| match chosen {
            Chosen::Place => editor.press_at(hit.row, hit.byte, selects),
            Chosen::Word => editor.select_the_word_at(hit.row, hit.byte),
            Chosen::Line => editor.select_the_line_at(hit.row),
        });
        self.typing.show();
    }

    fn pointer_down(self, event: &PointerEvent) {
        let at = spot_of(event);
        let is_a_finger = event.pointer_type() == FINGER;

        self.stop_moving();

        if !event.is_primary() {
            return;
        }

        if asks_for_the_menu(event.button(), event.ctrl_key(), is_a_mac()) {
            self.press_for_a_menu(at);
            return;
        }

        self.typing.put_the_menu_away();

        if event.button() != 0 {
            return;
        }

        if !is_a_finger {
            let chosen = self.count_the_press(at);

            self.press(at, chosen, event.shift_key());
            self.begin_selecting(event, at);
            return;
        }

        let follows = self.hand.get_value().presses.press(at, uptime()) == Chosen::Word;

        if follows {
            let chosen = self.count_the_press(at);

            self.press(at, chosen, false);
            self.begin_selecting(event, at);
        } else {
            self.grips(Grip::Finger(Finger::down(event.pointer_id(), at, uptime())));
        }
    }

    fn press_for_a_menu(self, at: Spot) {
        let Some(hit) = self.hit(at) else {
            return;
        };

        self.desk()
            .turn(|editor| editor.press_for_a_menu(hit.row, hit.byte));

        let caret = self.desk().read(Editor::caret);

        self.change_the_hand(|hand| {
            hand.grip = Grip::Nothing;
            hand.brought = Some(caret);
        });
        self.typing.lie_under(at);
    }

    fn count_the_press(self, at: Spot) -> Chosen {
        self.change_the_hand(|hand| hand.presses.press(at, uptime()))
    }

    fn begin_selecting(self, event: &PointerEvent, at: Spot) {
        self.grips(Grip::selecting(event.pointer_id(), at));
        self.typing.take_the_focus();

        if let Some(area) = self.area.get_untracked() {
            let _without_it_the_drag_ends_at_the_edge =
                area.set_pointer_capture(event.pointer_id());
        }
    }

    fn pointer_move(self, event: &PointerEvent) {
        let at = spot_of(event);

        if event.buttons() == 0 {
            self.typing.put_the_menu_away();
        }

        match self.hand.get_value().grip {
            Grip::Selecting { pointer, .. } if pointer == event.pointer_id() => {
                if self.change_the_hand(|hand| hand.grip.selects_up_to(at)) {
                    self.press(at, Chosen::Place, true);
                    self.pull_along();
                }
            }

            Grip::Finger(mut finger) if finger.pointer == event.pointer_id() => {
                let by = finger.moved_by(at, uptime());

                self.grips(Grip::Finger(finger));

                if by != 0.0 {
                    self.change_the_hand(|hand| hand.presses = Presses::default());
                    self.scroll_by_pixels(by);
                }
            }

            _ => {}
        }
    }

    fn pointer_up(self, event: &PointerEvent) {
        let grip = self.change_the_hand(|hand| std::mem::take(&mut hand.grip));

        if let Grip::Finger(finger) = grip {
            if finger.has_moved {
                self.go_on_alone(finger.speed_when_let_go(uptime()));
            } else {
                let at = spot_of(event);

                self.count_the_press(at);
                self.press(at, Chosen::Place, false);
                self.typing.take_the_focus();
            }
        }
    }

    fn pointer_lost(self) {
        self.grips(Grip::Nothing);
    }

    fn go_on_alone(self, speed: f64) {
        self.coast(speed, self.stop_moving());
    }

    fn coast(self, speed: f64, turn: u64) {
        let began = uptime();

        request_animation_frame(move || {
            if let Some((by, left)) = coast(speed, uptime().saturating_sub(began))
                && self.hand_in_turn(turn).is_some()
            {
                self.scroll_by_pixels(by);
                self.coast(left, turn);
            }
        });
    }

    fn pull_along(self) {
        self.pull(self.stop_moving());
    }

    fn pull(self, turn: u64) {
        request_animation_frame(move || {
            let grip = self.hand_in_turn(turn).map(|hand| hand.grip);
            let Some((Grip::Selecting { now, .. }, area)) = grip.zip(self.area.get_untracked())
            else {
                return;
            };

            let edge = area.get_bounding_client_rect();
            let by = pull_at_an_edge(now.y, edge.top(), edge.bottom());

            if by != 0.0 {
                self.scroll_by_pixels(by);
                self.press(now, Chosen::Place, true);
                self.pull(turn);
            }
        });
    }

    fn roll(self, event: &WheelEvent) {
        let (aside, down) = (event.delta_x(), event.delta_y());

        let is_for_the_browser = event.ctrl_key() || event.shift_key() || aside.abs() > down.abs();

        if is_for_the_browser {
            return;
        }

        event.prevent_default();
        self.stop_moving();
        self.typing.put_the_menu_away();

        match event.delta_mode() {
            LINES => self.desk().turn(|editor| editor.scroll_by(down)),
            PAGES => self
                .desk()
                .turn(|editor| editor.scroll_by(down * editor.scroll().rows())),
            _ => self.scroll_by_pixels(down),
        }
    }

    fn stay_at_the_top(self) {
        if let Some(area) = self.area.get_untracked()
            && area.scroll_top() != 0
        {
            area.set_scroll_top(0);
        }
    }

    fn measure(self) {
        let (Some(area), Some(sheet)) = (self.area.get_untracked(), self.sheet.get_untracked())
        else {
            return;
        };

        let widest = f64::from(sheet.scroll_width());

        if widest > self.widest.get_untracked() {
            self.widest.set(widest);
        }

        let caret = area.query_selector(".code-caret").ok().flatten();
        let Some(caret) = caret else {
            return;
        };

        let seen = area.get_bounding_client_rect();
        let whole = sheet.get_bounding_client_rect();
        let rect = caret.get_bounding_client_rect();

        let left = rect.left() - whole.left();

        self.bring_aside(&area, left);

        let left_in_sight = left - f64::from(area.scroll_left());
        let place = Place {
            left,
            top: rect.top() - seen.top(),
            height: rect.height(),
            left_in_sight,
            room_below: seen.bottom() - rect.bottom(),
        };

        if place != self.place.get_untracked() {
            self.place.set(place);
        }
    }

    fn bring_aside(self, area: &HtmlElement, left: f64) {
        let caret = self.desk().read(Editor::caret);
        let was_brought = self.change_the_hand(|hand| hand.brought.replace(caret) == Some(caret));

        if was_brought {
            return;
        }

        let gutter = area
            .query_selector(".code-number")
            .ok()
            .flatten()
            .map_or(0.0, |number| number.get_bounding_client_rect().width());

        let from = f64::from(area.scroll_left());
        let width = f64::from(area.client_width());
        let first = left - gutter - LEAST_BESIDE_THE_CARET;
        let last = left + LEAST_BESIDE_THE_CARET - width;

        let to = if first < from {
            first.max(0.0)
        } else if last > from {
            last
        } else {
            return;
        };

        #[allow(clippy::cast_possible_truncation)]
        area.set_scroll_left(to.round() as i32);
    }

    fn follow_what_is_drawn(self, rows: Memo<Vec<DrawnRow>>) {
        self.area.on_load(move |area| {
            on_resize(&area, move || self.take_its_size());
            self.take_its_size();
        });

        Effect::new(move |_| {
            rows.track();
            request_animation_frame(move || {
                if self.place.try_get_untracked().is_some() {
                    self.typing.show();
                    self.measure();
                }
            });
        });
    }
}

fn spot_of(event: &PointerEvent) -> Spot {
    Spot {
        x: f64::from(event.client_x()),
        y: f64::from(event.client_y()),
    }
}

fn byte_under(line: &Element, x: f64, row: &ShownRow) -> usize {
    row.byte_after(units_under(line, x))
}

fn units_under(line: &Element, x: f64) -> usize {
    let Ok(pieces) = line.query_selector_all(".code-words") else {
        return 0;
    };

    let mut units = 0;

    for piece in (0..pieces.length()).filter_map(|index| pieces.item(index)) {
        let Some(text) = piece.first_child() else {
            continue;
        };

        let length = text
            .text_content()
            .map_or(0, |text| text.encode_utf16().count());
        let right = piece
            .dyn_ref::<Element>()
            .map_or(0.0, |piece| piece.get_bounding_client_rect().right());

        if x < right {
            return units + nearest_unit(&text, length, x);
        }

        units += length;
    }

    units
}

fn nearest_unit(text: &Node, length: usize, x: f64) -> usize {
    let Ok(range) = Range::new() else {
        return 0;
    };

    let right_of = |unit: usize| {
        let unit = u32::try_from(unit).unwrap_or(u32::MAX);
        let _it_is_within_the_text = range.set_start(text, 0);
        let _it_is_within_the_text = range.set_end(text, unit);
        let rect = range.get_bounding_client_rect();

        if unit == 0 { rect.left() } else { rect.right() }
    };

    let (mut before, mut after) = (0, length);

    while after - before > 1 {
        let middle = usize::midpoint(before, after);

        if right_of(middle) <= x {
            before = middle;
        } else {
            after = middle;
        }
    }

    if x - right_of(before) < right_of(after) - x {
        before
    } else {
        after
    }
}

#[component]
pub fn Code(typing: Typing, #[prop(into)] label: Signal<String>) -> impl IntoView {
    let view = CodeView::new(typing);
    let desk = typing.desk;
    let list_id = fresh_id("suggestions");
    let controls = list_id.clone();

    let digits = desk.follow_the_text(|editor| editor.lines().max(100).to_string().len());
    let is_open = desk.follow_the_text(|editor| editor.is_open());
    let is_suggesting = desk.follow_the_text(|editor| editor.suggestions().is_open());
    let reached = desk.follow_the_text(|editor| editor.suggestions().reached());
    let reached_id = {
        let list_id = list_id.clone();

        Signal::derive(move || Some(id_of(&list_id, reached.get()?)))
    };

    let line = desk.follow_the_text(|editor| editor.line_of_the_caret());
    let line_in_words = Memo::new(move |_| {
        line.track();
        desk.read(Editor::line_in_words)
    });

    let place = move || {
        if let Menu::UnderThePointer(Spot { x, y }) = typing.menu.get() {
            return format!("left:{x}px;top:{y}px");
        }

        let Place { left, top, .. } = view.place.get();

        format!("left:{left}px;top:{}px", top.max(0.0))
    };

    view! {
        <div class="code-box">
            <div
                class="code"
                style=move || format!("--digits:{}ch", digits.get())
                node_ref=view.area
                on:scroll=move |_| view.stay_at_the_top()
                on:wheel=move |event| view.roll(&event)
                on:mousedown=move |event: ev::MouseEvent| event.prevent_default()
                on:pointerdown=move |event| view.pointer_down(&event)
                on:pointermove=move |event| view.pointer_move(&event)
                on:pointerup=move |event| view.pointer_up(&event)
                on:pointercancel=move |_| view.pointer_lost()
                on:contextmenu=move |_| typing.offer_the_menu()
                on:select=move |_| typing.take_what_the_menu_chose()
            >
                <div class="code-row code-probe" aria-hidden="true" node_ref=view.probe></div>
                <div
                    class="code-sheet"
                    style=move || format!("min-width:max(100%, {}px)", view.widest.get())
                    node_ref=view.sheet
                >
                    <Rows view />
                    <TypingField
                        typing
                        label
                        is_open
                        is_suggesting
                        list_id=controls
                        reached_id
                        style=Signal::derive(place)
                    />
                </div>
            </div>
            <Track view />
            <Show when=move || is_suggesting.get()>
                <SuggestedNames view id=list_id.clone() reached />
            </Show>
            <p class="unseen" aria-live="polite">{line_in_words}</p>
        </div>
    }
}

#[component]
fn Rows(view: CodeView) -> impl IntoView {
    let desk = view.desk();
    let rows =
        desk.follow_the_text(|editor| editor.rows().iter().map(DrawnRow::of).collect::<Vec<_>>());
    let offset = desk.follow_the_text(|editor| editor.scroll().top().fract());

    view.follow_what_is_drawn(rows);

    view! {
        <div
            class="code-rows"
            aria-hidden="true"
            style=move || format!("transform:translateY(calc(var(--code-row) * -{}))", offset.get())
            node_ref=view.rows
        >
            <For each=move || rows.get() key=Clone::clone let(row)>
                <CodeRow row />
            </For>
        </div>
    }
}

#[component]
fn SuggestedNames(view: CodeView, id: String, reached: Memo<Option<usize>>) -> impl IntoView {
    let desk = view.desk();
    let list = desk.follow_the_text(|editor| editor.suggestions().list().to_vec());
    let in_words = desk.follow_the_text(|editor| editor.suggestions().in_words());

    let beside_the_caret = move || {
        let Place {
            top,
            height,
            left_in_sight,
            room_below,
            ..
        } = view.place.get();

        let is_above = room_below < ROOM_FOR_SUGGESTIONS && top > room_below;
        let left = left_in_sight.max(0.0);

        if is_above {
            format!("--left:{left}px;bottom:{}px", room_below + height + 4.0)
        } else {
            format!("--left:{left}px;top:{}px", top + height + 4.0)
        }
    };
    let take = move |index: usize| {
        desk.change(|editor, _| {
            editor.take_a_suggestion(index);
        });
        view.typing.show();
    };

    view! {
        <div class="code-suggestions" style=beside_the_caret>
            <CompletionList list reached id on_take=take />
            <p class="unseen" role="status">{in_words}</p>
        </div>
    }
}

#[component]
fn CodeRow(row: DrawnRow) -> impl IntoView {
    let parts = row
        .parts
        .into_iter()
        .map(|part| match part {
            Part::Caret => view! { <span class="code-caret"></span> }.into_any(),
            Part::Words(words) => view! { <CodeWords words /> }.into_any(),
        })
        .collect_view();

    view! {
        <div class="code-row" data-here=row.has_the_caret>
            <span class="code-number">{row.number}</span>
            {parts}
            {row
                .is_selected_to_the_edge
                .then(|| view! { <span class="code-break"></span> })}
            {row.is_cut.then(|| view! { <span class="code-cut">{ShownRow::CUT}</span> })}
        </div>
    }
}

#[component]
fn CodeWords(words: Words) -> impl IntoView {
    view! {
        <span
            class="code-words"
            style=format!("color:var({})", words.ink.css_variable())
            data-selected=words.is_selected
            data-found=words.is_found
            data-composed=words.is_composed
            data-tone=words.mistake.map(mistaken)
        >
            {words.text}
        </span>
    }
}

fn mistaken(tone: Tone) -> &'static str {
    toned(tone)
}

#[component]
fn Track(view: CodeView) -> impl IntoView {
    let track = NodeRef::<html::Div>::new();
    let held = RwSignal::new(None::<f64>);
    let thumb = view
        .desk()
        .follow_the_text(|editor| editor.thumb().map(|thumb| (thumb.from, thumb.length)));

    let place_on_it = move |event: &PointerEvent| {
        let rect = track.get_untracked()?.get_bounding_client_rect();

        (rect.height() > 0.0).then(|| (f64::from(event.client_y()) - rect.top()) / rect.height())
    };
    let drag_to = move |from: f64| view.desk().turn(|editor| editor.drag_the_thumb_to(from));

    let take = move |event: PointerEvent| {
        let Some((at, (from, length))) = place_on_it(&event).zip(thumb.get_untracked()) else {
            return;
        };

        let is_on_the_thumb = (from..=from + length).contains(&at);
        let grab = if is_on_the_thumb {
            at - from
        } else {
            length / 2.0
        };

        event.prevent_default();
        view.stop_moving();
        held.set(Some(grab));

        if let Some(track) = track.get_untracked() {
            let _without_it_the_drag_ends_at_the_edge =
                track.set_pointer_capture(event.pointer_id());
        }

        if !is_on_the_thumb {
            drag_to(at - grab);
        }
    };
    let drag = move |event: PointerEvent| {
        if let Some((grab, at)) = held.get_untracked().zip(place_on_it(&event)) {
            drag_to(at - grab);
        }
    };

    view! {
        <div
            class="code-track"
            aria-hidden="true"
            hidden=move || thumb.read().is_none()
            data-held=move || held.read().is_some()
            node_ref=track
            on:mousedown=move |event: ev::MouseEvent| event.prevent_default()
            on:pointerdown=take
            on:pointermove=drag
            on:pointerup=move |_| held.set(None)
            on:pointercancel=move |_| held.set(None)
        >
            <div
                class="code-thumb"
                style=move || {
                    let (from, length) = thumb.get().unwrap_or_default();

                    format!("top:{}%;height:{}%", from * 100.0, length * 100.0)
                }
            ></div>
        </div>
    }
}
