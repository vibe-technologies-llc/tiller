use std::{collections::HashMap, path::PathBuf};

use gpui::{
    App, Context, Entity, Focusable as _, FontWeight, IntoElement, Pixels, Point, Render, Role,
    ScrollHandle, SharedString, Subscription, Task, Window, div, prelude::*, px,
};
use tiller_client::{
    Depth, FileBlank, FileColumn, FileDeed, FileKind, FileLayout, FileOrder, FilePath, FileSearch,
    FileWork, FoundFiles, Icon, Page, Reach, Selection, Topic, format,
};

use super::{
    super::{calendar::on_every_new_day, title, viewer::ViewerDesk},
    FilesDesk, Opened, Place,
    deeds::{Deeds, press},
    forms::{ask_for_a_folder, ask_for_the_columns},
    list::{Dragged, Dropped, FileList, ListEvent, judge, taking_items},
    sending::Sending,
};
use crate::{
    connection::{Connection, Heard, Outcome},
    desk::Desk,
    ui::{
        controls::Controls,
        in_hand::{self, Held, Target},
        keys::{FILES, GoUp},
        parts::{
            button::{Button, Look},
            choice::Choice,
            empty::Empty,
            icon::Glyph,
            menu::{Menu, MenuItem, Trigger},
            sight::{KeepsInSight as _, a_stop},
            text_field::{TextField, TextFieldEvent},
            tick::tick_box,
        },
        skin::{Gives as _, Skin},
    },
};

const SEARCH: f32 = 360.0;
const NARROWEST_SEARCH: f32 = 160.0;
const PRINTS_LOOKED_THROUGH: usize = 100;
const TOOLS: f32 = 36.0;
const HEAD: f32 = 42.0;

pub struct Browser {
    controls: Controls,
    desk: Entity<Desk>,
    place: Entity<Place>,
    sending: Entity<Sending>,
    viewer: ViewerDesk,
    scroll: ScrollHandle,
    list: Entity<FileList>,
    text: Entity<TextField>,
    order: Entity<Menu>,
    search: FileSearch,
    layout: FileLayout,
    found: FoundFiles,
    roots: Vec<String>,
    free: Option<String>,
    blank: Option<FileBlank>,
    refused: Option<SharedString>,
    left_at: HashMap<FilePath, Point<Pixels>>,
    moving: Option<(Vec<FilePath>, FilePath)>,
    _following: [Subscription; 5],
    _watching_the_calendar: Task<()>,
}

impl Browser {
    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        FilesDesk {
            place,
            sending,
            viewer,
        }: &FilesDesk,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = controls.connection.clone();
        let list = cx.new(|cx| FileList::new(&connection, scroll.clone(), window, cx));
        let text = cx.new(|cx| {
            TextField::new(
                "Search by name in this folder and below",
                "Search",
                window,
                cx,
            )
        });
        let order = {
            let (desk, place) = (desk.clone(), place.clone());

            cx.new(|cx| {
                let draw_face = move |_: &mut Window, cx: &mut App| {
                    let order = desk.read(cx).files_layout().order_in(&place.read(cx).open);

                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .whitespace_nowrap()
                        .child(FileOrder::label(order.by))
                        .child(Glyph::new(Icon::Down))
                        .into_any_element()
                };

                Menu::new("Order", Trigger::Button, draw_face, window, cx)
            })
        };

        let following = [
            cx.subscribe_in(
                &connection,
                window,
                |browser, _, Heard(changes), window, cx| {
                    let is_news = [Topic::Files, Topic::Prints, Topic::Phase]
                        .into_iter()
                        .any(|topic| changes.is_about(topic));

                    if is_news {
                        browser.look_again(cx);
                        browser.move_once_the_folder_is_known(window, cx);
                    }
                },
            ),
            cx.subscribe_in(&list, window, Self::hear_the_list),
            cx.subscribe(&text, |browser, text, event, cx| {
                if *event == TextFieldEvent::Changed {
                    text.read(cx).text().clone_into(&mut browser.search.text);
                    browser.read(cx);
                    browser.look_again(cx);
                }
            }),
            cx.observe(desk, |browser, desk, cx| {
                if browser.layout != *desk.read(cx).files_layout() {
                    browser.read(cx);
                    browser.look_again(cx);
                }
            }),
            cx.observe(place, |browser, _, cx| {
                browser.read(cx);
                browser.look_again(cx);
            }),
        ];

        let mut browser = Self {
            controls: controls.clone(),
            desk: desk.clone(),
            place: place.clone(),
            sending: sending.clone(),
            viewer: viewer.clone(),
            scroll,
            list,
            text,
            order,
            search: FileSearch::default(),
            layout: FileLayout::default(),
            found: FoundFiles::default(),
            roots: Vec::new(),
            free: None,
            blank: None,
            refused: None,
            left_at: HashMap::new(),
            moving: None,
            _following: following,
            _watching_the_calendar: on_every_new_day(cx, |browser: &mut Self, cx| {
                browser.list.update(cx, |_, cx| cx.notify());
            }),
        };

        browser.read(cx);
        browser.look_again(cx);
        browser
    }

    #[cfg(test)]
    pub fn list(&self) -> &Entity<FileList> {
        &self.list
    }

    pub fn take_the_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.list
            .update(cx, |list, cx| list.take_the_focus(window, cx));
    }

    fn open(&self, cx: &App) -> FilePath {
        self.place.read(cx).open.clone()
    }

    fn read(&self, cx: &Context<Self>) {
        let connection = self.controls.connection.read(cx);
        let open = self.open(cx);
        let shows_prints = self
            .desk
            .read(cx)
            .files_layout()
            .columns
            .contains(&FileColumn::LastPrinted);

        connection.read_files(&open, self.search.depth());

        if shows_prints && open.is_among_gcodes() {
            connection.read_prints(Reach::newest(PRINTS_LOOKED_THROUGH));
        }
    }

    fn look_again(&mut self, cx: &mut Context<Self>) {
        let open = self.open(cx);
        let layout = self.desk.read(cx).files_layout().clone();

        self.controls.connection.read(cx).read(|session| {
            let files = session.files();

            self.found = self.search.find(files, &open, &layout);
            self.blank = FileBlank::of(session, &open, &self.search, self.found.items.len());
            self.roots = files.roots().map(str::to_owned).collect();
            self.free = files
                .free_space()
                .map(|free| format!("{} free", format::size(free)));
            self.refused = session
                .refuses_files_in(&open)
                .map(|reason| reason.to_string().into());
        });

        self.offer_the_orders(&open, &layout, cx);
        self.list.update(cx, |list, cx| {
            list.show(&open, &layout, self.found.clone(), cx);
        });
        self.layout = layout;
        cx.notify();
    }

    fn offer_the_orders(&self, open: &FilePath, layout: &FileLayout, cx: &mut Context<Self>) {
        let order = layout.order_in(open);
        let items = std::iter::once(None)
            .chain(FileLayout::choosable_in(open).into_iter().map(Some))
            .map(|by| {
                let is_current = by == order.by;
                let label = if is_current {
                    format!(
                        "{}, {}",
                        FileOrder::label(by),
                        order.way_label().to_lowercase()
                    )
                } else {
                    FileOrder::label(by).to_owned()
                };
                let browser = cx.weak_entity();

                MenuItem::new(label, move |_, cx| {
                    let _the_page_may_be_gone =
                        browser.update(cx, |browser, cx| browser.sort_by(by, cx));
                })
                .current(is_current)
            })
            .collect();

        self.order.update(cx, |menu, cx| menu.offer(items, cx));
    }

    fn sort_by(&self, by: Option<FileColumn>, cx: &mut Context<Self>) {
        let open = self.open(cx);

        self.desk.update(cx, |desk, cx| {
            desk.change_the_files_layout(|layout| layout.sort_by(&open, by), cx);
        });
    }

    fn hear_the_list(
        &mut self,
        _: &Entity<FileList>,
        event: &ListEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ListEvent::Chose => cx.notify(),
            ListEvent::Sorted(by) => self.sort_by(*by, cx),
            ListEvent::Asked { deed, paths } => self.does(*deed, paths.clone(), window, cx),

            ListEvent::Dropped { items, into } => {
                self.drop_into(items.clone(), into.clone(), window, cx);
            }

            ListEvent::Arrived { paths, into } => self.send(paths.clone(), into.clone(), cx),

            ListEvent::Opened { path, kind } => match kind {
                FileKind::Folder => self.go(path.clone(), window, cx),
                FileKind::Gcode | FileKind::Other => cx.emit(Opened(path.clone())),
            },
        }
    }

    fn does(
        &self,
        deed: FileDeed,
        paths: Vec<FilePath>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let deeds = Deeds {
            controls: self.controls.clone(),
            desk: self.desk.clone(),
            sending: self.sending.clone(),
            viewer: self.viewer.clone(),
            shows_hidden: self.layout.shows_hidden,
        };

        window.defer(cx, move |window, cx| {
            deeds.does(deed, paths, std::rc::Rc::new(|_, _, _| {}), window, cx);
        });
    }

    fn go(&mut self, folder: FilePath, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.open(cx);

        if before == folder {
            return;
        }

        let is_back = folder.covers(&before);

        self.left_at.insert(before, self.scroll.offset());

        let offset = self
            .left_at
            .get(&folder)
            .filter(|_| is_back)
            .copied()
            .unwrap_or_default();

        self.scroll.set_offset(offset);
        self.place.update(cx, |place, cx| {
            place.open = folder;
            cx.notify();
        });
        self.take_the_focus(window, cx);
    }

    fn send(&self, paths: Vec<PathBuf>, into: FilePath, cx: &mut Context<Self>) {
        let target = Target::Folder(into.clone());

        self.sending.update(cx, |_, cx| {
            Sending::take_dropped(into, paths, Some(target), cx);
        });
    }

    fn drop_into(
        &mut self,
        items: Vec<FilePath>,
        folder: FilePath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.controls
            .connection
            .read(cx)
            .look_into_folder(&folder, Depth::Here);
        self.moving = Some((items, folder));
        self.move_once_the_folder_is_known(window, cx);
    }

    fn move_once_the_folder_is_known(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let connection = self.controls.connection.read(cx);
        let ready = self.moving.take_if(|(_, folder)| {
            connection.read(|session| {
                let files = session.files();

                files.is_up_to_date(folder) || files.problem_in(folder).is_some()
            })
        });

        if let Some((items, folder)) = ready {
            let action = FileWork::move_to(items, folder.clone());
            let controls = self.controls.clone();

            window.defer(cx, move |window, cx| {
                let on_answer = move |outcome, _: &mut Window, cx: &mut App| {
                    if outcome == Outcome::Done {
                        in_hand::land_on(Target::Folder(folder), cx);
                    }
                };

                press(&controls, &action, on_answer, window, cx);
            });
        }
    }

    fn head(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let open = self.place.read(cx).open.root().to_owned();
        let place = self.roots.iter().position(|root| *root == open);
        let names: Vec<_> = self
            .roots
            .iter()
            .map(|root| FilePath::root_title(root))
            .collect();
        let (browser, roots) = (cx.weak_entity(), self.roots.clone());

        let choice = (!names.is_empty()).then(|| {
            Choice::new(
                "roots",
                "Place",
                names,
                place.unwrap_or(usize::MAX),
                move |index, window, cx| {
                    if let Some(root) = roots.get(index).and_then(|root| FilePath::parse(root)) {
                        let _the_page_may_be_gone =
                            browser.update(cx, |browser, cx| browser.go(root, window, cx));
                    }
                },
            )
            .segmented()
        });

        div()
            .flex()
            .items_center()
            .gap(px(24.0))
            .h(px(HEAD))
            .child(title(Page::Files.title()))
            .children(choice)
    }

    fn crumbs(
        &self,
        skin: Skin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let way = self.open(cx).way_here();
        let last = way.len() - 1;

        let crumbs = way.into_iter().enumerate().map(|(index, folder)| {
            let title = folder.title();
            let selector = format!("go to {title}");
            let (going, opening, dropping) = (cx.weak_entity(), cx.weak_entity(), cx.weak_entity());
            let is_here = index == last;
            let to = folder.clone();
            let opened = folder.clone();

            let stop = (!is_here).then(|| a_stop(("crumb-stop", index), window, cx));

            let crumb = div()
                .id(("crumb", index))
                .debug_selector(|| selector)
                .role(Role::Link)
                .aria_label(title.clone())
                .min_w_0()
                .truncate()
                .relative()
                .px(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(skin.clear())
                .map(|crumb| {
                    if is_here {
                        crumb.font_weight(FontWeight::SEMIBOLD)
                    } else {
                        crumb
                            .when_some(stop, |crumb, stop| crumb.keeps_in_sight(&stop))
                            .cursor_pointer()
                            .text_color(skin.accent)
                            .hover(|crumb| crumb.bg(skin.hover))
                            .gives_when_held(skin)
                            .focus_visible(|crumb| crumb.border_color(skin.accent))
                    }
                })
                .on_click(move |_, window, cx| {
                    let to = to.clone();
                    let _the_page_may_be_gone =
                        going.update(cx, |browser, cx| browser.go(to, window, cx));
                })
                .child(title);
            let open = move |window: &mut Window, cx: &mut App| {
                let _the_page_may_be_gone = opening.update(cx, |browser, cx| {
                    browser.go(opened.clone(), window, cx);
                });
            };
            let on_drop = move |dropped, into, window: &mut Window, cx: &mut App| {
                let _the_page_may_be_gone = dropping.update(cx, |browser, cx| match dropped {
                    Dropped::Items(items) => browser.drop_into(items, into, window, cx),
                    Dropped::Arrivals(paths) => browser.send(paths, into, cx),
                });
            };

            let crumb = taking_items(
                crumb,
                &self.controls.connection,
                folder,
                skin,
                cx,
                open,
                on_drop,
            );

            div()
                .flex()
                .items_center()
                .min_w_0()
                .when(index > 0, |step| {
                    step.child(div().flex_none().text_color(skin.muted).child("/"))
                })
                .child(crumb)
        });

        div()
            .flex()
            .items_center()
            .gap(px(16.0))
            .ml(px(-9.0))
            .child(div().flex().min_w_0().children(crumbs))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(skin.muted)
                    .child(self.found.words.clone()),
            )
            .children(
                self.free
                    .clone()
                    .map(|free| div().flex_none().text_color(skin.muted).child(free)),
            )
    }

    fn tools(&self, skin: Skin, window: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
        let is_focused = self.text.focus_handle(cx).is_focused(window);
        let open = self.open(cx);

        let columns = {
            let (controls, desk, open) = (self.controls.clone(), self.desk.clone(), open.clone());

            Button::icon_only("columns", "Columns", Icon::Settings).on_press(move |window, cx| {
                ask_for_the_columns(&controls, &desk, open.clone(), window, cx);
            })
        };
        let folder = {
            let (controls, open) = (self.controls.clone(), open.clone());

            Button::icon_only("new-folder", "New folder", Icon::NewFolder)
                .refused(self.refused.clone())
                .on_press(move |window, cx| {
                    ask_for_a_folder(&controls, open.clone(), window, cx);
                })
        };
        let sending = self.sending.clone();
        let upload = Button::new("upload", "Upload")
            .icon(Icon::Upload)
            .look(Look::Primary)
            .refused(self.refused.clone())
            .on_press(move |_, cx| {
                sending.update(cx, |_, cx| Sending::choose(open.clone(), cx));
            });

        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(TOOLS))
            .child(
                div()
                    .debug_selector(|| "search".to_owned())
                    .flex()
                    .items_center()
                    .flex_1()
                    .min_w(px(NARROWEST_SEARCH))
                    .max_w(px(SEARCH))
                    .h_full()
                    .px(px(16.0))
                    .rounded_full()
                    .border_1()
                    .border_color(if is_focused { skin.accent } else { skin.border })
                    .bg(skin.ground)
                    .child(self.text.clone()),
            )
            .child(self.order.clone())
            .child(div().flex_1())
            .child(columns)
            .child(folder)
            .child(upload)
    }

    fn tools_for_what_is_chosen(
        &self,
        selection: &Selection,
        skin: Skin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let all_stop = a_stop("select-all-stop", window, cx);
        let targets = selection.targets();
        let has_all = selection.has_all(&self.found.items);
        let offered = self
            .controls
            .connection
            .read(cx)
            .read(|session| FileDeed::with_several(session, &targets));

        let buttons = offered.into_iter().map(|offered| {
            let (browser, targets, deed) = (cx.weak_entity(), targets.clone(), offered.deed);
            let look = if deed == FileDeed::Delete {
                Look::Danger
            } else {
                Look::Plain
            };

            Button::new(deed.label(), deed.label())
                .icon(deed.icon())
                .look(look)
                .refused(offered.refused)
                .on_press(move |window, cx| {
                    let _the_page_may_be_gone = browser.update(cx, |browser, cx| {
                        browser.does(deed, targets.clone(), window, cx);
                    });
                })
        });
        let (all, none) = (self.list.clone(), self.list.clone());

        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(TOOLS))
            .pl(px(13.0))
            .child(
                tick_box(has_all, skin)
                    .cursor_pointer()
                    .id("select-all")
                    .debug_selector(|| "select all".to_owned())
                    .role(Role::CheckBox)
                    .aria_label("Select everything shown")
                    .aria_toggled(has_all.into())
                    .keeps_in_sight(&all_stop)
                    .focus_visible(|check| check.border_color(skin.text))
                    .on_click(move |_, _, cx| {
                        all.update(cx, |list, cx| {
                            list.change_the_selection(
                                |selection, items| {
                                    if has_all {
                                        selection.clear();
                                    } else {
                                        selection.choose_all(items);
                                    }
                                },
                                cx,
                            );
                        });
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .pl(px(4.0))
                    .child(selection.words()),
            )
            .children(buttons)
            .child(
                Button::icon_only("select-nothing", "Select nothing", Icon::Close).on_press(
                    move |_, cx| {
                        none.update(cx, |list, cx| {
                            list.change_the_selection(|selection, _| selection.clear(), cx);
                        });
                    },
                ),
            )
    }
}

pub fn nothing_to_show(
    blank: &FileBlank,
    connection: &Entity<Connection>,
    sending: &Entity<Sending>,
    open: &FilePath,
) -> Empty {
    let (connection, sending, open) = (connection.clone(), sending.clone(), open.clone());
    let again = Button::new("again", "Try again")
        .on_press(move |_, cx| connection.read(cx).read_files_again());

    let upload = Button::new("upload-here", "Upload")
        .icon(Icon::Upload)
        .look(Look::Primary)
        .on_press(move |_, cx| {
            sending.update(cx, |_, cx| Sending::choose(open.clone(), cx));
        });

    Empty::new(Icon::Files, blank.title, blank.words.clone())
        .when(blank.can_try_again, |empty| empty.child(again))
        .when(blank.can_upload, |empty| empty.child(upload))
}

impl gpui::EventEmitter<Opened> for Browser {}

impl Render for Browser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let selection = self.list.read(cx).selection().clone();

        let tools = if selection.is_empty() {
            self.tools(skin, window, cx).into_any_element()
        } else {
            self.tools_for_what_is_chosen(&selection, skin, window, cx)
                .into_any_element()
        };
        let below = match &self.blank {
            Some(blank) => {
                let connection = &self.controls.connection;

                div()
                    .keeps_in_sight(&self.list.focus_handle(cx))
                    .key_context(FILES)
                    .child(nothing_to_show(
                        blank,
                        connection,
                        &self.sending,
                        &self.open(cx),
                    ))
                    .into_any_element()
            }

            None => self.list.clone().into_any_element(),
        };

        let open = self.open(cx);
        let judges = judge(&self.controls.connection, open.clone());
        let is_somewhere_else = {
            let open = open.clone();

            move |held: &Held| match held {
                Held::Items(items) => items
                    .iter()
                    .any(|item| item.parent().as_ref() != Some(&open)),
                Held::Arrivals(_) => false,
            }
        };

        div()
            .relative()
            .child(in_hand::takes_aim(
                Target::Page,
                move |held, cx| judges(held, cx).filter(|_| is_somewhere_else(held)),
                None,
            ))
            .on_drop(cx.listener(move |browser, dragged: &Dragged, window, cx| {
                let is_all_here = dragged
                    .0
                    .iter()
                    .all(|item| item.parent().as_ref() == Some(&open));

                if !is_all_here && dragged.may_go_into(&open) {
                    browser.drop_into(dragged.0.to_vec(), open.clone(), window, cx);
                }
            }))
            .on_action(cx.listener(|browser, _: &GoUp, window, cx| {
                if let Some(above) = browser.open(cx).parent() {
                    browser.go(above, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(self.head(cx))
            .child(self.crumbs(skin, window, cx))
            .child(tools)
            .child(below)
    }
}
