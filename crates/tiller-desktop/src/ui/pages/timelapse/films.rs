use std::collections::HashMap;

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, Render, Role, SharedString,
    Subscription, Task, Window, div, prelude::*, px,
};
use tiller_client::{FilePath, Film, Films, TimelapseBlank, Topic};

use super::measuring::measure_the_next;
use crate::{
    clock::{seconds_east, since_the_epoch},
    connection::Heard,
    ui::{
        controls::{ActionButton, Controls},
        pages::{calendar::on_every_minute, files::Sending},
        parts::{
            button::{Button, Look},
            card::Card,
            empty::Empty,
            icon::{Glyph, Icon},
            pictures::{Pictured, Pictures},
        },
        skin::Skin,
    },
};

const TITLE: &str = "Videos";
const SHAPE_OF_A_PICTURE: f32 = 16.0 / 9.0;
const COLUMN: f32 = 300.0;
const ROOM_OF_THE_NAVIGATION: f32 = 240.0;
const MOST_COLUMNS: u16 = 4;
const NEWS_FOR_IT: [Topic; 4] = [Topic::Files, Topic::Timelapse, Topic::Phase, Topic::Units];

pub struct FilmShelf {
    controls: Controls,
    sending: Entity<Sending>,
    films: Films,
    most: usize,
    pictures: Pictures,
    deleting: HashMap<FilePath, Entity<ActionButton>>,
    measuring: Option<Task<()>>,
    _following: Subscription,
    _watching_the_clock: Task<()>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl FilmShelf {
    pub fn new(controls: &Controls, sending: &Entity<Sending>, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        let mut shelf = Self {
            films: Films {
                films: Vec::new(),
                more: 0,
                blank: None,
            },
            most: Films::AT_ONCE,
            pictures: Pictures::new(connection.clone()),
            deleting: HashMap::new(),
            measuring: None,
            _following: cx.subscribe(connection, |shelf, _, Heard(changes), cx| {
                if NEWS_FOR_IT.iter().any(|topic| changes.is_about(*topic)) {
                    shelf.look_again(cx);
                }
            }),
            _watching_the_clock: on_every_minute(cx, Self::look_again),
            controls: controls.clone(),
            sending: sending.clone(),
            #[cfg(test)]
            times_drawn: 0,
        };

        shelf.look_again(cx);
        shelf
    }

    #[cfg(test)]
    pub fn in_words(&self) -> Vec<String> {
        self.films
            .films
            .iter()
            .map(|film| film.in_words.clone())
            .collect()
    }

    fn look_again(&mut self, cx: &mut Context<Self>) {
        let films = self
            .controls
            .connection
            .read(cx)
            .read(|session| Films::of(session, self.most, since_the_epoch(), seconds_east));

        if self.films != films {
            self.films = films;
            self.offer_to_delete(cx);
            cx.notify();
        }

        self.measure(cx);
    }

    fn measure(&mut self, cx: &mut Context<Self>) {
        if self.measuring.is_none() {
            let is_done = |shelf: &mut Self, cx: &mut Context<Self>| {
                shelf.measuring = None;
                shelf.look_again(cx);
            };

            self.measuring =
                measure_the_next(&self.controls.connection.clone(), self.most, is_done, cx);
        }
    }

    fn offer_to_delete(&mut self, cx: &mut Context<Self>) {
        let mut known = std::mem::take(&mut self.deleting);

        self.deleting = self
            .films
            .films
            .iter()
            .map(|film| {
                let button = known.remove(&film.path).unwrap_or_else(|| {
                    let controls = self.controls.clone();

                    cx.new(|cx| {
                        ActionButton::new(controls, film.delete(), Look::Bare, cx)
                            .named("Delete", format!("Delete {}", film.name))
                    })
                });

                (film.path.clone(), button)
            })
            .collect();
    }

    fn show_more(&mut self, cx: &mut Context<Self>) {
        self.most += Films::AT_ONCE;
        self.look_again(cx);
    }

    fn card(&self, film: &Film, skin: Skin) -> AnyElement {
        let sending = self.sending.clone();
        let path = film.path.clone();
        let play = move |_: &mut Window, cx: &mut App| {
            let path = path.clone();

            sending.update(cx, |sending, cx| sending.watch(path, cx));
        };

        let (sending, path) = (self.sending.clone(), film.path.clone());
        let download = move |_: &mut Window, cx: &mut App| {
            let path = path.clone();

            sending.update(cx, |_, cx| Sending::fetch(path, cx));
        };

        let picture = self.pictures.of(film.path.as_str(), skin);
        let delete = self
            .deleting
            .get(&film.path)
            .map(|delete| delete.clone().into_any_element());

        film_card(film, picture, delete, play, download, skin)
    }

    fn nothing_to_show(&self, blank: &TimelapseBlank) -> Empty {
        let connection = self.controls.connection.clone();
        let again = Button::new("again", "Try again")
            .on_press(move |_, cx| connection.read(cx).read_files_again());

        Empty::new(Icon::Timelapse, blank.title, blank.words.clone())
            .in_a_card()
            .when(blank.can_try_again, |empty| empty.child(again))
    }
}

impl Render for FilmShelf {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let pictured: Vec<_> = self
            .films
            .films
            .iter()
            .map(|film| Pictured {
                id: film.path.as_str().to_owned(),
                path: film.picture.clone(),
            })
            .collect();

        self.pictures
            .fetch_what_is_missing(&pictured, |shelf: &mut Self| &mut shelf.pictures, cx);

        let cards: Vec<_> = self
            .films
            .films
            .iter()
            .map(|film| self.card(film, skin))
            .collect();
        let row = (!cards.is_empty()).then(|| {
            div()
                .id("films")
                .role(Role::List)
                .aria_label(TITLE)
                .grid()
                .grid_cols(columns_in(window))
                .gap(px(20.0))
                .children(cards)
        });
        let more = (self.films.more > 0).then(|| {
            let longer = cx.entity();
            let count = self.films.more.min(Films::AT_ONCE);

            div().flex().child(
                Button::new("more", format!("Show {count} more"))
                    .on_press(move |_, cx| longer.update(cx, Self::show_more)),
            )
        });

        Card::new(TITLE)
            .children(
                self.films
                    .blank
                    .as_ref()
                    .map(|blank| self.nothing_to_show(blank)),
            )
            .children(row)
            .children(more)
    }
}

pub fn film_card(
    film: &Film,
    picture: AnyElement,
    delete: Option<AnyElement>,
    on_play: impl Fn(&mut Window, &mut App) + Clone + 'static,
    on_download: impl Fn(&mut Window, &mut App) + 'static,
    skin: Skin,
) -> AnyElement {
    let spoken = |deed: &str| Some(SharedString::from(format!("{deed} {}", film.name)));
    let selector = format!(
        "film {} {}",
        film.name,
        film.length.as_deref().unwrap_or_default()
    );

    let face = div()
        .id("face")
        .relative()
        .w_full()
        .aspect_ratio(SHAPE_OF_A_PICTURE);
    let face = if film.is_a_video() {
        let play = on_play.clone();

        face.cursor_pointer()
            .on_click(move |_, window, cx| play(window, cx))
            .child(picture)
    } else {
        face.flex()
            .items_center()
            .justify_center()
            .rounded(px(10.0))
            .bg(skin.ground)
            .child(Glyph::new(Icon::Files).size(px(32.0)).colour(skin.muted))
    };

    let play = film.is_a_video().then(|| {
        Button::new("play", "Play")
            .icon(Icon::Play)
            .spoken(spoken("Play"))
            .on_press(on_play)
    });
    let download = Button::new("download", "Download")
        .icon(Icon::Download)
        .spoken(spoken("Download"))
        .on_press(on_download);

    div()
        .id(SharedString::from(film.path.as_str().to_owned()))
        .debug_selector(|| selector)
        .role(Role::ListItem)
        .aria_label(film.in_words.clone())
        .flex()
        .flex_col()
        .min_w_0()
        .gap(px(6.0))
        .child(face)
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .truncate()
                .child(film.name.clone()),
        )
        .child(
            div()
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(film.in_short.clone()),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .children(play)
                .child(download)
                .children(delete),
        )
        .into_any_element()
}

fn columns_in(window: &Window) -> u16 {
    let room = window.viewport_size().width - px(ROOM_OF_THE_NAVIGATION);

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let fitting = (room / px(COLUMN)) as u16;

    fitting.clamp(1, MOST_COLUMNS)
}
