use gpui::{
    App, Context, Entity, FocusHandle, Focusable as _, IntoElement, Render, Role, ScrollHandle,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use tiller_client::{Action, Depth, FileLayout, FilePath, FileWork, Icon, Topic};

use super::deeds::{Became, Deeds, OnDone, press};
use crate::{
    connection::{Connection, Heard, Outcome},
    desk::Desk,
    ui::{
        controls::Controls,
        parts::{
            button::{Button, Look},
            icon::Glyph,
            labelled::Labelled,
            scroll::Scrollbar,
            sight::{KeepsInSight as _, ScrollsToTheFocus, a_stop},
            switch::Switch,
            text_field::{TextField, TextFieldEvent},
        },
        skin::Skin,
    },
};

const FOLDERS: f32 = 260.0;
const FOLDER: f32 = 40.0;

type Turn = Box<dyn Fn(&str) -> Action>;
type OnNamed = Box<dyn Fn(&str, &mut Window, &mut App)>;

struct Naming {
    controls: Controls,
    name: Entity<TextField>,
    yes: &'static str,
    turn: Turn,
    on_named: OnNamed,
    is_touched: bool,
    is_waiting: bool,
    _following: [Subscription; 2],
}

struct Moving {
    controls: Controls,
    items: Vec<FilePath>,
    place: FilePath,
    shows_hidden: bool,
    on_done: OnDone,
    first: FocusHandle,
    scroll: ScrollHandle,
    _following: Subscription,
}

struct Columns {
    controls: Controls,
    desk: Entity<Desk>,
    folder: FilePath,
    done: FocusHandle,
}

pub fn ask_for_a_new_name(
    controls: &Controls,
    path: FilePath,
    on_done: OnDone,
    window: &mut Window,
    cx: &mut App,
) {
    let title = format!("Rename {}", path.name());
    let beginning = path.name().to_owned();
    let renamed = path.clone();

    let turn = Box::new(move |name: &str| FileWork::rename(path.clone(), name));
    let on_named = Box::new(move |name: &str, window: &mut Window, cx: &mut App| {
        let now = renamed.parent().and_then(|folder| folder.join(name));

        if let Some(path) = now {
            on_done(Became::Renamed(path), window, cx);
        }
    });

    ask_for_a_name(
        controls,
        title,
        beginning,
        "Rename",
        (turn, on_named),
        window,
        cx,
    );
}

pub fn ask_for_a_folder(controls: &Controls, folder: FilePath, window: &mut Window, cx: &mut App) {
    ask_for_a_name(
        controls,
        format!("New folder in {}", folder.title()),
        String::new(),
        "Create",
        (
            Box::new(move |name: &str| FileWork::new_folder(folder.clone(), name)),
            Box::new(|_: &str, _: &mut Window, _: &mut App| {}),
        ),
        window,
        cx,
    );
}

fn ask_for_a_name(
    controls: &Controls,
    title: String,
    beginning: String,
    yes: &'static str,
    (turn, on_named): (Turn, OnNamed),
    window: &mut Window,
    cx: &mut App,
) {
    let name = cx.new(|cx| {
        let mut name = TextField::new("Name", "", window, cx);

        name.set_text(beginning, cx);
        name
    });
    let first = name.focus_handle(cx);
    let form = cx.new(|cx| Naming {
        _following: [
            cx.subscribe_in(
                &name,
                window,
                |form: &mut Naming, _, event, window, cx| match event {
                    TextFieldEvent::Submitted => form.press(window, cx),

                    TextFieldEvent::Changed => {
                        form.is_touched = true;
                        cx.notify();
                    }

                    TextFieldEvent::Left => {}
                },
            ),
            on_news(&controls.connection, cx),
        ],
        controls: controls.clone(),
        name,
        yes,
        turn,
        on_named,
        is_touched: false,
        is_waiting: false,
    });

    controls.overlays.update(cx, |overlays, cx| {
        overlays.open(title, form, &first, window, cx);
    });
}

fn on_news<V: 'static>(connection: &Entity<Connection>, cx: &mut Context<V>) -> Subscription {
    cx.subscribe(connection, |_, _, Heard(changes), cx| {
        if changes.is_about(Topic::Files) || changes.is_about(Topic::Phase) {
            cx.notify();
        }
    })
}

impl Naming {
    fn refused(&self, cx: &App) -> Option<SharedString> {
        let action = (self.turn)(self.name.read(cx).text());

        refusal(&self.controls, &action, cx)
    }

    fn press(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_touched = true;
        cx.notify();

        if self.is_waiting || self.refused(cx).is_some() {
            return;
        }

        let action = (self.turn)(self.name.read(cx).text());
        let (form, controls) = (cx.weak_entity(), self.controls.clone());

        self.is_waiting = true;
        window.defer(cx, move |window, cx| {
            let on_answer = move |outcome, window: &mut Window, cx: &mut App| {
                let _the_form_may_be_closed =
                    form.update(cx, |form, cx| form.end(outcome, window, cx));
            };

            press(&controls, &action, on_answer, window, cx);
        });
    }

    fn end(&mut self, outcome: Outcome, window: &mut Window, cx: &mut Context<Self>) {
        self.is_waiting = false;
        cx.notify();

        if outcome == Outcome::Done {
            let name = self.name.read(cx).text().trim().to_owned();

            self.controls
                .overlays
                .update(cx, |overlays, cx| overlays.close(window, cx));
            (self.on_named)(&name, window, cx);
        }
    }
}

impl Render for Naming {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let form = cx.entity();
        let refused = self.refused(cx);
        let problem = refused.clone().filter(|_| self.is_touched);

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(Labelled::new("Name", &self.name).problem(problem))
            .child(
                answers(&self.controls).child(
                    Button::new("name-it", self.yes)
                        .look(Look::Primary)
                        .refused(refused)
                        .busy(self.is_waiting)
                        .on_press(move |window, cx| {
                            form.update(cx, |form, cx| form.press(window, cx));
                        }),
                ),
            )
    }
}

pub fn ask_where_to(
    deeds: &Deeds,
    items: Vec<FilePath>,
    on_done: OnDone,
    window: &mut Window,
    cx: &mut App,
) {
    let title = match items.as_slice() {
        [one] => format!("Move {}", one.name()),
        several => format!("Move {} items", several.len()),
    };
    let place = items.first().and_then(FilePath::parent).unwrap_or_default();
    let form = cx.new(|cx| Moving {
        _following: on_news(&deeds.controls.connection, cx),
        controls: deeds.controls.clone(),
        items,
        shows_hidden: deeds.shows_hidden,
        on_done,
        first: cx.focus_handle().tab_stop(true),
        scroll: ScrollHandle::new(),
        place: FilePath::default(),
    });
    let first = form.read(cx).first.clone();

    form.update(cx, |form, cx| form.go(place, cx));
    deeds.controls.overlays.update(cx, |overlays, cx| {
        overlays.open(title, form, &first, window, cx);
    });
}

impl Moving {
    fn go(&mut self, place: FilePath, cx: &mut Context<Self>) {
        self.controls
            .connection
            .read(cx)
            .look_into_folder(&place, Depth::Here);
        self.place = place;
        self.scroll.set_offset(gpui::Point::default());
        cx.notify();
    }

    fn action(&self) -> Action {
        FileWork::move_to(self.items.clone(), self.place.clone())
    }

    fn move_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (action, controls) = (self.action(), self.controls.clone());
        let on_done = self.on_done.clone();

        self.controls
            .overlays
            .update(cx, |overlays, cx| overlays.close(window, cx));
        window.defer(cx, move |window, cx| {
            let on_answer = move |outcome, window: &mut Window, cx: &mut App| {
                if outcome == Outcome::Done {
                    on_done(Became::Gone, window, cx);
                }
            };

            press(&controls, &action, on_answer, window, cx);
        });
    }

    fn folder(
        name: String,
        to: FilePath,
        icon: Icon,
        skin: Skin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let selector = name.clone();
        let stop = a_stop(SharedString::from(format!("stop {name}")), window, cx);
        let form = cx.weak_entity();

        div()
            .id(SharedString::from(name.clone()))
            .debug_selector(|| selector)
            .role(Role::Button)
            .aria_label(name.clone())
            .keeps_in_sight(&stop)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.0))
            .h(px(FOLDER))
            .px(px(8.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(skin.clear())
            .cursor_pointer()
            .hover(|row| row.bg(skin.hover))
            .focus_visible(|row| skin.ring_in(skin.accent, row))
            .on_click(move |_, window, cx| {
                let to = to.clone();

                let _the_form_may_be_closed = form.update(cx, |form, cx| {
                    window.focus(&form.first, cx);
                    form.go(to, cx);
                });
            })
            .child(Glyph::new(icon))
            .child(div().min_w_0().truncate().child(name))
    }
}

impl Render for Moving {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let refused = refusal(&self.controls, &self.action(), cx);

        let (is_known, folders) = self.controls.connection.read(cx).read(|session| {
            let files = session.files();
            let folders: Vec<_> = files
                .folders_in(&self.place, self.shows_hidden)
                .iter()
                .map(|item| item.path.clone())
                .filter(|path| !self.items.contains(path))
                .collect();

            (files.is_known(&self.place), folders)
        });

        let words = match (is_known, folders.is_empty()) {
            (false, _) => Some("Reading the folder"),
            (true, true) => Some("No folders in here"),
            (true, false) => None,
        };
        let above = self.place.parent().map(|parent| {
            let title = format!("Up to {}", parent.title());

            Self::folder(title, parent, Icon::Up, skin, window, cx)
        });
        let below: Vec<_> = folders
            .into_iter()
            .map(|folder| Self::folder(folder.title(), folder, Icon::Files, skin, window, cx))
            .collect();
        let form = cx.entity();

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .text_color(skin.muted)
                    .child(format!("Into {}", self.place.title())),
            )
            .child(
                div()
                    .relative()
                    .h(px(FOLDERS))
                    .child(ScrollsToTheFocus::new(
                        &self.scroll,
                        div()
                            .id("folders")
                            .size_full()
                            .flex()
                            .flex_col()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .children(above)
                            .children(below)
                            .children(words.map(|words| {
                                div()
                                    .flex_none()
                                    .p(px(8.0))
                                    .text_color(skin.muted)
                                    .child(words)
                            })),
                    ))
                    .child(Scrollbar::new("folders-scrollbar", &self.scroll)),
            )
            .child(
                answers(&self.controls).child(
                    Button::new("move-here", "Move here")
                        .look(Look::Primary)
                        .focus(&self.first)
                        .refused(refused)
                        .on_press(move |window, cx| {
                            form.update(cx, |form, cx| form.move_here(window, cx));
                        }),
                ),
            )
    }
}

pub fn ask_for_the_columns(
    controls: &Controls,
    desk: &Entity<Desk>,
    folder: FilePath,
    window: &mut Window,
    cx: &mut App,
) {
    let form = cx.new(|cx| Columns {
        controls: controls.clone(),
        desk: desk.clone(),
        folder,
        done: cx.focus_handle().tab_stop(true),
    });
    let first = form.read(cx).done.clone();

    controls.overlays.update(cx, |overlays, cx| {
        overlays.open("Columns", form, &first, window, cx);
    });
}

impl Columns {
    fn switch(
        &self,
        label: &'static str,
        is_on: bool,
        change: impl Fn(&mut FileLayout, bool) + 'static,
        cx: &Context<Self>,
    ) -> Switch {
        let (desk, form) = (self.desk.clone(), cx.weak_entity());

        Switch::new(label, label, is_on, move |is_on, _, cx| {
            desk.update(cx, |desk, cx| {
                desk.change_the_files_layout(|layout| change(layout, is_on), cx);
            });

            let _the_form_may_be_closed = form.update(cx, |_, cx| cx.notify());
        })
    }
}

impl Render for Columns {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let layout = self.desk.read(cx).files_layout().clone();
        let overlays = self.controls.overlays.clone();

        let columns = FileLayout::choosable_in(&self.folder)
            .into_iter()
            .map(|column| {
                let is_on = layout.columns.contains(&column);

                self.switch(
                    column.label(),
                    is_on,
                    move |layout, is_on| layout.show(column, is_on),
                    cx,
                )
            });
        let hidden = self.switch(
            "Show hidden files",
            layout.shows_hidden,
            |layout, is_on| layout.shows_hidden = is_on,
            cx,
        );

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(div().flex().flex_col().gap(px(4.0)).children(columns))
            .child(hidden)
            .child(
                div().flex().justify_end().child(
                    Button::new("done", "Done")
                        .look(Look::Primary)
                        .focus(&self.done)
                        .on_press(move |window, cx| {
                            overlays.update(cx, |overlays, cx| overlays.close(window, cx));
                        }),
                ),
            )
    }
}

fn refusal(controls: &Controls, action: &Action, cx: &App) -> Option<SharedString> {
    controls.connection.read(cx).read(|session| {
        session
            .offer(action)
            .reason()
            .map(|reason| reason.to_string().into())
    })
}

fn answers(controls: &Controls) -> gpui::Div {
    let overlays = controls.overlays.clone();

    div()
        .flex()
        .justify_end()
        .gap(px(8.0))
        .child(Button::new("back", "Back").on_press(move |window, cx| {
            overlays.update(cx, |overlays, cx| overlays.close(window, cx));
        }))
}
