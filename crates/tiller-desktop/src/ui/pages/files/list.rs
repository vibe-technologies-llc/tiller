use std::{path::PathBuf, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, EventEmitter, ExternalPaths, FocusHandle,
    Focusable, IntoElement, MouseButton, MouseDownEvent, Pixels, Point, Render, Role, ScrollHandle,
    SharedString, Stateful, Toggled, Window, div, point, prelude::*, px,
};
use tiller_client::{
    Depth, DropWords, FileColumn, FileDeed, FileItem, FileKind, FileLayout, FileOrder, FilePath,
    FileRow, FoundFiles, Icon, Jump, Selection, Units,
};
use tiller_protocol::objects::JobState;

use super::{
    deeds::Deeds,
    line::{COLUMN, GAP, NARROW_ROW, ROW, file_line, heading, icon_of, picture_of},
};
use crate::{
    clock::{seconds_east, since_the_epoch},
    connection::{Connection, Feed, Watch},
    ui::{
        in_hand::{self, Held, Target, Verdict},
        keys::{self, FILES, LIST},
        parts::{
            ghost::Ghost,
            icon::Glyph,
            menu::{Menu, MenuItem},
            pictures::{Pictured, Pictures},
            sight::KeepsInSight as _,
            tick::{BOX, tick_box},
            viewport::{Viewport, pixels},
        },
        skin::Skin,
    },
};

const NARROW: f32 = 640.0;
const LEAST_FOR_THE_NAME: f32 = 320.0;
const PICTURE_PIXELS: u32 = 96;
const PAGE: usize = 8;
const MOST_FOLDERS_COUNTED: usize = 20;
const DEEDS: f32 = 36.0;
const PADDING: f32 = 12.0;
const IN_HAND: f32 = 0.45;
const AIMED_AT: f32 = 0.16;
const OPEN_TO_IT: f32 = 0.45;

pub enum ListEvent {
    Opened {
        path: FilePath,
        kind: FileKind,
    },
    Asked {
        deed: FileDeed,
        paths: Vec<FilePath>,
    },
    Sorted(Option<FileColumn>),
    Dropped {
        items: Vec<FilePath>,
        into: FilePath,
    },
    Arrived {
        paths: Vec<PathBuf>,
        into: FilePath,
    },
    Chose,
}

#[derive(Clone)]
pub struct Dragged(pub Rc<Vec<FilePath>>);

pub struct FileList {
    connection: Entity<Connection>,
    viewport: Viewport,
    open: FilePath,
    layout: FileLayout,
    found: FoundFiles,
    selection: Selection,
    pictures: Pictures,
    popup: Entity<Menu>,
    focus: FocusHandle,
    _changes_every_row: Watch<(String, JobState, Units)>,
    #[cfg(test)]
    pub rows_drawn: usize,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl EventEmitter<ListEvent> for FileList {}

impl Focusable for FileList {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Dragged {
    pub fn may_go_into(&self, folder: &FilePath) -> bool {
        !self.0.iter().any(|item| item.covers(folder))
    }
}

impl FileList {
    pub fn new(
        connection: &Entity<Connection>,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            connection: connection.clone(),
            viewport: Viewport::new(scroll),
            open: FilePath::default(),
            layout: FileLayout::default(),
            found: FoundFiles::default(),
            selection: Selection::default(),
            pictures: Pictures::new(connection.clone()),
            popup: cx.new(|cx| Menu::without_a_button("What can be done", window, cx)),
            focus: cx.focus_handle().tab_stop(true),
            _changes_every_row: Watch::new(connection, Feed::Printer, cx, |session| {
                let job = session.printer().job();

                (job.file.clone(), job.state, session.units())
            }),
            #[cfg(test)]
            rows_drawn: 0,
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    pub fn show(
        &mut self,
        open: &FilePath,
        layout: &FileLayout,
        found: FoundFiles,
        cx: &mut Context<Self>,
    ) {
        let before = self.selection.clone();

        if self.open == *open {
            self.selection.keep(&found.items);
        } else {
            self.selection = Selection::default();
        }

        self.open = open.clone();
        self.layout = layout.clone();
        self.found = found;

        if self.selection != before {
            cx.emit(ListEvent::Chose);
        }

        cx.notify();
    }

    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    pub fn change_the_selection(
        &mut self,
        change: impl FnOnce(&mut Selection, &[Arc<FileItem>]),
        cx: &mut Context<Self>,
    ) {
        change(&mut self.selection, &self.found.items);
        self.has_chosen(cx);
    }

    fn has_chosen(&self, cx: &mut Context<Self>) {
        for path in self.selection.targets().iter().take(MOST_FOLDERS_COUNTED) {
            self.count_a_folder(path, cx);
        }

        cx.emit(ListEvent::Chose);
        cx.notify();
    }

    pub fn take_the_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    fn count_a_folder(&self, path: &FilePath, cx: &Context<Self>) {
        let connection = self.connection.read(cx);
        let is_a_folder = connection.read(|session| {
            session
                .files()
                .item(path)
                .is_some_and(|item| item.is_folder())
        });

        if is_a_folder {
            connection.look_into_folder(path, Depth::Below);
        }
    }

    fn is_narrow(&self) -> bool {
        self.viewport.is_narrower_than(NARROW)
    }

    fn row_height(&self) -> f32 {
        if self.is_narrow() { NARROW_ROW } else { ROW }
    }

    fn columns(&self) -> Vec<FileColumn> {
        let mut columns = self.layout.columns_in(&self.open);

        if !self.is_narrow()
            && let Some(width) = self.viewport.width()
        {
            let room = (f32::from(width) - LEAST_FOR_THE_NAME) / (COLUMN + GAP);

            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            columns.truncate(room.max(0.0) as usize);
        }

        columns
    }

    fn walk(&mut self, jump: Jump, extends: bool, cx: &mut Context<Self>) {
        let reached = self.selection.go(&self.found.items, jump, extends);

        if let Some(index) = reached {
            self.viewport.bring_into_sight(self.row_height(), index);
        }

        self.has_chosen(cx);
    }

    fn open(&mut self, path: &FilePath, cx: &mut Context<Self>) {
        let kind = self
            .found
            .items
            .iter()
            .find(|item| item.path == *path)
            .map(|item| item.kind);

        if let Some(kind) = kind {
            self.selection.lead_to(path);
            cx.emit(ListEvent::Opened {
                path: path.clone(),
                kind,
            });
        }
    }

    fn open_the_lead(&mut self, cx: &mut Context<Self>) {
        if let Some(lead) = self.selection.lead().cloned() {
            self.open(&lead, cx);
        }
    }

    fn press(&mut self, path: &FilePath, event: &ClickEvent, cx: &mut Context<Self>) {
        let modifiers = event.modifiers();

        if modifiers.shift {
            self.change_the_selection(|selection, items| selection.extend_to(items, path), cx);
        } else if modifiers.secondary(cx) {
            self.change_the_selection(|selection, _| selection.toggle(path), cx);
        } else {
            self.open(path, cx);
        }
    }

    fn ask(deed: FileDeed, paths: Vec<FilePath>, cx: &mut Context<Self>) {
        if !paths.is_empty() {
            cx.emit(ListEvent::Asked { deed, paths });
        }
    }

    fn open_the_menu(
        &mut self,
        path: &FilePath,
        place: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = self.selection.targets_with(path);

        for path in paths.iter().take(MOST_FOLDERS_COUNTED) {
            self.count_a_folder(path, cx);
        }

        let offered = self
            .connection
            .read(cx)
            .read(|session| match paths.as_slice() {
                [one] => Deeds::offered_with_one(session, one),
                several => FileDeed::with_several(session, several),
            });
        let list = cx.weak_entity();
        let items = offered
            .into_iter()
            .map(|offered| {
                let (list, paths, deed) = (list.clone(), paths.clone(), offered.deed);

                MenuItem::new(deed.label(), move |_, cx| {
                    let _the_list_may_be_gone =
                        list.update(cx, |_, cx| Self::ask(deed, paths.clone(), cx));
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
        let Some(lead) = self.selection.lead().cloned() else {
            return;
        };
        let Some(index) = self.selection.place_of_the_lead(&self.found.items) else {
            return;
        };

        let below = self.viewport.sight(self.row_height()).top_of(index + 1);
        let place = self.viewport.top_left() + point(px(DEEDS), pixels(below));

        self.open_the_menu(&lead, place, window, cx);
    }

    fn rows_in_sight(&self, columns: &[FileColumn], cx: &Context<Self>) -> Vec<(usize, FileRow)> {
        let now = since_the_epoch();
        let rows = self
            .viewport
            .sight(self.row_height())
            .rows(self.found.items.len());

        self.connection.read(cx).read(|session| {
            rows.map(|index| {
                let item = &self.found.items[index];
                let row = FileRow::of(
                    session,
                    item,
                    &self.open,
                    columns,
                    PICTURE_PIXELS,
                    now,
                    seconds_east,
                );

                (index, row)
            })
            .collect()
        })
    }

    fn fetch_what_is_missing(&mut self, rows: &[(usize, FileRow)], cx: &mut Context<Self>) {
        let rows: Vec<_> = rows
            .iter()
            .map(|(_, row)| Pictured {
                id: row.path.as_str().to_owned(),
                path: row.picture.clone(),
            })
            .collect();

        self.pictures
            .fetch_what_is_missing(&rows, |list: &mut Self| &mut list.pictures, cx);
    }

    fn row(
        &self,
        index: usize,
        row: &FileRow,
        chosen: &Rc<Vec<FilePath>>,
        is_reached_by_keyboard: bool,
        skin: Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = row.path.clone();
        let is_chosen = self.selection.has(&path);
        let is_lead = self.selection.lead() == Some(&path);
        let selector = format!("file {}", row.name);
        let picture = match row.kind {
            FileKind::Gcode if row.picture.is_some() => self.pictures.of(path.as_str(), skin),
            kind => picture_of(kind, skin),
        };

        let dragged = Dragged(if is_chosen {
            Rc::clone(chosen)
        } else {
            Rc::new(vec![path.clone()])
        });

        let ghost = {
            let (picture, icon) = (self.pictures.picture_of(path.as_str()), icon_of(row.kind));
            let name = row.name.clone();

            move |dragged: &Dragged, held_at, cx: &mut App| {
                let (words, count) = match dragged.0.as_slice() {
                    [_] => (name.clone(), 1),
                    several => (format!("{} items", several.len()), several.len()),
                };

                let ghost = Ghost::new(words, icon, held_at)
                    .picture(picture.clone())
                    .standing_for(count)
                    .hint(DropWords::ITEMS_HINT)
                    .shown(cx);

                in_hand::take(Rc::clone(&dragged.0), cx);
                ghost
            }
        };
        let is_in_hand = in_hand::holds_item(&path, cx);

        let line = div()
            .id(SharedString::from(path.as_str().to_owned()))
            .debug_selector(|| selector)
            .role(Role::Row)
            .aria_label(row.in_words.clone())
            .aria_row_index(index + 1)
            .aria_selected(is_chosen)
            .absolute()
            .left_0()
            .top(pixels(self.viewport.sight(self.row_height()).top_of(index)))
            .w_full()
            .h(px(self.row_height()))
            .flex()
            .items_center()
            .gap(px(GAP))
            .pl(px(PADDING))
            .pr(px(4.0))
            .rounded(px(12.0))
            .border_1()
            .border_color(skin.clear())
            .cursor_pointer()
            .when(is_chosen, |line| line.bg(skin.raised))
            .hover(|line| line.bg(skin.hover))
            .on_click(cx.listener({
                let path = path.clone();

                move |list, event, _, cx| list.press(&path, event, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener({
                    let path = path.clone();

                    move |list, event: &MouseDownEvent, window, cx| {
                        list.open_the_menu(&path, event.position, window, cx);
                    }
                }),
            )
            .when(is_in_hand, |line| {
                line.opacity(IN_HAND)
                    .border_dashed()
                    .border_color(skin.muted)
            })
            .on_drag(dragged, move |dragged, held_at, _, cx| {
                ghost(dragged, held_at, cx)
            })
            .child(Self::check(&row.name, path.clone(), is_chosen, skin, cx))
            .child(file_line(row, picture, self.is_narrow(), skin))
            .child(Self::deeds_button(&row.name, path.clone(), cx))
            .when(is_lead && is_reached_by_keyboard, |line| {
                line.child(ring(skin))
            });

        if row.kind == FileKind::Folder {
            self.taking_what_is_dropped(line, path, skin, cx)
                .into_any_element()
        } else {
            line.into_any_element()
        }
    }

    fn taking_what_is_dropped(
        &self,
        line: Stateful<Div>,
        path: FilePath,
        skin: Skin,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let (list, opening) = (cx.weak_entity(), cx.weak_entity());
        let folder = path.clone();

        let open = move |_: &mut Window, cx: &mut App| {
            let _the_list_may_be_gone = opening.update(cx, |list, cx| list.open(&folder, cx));
        };

        taking_items(
            line,
            &self.connection,
            path,
            skin,
            cx,
            open,
            move |dropped, into, _, cx| {
                let _the_list_may_be_gone = list.update(cx, |_, cx| {
                    cx.emit(match dropped {
                        Dropped::Items(items) => ListEvent::Dropped { items, into },
                        Dropped::Arrivals(paths) => ListEvent::Arrived { paths, into },
                    });
                });
            },
        )
    }

    fn check(
        name: &str,
        path: FilePath,
        is_chosen: bool,
        skin: Skin,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let selector = format!("select {name}");

        tick_box(is_chosen, skin)
            .cursor_pointer()
            .id("check")
            .debug_selector(|| selector)
            .role(Role::CheckBox)
            .aria_label(format!("Select {name}"))
            .aria_toggled(Toggled::from(is_chosen))
            .on_click(cx.listener(move |list, _, _, cx| {
                cx.stop_propagation();
                list.change_the_selection(|selection, _| selection.toggle(&path), cx);
            }))
    }

    fn deeds_button(name: &str, path: FilePath, cx: &Context<Self>) -> impl IntoElement + use<> {
        let selector = format!("deeds of {name}");
        let label = format!("What can be done with {name}");

        div()
            .id("deeds")
            .debug_selector(|| selector)
            .role(Role::Button)
            .aria_label(label)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(DEEDS))
            .rounded(px(10.0))
            .hover(|button| button.bg(Skin::of(cx).border))
            .on_click(cx.listener(move |list, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                list.open_the_menu(&path, event.position(), window, cx);
            }))
            .child(Glyph::new(Icon::Deeds))
    }

    fn headings(&self, columns: &[FileColumn], skin: Skin, cx: &Context<Self>) -> Div {
        let order = self.layout.order_in(&self.open);
        let way = if order.is_descending { "↓" } else { "↑" };

        let headings = std::iter::once(None)
            .chain(columns.iter().copied().map(Some))
            .map(|by| {
                let label = FileOrder::label(by);
                let is_current = order.by == by;

                heading(by).child(
                    div()
                        .id(label)
                        .debug_selector(|| format!("sort by {label}"))
                        .role(Role::ColumnHeader)
                        .aria_label(format!("Sort by {label}"))
                        .flex()
                        .gap(px(4.0))
                        .cursor_pointer()
                        .when(is_current, |heading| heading.text_color(skin.accent))
                        .hover(|heading| heading.text_color(skin.text))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.emit(ListEvent::Sorted(by));
                        }))
                        .child(label)
                        .when(is_current, |heading| heading.child(way)),
                )
            });

        div()
            .flex()
            .items_center()
            .h(px(36.0))
            .gap(px(GAP))
            .pl(px(PADDING + BOX + GAP))
            .pr(px(4.0 + DEEDS + GAP))
            .text_size(px(12.0))
            .text_color(skin.muted)
            .whitespace_nowrap()
            .children(headings)
    }

    fn with_the_keys(list: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        list.on_action(cx.listener(|list, _: &keys::Previous, _, cx| {
            list.walk(Jump::Up, false, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::Next, _, cx| {
            list.walk(Jump::Down, false, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::PreviousPage, _, cx| {
            list.walk(Jump::PageUp(PAGE), false, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::NextPage, _, cx| {
            list.walk(Jump::PageDown(PAGE), false, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::First, _, cx| {
            list.walk(Jump::First, false, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::Last, _, cx| {
            list.walk(Jump::Last, false, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::ExtendUp, _, cx| {
            list.walk(Jump::Up, true, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::ExtendDown, _, cx| {
            list.walk(Jump::Down, true, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::ExtendPageUp, _, cx| {
            list.walk(Jump::PageUp(PAGE), true, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::ExtendPageDown, _, cx| {
            list.walk(Jump::PageDown(PAGE), true, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::ExtendToFirst, _, cx| {
            list.walk(Jump::First, true, cx);
        }))
        .on_action(cx.listener(|list, _: &keys::ExtendToLast, _, cx| {
            list.walk(Jump::Last, true, cx);
        }))
    }

    fn with_the_deeds(list: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        list.on_action(cx.listener(|list, _: &keys::Choose, _, cx| list.open_the_lead(cx)))
            .on_action(cx.listener(|list, _: &keys::Toggle, _, cx| {
                list.change_the_selection(
                    |selection, _| {
                        if let Some(lead) = selection.lead().cloned() {
                            selection.toggle(&lead);
                        }
                    },
                    cx,
                );
            }))
            .on_action(cx.listener(|list, _: &keys::SelectAll, _, cx| {
                list.change_the_selection(Selection::choose_all, cx);
            }))
            .on_action(cx.listener(|list, _: &keys::Dismiss, _, cx| {
                list.change_the_selection(|selection, _| selection.clear(), cx);
            }))
            .on_action(cx.listener(|list, _: &keys::Rename, _, cx| {
                let lead = list.selection.lead().cloned();

                Self::ask(FileDeed::Rename, lead.into_iter().collect(), cx);
            }))
            .on_action(cx.listener(|list, _: &keys::Delete, _, cx| {
                Self::ask(FileDeed::Delete, list.selection.targets(), cx);
            }))
            .on_action(cx.listener(|list, _: &keys::OpenMenu, window, cx| {
                list.open_the_menu_by_key(window, cx);
            }))
    }
}

pub enum Dropped {
    Items(Vec<FilePath>),
    Arrivals(Vec<PathBuf>),
}

pub fn judge(
    connection: &Entity<Connection>,
    folder: FilePath,
) -> impl Fn(&Held, &App) -> Option<DropWords> + 'static {
    let connection = connection.clone();

    move |held, cx| {
        connection.read(cx).read(|session| match held {
            Held::Items(items) => {
                (!items.contains(&folder)).then(|| DropWords::moving(session, items, &folder))
            }

            Held::Arrivals(arriving) => {
                Some(DropWords::uploading(session, arriving.known, &folder))
            }
        })
    }
}

pub fn taking_items(
    line: Stateful<Div>,
    connection: &Entity<Connection>,
    into: FilePath,
    skin: Skin,
    cx: &App,
    open: impl Fn(&mut Window, &mut App) + 'static,
    on_drop: impl Fn(Dropped, FilePath, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let target = Target::Folder(into.clone());
    let judge = Rc::new(judge(connection, into.clone()));
    let is_open_to_it = in_hand::held(cx)
        .and_then(|held| judge(&held, cx))
        .is_some_and(|says| !says.is_refused);
    let verdict = in_hand::verdict_on(&target, cx);
    let has_landed = in_hand::has_landed_on(&target, cx);

    let on_drop = Rc::new(on_drop);
    let (items_drop, arrivals_drop) = (Rc::clone(&on_drop), on_drop);
    let (items_into, arrivals_into) = (into.clone(), into);

    line.when(is_open_to_it, |line| {
        line.border_dashed()
            .border_color(Skin::tinted(skin.accent, OPEN_TO_IT))
    })
    .when(verdict == Some(Verdict::Takes), |line| {
        line.border_color(skin.accent)
            .bg(Skin::tinted(skin.accent, AIMED_AT))
    })
    .when(verdict == Some(Verdict::Refuses), |line| {
        line.border_dashed()
            .border_color(skin.danger)
            .bg(Skin::tinted(skin.danger, AIMED_AT / 2.0))
    })
    .when(has_landed, |line| {
        line.border_color(skin.good)
            .bg(Skin::tinted(skin.good, AIMED_AT))
    })
    .child(in_hand::takes_aim(
        target,
        move |held, cx| judge(held, cx),
        Some(Rc::new(open)),
    ))
    .on_drop(move |dragged: &Dragged, window, cx| {
        if dragged.may_go_into(&items_into) {
            items_drop(
                Dropped::Items(dragged.0.to_vec()),
                items_into.clone(),
                window,
                cx,
            );
        }
    })
    .on_drop(move |arrivals: &ExternalPaths, window, cx| {
        arrivals_drop(
            Dropped::Arrivals(arrivals.paths().to_vec()),
            arrivals_into.clone(),
            window,
            cx,
        );
    })
}

fn ring(skin: Skin) -> Div {
    div()
        .absolute()
        .inset(px(-1.0))
        .rounded(px(12.0))
        .border_2()
        .border_color(skin.accent)
}

impl Render for FileList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_reached_by_keyboard =
            self.focus.is_focused(window) && window.last_input_was_keyboard();
        let count = self.found.items.len();
        let whole = self.viewport.sight(self.row_height()).top_of(count);
        let columns = self.columns();
        let rows = self.rows_in_sight(&columns, cx);
        let chosen = Rc::new(self.selection.targets());

        #[cfg(test)]
        {
            self.rows_drawn = rows.len();
            self.times_drawn += 1;
        }

        self.fetch_what_is_missing(&rows, cx);

        let lines: Vec<_> = rows
            .iter()
            .map(|(index, row)| self.row(*index, row, &chosen, is_reached_by_keyboard, skin, cx))
            .collect();
        let measure = Viewport::measuring(cx, |list: &mut Self| &mut list.viewport);
        let headings = (!self.is_narrow()).then(|| self.headings(&columns, skin, cx));

        let list = div()
            .id("files")
            .debug_selector(|| "files-list".to_owned())
            .keeps_in_sight(&self.focus)
            .key_context(format!("{LIST} {FILES}").as_str())
            .role(Role::Grid)
            .aria_label("Files")
            .aria_row_count(count)
            .w_full();
        let list = Self::with_the_keys(list, cx);

        Self::with_the_deeds(list, cx)
            .children(headings)
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(pixels(whole))
                    .child(measure)
                    .children(lines),
            )
            .child(self.popup.clone())
    }
}
