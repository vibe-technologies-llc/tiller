mod films;
mod head;
mod measuring;
mod settings;
mod to_set_up;

use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*, px};
use tiller_client::{Depth, Films, TimelapseBlank, ToSetUp};

use self::{films::FilmShelf, head::Head, settings::SettingsCard, to_set_up::what_is_missing};
pub use self::{films::film_card, head::head_face};
use super::files::{FilesDesk, Over, ROOM_FOR_WHAT_IS_SENT};
use crate::{
    connection::{Connection, Feed, Watch},
    desk::Desk,
    ui::{
        controls::Controls,
        parts::{button::Button, empty::Empty, icon::Icon, kept::Kept},
        skin::Skin,
    },
};

const TWO_COLUMNS_FROM: f32 = 1100.0;
const GAP: f32 = 20.0;

pub struct Timelapse {
    connection: Entity<Connection>,
    desk: Entity<Desk>,
    blank: Watch<Option<TimelapseBlank>>,
    missing: Watch<Option<ToSetUp>>,
    head: Kept<Head>,
    settings: Kept<SettingsCard>,
    films: Kept<FilmShelf>,
    over: Entity<Over>,
    is_covered: bool,
    _following: Subscription,
}

impl Timelapse {
    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        files_desk: &FilesDesk,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = &controls.connection;
        let sending = files_desk.sending();

        connection.read(cx).read_timelapse();
        connection
            .read(cx)
            .read_files(&Films::folder(), Depth::Here);

        let head = cx.new(|cx| Head::new(controls, cx));
        let settings = cx.new(|cx| SettingsCard::new(controls, window, cx));
        let films = cx.new(|cx| FilmShelf::new(controls, sending, cx));

        Self {
            blank: Watch::new(connection, Feed::Printer, cx, TimelapseBlank::of),
            missing: Watch::new(connection, Feed::Printer, cx, ToSetUp::of),
            head: Kept::new(head, cx),
            settings: Kept::new(settings, cx),
            films: Kept::new(films, cx),
            over: files_desk.over_another_page(&controls.connection, cx),
            is_covered: !sending.read(cx).is_empty(),
            _following: cx.observe(sending, |page, sending, cx| {
                let is_covered = !sending.read(cx).is_empty();

                if page.is_covered != is_covered {
                    page.is_covered = is_covered;
                    cx.notify();
                }
            }),
            connection: connection.clone(),
            desk: desk.clone(),
        }
    }

    pub fn over(&self) -> &Entity<Over> {
        &self.over
    }

    #[cfg(test)]
    pub fn films_in_words(&self, cx: &gpui::App) -> Vec<String> {
        self.films.view().read(cx).in_words()
    }

    #[cfg(test)]
    pub fn times_drawn(&self, cx: &gpui::App) -> [usize; 3] {
        [
            self.head.view().read(cx).times_drawn,
            self.settings.view().read(cx).times_drawn,
            self.films.view().read(cx).times_drawn,
        ]
    }

    fn nothing_to_show(&self, blank: &TimelapseBlank) -> Empty {
        let connection = self.connection.clone();
        let again = Button::new("again", "Try again")
            .on_press(move |_, cx| connection.read(cx).read_timelapse_again());

        Empty::new(Icon::Timelapse, blank.title, blank.words.clone())
            .when(blank.can_try_again, |empty| empty.child(again))
    }
}

impl Render for Timelapse {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
        let page = div().flex().flex_col().gap(px(GAP));

        if let Some(blank) = &*self.blank.get() {
            return page.child(self.nothing_to_show(blank));
        }

        let missing = self
            .missing
            .get()
            .as_ref()
            .map(|missing| what_is_missing(missing, &self.desk, skin));
        let head = div().min_w_0().child(self.head.show(window));
        let settings = div().min_w_0().child(self.settings.show(window));

        let first = div().flex().gap(px(GAP)).map(|first| {
            if is_wide {
                first
                    .items_start()
                    .child(head.flex_1())
                    .child(settings.flex_1())
            } else {
                first
                    .flex_col()
                    .child(head.w_full())
                    .child(settings.w_full())
            }
        });

        page.children(missing)
            .child(first)
            .child(self.films.show(window))
            .when(self.is_covered, |page| {
                page.child(div().h(px(ROOM_FOR_WHAT_IS_SENT)))
            })
    }
}
