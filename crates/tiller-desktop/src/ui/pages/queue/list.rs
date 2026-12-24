use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Div, DragMoveEvent, Entity, FocusHandle, Focusable, IntoElement,
    MouseButton, MouseDownEvent, Pixels, Point, Render, Role, ScrollHandle, SharedString, Stateful,
    Task, Window, div, point, prelude::*, px,
};
use tiller_client::{
    Action, Icon, Jump, PrintQueue, QueueDeed, QueueEcho, QueueRow, QueueWork, Reason, Session,
};

use super::{
    News,
    line::{EDGE, GAP, GRIP, NARROW_ROW, ROW, Refusals, Room, headings, queue_line, small_button},
    news,
};
use crate::{
    clock::{seconds_east, since_the_epoch},
    connection::{Answer, Connection, Feed, Outcome, Watch},
    ui::{
        controls::Controls,
        keys::{self, LIST, QUEUE},
        parts::{
            icon::Glyph,
            menu::{Menu, MenuItem},
            pictures::{Pictured, Pictures},
            viewport::{Viewport, pixels},
        },
        skin::Skin,
    },
};

const NARROW: f32 = 640.0;
const WIDE: f32 = 860.0;
const PICTURE_PIXELS: u32 = 96;
const PAGE: usize = 8;
const BESIDE_THE_POINTER: f32 = 14.0;
const BETWEEN_PULLS: Duration = Duration::from_millis(16);

pub struct QueueList {
    controls: Controls,
    viewport: Viewport,
    lead: Option<String>,
    lead_row: usize,
    held: Option<Held>,
    pulling: Option<Task<()>>,
    waiting: Option<Task<()>>,
    echo: Option<QueueEcho>,
    said: SharedString,
    pictures: Pictures,
    popup: Entity<Menu>,
    focus: FocusHandle,
    _news: Watch<News>,
    #[cfg(test)]
    pub rows_drawn: usize,
    #[cfg(test)]
    pub times_drawn: usize,
}

#[derive(Clone)]
struct Dragged(String);

struct DraggedPrint {
    name: SharedString,
    held_at: Point<Pixels>,
}

struct Held {
    id: String,
    at: Pixels,
}

impl Focusable for QueueList {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl QueueList {
    pub fn new(
        controls: &Controls,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle().tab_stop(true);

        cx.observe_self(Self::take_the_news).detach();
        cx.on_focus(&focus, window, |list, _, cx| {
            if list.lead.is_none() {
                list.walk(Jump::First, cx);
            }
        })
        .detach();

        Self {
            controls: controls.clone(),
            viewport: Viewport::new(scroll),
            lead: None,
            lead_row: 0,
            held: None,
            pulling: None,
            waiting: None,
            echo: None,
            said: SharedString::default(),
            pictures: Pictures::new(controls.connection.clone()),
            popup: cx.new(|cx| Menu::without_a_button("What can be done", window, cx)),
            focus,
            _news: Watch::new(&controls.connection, Feed::Printer, cx, news),
            #[cfg(test)]
            rows_drawn: 0,
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    fn connection<'a>(&self, cx: &'a Context<Self>) -> &'a Connection {
        self.controls.connection.read(cx)
    }

    fn ask_the_queue<T>(&self, cx: &Context<Self>, ask: impl FnOnce(&PrintQueue) -> T) -> T {
        self.connection(cx).read(|session| ask(session.queue()))
    }

    fn room(&self) -> Room {
        if self.viewport.is_narrower_than(NARROW) {
            Room::Narrow
        } else if self.viewport.is_narrower_than(WIDE) {
            Room::Usual
        } else {
            Room::Wide
        }
    }

    fn row_height(&self) -> f32 {
        match self.room() {
            Room::Narrow => NARROW_ROW,
            Room::Usual | Room::Wide => ROW,
        }
    }

    fn take_the_news(&mut self, cx: &mut Context<Self>) {
        self.keep_the_lead(cx);

        let heard = self
            .echo
            .as_ref()
            .and_then(|echo| self.ask_the_queue(cx, |queue| echo.heard(queue)));

        if let Some(heard) = heard {
            self.echo = None;
            self.said = heard.into();
            self.show_the_lead(cx);
        }
    }

    fn place_of_the_lead(&self, cx: &Context<Self>) -> Option<usize> {
        let lead = self.lead.as_deref()?;

        self.ask_the_queue(cx, |queue| queue.row_of(lead))
    }

    fn lead_to(&mut self, row: usize, cx: &Context<Self>) {
        self.lead_row = row;
        self.lead = self.ask_the_queue(cx, |queue| queue.id_of_row(row).map(str::to_owned));
    }

    fn keep_the_lead(&mut self, cx: &Context<Self>) {
        if self.lead.is_none() {
            return;
        }

        let last = self
            .ask_the_queue(cx, PrintQueue::count_of_rows)
            .checked_sub(1);

        match (self.place_of_the_lead(cx), last) {
            (Some(row), _) => self.lead_row = row,
            (None, Some(last)) => self.lead_to(self.lead_row.min(last), cx),
            (None, None) => self.lead = None,
        }
    }

    fn show_the_lead(&self, cx: &Context<Self>) {
        if let Some(row) = self.place_of_the_lead(cx) {
            self.viewport.bring_into_sight(self.row_height(), row);
        }
    }

    fn walk(&mut self, jump: Jump, cx: &mut Context<Self>) {
        let Some(last) = self
            .ask_the_queue(cx, PrintQueue::count_of_rows)
            .checked_sub(1)
        else {
            return;
        };

        self.lead_to(jump.from(self.place_of_the_lead(cx), last), cx);
        self.show_the_lead(cx);
        cx.notify();
    }

    fn does(&mut self, deed: QueueDeed, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let planned = self.connection(cx).read(|session| {
            let queue = session.queue();
            let action = deed.action(queue, id)?;
            let goes_nowhere = matches!(
                session.offer(&action).reason(),
                Some(Reason::AlreadyThere(_))
            );

            Some((
                action,
                QueueEcho::of(queue, deed, id),
                goes_nowhere.then(|| queue.place_in_words(id)),
            ))
        });

        match planned {
            Some((_, _, Some(where_it_is))) => {
                self.said = where_it_is.into();
                cx.notify();
            }

            Some((action, echo, None)) => self.press(action, echo, window, cx),
            None => {}
        }
    }

    fn does_with_the_lead(&mut self, deed: QueueDeed, window: &mut Window, cx: &mut Context<Self>) {
        match self.lead.clone() {
            Some(lead) => self.does(deed, &lead, window, cx),
            None => self.walk(Jump::First, cx),
        }
    }

    fn press(&self, action: Action, echo: QueueEcho, window: &mut Window, cx: &mut Context<Self>) {
        if self.waiting.is_some() {
            return;
        }

        let list = cx.weak_entity();
        let controls = self.controls.clone();
        let on_sent = move |answer: Answer, cx: &mut App| {
            let _the_list_may_be_gone =
                list.update(cx, |list, cx| list.wait_for(answer, echo.clone(), cx));
        };

        window.defer(cx, move |window, cx| {
            controls.press(&action, on_sent, window, cx);
        });
    }

    fn wait_for(&mut self, answer: Answer, echo: QueueEcho, cx: &mut Context<Self>) {
        self.waiting = Some(cx.spawn(async move |this, cx| {
            let outcome = answer.recv().await;

            let _the_list_may_be_gone = this.update(cx, |list, cx| {
                list.waiting = None;
                list.echo = (outcome == Ok(Outcome::Done)).then_some(echo);
                cx.notify();
            });
        }));
    }

    fn open_the_menu(
        &mut self,
        id: &str,
        place: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.take_the_lead(id, cx);

        let offered = self
            .connection(cx)
            .read(|session| QueueDeed::with_one(session, id));
        let list = cx.weak_entity();
        let items = offered
            .into_iter()
            .map(|offered| {
                let (list, id, deed) = (list.clone(), id.to_owned(), offered.deed);

                MenuItem::new(deed.label(), move |window, cx| {
                    let _the_list_may_be_gone =
                        list.update(cx, |list, cx| list.does(deed, &id, window, cx));
                })
                .icon(deed.icon())
                .refused(offered.refused)
            })
            .collect();

        self.popup.update(cx, |popup, cx| {
            popup.offer(items, cx);
            popup.open_at(place, &self.focus, window, cx);
        });
    }

    fn open_the_menu_by_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(lead), Some(row)) = (self.lead.clone(), self.place_of_the_lead(cx)) else {
            return;
        };

        let below = self.viewport.sight(self.row_height()).top_of(row + 1);
        let place = self.viewport.top_left() + point(px(EDGE + GRIP + GAP), pixels(below));

        self.open_the_menu(&lead, place, window, cx);
    }

    fn take_the_lead(&mut self, id: &str, cx: &mut Context<Self>) {
        self.lead = Some(id.to_owned());
        self.keep_the_lead(cx);
        cx.notify();
    }

    fn hold(&mut self, id: &str, at: Pixels, cx: &mut Context<Self>) {
        let is_begun = self.held.is_none();

        self.held = Some(Held {
            id: id.to_owned(),
            at,
        });
        self.take_the_lead(id, cx);

        if is_begun {
            self.pull_along(cx);
        }
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        self.held = None;
        self.pulling = None;
        cx.notify();
    }

    fn pull_along(&mut self, cx: &mut Context<Self>) {
        self.pulling = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BETWEEN_PULLS).await;

                let goes_on = this.update(cx, |list, cx| {
                    if !cx.has_active_drag() {
                        list.let_go(cx);
                        return false;
                    }

                    if let Some(held) = &list.held
                        && list.viewport.pull(held.at)
                    {
                        cx.notify();
                    }

                    true
                });

                if !goes_on.unwrap_or(false) {
                    return;
                }
            }
        }));
    }

    fn would_go(&self, cx: &Context<Self>) -> Option<(usize, usize)> {
        let held = self.held.as_ref()?;
        let down = f64::from(f32::from(held.at - self.viewport.top_left().y))
            / f64::from(self.row_height());

        self.ask_the_queue(cx, |queue| {
            Some((queue.row_of(&held.id)?, queue.gap_at(down)))
        })
    }

    fn drop(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let gap = self.would_go(cx).map(|(_, gap)| gap);

        self.let_go(cx);

        let planned = gap.and_then(|gap| {
            self.ask_the_queue(cx, |queue| {
                Some((
                    QueueWork::into_gap(queue, id, gap)?,
                    QueueEcho::of_a_drop(queue, id),
                ))
            })
        });

        if let Some((action, echo)) = planned {
            self.press(action, echo, window, cx);
        }
    }

    fn rows_in_sight(&self, cx: &Context<Self>) -> (usize, Vec<ShownRow>) {
        self.connection(cx).read(|session| {
            let count = session.queue().count_of_rows();
            let rows = self.viewport.sight(self.row_height()).rows(count);
            let first = rows.start;

            let shown = QueueRow::of_those(
                session,
                rows,
                PICTURE_PIXELS,
                since_the_epoch(),
                seconds_east,
            )
            .into_iter()
            .enumerate()
            .map(|(at, row)| ShownRow {
                at: first + at,
                refused: refusals(session, &row.id),
                row,
            })
            .collect();

            (count, shown)
        })
    }

    fn fetch_what_is_missing(&mut self, rows: &[ShownRow], cx: &mut Context<Self>) {
        let rows: Vec<_> = rows
            .iter()
            .map(|ShownRow { row, .. }| Pictured {
                id: row.file.clone(),
                path: row.picture.clone(),
            })
            .collect();

        self.pictures
            .fetch_what_is_missing(&rows, |list: &mut Self| &mut list.pictures, cx);
    }

    fn row(
        &self,
        shown: &ShownRow,
        makes_way: Option<(usize, usize)>,
        is_reached_by_keyboard: bool,
        skin: Skin,
        cx: &Context<Self>,
    ) -> AnyElement {
        let ShownRow { at, row, refused } = shown;
        let id = row.id.clone();

        let is_lead = self.lead.as_ref() == Some(&id);
        let is_held = makes_way.is_some_and(|(from, _)| from == *at);
        let stands_at = makes_way.map_or(*at, |(from, gap)| {
            QueueRow::place_making_way(*at, from, gap)
        });

        let selector = format!("queued {} at {}", row.name, stands_at + 1);
        let list = cx.weak_entity();
        let on_count = {
            let id = id.clone();

            move |deed, window: &mut Window, cx: &mut App| {
                let _the_list_may_be_gone =
                    list.update(cx, |list, cx| list.does(deed, &id, window, cx));
            }
        };

        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(|| selector)
            .role(Role::Row)
            .aria_label(row.in_words.clone())
            .aria_row_index(at + 1)
            .aria_selected(is_lead)
            .absolute()
            .left_0()
            .top(pixels(
                self.viewport.sight(self.row_height()).top_of(stands_at),
            ))
            .w_full()
            .h(px(self.row_height()))
            .flex()
            .items_center()
            .gap(px(GAP))
            .px(px(EDGE))
            .border_t_1()
            .border_color(skin.border)
            .when(is_lead, |line| line.bg(skin.raised))
            .hover(|line| line.bg(skin.hover))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener({
                    let id = id.clone();

                    move |list, _, _, cx| list.take_the_lead(&id, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener({
                    let id = id.clone();

                    move |list, event: &MouseDownEvent, window, cx| {
                        list.open_the_menu(&id, event.position, window, cx);
                    }
                }),
            )
            .when(!row.is_being_started, |line| {
                let name = SharedString::from(row.name.clone());

                line.on_drag(Dragged(id.clone()), move |_, held_at, _, cx| {
                    cx.new(|_| DraggedPrint {
                        name: name.clone(),
                        held_at,
                    })
                })
            })
            .child(queue_line(
                row,
                self.pictures.of(&row.file, skin),
                self.room(),
                refused,
                on_count,
                skin,
            ))
            .child(Self::deeds_button(&row.name, id, skin, cx))
            .when(is_held, |line| line.opacity(0.5))
            .when(is_held || is_lead && is_reached_by_keyboard, |line| {
                line.child(ring(skin))
            })
            .into_any_element()
    }

    fn deeds_button(
        name: &str,
        id: String,
        skin: Skin,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let label = format!("What can be done with {name}");
        let selector = format!("deeds of {name}");

        small_button("deeds", label, skin)
            .debug_selector(|| selector)
            .on_click(
                cx.listener(move |list, event: &gpui::ClickEvent, window, cx| {
                    cx.stop_propagation();
                    list.open_the_menu(&id, event.position(), window, cx);
                }),
            )
            .child(Glyph::new(Icon::Deeds))
    }

    fn with_the_keys(list: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        list.on_action(cx.listener(|list, _: &keys::Previous, _, cx| {
            list.walk(Jump::Up, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::Next, _, cx| {
            list.walk(Jump::Down, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::PreviousPage, _, cx| {
            list.walk(Jump::PageUp(PAGE), cx);
        }))
        .on_action(cx.listener(|list, _: &keys::NextPage, _, cx| {
            list.walk(Jump::PageDown(PAGE), cx);
        }))
        .on_action(cx.listener(|list, _: &keys::First, _, cx| {
            list.walk(Jump::First, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::Last, _, cx| {
            list.walk(Jump::Last, cx);
        }))
    }

    fn with_the_deeds(list: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        list.on_action(cx.listener(|list, _: &keys::MoveUp, window, cx| {
            list.does_with_the_lead(QueueDeed::Up, window, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::MoveDown, window, cx| {
            list.does_with_the_lead(QueueDeed::Down, window, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::MoveToFront, window, cx| {
            list.does_with_the_lead(QueueDeed::ToFront, window, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::MoveToEnd, window, cx| {
            list.does_with_the_lead(QueueDeed::ToEnd, window, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::OneMore, window, cx| {
            list.does_with_the_lead(QueueDeed::OneMore, window, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::OneLess, window, cx| {
            list.does_with_the_lead(QueueDeed::OneLess, window, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::Delete, window, cx| {
            list.does_with_the_lead(QueueDeed::Remove, window, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::Choose, window, cx| {
            list.open_the_menu_by_key(window, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::OpenMenu, window, cx| {
            list.open_the_menu_by_key(window, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::Dismiss, window, cx| {
            cx.stop_active_drag(window);
            list.let_go(cx);
        }))
    }

    #[cfg(test)]
    pub fn take_the_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    #[cfg(test)]
    pub fn said(&self) -> &str {
        &self.said
    }
}

struct ShownRow {
    at: usize,
    row: QueueRow,
    refused: Refusals,
}

fn refusals(session: &Session, id: &str) -> Refusals {
    [QueueDeed::OneLess, QueueDeed::OneMore].map(|deed| {
        deed.offered(session, id)
            .and_then(|offered| offered.refused)
    })
}

fn ring(skin: Skin) -> Div {
    div()
        .absolute()
        .top(px(-1.0))
        .bottom_0()
        .left_0()
        .right_0()
        .border_1()
        .border_color(skin.accent)
}

impl Render for DraggedPrint {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);

        div()
            .pl(self.held_at.x + px(BESIDE_THE_POINTER))
            .pt(self.held_at.y)
            .child(
                div()
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(skin.accent)
                    .bg(skin.raised)
                    .text_color(skin.text)
                    .text_size(px(13.0))
                    .whitespace_nowrap()
                    .child(self.name.clone()),
            )
    }
}

impl Render for QueueList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_reached_by_keyboard =
            self.focus.is_focused(window) && window.last_input_was_keyboard();
        let room = self.room();

        let (count, rows) = self.rows_in_sight(cx);
        let whole = self.viewport.sight(self.row_height()).top_of(count);
        let makes_way = self.would_go(cx).filter(|_| cx.has_active_drag());
        let hint = self
            .connection(cx)
            .read(|session| QueueRow::hint(session, true));

        #[cfg(test)]
        {
            self.rows_drawn = rows.len();
            self.times_drawn += 1;
        }

        self.fetch_what_is_missing(&rows, cx);

        let lines: Vec<_> = rows
            .iter()
            .map(|row| self.row(row, makes_way, is_reached_by_keyboard, skin, cx))
            .collect();
        let measure = Viewport::measuring(cx, |list: &mut Self| &mut list.viewport);

        let list = div()
            .id("queue")
            .debug_selector(|| "queue-list".to_owned())
            .track_focus(&self.focus)
            .key_context(format!("{LIST} {QUEUE}").as_str())
            .role(Role::Grid)
            .aria_label("Queue")
            .aria_row_count(count)
            .w_full()
            .rounded(px(8.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.panel)
            .overflow_hidden()
            .when(is_reached_by_keyboard, |list| {
                list.border_color(skin.accent)
            });
        let list = Self::with_the_keys(list, cx);
        let list = Self::with_the_deeds(list, cx)
            .children((room != Room::Narrow).then(|| headings(room, skin)))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(pixels(whole))
                    .child(measure)
                    .children(lines),
            )
            .child(self.popup.clone());

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .on_drag_move(
                cx.listener(|list, event: &DragMoveEvent<Dragged>, window, cx| {
                    let id = event.drag(cx).0.clone();

                    window.focus(&list.focus, cx);
                    list.hold(&id, event.event.position.y, cx);
                }),
            )
            .on_drop(cx.listener(|list, Dragged(id): &Dragged, window, cx| {
                list.drop(id, window, cx);
            }))
            .child(list)
            .child(div().text_size(px(13.0)).text_color(skin.muted).child(hint))
            .child(
                div()
                    .id("said")
                    .role(Role::Status)
                    .aria_label(self.said.clone()),
            )
    }
}
