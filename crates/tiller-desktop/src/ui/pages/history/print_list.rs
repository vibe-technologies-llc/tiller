use std::{collections::HashMap, time::Duration};

use gpui::{
    AnyElement, Bounds, Context, Entity, EventEmitter, FocusHandle, IntoElement, Pixels, Render,
    Role, ScrollHandle, Task, Window, canvas, div, point, prelude::*, px,
};
use tiller_client::{FoundPrints, InSight, PrintRow};

use super::line::{NARROW_ROW, ROW, headings, print_line};
use crate::{
    clock::{seconds_east, since_the_epoch},
    connection::Connection,
    ui::{
        keys::{self, LIST},
        parts::picture::Picture,
        skin::Skin,
    },
};

const NARROW: f32 = 720.0;
const PICTURE_PIXELS: u32 = 112;
const HEIGHT_BEFORE_IT_IS_MEASURED: f64 = 800.0;
const PAGE: usize = 8;
const PICTURES_AT_ONCE: usize = 4;
const PICTURES_KEPT: usize = 60;
const SCROLLING_RESTS: Duration = Duration::from_millis(120);

pub struct Opened(pub String);

pub struct Reached(pub usize);

pub struct PrintList {
    connection: Entity<Connection>,
    scroll: ScrollHandle,
    found: FoundPrints,
    selected: Option<usize>,
    place: Option<Place>,
    pictures: HashMap<String, (String, Entity<Picture>)>,
    fetching: Option<Task<()>>,
    reached: usize,
    focus: FocusHandle,
    #[cfg(test)]
    pub rows_drawn: usize,
    #[cfg(test)]
    pub times_drawn: usize,
}

#[derive(Clone, Copy, PartialEq)]
struct Place {
    below_the_top_of_the_page: Pixels,
    width: Pixels,
}

impl EventEmitter<Opened> for PrintList {}

impl EventEmitter<Reached> for PrintList {}

impl PrintList {
    pub fn new(
        connection: Entity<Connection>,
        scroll: ScrollHandle,
        found: FoundPrints,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            connection,
            scroll,
            found,
            selected: None,
            place: None,
            pictures: HashMap::new(),
            fetching: None,
            reached: 0,
            focus: cx.focus_handle().tab_stop(true),
            #[cfg(test)]
            rows_drawn: 0,
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    pub fn show(&mut self, found: FoundPrints, cx: &mut Context<Self>) {
        let chosen = self
            .selected
            .and_then(|index| self.found.prints.get(index))
            .map(|print| print.id.clone());

        self.selected = chosen.and_then(|id| found.prints.iter().position(|print| print.id == id));
        self.found = found;
        cx.notify();
    }

    pub fn take_the_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    fn is_narrow(&self) -> bool {
        self.place.is_some_and(|place| place.width < px(NARROW))
    }

    fn sight(&self) -> InSight {
        let row = f64::from(if self.is_narrow() { NARROW_ROW } else { ROW });

        match self.place {
            Some(place) => InSight {
                row,
                above: f64::from(f32::from(
                    -self.scroll.offset().y - place.below_the_top_of_the_page,
                )),
                height: f64::from(f32::from(self.scroll.bounds().size.height)),
            },

            None => InSight {
                row,
                above: 0.0,
                height: HEIGHT_BEFORE_IT_IS_MEASURED,
            },
        }
    }

    fn measured(&mut self, list: Bounds<Pixels>, cx: &mut Context<Self>) {
        let place = Place {
            below_the_top_of_the_page: list.top()
                - self.scroll.bounds().top()
                - self.scroll.offset().y,
            width: list.size.width,
        };

        if self.place != Some(place) {
            self.place = Some(place);
            cx.notify();
        }
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(last) = self.found.prints.len().checked_sub(1) else {
            return;
        };
        let index = index.min(last);
        let sight = self.sight();

        if let Some(above) = sight.above_to_show(index) {
            let further = pixels(above - sight.above);
            let offset = self.scroll.offset();

            self.scroll.set_offset(point(offset.x, offset.y - further));
        }

        self.selected = Some(index);
        cx.notify();
    }

    fn step(&mut self, is_forward: bool, by: usize, cx: &mut Context<Self>) {
        let next = match self.selected {
            None => 0,
            Some(at) if is_forward => at.saturating_add(by),
            Some(at) => at.saturating_sub(by),
        };

        self.select(next, cx);
    }

    fn open(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(print) = self.found.prints.get(index) {
            self.selected = Some(index);
            cx.emit(Opened(print.id.clone()));
        }
    }

    fn fetch_what_is_missing(&mut self, rows: &[(usize, PrintRow)], cx: &mut Context<Self>) {
        let is_fetched = |row: &PrintRow| {
            let known = self.pictures.get(&row.id).map(|(path, _)| path);

            known == row.picture.as_ref()
        };
        let missing: Vec<_> = rows
            .iter()
            .filter(|(_, row)| !is_fetched(row))
            .filter_map(|(_, row)| Some((row.id.clone(), row.picture.clone()?)))
            .take(PICTURES_AT_ONCE)
            .collect();

        self.fetching = (!missing.is_empty()).then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SCROLLING_RESTS).await;

                let _the_list_may_be_gone = this.update(cx, |list, cx| {
                    for (id, path) in missing {
                        let connection = list.connection.clone();
                        let wanted = path.clone();

                        let picture = cx.new(|cx| {
                            Picture::new(connection, move |_| Some(wanted.clone()), cx).small()
                        });

                        list.pictures.insert(id, (path, picture));
                    }

                    cx.notify();
                });
            })
        });

        if self.pictures.len() > PICTURES_KEPT {
            self.pictures
                .retain(|id, _| rows.iter().any(|(_, row)| row.id == *id));
        }
    }

    fn rows_in_sight(&self, cx: &Context<Self>) -> Vec<(usize, PrintRow)> {
        let now = since_the_epoch();
        let count = self.found.prints.len();
        let rows = self.sight().rows(count);

        self.connection.read(cx).read(|session| {
            rows.map(|index| {
                let print = &self.found.prints[index];

                (
                    index,
                    PrintRow::of(session, print, PICTURE_PIXELS, now, seconds_east),
                )
            })
            .collect()
        })
    }

    fn row(
        &self,
        index: usize,
        row: &PrintRow,
        is_reached_by_keyboard: bool,
        skin: Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_narrow = self.is_narrow();
        let sight = self.sight();
        let is_selected = self.selected == Some(index);
        let selector = format!("print {}", row.id);

        let picture = match self.pictures.get(&row.id) {
            Some((_, picture)) => picture.clone().into_any_element(),
            None => Picture::nothing_yet(skin),
        };

        div()
            .id(gpui::SharedString::from(row.id.clone()))
            .debug_selector(|| selector)
            .role(Role::ListItem)
            .aria_label(row.in_words.clone())
            .aria_position_in_set(index + 1)
            .aria_size_of_set(self.found.prints.len())
            .aria_selected(is_selected)
            .absolute()
            .left_0()
            .top(pixels(sight.top_of(index)))
            .w_full()
            .h(pixels(sight.row))
            .border_t_1()
            .border_color(skin.border)
            .cursor_pointer()
            .when(is_selected && is_reached_by_keyboard, |row| {
                row.bg(skin.raised)
            })
            .hover(|row| row.bg(skin.hover))
            .on_click(cx.listener(move |list, _, _, cx| list.open(index, cx)))
            .child(print_line(row, picture, is_narrow, skin))
            .into_any_element()
    }
}

#[allow(clippy::cast_possible_truncation)]
fn pixels(length: f64) -> Pixels {
    px(length as f32)
}

impl Render for PrintList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_reached_by_keyboard =
            self.focus.is_focused(window) && window.last_input_was_keyboard();
        let count = self.found.prints.len();
        let whole = self.sight().top_of(count);
        let rows = self.rows_in_sight(cx);

        #[cfg(test)]
        {
            self.rows_drawn = rows.len();
            self.times_drawn += 1;
        }

        let reached = rows.last().map_or(0, |(index, _)| index + 1);

        if reached > self.reached {
            self.reached = reached;
            cx.emit(Reached(reached));
        }

        self.fetch_what_is_missing(&rows, cx);

        let lines: Vec<_> = rows
            .iter()
            .map(|(index, row)| self.row(*index, row, is_reached_by_keyboard, skin, cx))
            .collect();
        let list = cx.weak_entity();
        let measure = canvas(
            move |bounds, window, cx| {
                let list = list.clone();

                window.defer(cx, move |_, cx| {
                    let _the_list_may_be_gone =
                        list.update(cx, |list, cx| list.measured(bounds, cx));
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();

        div()
            .id("prints")
            .track_focus(&self.focus)
            .key_context(LIST)
            .role(Role::List)
            .aria_label("Prints")
            .w_full()
            .rounded(px(8.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.panel)
            .overflow_hidden()
            .when(is_reached_by_keyboard, |list| {
                list.border_color(skin.accent)
            })
            .on_action(cx.listener(|list, _: &keys::Previous, _, cx| list.step(false, 1, cx)))
            .on_action(cx.listener(|list, _: &keys::Next, _, cx| list.step(true, 1, cx)))
            .on_action(cx.listener(|list, _: &keys::PreviousPage, _, cx| {
                list.step(false, PAGE, cx);
            }))
            .on_action(cx.listener(|list, _: &keys::NextPage, _, cx| list.step(true, PAGE, cx)))
            .on_action(cx.listener(|list, _: &keys::First, _, cx| list.select(0, cx)))
            .on_action(cx.listener(|list, _: &keys::Last, _, cx| list.select(usize::MAX, cx)))
            .on_action(cx.listener(|list, _: &keys::Choose, _, cx| {
                if let Some(selected) = list.selected {
                    list.open(selected, cx);
                }
            }))
            .when(!self.is_narrow(), |list| list.child(headings(skin)))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(pixels(whole))
                    .child(measure)
                    .children(lines),
            )
    }
}
