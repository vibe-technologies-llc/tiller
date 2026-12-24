mod head;
mod line;
mod list;

use gpui::{Context, Entity, IntoElement, Render, ScrollHandle, Task, Window, div, prelude::*, px};
use tiller_client::{Page, Phase, QueueBlank, Session};
use tiller_protocol::KlippyState;

use self::head::Head;
pub use self::line::{Room, queue_line};
#[cfg(test)]
pub use self::list::QueueList;
#[cfg(not(test))]
use self::list::QueueList;
use super::{calendar::on_every_minute, title};
use crate::{
    connection::{Connection, Feed, Watch},
    desk::Desk,
    ui::{
        controls::Controls,
        parts::{
            button::{Button, Look},
            empty::Empty,
            icon::Icon,
        },
    },
};

const GAP: f32 = 16.0;

type News = (u64, Phase, KlippyState, bool, bool, String);

pub struct Queue {
    connection: Entity<Connection>,
    desk: Entity<Desk>,
    blank: Watch<Option<QueueBlank>>,
    head: Entity<Head>,
    list: Entity<QueueList>,
    _watching_the_clock: Task<()>,
}

impl Queue {
    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = &controls.connection;

        connection.read(cx).read_queue();

        Self {
            blank: Watch::new(connection, Feed::Printer, cx, QueueBlank::of),
            head: cx.new(|cx| Head::new(controls, cx)),
            list: cx.new(|cx| QueueList::new(controls, scroll, window, cx)),
            connection: connection.clone(),
            desk: desk.clone(),
            _watching_the_clock: on_every_minute(cx, |queue, cx| {
                queue.head.update(cx, |_, cx| cx.notify());
                queue.list.update(cx, |_, cx| cx.notify());
            }),
        }
    }

    #[cfg(test)]
    pub fn list(&self) -> &Entity<QueueList> {
        &self.list
    }

    fn add_files(&self, look: Look) -> Button {
        let desk = self.desk.clone();

        Button::new("add", "Add files")
            .icon(Icon::Plus)
            .look(look)
            .on_press(move |_, cx| desk.update(cx, |desk, cx| desk.open_page(Page::Files, cx)))
    }

    fn nothing_to_show(&self, blank: &QueueBlank) -> Empty {
        let connection = self.connection.clone();
        let again = Button::new("again", "Try again")
            .on_press(move |_, cx| connection.read(cx).read_queue_again());

        Empty::new(Icon::Queue, blank.title, blank.words.clone())
            .when(blank.can_try_again, |empty| empty.child(again))
            .when(blank.can_add, |empty| {
                empty.child(self.add_files(Look::Primary))
            })
    }
}

fn news(session: &Session) -> News {
    let printer = session.printer();

    (
        session.queue().revision(),
        session.phase(),
        printer.klippy().state,
        printer.has_a_job(),
        printer.is_paused(),
        printer.job().file.clone(),
    )
}

impl Render for Queue {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let blank = self.blank.get();

        let heading = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .min_h(px(36.0))
            .child(title(Page::Queue.title()))
            .when(blank.is_none(), |heading| {
                heading.child(self.add_files(Look::Plain))
            });
        let page = div().flex().flex_col().gap(px(GAP)).child(heading);

        match &*blank {
            Some(blank) => page.child(self.nothing_to_show(blank)),
            None => page.child(self.head.clone()).child(self.list.clone()),
        }
    }
}
