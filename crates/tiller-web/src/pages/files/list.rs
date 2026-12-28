use std::ops::Range;

use leptos::{
    ev::{self, DragEvent, KeyboardEvent, MouseEvent},
    html,
    prelude::*,
};
use tiller_client::{
    FileColumn, FileDeed, FileItem, FileKind, FileOrder, FilePath, FileRow, FoundFiles, Jump,
    Selection,
};
use wasm_bindgen::{JsCast as _, closure::Closure};
use web_sys::{AddEventListenerOptions, Element, EventTarget, HtmlElement};

use super::{
    FilesView, count_a_folder, follow_the_minute, follow_the_rows, icon_of,
    line::{DeedsButton, FileLine},
};
use crate::{
    browser::screen_pixels,
    controls::Controls,
    in_hand::{Held, InHand, Pointer, Target},
    link::{Feed, Link, expect_link},
    pane::Pane,
    parts::menu::{MenuDeed, MenuItem, Popup, PopupMenu},
    routes::{Route, Router},
};

const ROW: f64 = 64.0;
const NARROW_ROW: f64 = 72.0;
const NARROW: i32 = 640;
const LEAST_FOR_THE_NAME: i32 = 320;
const A_COLUMN: i32 = 116;
const ROWS_BEFORE_IT_IS_MEASURED: usize = 20;
const ROWS_A_PAGE: usize = 10;
const PICTURE: u32 = 40;
const ITS_OWN: &str = "button, input, label";
const SELECT: usize = usize::MAX;

#[derive(Clone, Copy)]
struct Table {
    link: Link,
    pane: Pane,
    router: Router,
    controls: Controls,
    view: FilesView,
    found: Memo<FoundFiles>,
    open: Memo<FilePath>,
    list: NodeRef<html::Div>,
    width: RwSignal<i32>,
    window: RwSignal<Range<usize>>,
    popup: Popup,
    meant: RwSignal<Option<FilePath>>,
    in_hand: InHand,
}

fn path_to(kind: FileKind, path: &FilePath) -> String {
    match kind {
        FileKind::Folder => Route::path_to_folder(path),
        FileKind::Gcode | FileKind::Other => Route::path_to_file(path),
    }
}

fn hits_something_of_its_own(event: &MouseEvent) -> bool {
    event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok())
        .and_then(|target| target.closest(ITS_OWN).ok().flatten())
        .is_some()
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

fn jump(key: &str) -> Option<Jump> {
    Some(match key {
        "ArrowUp" => Jump::Up,
        "ArrowDown" => Jump::Down,
        "PageUp" => Jump::PageUp(ROWS_A_PAGE),
        "PageDown" => Jump::PageDown(ROWS_A_PAGE),
        "Home" => Jump::First,
        "End" => Jump::Last,
        _ => return None,
    })
}

fn hears_its_own_end(source: &EventTarget, in_hand: InHand) {
    let ended = Closure::once_into_js(move || in_hand.let_go());
    let once = AddEventListenerOptions::new();

    once.set_once(true);

    let _the_window_hears_it_too = source
        .add_event_listener_with_callback_and_add_event_listener_options(
            "dragend",
            ended.unchecked_ref(),
            &once,
        );
}

fn id_of(index: usize) -> String {
    format!("file-{index}")
}

impl Table {
    fn new(found: Memo<FoundFiles>, open: Memo<FilePath>) -> Self {
        Self {
            link: expect_link(),
            pane: expect_context(),
            router: expect_context(),
            controls: expect_context(),
            view: expect_context(),
            found,
            open,
            list: NodeRef::new(),
            width: RwSignal::new(i32::MAX),
            window: RwSignal::new(0..ROWS_BEFORE_IT_IS_MEASURED),
            popup: Popup::default(),
            meant: RwSignal::new(None),
            in_hand: expect_context(),
        }
    }

    fn selection(self) -> RwSignal<Selection> {
        self.view.selection
    }

    fn is_narrow(self) -> bool {
        self.width.get() < NARROW
    }

    fn row(self) -> f64 {
        if self.is_narrow() { NARROW_ROW } else { ROW }
    }

    fn columns(self) -> Vec<FileColumn> {
        let mut columns = self.view.layout.read().columns_in(&self.open.read());

        if !self.is_narrow() {
            let room = (self.width.get() - LEAST_FOR_THE_NAME) / A_COLUMN;

            columns.truncate(usize::try_from(room).unwrap_or(0));
        }

        columns
    }

    fn measure(self) {
        let Some(list) = self.list.get() else {
            return;
        };

        if self.width.get_untracked() != list.client_width() {
            self.width.set(list.client_width());
        }

        let count = self.found.read().items.len();
        let in_sight = self.pane.sight_of(&list, self.row()).rows(count);

        if in_sight != self.window.get_untracked() {
            self.window.set(in_sight);
        }
    }

    fn follow_the_scrolling(self) {
        Effect::new(move |_| {
            self.pane.follow_the_scrolling();
            self.measure();
        });

        let on_resize = window_event_listener(ev::resize, move |_| self.measure());

        on_cleanup(move || on_resize.remove());
    }

    fn return_to_the_place_left(self) {
        Effect::new(move |before: Option<FilePath>| {
            let here = self.open.get();

            if before.as_ref() == Some(&here) {
                return here;
            }

            let is_back = before.as_ref().is_none_or(|before| here.covers(before));

            if let Some(before) = before {
                self.leave(before);
                self.selection().set(Selection::default());
            }

            let place = self
                .view
                .left_at
                .with_value(|left| left.get(&here).copied())
                .filter(|place| is_back && *place > 0);

            if let Some(place) = place {
                request_animation_frame(move || self.pane.scroll_to(place));
            }

            here
        });

        on_cleanup(move || {
            if let Some(here) = self.open.try_get_untracked() {
                self.leave(here);
            }
        });
    }

    fn leave(self, folder: FilePath) {
        let place = self.pane.last_place();

        self.view.left_at.update_value(|left| {
            left.insert(folder, place);
        });
    }

    fn item(self, index: usize) -> Option<std::sync::Arc<FileItem>> {
        self.found.read_untracked().items.get(index).cloned()
    }

    fn index_of_the_lead(self) -> Option<usize> {
        self.selection()
            .read_untracked()
            .place_of_the_lead(&self.found.read_untracked().items)
    }

    fn lead(self) -> Option<FilePath> {
        self.selection().read_untracked().lead().cloned()
    }

    fn does(self, deed: FileDeed, paths: &[FilePath]) {
        self.view.does(deed, paths, self.link, self.controls);
    }

    fn walk(self, jump: Jump, extends: bool) {
        let found = self.found.get_untracked();
        let index = self
            .selection()
            .try_update(|selection| selection.go(&found.items, jump, extends))
            .flatten();

        if let (Some(index), Some(list)) = (index, self.list.get_untracked()) {
            self.pane
                .bring_into_sight(&list, untrack(move || self.row()), index);
        }
    }

    fn take_key(self, event: &KeyboardEvent) {
        let selection = self.selection();

        if let Some(jump) = jump(&event.key()) {
            event.prevent_default();
            self.walk(jump, event.shift_key());
            return;
        }

        match event.key().as_str() {
            "a" | "A" if event.ctrl_key() || event.meta_key() => {
                let found = self.found.get_untracked();

                selection.update(|selection| selection.choose_all(&found.items));
            }

            "Escape" => selection.update(Selection::clear),

            " " => {
                if let Some(lead) = self.lead() {
                    selection.update(|selection| selection.toggle(&lead));
                }
            }

            "Enter" => {
                if let Some(item) = self.index_of_the_lead().and_then(|index| self.item(index)) {
                    self.router.go(&path_to(item.kind, &item.path));
                }
            }

            "F2" => {
                if let Some(lead) = self.lead() {
                    self.does(FileDeed::Rename, &[lead]);
                }
            }

            "Delete" => {
                let targets = selection.read_untracked().targets();

                self.does(FileDeed::Delete, &targets);
            }

            _ => return,
        }

        event.prevent_default();
    }

    fn press(self, event: &MouseEvent, path: &FilePath, goes_to: &str) {
        if hits_something_of_its_own(event) {
            return;
        }

        event.prevent_default();

        let selection = self.selection();
        let is_choosing =
            untrack(move || self.is_narrow()) && !selection.read_untracked().is_empty();

        if event.shift_key() {
            let found = self.found.get_untracked();

            selection.update(|selection| selection.extend_to(&found.items, path));
        } else if event.ctrl_key() || event.meta_key() || is_choosing {
            selection.update(|selection| selection.toggle(path));
        } else {
            selection.update(|selection| selection.lead_to(path));
            self.router.go(goes_to);
        }
    }

    fn lead_with_the_focus(self) {
        if self.lead().is_none()
            && let Some(first) = self.item(self.window.read_untracked().start)
        {
            self.selection()
                .update(|selection| selection.lead_to(&first.path));
        }
    }

    fn open_the_menu(self, path: &FilePath, place: (i32, i32)) {
        let opener = self
            .list
            .get_untracked()
            .and_then(|list| list.dyn_into::<HtmlElement>().ok());

        for path in self.selection().read_untracked().targets_with(path) {
            count_a_folder(self.link, &path);
        }

        self.meant.set(Some(path.clone()));
        self.popup.open(place, opener);
    }

    fn open_the_menu_by_key(self, event: &MouseEvent) {
        if event.target() != event.current_target() {
            return;
        }

        let (Some(lead), Some(index), Some(list)) = (
            self.lead(),
            self.index_of_the_lead(),
            self.list.get_untracked(),
        ) else {
            return;
        };

        let edge = list.get_bounding_client_rect();

        #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
        let place = (
            edge.left() as i32 + 48,
            (edge.top() + (index as f64 + 1.0) * untrack(move || self.row())) as i32,
        );

        event.prevent_default();
        self.open_the_menu(&lead, place);
    }

    fn drag(self, event: &DragEvent, path: &FilePath, kind: FileKind) {
        let items = self.selection().read_untracked().targets_with(path);
        let icon = icon_of(kind);

        self.in_hand.point_at(Pointer {
            x: event.client_x(),
            y: event.client_y(),
            is_a_finger: false,
        });
        self.in_hand.take(Held::Items { items, icon });

        if let Some(source) = event.target() {
            hears_its_own_end(&source, self.in_hand);
        }

        if let Some(brought) = event.data_transfer() {
            brought.set_effect_allowed("copyMove");
            self.in_hand.hide_the_browsers_picture(&brought);

            let _a_drag_needs_some_words = brought.set_data("text/plain", path.name());
        }
    }
}

#[component]
pub fn FileList(found: Memo<FoundFiles>, open: Memo<FilePath>) -> impl IntoView {
    let table = Table::new(found, open);
    let shown = Memo::new(move |_| table.columns());
    let minute = follow_the_minute();

    let rows = follow_the_rows(
        table.link,
        found,
        open.into(),
        shown.into(),
        table.window.into(),
        screen_pixels(PICTURE),
    );

    table.follow_the_scrolling();
    table.return_to_the_place_left();

    let count = Memo::new(move |_| found.read().items.len());
    let lead = Memo::new(move |_| {
        table
            .selection()
            .read()
            .place_of_the_lead(&found.read().items)
            .filter(|index| table.window.read().contains(index))
            .map(id_of)
    });
    let sizes = move || {
        format!(
            "--row:{}px;--rows:{};--columns:{}",
            table.row(),
            count.get(),
            shown.read().len()
        )
    };

    view! {
        <div
            class="files-table"
            data-narrow=move || table.is_narrow()
            data-choosing=move || !table.selection().read().is_empty()
        >
            <Headings open shown />
            <div
                class="files-list"
                role="grid"
                tabindex="0"
                aria-label="Files"
                aria-multiselectable="true"
                aria-rowcount=count
                aria-activedescendant=lead
                node_ref=table.list
                style=sizes
                on:keydown=move |event| table.take_key(&event)
                on:focus=move |_| table.lead_with_the_focus()
                on:contextmenu=move |event| table.open_the_menu_by_key(&event)
            >
                <For
                    each=move || {
                        minute.track();
                        rows.get()
                    }
                    key=|row| row.clone()
                    let((index, row))
                >
                    <Line table index row />
                </For>
            </div>
        </div>
        <Deeds table />
    }
}

#[component]
fn Line(table: Table, index: usize, row: FileRow) -> impl IntoView {
    let selection = table.selection();
    let path = StoredValue::new(row.path.clone());
    let href = path_to(row.kind, &row.path);
    let kind = row.kind;
    let into = (kind == FileKind::Folder).then(|| row.path.as_str().to_owned());
    let target = (kind == FileKind::Folder).then(|| Target::Folder(row.path.clone()));

    let is_chosen = Memo::new(move |_| path.with_value(|path| selection.read().has(path)));
    let is_lead = Memo::new(move |_| path.with_value(|path| selection.read().lead() == Some(path)));

    let name = row.name.clone();
    let in_words = row.in_words.clone();
    let goes_to = href.clone();

    view! {
        <div
            class="file"
            role="row"
            id=id_of(index)
            aria-rowindex=index + 1
            aria-label=in_words
            aria-selected=move || if is_chosen.get() { "true" } else { "false" }
            data-lead=is_lead
            data-into=into
            data-drop=move || target.as_ref().and_then(|target| table.in_hand.mark(target))
            data-held=move || path.with_value(|path| table.in_hand.holds_item(path))
            style=format!("--at:{index}")
            draggable="true"
            on:click=move |event| {
                path.with_value(|path| table.press(&event, path, &goes_to));
            }
            on:contextmenu=move |event| {
                event.prevent_default();
                event.stop_propagation();
                table.open_the_menu(&path.get_value(), (event.client_x(), event.client_y()));
            }
            on:dragstart=move |event| path.with_value(|path| table.drag(&event, path, kind))
        >
            <label class="file-check">
                <input
                    type="checkbox"
                    tabindex="-1"
                    aria-label=format!("Select {name}")
                    prop:checked=is_chosen
                    on:change=move |_| {
                        selection.update(|selection| selection.toggle(&path.get_value()));
                    }
                />
            </label>
            <FileLine row href />
            <DeedsButton
                label=format!("What can be done with {name}")
                on_press=move |event: MouseEvent| {
                    table.open_the_menu(&path.get_value(), under_the_button(&event));
                }
            />
        </div>
    }
}

#[component]
fn Deeds(table: Table) -> impl IntoView {
    let targets = move || {
        table
            .meant
            .read()
            .as_ref()
            .map_or_else(Vec::new, |path| table.selection().read().targets_with(path))
    };
    let offered = table
        .link
        .follow(Feed::Printer, move |session| match targets().as_slice() {
            [] => Vec::new(),
            [one] => FileDeed::with_one(session, one),
            several => FileDeed::with_several(session, several),
        });

    let item = |deed: FileDeed, index, refused| MenuItem {
        label: deed.label().to_owned(),
        icon: Some(deed.icon()),
        does: MenuDeed::Choose(index),
        is_current: false,
        refused,
    };
    let items = move || {
        let can_begin_choosing = table.is_narrow() && table.selection().read().is_empty();

        offered
            .get()
            .into_iter()
            .enumerate()
            .map(|(index, offered)| item(offered.deed, index, offered.refused))
            .chain(can_begin_choosing.then(|| item(FileDeed::Select, SELECT, None)))
            .collect::<Vec<_>>()
    };
    let choose = move |index: usize| {
        let deed = offered
            .read_untracked()
            .get(index)
            .map_or(FileDeed::Select, |offered| offered.deed);

        table.does(deed, &untrack(targets));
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

#[component]
fn Headings(open: Memo<FilePath>, shown: Memo<Vec<FileColumn>>) -> impl IntoView {
    let view = expect_context::<FilesView>();
    let order = Memo::new(move |_| view.layout.read().order_in(&open.read()));

    let heading = move |by: Option<FileColumn>| {
        let way = move || {
            let order = order.get();

            (order.by == by).then_some(if order.is_descending { "↓" } else { "↑" })
        };

        view! {
            <button
                type="button"
                class="files-heading"
                aria-pressed=move || if order.get().by == by { "true" } else { "false" }
                on:click=move |_| {
                    view.change_the_layout(|layout| layout.sort_by(&open.read_untracked(), by));
                }
            >
                <span>{FileOrder::label(by)}</span>
                <span aria-hidden="true">{way}</span>
            </button>
        }
    };

    view! {
        <div
            class="files-heads"
            role="group"
            aria-label="Sort by"
            style=move || format!("--columns:{}", shown.read().len())
        >
            {heading(None)}
            <For each=move || shown.get() key=|column| *column let(column)>
                {heading(Some(column))}
            </For>
        </div>
    }
}
