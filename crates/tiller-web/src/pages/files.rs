mod about;
mod bar;
mod dialogs;
mod dropped;
mod line;
mod list;
mod sending;

use std::{collections::HashMap, ops::Range, time::Duration};

use leptos::prelude::*;
use tiller_client::{
    Action, Depth, FileBlank, FileColumn, FileDeed, FileItem, FileKind, FileLayout, FilePath,
    FileRow, FileSearch, FoundFiles, Page, Phase, Reach, Selection, Session, Ticket, Topic,
    with_token,
};
use tiller_protocol::Secret;

pub use self::{about::FilePage, sending::UploadDesk};
use self::{
    bar::{Crumbs, Roots, Toolbar},
    dialogs::FileDialogs,
    dropped::DropPlace,
    list::FileList,
    sending::SendingPanel,
};
#[cfg(debug_assertions)]
pub use self::{line::FileLine, sending::SendingList};
use crate::{
    browser::{
        download, every_second, keep_the_layout, layout_as_kept, seconds_east, since_the_epoch,
    },
    controls::Controls,
    link::{Feed, Link, Sent, expect_link},
    parts::{
        button::{Button, Look},
        empty::Empty,
        icon::Icon,
    },
    routes::{Route, Router},
};

const PRINTS_LOOKED_THROUGH: usize = 100;
const MOST_FOLDERS_COUNTED: usize = 20;

pub type ShownRows = Vec<(usize, FileRow)>;

#[derive(Clone, Debug, PartialEq)]
pub enum Asking {
    NewFolder(FilePath),
    Rename(FilePath),
    Move(Vec<FilePath>),
    View,
}

#[derive(Clone, Copy)]
pub struct FilesView {
    layout: RwSignal<FileLayout>,
    search: RwSignal<FileSearch>,
    selection: RwSignal<Selection>,
    asking: RwSignal<Option<Asking>>,
    dragged: RwSignal<Vec<FilePath>>,
    moving: RwSignal<Option<(Vec<FilePath>, FilePath)>>,
    fetched: RwSignal<Option<(FilePath, Ticket<Secret>)>>,
    sent: RwSignal<Option<Sent>>,
    left_at: StoredValue<HashMap<FilePath, i32>>,
}

impl FilesView {
    pub fn new() -> Self {
        Self {
            layout: RwSignal::new(layout_as_kept()),
            search: RwSignal::default(),
            selection: RwSignal::default(),
            asking: RwSignal::new(None),
            dragged: RwSignal::default(),
            moving: RwSignal::new(None),
            fetched: RwSignal::new(None),
            sent: RwSignal::new(None),
            left_at: StoredValue::default(),
        }
    }

    fn change_the_layout(self, change: impl FnOnce(&mut FileLayout)) {
        self.layout.update(change);
        self.layout.with_untracked(keep_the_layout);
    }

    fn does(self, deed: FileDeed, paths: &[FilePath], link: Link, controls: Controls) {
        let Some(first) = paths.first() else {
            return;
        };

        match deed {
            FileDeed::Rename => self.asking.set(Some(Asking::Rename(first.clone()))),
            FileDeed::Move => self.asking.set(Some(Asking::Move(paths.to_vec()))),
            FileDeed::Select => self.selection.update(|selection| selection.toggle(first)),
            FileDeed::Download => self.fetch(first, link),

            FileDeed::Print | FileDeed::Enqueue | FileDeed::Delete => {
                if let Some(action) = link.read(|session| deed.action(session, paths)) {
                    controls.press(&action, self.sent);
                }
            }
        }
    }

    fn fetch(self, path: &FilePath, link: Link) {
        if link.read(Session::needs_a_token) {
            self.fetched
                .set(link.ask_for_a_token().map(|token| (path.clone(), token)));
        } else {
            download(&path.served_at(), path.name());
        }
    }

    fn fetch_once_let_in(self, link: Link) {
        let address = link.follow(Feed::Answers, move |_| {
            self.fetched.with(|fetched| {
                let (path, token) = fetched.as_ref()?;
                let token = token.outcome()?.as_ref().ok()?;

                Some((path.clone(), with_token(&path.served_at(), token)))
            })
        });

        Effect::new(move |_| {
            if let Some((path, address)) = address.get() {
                download(&address, path.name());
                self.fetched.set(None);
            }
        });
    }

    fn move_once_the_folder_is_known(self, link: Link, controls: Controls) {
        let news = follow_the_news(link);
        let action = Memo::new(move |_| {
            news.get();

            let (items, to) = self.moving.get()?;
            let is_known = link.read(|session| {
                session.files().is_up_to_date(&to) || session.files().problem_in(&to).is_some()
            });

            is_known.then(|| tiller_client::FileWork::move_to(items, to))
        });

        Effect::new(move |_| {
            if let Some(action) = action.get() {
                self.moving.set(None);
                self.press(&action, controls);
            }
        });
    }

    fn drop_into(self, folder: &FilePath, link: Link) {
        let items = self.dragged.get_untracked();

        self.dragged.set(Vec::new());

        if !items.is_empty() && !items.contains(folder) {
            link.look_into_folder(folder, Depth::Here);
            self.moving.set(Some((items, folder.clone())));
        }
    }

    fn press(self, action: &Action, controls: Controls) {
        controls.press(action, self.sent);
    }
}

fn follow_the_news(link: Link) -> Memo<(u64, u64, Phase)> {
    let files = link.follow(Feed::Topic(Topic::Files), |session| {
        session.files().revision()
    });
    let prints = link.follow(Feed::Topic(Topic::Prints), |session| {
        session.prints().revision()
    });
    let phase = link.follow(Feed::Printer, Session::phase);

    Memo::new(move |_| (files.get(), prints.get(), phase.get()))
}

pub fn find(
    link: Link,
    open: Signal<FilePath>,
    search: Signal<FileSearch>,
    layout: Signal<FileLayout>,
) -> Memo<FoundFiles> {
    let news = follow_the_news(link);

    Memo::new(move |_| {
        news.get();
        link.read(|session| {
            search
                .read()
                .find(session.files(), &open.read(), &layout.read())
        })
    })
}

pub fn follow_the_rows(
    link: Link,
    found: Memo<FoundFiles>,
    open: Signal<FilePath>,
    columns: Signal<Vec<FileColumn>>,
    window: Signal<Range<usize>>,
    pixels: u32,
) -> Memo<ShownRows> {
    let news = follow_the_news(link);
    let printed = link.follow(Feed::Printer, |session| {
        session.printer().job().file.clone()
    });

    Memo::new(move |_| {
        news.get();
        printed.track();

        let (found, open, columns, window) =
            (found.read(), open.read(), columns.read(), window.get());

        link.read(|session| {
            let row = |item: &FileItem| {
                FileRow::of(
                    session,
                    item,
                    &open,
                    &columns,
                    pixels,
                    since_the_epoch(),
                    seconds_east,
                )
            };

            found
                .items
                .iter()
                .enumerate()
                .skip(window.start)
                .take(window.len())
                .map(|(index, item)| (index, row(item)))
                .collect()
        })
    })
}

fn icon_of(kind: FileKind) -> Icon {
    match kind {
        FileKind::Folder => Icon::Files,
        FileKind::Gcode => Icon::Viewer,
        FileKind::Other => Icon::File,
    }
}

fn read_what_is_shown(link: Link, view: FilesView, open: Memo<FilePath>) {
    Effect::new(move |_| {
        link.read_files(&open.read(), view.search.read().depth());
    });

    Effect::new(move |_| {
        let shows_prints = view
            .layout
            .read()
            .columns
            .contains(&FileColumn::LastPrinted);

        if shows_prints && open.read().is_among_gcodes() {
            link.read_prints(Reach::newest(PRINTS_LOOKED_THROUGH));
        }
    });

    Effect::new(move |_| {
        let chosen = view.selection.read().targets();

        for path in chosen.iter().take(MOST_FOLDERS_COUNTED) {
            count_a_folder(link, path);
        }
    });
}

fn count_a_folder(link: Link, path: &FilePath) {
    let is_a_folder = link.read(|session| {
        session
            .files()
            .item(path)
            .is_some_and(|item| item.is_folder())
    });

    if is_a_folder {
        link.look_into_folder(path, Depth::Below);
    }
}

fn follow_the_minute() -> Memo<Duration> {
    let seconds = every_second();

    Memo::new(move |_| {
        seconds.track();
        Duration::from_mins(since_the_epoch().as_secs() / 60)
    })
}

#[component]
pub fn Files() -> impl IntoView {
    let link = expect_link();
    let router = expect_context::<Router>();
    let view = expect_context::<FilesView>();

    let last_open = StoredValue::new(FilePath::default());
    let open = Memo::new(move |_| {
        if let Some(folder) = router.route().open_folder() {
            last_open.set_value(folder);
        }

        last_open.get_value()
    });

    read_what_is_shown(link, view, open);

    let found = find(link, open.into(), view.search.into(), view.layout.into());
    let words = Memo::new(move |_| found.read().words.clone());
    let news = follow_the_news(link);

    let blank = Memo::new(move |_| {
        news.get();

        let count = found.read().items.len();

        link.read(|session| FileBlank::of(session, &open.read(), &view.search.read(), count))
    });

    Effect::new(move |_| {
        let found = found.read();
        let mut selection = view.selection.get_untracked();

        selection.keep(&found.items);

        if selection != *view.selection.read_untracked() {
            view.selection.set(selection);
        }
    });

    let inside = move || match blank.get() {
        Some(blank) => view! { <NothingToShow blank open /> }.into_any(),
        None => view! { <FileList found open /> }.into_any(),
    };

    view! {
        <div class="files">
            <div class="files-head">
                <h1>{Page::Files.title()}</h1>
                <Roots open />
            </div>
            <Crumbs open words />
            <Toolbar open found />
            {inside}
            <SendingPanel />
        </div>
        <DropPlace open />
        <FileDialogs />
    }
}

#[component]
fn NothingToShow(blank: FileBlank, #[prop(into)] open: Signal<FilePath>) -> impl IntoView {
    let link = expect_link();
    let desk = expect_context::<UploadDesk>();

    view! {
        <Empty icon=Icon::Files title=blank.title words=blank.words>
            {blank
                .can_try_again
                .then(|| {
                    view! { <Button label="Try again" on_press=move |()| link.read_files_again() /> }
                })}
            {blank
                .can_upload
                .then(|| {
                    view! {
                        <Button
                            label="Upload"
                            look=Look::Primary
                            icon=Icon::Upload
                            on_press=move |()| desk.choose(&open.read_untracked())
                        />
                    }
                })}
        </Empty>
    }
}

fn go_to_folder(router: Router, folder: &FilePath) {
    router.go(&Route::path_to_folder(folder));
}

#[cfg(test)]
mod tests;
