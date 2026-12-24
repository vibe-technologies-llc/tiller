mod marked;

use std::{cell::RefCell, collections::BTreeMap, ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, ClipboardItem, Context, CursorStyle, DispatchPhase, Entity, EventEmitter,
    FocusHandle, Focusable, FollowMode, FontFeatures, HighlightStyle, IntoElement, ListAlignment,
    ListOffset, ListState, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, Render, Role, SharedString, StyledText, TextLayout, Window, canvas, div, list, point,
    prelude::*, px,
};
use tiller_client::{Clock, ConsoleEntry, ConsoleKind, Day, Reader};

use self::marked::{Mark, Marked};
use crate::{
    clock::{seconds_east, since_the_epoch},
    ui::{
        fonts::MONO,
        keys::{self, LOG},
        parts::{button::Button, scroll::Scrollbar, sight::KeepsInSight as _},
        skin::Skin,
    },
};

const USUAL_ROW: Pixels = px(24.0);
const DRAWN_BEYOND_THE_EDGES: Pixels = px(120.0);
const ROOM_FOR_THE_TIME: Pixels = px(94.0);
const LEFT_OF_A_PAGE: f32 = 0.9;

pub struct Reused(pub String);

type Lines = Rc<Vec<Rc<ConsoleEntry>>>;
type Painted = Rc<RefCell<BTreeMap<usize, TextLayout>>>;

pub struct Log {
    label: SharedString,
    lines: Lines,
    clock: Clock,
    list: ListState,
    reader: Reader,
    marked: Option<Marked>,
    is_marking: bool,
    painted: Painted,
    focus: FocusHandle,
    #[cfg(test)]
    pub times_drawn: usize,
}

struct Row {
    log: Entity<Log>,
    skin: Skin,
    today: Day,
    clock: Clock,
    marked: Option<Marked>,
    painted: Painted,
}

impl EventEmitter<Reused> for Log {}

impl Focusable for Log {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Log {
    pub fn new(label: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let list = ListState::new(0, ListAlignment::Top, DRAWN_BEYOND_THE_EDGES)
            .with_uniform_item_height(USUAL_ROW);

        list.set_follow_mode(FollowMode::Tail);

        Self {
            label: label.into(),
            lines: Rc::default(),
            clock: Clock::default(),
            list,
            reader: Reader::default(),
            marked: None,
            is_marking: false,
            painted: Painted::default(),
            focus: cx.focus_handle().tab_stop(true),
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    #[cfg(test)]
    pub fn lines(&self) -> Vec<(String, tiller_client::ConsoleInk)> {
        self.lines
            .iter()
            .map(|line| (line.text.clone(), line.ink()))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn tell_the_time(&mut self, clock: Clock, cx: &mut Context<Self>) {
        if self.clock != clock {
            self.clock = clock;
            cx.notify();
        }
    }

    pub fn show<'a>(
        &mut self,
        shown: impl Iterator<Item = &'a ConsoleEntry>,
        cx: &mut Context<Self>,
    ) {
        self.notice_the_reader();

        let mut known = self.lines.iter().peekable();
        let mut lines = Vec::with_capacity(self.lines.len() + 1);
        let mut is_changed = false;

        for entry in shown {
            while known.next_if(|line| line.serial < entry.serial).is_some() {
                self.list.splice(lines.len()..lines.len() + 1, 0);
                is_changed = true;
            }

            if let Some(line) = known.next_if(|line| line.serial == entry.serial) {
                lines.push(Rc::clone(line));
            } else {
                self.list.splice(lines.len()..lines.len(), 1);
                lines.push(Rc::new(entry.clone()));
                is_changed = true;
            }
        }

        let gone = known.count();

        self.list.splice(lines.len()..lines.len() + gone, 0);

        if !is_changed && gone == 0 {
            return;
        }

        self.lines = Rc::new(lines);
        self.reader
            .shown(self.lines.first().map(|line| line.serial));

        if self.reader.follows() && !self.list.is_following_tail() {
            self.list.set_follow_mode(FollowMode::Tail);
        }

        cx.notify();
    }

    fn notice_the_reader(&mut self) {
        let newest = self.lines.last().map(|line| line.serial);

        self.reader.scrolled(self.list.is_following_tail(), newest);
    }

    fn unseen(&self) -> Option<String> {
        let serials = self.lines.iter().map(|line| line.serial);

        Reader::told(self.reader.unseen(serials))
    }

    fn go_to_the_end(&mut self, cx: &mut Context<Self>) {
        self.list.set_follow_mode(FollowMode::Tail);
        cx.notify();
    }

    fn go_to_the_start(&mut self, cx: &mut Context<Self>) {
        self.list.scroll_to(ListOffset {
            item_ix: 0,
            offset_in_item: px(0.0),
        });
        cx.notify();
    }

    fn scroll(&mut self, by: Pixels, cx: &mut Context<Self>) {
        self.list.scroll_by(by);
        cx.notify();
    }

    fn page(&self) -> Pixels {
        self.list.viewport_bounds().size.height * LEFT_OF_A_PAGE
    }

    fn place_at(&self, position: Point<Pixels>) -> Option<Mark> {
        let seen = self.list.viewport_bounds();
        let within = point(
            position.x,
            position.y.clamp(seen.top(), seen.bottom() - px(1.0)),
        );

        let painted = self.painted.borrow();
        let (index, layout) = painted.iter().rfind(|(index, _)| {
            self.list
                .bounds_for_item(**index)
                .is_some_and(|row| row.top() <= within.y && row.bottom() > seen.top())
        })?;
        let line = self.lines.get(*index)?;

        Some(Mark {
            serial: line.serial,
            at: layout
                .index_for_position(within)
                .unwrap_or_else(|nearest| nearest)
                .min(words(line).len()),
        })
    }

    fn begin_marking(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);

        let Some(place) = self.place_at(event.position) else {
            return;
        };
        let begun = self
            .marked
            .filter(|_| event.modifiers.shift)
            .map_or(place, |marked| marked.begun);

        self.marked = Some(if event.click_count > 1 {
            Marked {
                begun: Mark { at: 0, ..place },
                reached: Mark {
                    at: usize::MAX,
                    ..place
                },
            }
        } else {
            Marked {
                begun,
                reached: place,
            }
        });
        self.is_marking = event.click_count == 1;
        cx.notify();
    }

    fn mark_up_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let seen = self.list.viewport_bounds();

        if position.y < seen.top() {
            self.list.scroll_by(position.y - seen.top());
        } else if position.y > seen.bottom() {
            self.list.scroll_by(position.y - seen.bottom());
        }

        let reached = self.place_at(position);

        if let Some((marked, reached)) = self.marked.as_mut().zip(reached) {
            marked.reached = reached;
        }

        cx.notify();
    }

    fn mark_everything(&mut self, cx: &mut Context<Self>) {
        self.marked = self
            .lines
            .first()
            .zip(self.lines.last())
            .map(|(first, last)| Marked {
                begun: Mark {
                    serial: first.serial,
                    at: 0,
                },
                reached: Mark {
                    serial: last.serial,
                    at: usize::MAX,
                },
            });
        cx.notify();
    }

    fn marked_text(&self) -> Option<String> {
        let marked = self.marked.filter(|marked| !marked.is_empty())?;
        let today = today();

        let lines: Vec<_> = self
            .lines
            .iter()
            .filter_map(|line| {
                let words = words(line);
                let range = marked.within(line.serial, words.len())?;
                let is_with_its_time = range.start == 0 && !marked.is_in_one_line();

                let taken = words.get(range)?;

                Some(if is_with_its_time {
                    format!("{} {taken}", line.time(today, self.clock, seconds_east))
                } else {
                    taken.to_owned()
                })
            })
            .collect();

        Some(lines.join("\n"))
    }

    fn copy(&self, cx: &mut Context<Self>) {
        if let Some(text) = self.marked_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    fn press(&self, line: &ConsoleEntry, cx: &mut Context<Self>) {
        let has_marked_something = self.marked.is_some_and(|marked| !marked.is_empty());

        if line.kind == ConsoleKind::Command && !has_marked_something {
            cx.emit(Reused(line.text.clone()));
        }
    }

    fn follow_the_pointer(log: &Entity<Self>, window: &mut Window) {
        let marking = log.clone();

        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble && marking.read(cx).is_marking {
                marking.update(cx, |log, cx| {
                    if event.pressed_button == Some(MouseButton::Left) {
                        log.mark_up_to(event.position, cx);
                    } else {
                        log.is_marking = false;
                    }
                });
            }
        });

        let marking = log.clone();

        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                marking.update(cx, |log, _| log.is_marking = false);
            }
        });
    }
}

fn today() -> Day {
    Day::of(since_the_epoch(), seconds_east)
}

fn words(line: &ConsoleEntry) -> String {
    let mark = line.kind.mark();

    if mark.is_empty() {
        line.text.clone()
    } else {
        format!("{mark} {}", line.text)
    }
}

impl Row {
    fn draw(&self, index: usize, line: &Rc<ConsoleEntry>) -> AnyElement {
        let skin = self.skin;
        let words = words(line);

        let highlights = self
            .marked
            .and_then(|marked| marked.within(line.serial, words.len()))
            .filter(|range: &Range<usize>| !range.is_empty())
            .map(|range| {
                let highlight = HighlightStyle {
                    background_color: Some(skin.selection().into()),
                    ..HighlightStyle::default()
                };

                (range, highlight)
            });

        let selector = format!("line {}", line.text);
        let spoken = [line.kind.spoken(), &line.text].join(" ");
        let text = StyledText::new(words).with_highlights(highlights);
        let is_command = line.kind == ConsoleKind::Command;

        self.painted
            .borrow_mut()
            .insert(index, text.layout().clone());

        let (log, line) = (self.log.clone(), Rc::clone(line));

        div()
            .id(("line", line.serial))
            .debug_selector(|| selector)
            .role(Role::Paragraph)
            .aria_label(spoken.trim().to_owned())
            .flex()
            .w_full()
            .py(px(2.0))
            .pl(px(13.0))
            .pr(px(20.0))
            .border_l(px(3.0))
            .border_color(if line.is_an_error() {
                skin.danger
            } else {
                skin.clear()
            })
            .when(is_command, |row| row.hover(|row| row.bg(skin.hover)))
            .child(
                div()
                    .flex_none()
                    .w(ROOM_FOR_THE_TIME)
                    .text_color(skin.muted)
                    .child(line.time(self.today, self.clock, seconds_east)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(skin.ink(line.ink()))
                    .child(text),
            )
            .on_click(move |_, _, cx| log.update(cx, |log, cx| log.press(&line, cx)))
            .into_any_element()
    }
}

impl Render for Log {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        self.notice_the_reader();
        self.painted.borrow_mut().clear();

        let skin = Skin::of(cx);
        let is_reached_by_keyboard =
            self.focus.is_focused(window) && window.last_input_was_keyboard();
        let row = Row {
            log: cx.entity(),
            skin,
            today: today(),
            clock: self.clock,
            marked: self.marked,
            painted: Rc::clone(&self.painted),
        };
        let lines = Rc::clone(&self.lines);
        let follows = self.reader.follows();
        let log = cx.entity();

        let after_the_list = canvas(
            {
                let (log, list) = (log.clone(), self.list.clone());

                move |_, _, cx| {
                    if list.is_following_tail() != follows {
                        cx.defer(move |cx| log.update(cx, |_, cx| cx.notify()));
                    }
                }
            },
            move |_, (), window, _| Self::follow_the_pointer(&log, window),
        );

        let rows = list(self.list.clone(), move |index, _, _| {
            lines
                .get(index)
                .map_or_else(|| div().into_any_element(), |line| row.draw(index, line))
        })
        .size_full()
        .py(px(8.0));

        div()
            .id("log")
            .keeps_in_sight(&self.focus)
            .key_context(LOG)
            .role(Role::Log)
            .aria_label(self.label.clone())
            .relative()
            .size_full()
            .rounded(px(8.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.panel)
            .overflow_hidden()
            .font_family(MONO)
            .font_features(FontFeatures::disable_ligatures())
            .text_size(px(13.0))
            .line_height(px(20.0))
            .cursor(CursorStyle::IBeam)
            .when(is_reached_by_keyboard, |log| skin.ring(log))
            .on_action(cx.listener(|log, _: &keys::Previous, _, cx| log.scroll(-USUAL_ROW, cx)))
            .on_action(cx.listener(|log, _: &keys::Next, _, cx| log.scroll(USUAL_ROW, cx)))
            .on_action(cx.listener(|log, _: &keys::PreviousPage, _, cx| {
                log.scroll(-log.page(), cx);
            }))
            .on_action(cx.listener(|log, _: &keys::NextPage, _, cx| log.scroll(log.page(), cx)))
            .on_action(cx.listener(|log, _: &keys::First, _, cx| log.go_to_the_start(cx)))
            .on_action(cx.listener(|log, _: &keys::Last, _, cx| log.go_to_the_end(cx)))
            .on_action(cx.listener(|log, _: &keys::SelectAll, _, cx| log.mark_everything(cx)))
            .on_action(cx.listener(|log, _: &keys::Copy, _, cx| log.copy(cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::begin_marking))
            .child(rows)
            .child(after_the_list.absolute().size_0())
            .child(Scrollbar::new("log-scrollbar", &self.list))
            .children(self.unseen().map(|told| {
                let log = cx.entity();

                div()
                    .absolute()
                    .bottom(px(12.0))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .font_family(crate::ui::fonts::SANS)
                    .text_size(px(14.0))
                    .child(
                        div().occlude().child(
                            Button::new("new-lines", told)
                                .on_press(move |_, cx| log.update(cx, Self::go_to_the_end)),
                        ),
                    )
            }))
    }
}
