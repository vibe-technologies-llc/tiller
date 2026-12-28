use std::{ops::Range, time::Duration};

use leptos::{
    ev::{self, KeyboardEvent, MouseEvent, PointerEvent},
    html,
    prelude::*,
};
use tiller_client::{
    Action, DropWords, OfferedQueueDeed, QueueDeed, QueueEcho, QueueRow, QueueWork, Reason, Session,
};
use wasm_bindgen::JsCast as _;
use web_sys::{Element, HtmlElement};

use super::{
    ShownRows,
    drag::Drag,
    follow_the_news, follow_the_rows,
    line::{QueueLine, Refusals},
};
use crate::{
    browser::screen_pixels,
    controls::Controls,
    in_hand::{InHand, Pointer},
    link::{Link, Outcome, Sent, expect_link},
    pane::Pane,
    parts::menu::{MenuDeed, MenuItem, Popup, PopupMenu},
};

const ROW: f64 = 68.0;
const NARROW_ROW: f64 = 72.0;
const NARROW: i32 = 640;
const ROWS_BEFORE_IT_IS_MEASURED: usize = 20;
const ROWS_A_PAGE: usize = 10;
const PICTURE: u32 = 52;
const GRIP: &str = ".queue-grip";
const ITS_OWN: &str = "a, button";
const MOUSE: &str = "mouse";
const MAIN_BUTTON: i16 = 0;

#[derive(Clone, Copy)]
struct Table {
    link: Link,
    pane: Pane,
    controls: Controls,
    list: NodeRef<html::Div>,
    width: RwSignal<i32>,
    window: RwSignal<Range<usize>>,
    lead: RwSignal<Option<String>>,
    lead_row: StoredValue<usize>,
    popup: Popup,
    drag: RwSignal<Option<Drag>>,
    held_at: StoredValue<f64>,
    sent: RwSignal<Option<Sent>>,
    echo: RwSignal<Option<QueueEcho>>,
    said: RwSignal<String>,
    in_hand: InHand,
}

fn is_within(event: &web_sys::Event, what: &str) -> bool {
    event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok())
        .and_then(|target| target.closest(what).ok().flatten())
        .is_some()
}

fn row_id(index: usize) -> String {
    format!("queued-{index}")
}

fn walked(key: &str, from: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let from_the_top = from.unwrap_or(0);

    Some(match key {
        "ArrowDown" => from.map_or(0, |from| (from + 1).min(last)),
        "ArrowUp" => from_the_top.saturating_sub(1),
        "PageDown" => (from_the_top + ROWS_A_PAGE).min(last),
        "PageUp" => from_the_top.saturating_sub(ROWS_A_PAGE),
        "Home" => 0,
        "End" => last,
        _ => return None,
    })
}

fn deed_of_a_key(key: &str, has_alt: bool) -> Option<QueueDeed> {
    Some(match (key, has_alt) {
        ("ArrowUp", true) => QueueDeed::Up,
        ("ArrowDown", true) => QueueDeed::Down,
        ("Home", true) => QueueDeed::ToFront,
        ("End", true) => QueueDeed::ToEnd,
        ("+" | "=", false) => QueueDeed::OneMore,
        ("-", false) => QueueDeed::OneLess,
        ("Delete", false) => QueueDeed::Remove,
        _ => return None,
    })
}

#[allow(clippy::cast_precision_loss)]
fn rows_aside(row: usize, from: usize, gap: usize) -> f64 {
    QueueRow::place_making_way(row, from, gap) as f64 - row as f64
}

impl Table {
    fn new() -> Self {
        Self {
            link: expect_link(),
            pane: expect_context(),
            controls: expect_context(),
            list: NodeRef::new(),
            width: RwSignal::new(i32::MAX),
            window: RwSignal::new(0..ROWS_BEFORE_IT_IS_MEASURED),
            lead: RwSignal::new(None),
            lead_row: StoredValue::new(0),
            popup: Popup::default(),
            drag: RwSignal::new(None),
            held_at: StoredValue::new(0.0),
            sent: RwSignal::new(None),
            echo: RwSignal::new(None),
            said: RwSignal::default(),
            in_hand: expect_context(),
        }
    }

    fn is_narrow(self) -> bool {
        self.width.get() < NARROW
    }

    fn row(self) -> f64 {
        if self.is_narrow() { NARROW_ROW } else { ROW }
    }

    fn row_now(self) -> f64 {
        untrack(move || self.row())
    }

    fn count(self) -> usize {
        self.link.read(|session| session.queue().count_of_rows())
    }

    fn measure(self) {
        let Some(list) = self.list.get() else {
            return;
        };

        if self.width.get_untracked() != list.client_width() {
            self.width.set(list.client_width());
        }

        let in_sight = self.pane.sight_of(&list, self.row()).rows(self.count());

        if in_sight != self.window.get_untracked() {
            self.window.set(in_sight);
        }
    }

    fn follow_the_scrolling(self, count: Memo<usize>) {
        Effect::new(move |_| {
            count.get();
            self.pane.follow_the_scrolling();
            self.measure();
        });

        let on_resize = window_event_listener(ev::resize, move |_| self.measure());

        on_cleanup(move || on_resize.remove());
    }

    fn place_of_the_lead(self) -> Option<usize> {
        let lead = self.lead.read_untracked();

        self.link
            .read(|session| session.queue().row_of(lead.as_deref()?))
    }

    fn lead_to(self, row: usize) {
        self.lead_row.set_value(row);
        self.lead.set(
            self.link
                .read(|session| session.queue().id_of_row(row).map(str::to_owned)),
        );
    }

    fn keep_the_lead(self) {
        if self.lead.read_untracked().is_none() {
            return;
        }

        match (self.place_of_the_lead(), self.count().checked_sub(1)) {
            (Some(row), _) => self.lead_row.set_value(row),
            (None, Some(last)) => self.lead_to(self.lead_row.get_value().min(last)),
            (None, None) => self.lead.set(None),
        }
    }

    fn show(self, row: usize) {
        if let Some(list) = self.list.get_untracked() {
            self.pane.bring_into_sight(&list, self.row_now(), row);
        }
    }

    fn follow_the_lead(self) {
        if let Some(row) = self.place_of_the_lead() {
            self.show(row);
        }
    }

    fn is_waiting(self) -> bool {
        self.sent
            .read_untracked()
            .as_ref()
            .is_some_and(|sent| sent.outcome().is_none())
    }

    fn does(self, deed: QueueDeed, id: &str) {
        let planned = self.link.read(|session| {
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
            Some((_, _, Some(where_it_is))) => self.said.set(where_it_is),
            Some((action, echo, None)) => self.press(&action, echo),
            None => {}
        }
    }

    fn press(self, action: &Action, echo: QueueEcho) {
        if self.is_waiting() {
            return;
        }

        self.echo.set(Some(echo));
        self.controls.press(action, self.sent);
    }

    fn take_key(self, event: &KeyboardEvent) {
        let key = event.key();

        if event.ctrl_key() || event.meta_key() {
            return;
        }

        if let Some(deed) = deed_of_a_key(&key, event.alt_key()) {
            event.prevent_default();

            if let Some(lead) = self.lead.get_untracked() {
                self.does(deed, &lead);
            }

            return;
        }

        if event.alt_key() {
            return;
        }

        if let Some(row) = walked(&key, self.place_of_the_lead(), self.count()) {
            event.prevent_default();
            self.lead_to(row);
            self.show(row);
        } else if key == "Enter" || key == " " {
            event.prevent_default();
            self.open_the_menu_of_the_lead();
        }
    }

    fn take_the_focus(self) {
        if self.lead.read_untracked().is_none() {
            self.lead_to(self.window.read_untracked().start);
        }
    }

    fn open_the_menu(self, place: (i32, i32)) {
        let opener = self
            .list
            .get_untracked()
            .and_then(|list| list.dyn_into::<HtmlElement>().ok());

        self.popup.open(place, opener);
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn open_the_menu_of_the_lead(self) {
        if let (Some(row), Some(list)) = (self.place_of_the_lead(), self.list.get_untracked()) {
            let edge = list.get_bounding_client_rect();
            let below = (row as f64 + 1.0) * self.row_now();

            self.open_the_menu((edge.left() as i32 + 48, (edge.top() + below) as i32));
        }
    }

    fn down_the_list(self, client_y: f64) -> Option<f64> {
        let list = self.list.get_untracked()?;

        Some(client_y - list.get_bounding_client_rect().top())
    }

    fn grab(self, event: &PointerEvent, id: &str) {
        let is_by_the_grip = is_within(event, GRIP);
        let is_by_the_mouse = event.pointer_type() == MOUSE && !is_within(event, ITS_OWN);
        let is_held = self
            .link
            .read(|session| session.queue().gap_at(0.0) > session.queue().row_of(id).unwrap_or(0));

        if event.button() != MAIN_BUTTON
            || !event.is_primary()
            || is_held
            || !(is_by_the_grip || is_by_the_mouse)
        {
            return;
        }

        let client_y = f64::from(event.client_y());

        if let Some(at) = self.down_the_list(client_y) {
            self.held_at.set_value(client_y);
            self.point_at(event);
            self.drag
                .set(Some(Drag::begun(id.to_owned(), event.pointer_id(), at)));
        }
    }

    fn point_at(self, event: &PointerEvent) {
        self.in_hand.point_at(Pointer {
            x: event.client_x(),
            y: event.client_y(),
            is_a_finger: event.pointer_type() != MOUSE,
        });
    }

    fn label_what_is_carried(self) {
        Effect::new(move |_| match self.carried() {
            Some((name, says)) => self.in_hand.carry_a_row(&name, says),
            None => self.in_hand.put_the_row_down(),
        });

        on_cleanup(move || self.in_hand.put_the_row_down());
    }

    fn carried(self) -> Option<(String, DropWords)> {
        let (from, gap) = self.makes_way()?;
        let id = self.drag.read().as_ref()?.id.clone();
        let (name, count) = self.link.read(|session| {
            let queue = session.queue();
            let job = queue.jobs().iter().find(|job| job.job_id == id)?;
            let name = job
                .filename
                .rsplit_once('/')
                .map_or(job.filename.as_str(), |(_, name)| name);

            Some((name.to_owned(), queue.count_of_rows()))
        })?;

        let place = QueueRow::place_making_way(from, from, gap);

        Some((name, DropWords::place_in_the_queue(place, count)))
    }

    fn drag_on(self) {
        let Some(at) = self.down_the_list(self.held_at.get_value()) else {
            return;
        };
        let was_meant = self.is_dragging();

        self.drag.update(|drag| {
            if let Some(drag) = drag {
                drag.moved_to(at);
            }
        });

        if !was_meant && self.is_dragging() {
            self.pull_along();
        }
    }

    fn is_dragging(self) -> bool {
        self.drag
            .try_with_untracked(|drag| drag.as_ref().is_some_and(Drag::is_meant))
            .unwrap_or(false)
    }

    fn pull_along(self) {
        if !self.is_dragging() {
            return;
        }

        if self.pane.pull(self.held_at.get_value()) {
            self.drag_on();
        }

        request_animation_frame(move || self.pull_along());
    }

    fn follow_the_pointer(self) {
        let is_the_one = move |event: &PointerEvent| {
            self.drag
                .read_untracked()
                .as_ref()
                .is_some_and(|drag| drag.pointer == event.pointer_id())
        };

        let listeners = [
            window_event_listener(ev::pointermove, move |event| {
                if is_the_one(&event) {
                    self.held_at.set_value(f64::from(event.client_y()));
                    self.point_at(&event);
                    self.drag_on();
                }
            }),
            window_event_listener(ev::pointerup, move |event| {
                if is_the_one(&event) {
                    self.drop();
                }
            }),
            window_event_listener(ev::pointercancel, move |event| {
                if is_the_one(&event) {
                    self.drag.set(None);
                }
            }),
            window_event_listener(ev::keydown, move |event| {
                if event.key() == "Escape" && self.drag.read_untracked().is_some() {
                    self.drag.set(None);
                }
            }),
        ];

        on_cleanup(move || {
            for listener in listeners {
                listener.remove();
            }
        });
    }

    fn drop(self) {
        let gap = untrack(move || self.gap());
        let Some(drag) = self.drag.get_untracked() else {
            return;
        };

        self.drag.set(None);

        let planned = gap.and_then(|gap| {
            self.link.read(|session| {
                let queue = session.queue();

                Some((
                    QueueWork::into_gap(queue, &drag.id, gap)?,
                    QueueEcho::of_a_drop(queue, &drag.id),
                ))
            })
        });

        if let Some((action, echo)) = planned {
            self.press(&action, echo);
        }
    }

    fn gap(self) -> Option<usize> {
        let drag = self.drag.read();
        let drag = drag.as_ref().filter(|drag| drag.is_meant())?;
        let down = drag.rows_down(self.row());

        self.link.read(|session| {
            session
                .queue()
                .row_of(&drag.id)
                .map(|_| session.queue().gap_at(down))
        })
    }

    fn makes_way(self) -> Option<(usize, usize)> {
        let gap = self.gap()?;
        let drag = self.drag.read();
        let id = &drag.as_ref()?.id;

        self.link
            .read(|session| session.queue().row_of(id))
            .map(|from| (from, gap))
    }

    fn refusals(self, id: &str) -> Refusals {
        self.link.read(|session| {
            [QueueDeed::OneLess, QueueDeed::OneMore].map(|deed| {
                deed.offered(session, id)
                    .and_then(|offered| offered.refused)
            })
        })
    }

    fn say_what_became_of_it(self, news: Memo<(u64, tiller_client::Phase, bool)>) {
        let outcome = self.link.outcome(self.sent.into());

        Effect::new(move |_| {
            news.get();

            if outcome.get() != Outcome::Done {
                return;
            }

            let heard = self.echo.with(|echo| {
                echo.as_ref()
                    .and_then(|echo| self.link.read(|session| echo.heard(session.queue())))
            });

            if let Some(heard) = heard {
                self.echo.set(None);
                self.said.set(heard);
                self.follow_the_lead();
            }
        });
    }
}

#[component]
pub fn QueueList(#[prop(into)] minute: Signal<Duration>) -> impl IntoView {
    let table = Table::new();
    let news = follow_the_news(table.link);

    let count = Memo::new(move |_| {
        news.get();
        table.count()
    });
    let rows = follow_the_rows(
        table.link,
        minute,
        table.window.into(),
        screen_pixels(PICTURE),
    );

    table.follow_the_scrolling(count);
    table.follow_the_pointer();
    table.label_what_is_carried();
    table.say_what_became_of_it(news);

    Effect::new(move |_| {
        news.get();
        table.keep_the_lead();
    });

    let lead = Memo::new(move |_| {
        let lead = table.lead.read();

        rows.with(|rows| {
            rows.iter()
                .find(|(_, row)| Some(&row.id) == lead.as_ref())
                .map(|(index, _)| row_id(*index))
        })
    });
    let making_way = Memo::new(move |_| {
        news.get();
        table.makes_way()
    });
    let hint = Memo::new(move |_| {
        news.get();

        let has_keys = !table.is_narrow();

        table
            .link
            .read(|session: &Session| QueueRow::hint(session, has_keys))
    });

    view! {
        <div class="files-table queue-table" data-narrow=move || table.is_narrow()>
            <div class="files-heads" aria-hidden="true">
                <span class="queue-print">"Print"</span>
                <span class="queue-often">"Times"</span>
                <span>"Takes"</span>
                <span class="queue-filament">"Filament"</span>
                <span>"Done"</span>
            </div>
            <div
                class="files-list"
                role="grid"
                tabindex="0"
                aria-label="Queue"
                aria-describedby="queue-hint"
                aria-rowcount=count
                aria-activedescendant=lead
                node_ref=table.list
                style=move || format!("--row:{}px;--rows:{}", table.row(), count.get())
                data-dragging=move || table.drag.read().as_ref().is_some_and(Drag::is_meant)
                on:keydown=move |event| table.take_key(&event)
                on:focus=move |_| table.take_the_focus()
                on:contextmenu=move |event| {
                    if event.target() == event.current_target() {
                        event.prevent_default();
                        table.open_the_menu_of_the_lead();
                    }
                }
            >
                <For
                    each=move || {
                        rows.get().into_iter().map(|(_, row)| row.id).collect::<Vec<_>>()
                    }
                    key=|id| id.clone()
                    let(id)
                >
                    <Line table rows making_way id />
                </For>
            </div>
        </div>
        <p class="queue-hint" id="queue-hint">
            {hint}
        </p>
        <p class="unseen" role="status">
            {table.said}
        </p>
        <Deeds table />
    }
}

#[component]
fn Line(
    table: Table,
    rows: Memo<ShownRows>,
    making_way: Memo<Option<(usize, usize)>>,
    id: String,
) -> impl IntoView {
    let id = StoredValue::new(id);
    let news = follow_the_news(table.link);

    let found = move || {
        id.with_value(|id| rows.with(|rows| rows.iter().find(|(_, row)| row.id == *id).cloned()))
    };
    let first = untrack(found);

    let Some(first) = first else {
        return ().into_any();
    };

    let shown = Memo::new(move |last: Option<&(usize, QueueRow)>| {
        found().unwrap_or_else(|| last.cloned().unwrap_or_else(|| first.clone()))
    });
    let index = Memo::new(move |_| shown.read().0);
    let row = Signal::derive(move || shown.get().1);
    let refused = Memo::new(move |_| {
        news.get();
        id.with_value(|id| table.refusals(id))
    });

    let is_lead = Memo::new(move |_| id.with_value(|id| table.lead.read().as_ref() == Some(id)));
    let dragged_by = Memo::new(move |_| {
        id.with_value(|id| {
            table
                .drag
                .read()
                .as_ref()
                .filter(|drag| drag.is_meant() && drag.id == *id)
                .map(Drag::moved_by)
        })
    });
    let moved_by = Memo::new(move |_| {
        dragged_by.get().unwrap_or_else(|| {
            making_way.get().map_or(0.0, |(from, gap)| {
                rows_aside(index.get(), from, gap) * table.row()
            })
        })
    });
    let lead_here = move || {
        id.with_value(|id| table.lead.set(Some(id.clone())));
        table.lead_row.set_value(index.get_untracked());
    };

    view! {
        <div
            class="file"
            role="row"
            id=move || row_id(index.get())
            aria-rowindex=move || index.get() + 1
            aria-label=move || shown.read().1.in_words.clone()
            aria-selected=move || if is_lead.get() { "true" } else { "false" }
            data-lead=is_lead
            data-dragged=move || dragged_by.read().is_some()
            style=move || {
                format!("--at:{};--by:{}px", index.get(), moved_by.get())
            }
            on:pointerdown=move |event| {
                lead_here();
                id.with_value(|id| table.grab(&event, id));
            }
            on:contextmenu=move |event| {
                event.prevent_default();
                event.stop_propagation();
                lead_here();
                table.open_the_menu((event.client_x(), event.client_y()));
            }
        >
            <QueueLine
                row
                refused
                on_count=move |deed| id.with_value(|id| table.does(deed, id))
                on_deeds=move |event: MouseEvent| {
                    lead_here();
                    table.open_the_menu(under_the_button(&event));
                }
            />
        </div>
    }
    .into_any()
}

#[allow(clippy::cast_possible_truncation)]
fn under_the_button(event: &MouseEvent) -> (i32, i32) {
    event
        .current_target()
        .and_then(|button| button.dyn_into::<Element>().ok())
        .map_or((event.client_x(), event.client_y()), |button| {
            let edge = button.get_bounding_client_rect();

            (edge.left() as i32, edge.bottom() as i32)
        })
}

#[component]
fn Deeds(table: Table) -> impl IntoView {
    let news = follow_the_news(table.link);
    let offered = Memo::new(move |_| {
        news.get();

        match table.lead.read().as_deref() {
            Some(lead) if table.popup.is_open() => table
                .link
                .read(|session| QueueDeed::with_one(session, lead)),
            _ => Vec::new(),
        }
    });

    let item = |(index, offered): (usize, OfferedQueueDeed)| MenuItem {
        label: offered.deed.label().to_owned(),
        icon: Some(offered.deed.icon()),
        does: MenuDeed::Choose(index),
        is_current: false,
        refused: offered.refused,
    };
    let items = move || {
        offered
            .get()
            .into_iter()
            .enumerate()
            .map(item)
            .collect::<Vec<_>>()
    };
    let choose = move |index: usize| {
        if let (Some(deed), Some(lead)) = (QueueDeed::ALL.get(index), table.lead.get_untracked()) {
            table.does(*deed, &lead);
        }
    };

    view! {
        <PopupMenu
            popup=table.popup
            label="What can be done"
            items=Signal::derive(items)
            on_choose=choose
        />
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::bench::Bench;

    fn table_over_five_prints(bench: &mut Bench) -> Table {
        let jobs = (1..=5)
            .map(|number| {
                json!({
                    "job_id": format!("id{number}"),
                    "filename": format!("parts/{number}.gcode"),
                    "time_added": 1.0,
                    "time_in_queue": 1.0
                })
            })
            .collect::<Vec<_>>();

        bench.answers(
            "server.job_queue.status",
            json!({"queued_jobs": jobs, "queue_state": "paused"}),
        );
        bench.link.read_queue();
        bench.answer_everything();

        provide_context(bench.link);
        provide_context(Pane::new());
        provide_context(Controls::new(bench.link));
        provide_context(InHand::new(bench.link));

        Table::new()
    }

    #[test]
    fn a_row_held_over_another_place_is_named_and_told_which_place_that_is() {
        let mut bench = Bench::beside(
            json!({
                "klippy_connected": true,
                "klippy_state": "ready",
                "components": ["job_queue"]
            }),
            json!({}),
        );

        let table = table_over_five_prints(&mut bench);
        let mut drag = Drag::begun("id1".to_owned(), 1, 10.0);

        drag.moved_to(ROW * 1.9);
        table.drag.set(Some(drag));

        let (name, says) = table.carried().unwrap();

        assert_eq!(name, "1.gcode");
        assert_eq!(says.words, "Place 2 of 5");
    }

    #[test]
    fn arrows_walk_the_rows_and_stop_at_the_ends() {
        assert_eq!(walked("ArrowDown", None, 3), Some(0));
        assert_eq!(walked("ArrowDown", Some(2), 3), Some(2));
        assert_eq!(walked("ArrowUp", Some(0), 3), Some(0));
        assert_eq!(walked("PageDown", Some(1), 30), Some(11));
        assert_eq!(walked("End", Some(1), 30), Some(29));
        assert_eq!(walked("ArrowDown", None, 0), None);
        assert_eq!(walked("a", Some(1), 30), None);
    }

    #[test]
    fn with_alt_the_same_keys_move_the_print() {
        assert_eq!(deed_of_a_key("ArrowUp", true), Some(QueueDeed::Up));
        assert_eq!(deed_of_a_key("End", true), Some(QueueDeed::ToEnd));
        assert_eq!(deed_of_a_key("ArrowUp", false), None);
        assert_eq!(deed_of_a_key("Delete", false), Some(QueueDeed::Remove));
    }
}
