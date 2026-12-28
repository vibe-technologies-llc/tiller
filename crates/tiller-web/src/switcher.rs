use std::ops::Range;

use leptos::{attr::custom::custom_attribute, ev::KeyboardEvent, html, prelude::*};
use tiller_client::{Destination, Switcher, SwitcherAround, SwitcherRow, Topic};
use wasm_bindgen::{JsCast as _, closure::Closure};
use web_sys::{ScrollIntoViewOptions, ScrollLogicalPosition};

use crate::{
    browser::leave_for_another_site,
    link::{Feed, Link},
    overview::Printers,
    parts::{
        dialog::{Dialog, OpenDialogs},
        fresh_id,
        icon::Glyph,
    },
    routes::{Route, Router},
};

const KEY_DOWN: &str = "keydown";
const LETTER: &str = "k";
const LETTER_KEY: &str = "KeyK";

#[derive(Clone, Debug, PartialEq, Eq)]
enum Way {
    Here(String),
    Away(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Pressed {
    Took(Way),
    Moved,
    NotOurs,
}

#[derive(Clone, Copy, Debug)]
struct Stroke<'a> {
    key: &'a str,
    code: &'a str,
    is_with_control_or_command: bool,
    is_with_another: bool,
}

impl Stroke<'_> {
    fn switches(self) -> bool {
        let is_the_letter = self.key.eq_ignore_ascii_case(LETTER)
            || (!self.key.is_ascii() && self.code == LETTER_KEY);

        self.is_with_control_or_command && !self.is_with_another && is_the_letter
    }
}

#[derive(Clone, Copy)]
pub struct SwitcherDesk {
    link: Link,
    router: Router,
    printers: Printers,
    dialogs: OpenDialogs,
    switcher: RwSignal<Option<Switcher>>,
}

impl SwitcherDesk {
    pub fn new(link: Link, router: Router, printers: Printers, dialogs: OpenDialogs) -> Self {
        Self {
            link,
            router,
            printers,
            dialogs,
            switcher: RwSignal::new(None),
        }
    }

    pub fn open(self) {
        if self.dialogs.has_one_open() {
            return;
        }

        self.link.read_for_the_switcher();
        self.switcher.set(Some(self.around(Switcher::open)));
    }

    fn close(self) {
        if self.switcher.with_untracked(Option::is_some) {
            self.switcher.set(None);
        }
    }

    fn toggle(self) {
        if self.switcher.with_untracked(Option::is_some) {
            self.close();
        } else {
            self.open();
        }
    }

    pub fn listen_for_its_key(self) {
        let on_key = Closure::<dyn Fn(KeyboardEvent)>::new(move |event: KeyboardEvent| {
            let (key, code) = (event.key(), event.code());

            let switches = Stroke {
                key: &key,
                code: &code,
                is_with_control_or_command: event.ctrl_key() || event.meta_key(),
                is_with_another: event.alt_key() || event.shift_key(),
            }
            .switches();

            if !switches {
                return;
            }

            event.prevent_default();
            event.stop_immediate_propagation();

            if !event.repeat() {
                self.toggle();
            }
        })
        .into_js_value();

        let _the_window_takes_listeners = window().add_event_listener_with_callback_and_bool(
            KEY_DOWN,
            on_key.unchecked_ref(),
            true,
        );
    }

    fn around<T>(self, act: impl FnOnce(SwitcherAround<'_>) -> T) -> T {
        let here = place_of(&self.router.route_untracked());
        let printers = self.printers.elsewhere();

        self.link.read(|session| {
            act(SwitcherAround {
                session,
                here: here.as_ref(),
                printers: &printers,
            })
        })
    }

    fn change(self, change: impl FnOnce(&mut Switcher)) {
        self.switcher.update(|switcher| {
            if let Some(switcher) = switcher {
                change(switcher);
            }
        });
    }

    fn look_again(self) {
        let Some(mut switcher) = self.switcher.get_untracked() else {
            return;
        };

        self.around(|around| switcher.look(around));

        if self
            .switcher
            .with_untracked(|now| now.as_ref() != Some(&switcher))
        {
            self.switcher.set(Some(switcher));
        }
    }

    fn typed(self, text: &str) {
        self.around(|around| self.change(|switcher| switcher.typed(text, around)));
    }

    fn press(self, key: &str, is_held: bool) -> Pressed {
        let step: fn(&mut Switcher) = match key {
            "ArrowUp" => Switcher::up,
            "ArrowDown" => Switcher::down,
            "PageUp" => Switcher::first,
            "PageDown" => Switcher::last,
            "Enter" => return self.enter(is_held),
            _ => return Pressed::NotOurs,
        };

        self.change(step);

        Pressed::Moved
    }

    fn enter(self, is_held: bool) -> Pressed {
        let reached = self.switcher.with_untracked(|switcher| {
            switcher
                .as_ref()
                .and_then(Switcher::destination)
                .map(way_to)
        });

        reached
            .filter(|_| !is_held)
            .map_or(Pressed::Moved, Pressed::Took)
    }

    fn take(self, index: usize) {
        let way = self.switcher.with_untracked(|switcher| {
            switcher
                .as_ref()
                .and_then(|switcher| switcher.destination_of(index))
                .map(way_to)
        });

        if let Some(way) = way {
            self.follow(way);
        }
    }

    fn follow(self, way: Way) {
        self.close();

        match way {
            Way::Here(path) => self.router.go(&path),
            Way::Away(address) => leave_for_another_site(&address),
        }
    }

    fn read<T: Default>(self, read: impl FnOnce(&Switcher) -> T) -> T {
        self.switcher
            .with(|switcher| switcher.as_ref().map_or_default(read))
    }
}

fn place_of(route: &Route) -> Option<Destination> {
    Some(match route {
        Route::Page(page) => Destination::Page(*page),
        Route::Printers => Destination::AllPrinters,
        Route::Setup => Destination::KlipperSetup,
        Route::File(path) => Destination::File(path.clone()),
        Route::View(path) => Destination::Toolpaths(path.clone()),
        Route::Camera(uid) => Destination::Camera(uid.clone()),
        _ => return None,
    })
}

fn way_to(destination: &Destination) -> Way {
    Way::Here(match destination {
        Destination::Page(page) => Route::path_to(*page),
        Destination::AllPrinters => Route::path_to_the_printers(),
        Destination::KlipperSetup => Route::path_to_the_setup(),
        Destination::File(path) => Route::path_to_file(path),
        Destination::Toolpaths(path) => Route::path_to_view(path),
        Destination::Camera(uid) => Route::path_to_camera(uid),
        Destination::Printer(address) => return Way::Away(address.clone()),
    })
}

#[component]
pub fn QuickSwitcher() -> impl IntoView {
    let desk = expect_context::<SwitcherDesk>();
    let is_open = Memo::new(move |_| desk.switcher.with(Option::is_some));

    Effect::new(move |_| {
        for feed in [
            Feed::Printer,
            Feed::Lights,
            Feed::Topic(Topic::Files),
            Feed::Topic(Topic::Cameras),
        ] {
            desk.link.wakes(feed);
        }

        desk.look_again();
    });
    Effect::new(move |_| {
        desk.router.route();
        desk.close();
    });

    view! {
        <Show when=move || is_open.get()>
            <Dialog title=Switcher::TITLE kind="switcher-dialog" on_close=move |()| desk.close()>
                <Places />
            </Dialog>
        </Show>
    }
}

#[component]
fn Places() -> impl IntoView {
    let desk = expect_context::<SwitcherDesk>();
    let list_id = fresh_id("places");
    let controls = list_id.clone();
    let rows = Memo::new(move |_| desk.read(|switcher| switcher.rows().to_vec()));
    let groups = Memo::new(move |_| desk.read(Switcher::groups));
    let reached = Memo::new(move |_| desk.read(Switcher::reached));
    let nothing = Memo::new(move |_| desk.read(Switcher::nothing));
    let in_words = Memo::new(move |_| desk.read(Switcher::in_words));

    let reached_id = {
        let list_id = list_id.clone();

        move || reached.get().map(|index| id_of(&list_id, index))
    };
    let take_key = move |event: KeyboardEvent| {
        if event.is_composing() || event.ctrl_key() || event.alt_key() || event.meta_key() {
            return;
        }

        match desk.press(&event.key(), event.repeat()) {
            Pressed::Took(way) => {
                event.prevent_default();
                desk.follow(way);
            }

            Pressed::Moved => event.prevent_default(),
            Pressed::NotOurs => {}
        }
    };

    view! {
        <input
            class="switcher-field"
            type="text"
            role="combobox"
            data-focus-first
            aria-label=Switcher::TITLE
            aria-autocomplete="list"
            aria-expanded="true"
            aria-controls=controls.clone()
            aria-activedescendant=reached_id
            placeholder=Switcher::PLACEHOLDER
            autocapitalize="none"
            autocomplete="off"
            {..custom_attribute("autocorrect", "off")}
            spellcheck="false"
            enterkeyhint="go"
            on:input:target=move |event| desk.typed(&event.target().value())
            on:keydown=take_key
        />
        <PlaceList id=controls rows groups reached on_take=move |index| desk.take(index) />
        {move || nothing.get().map(|words| view! { <p class="switcher-nothing">{words}</p> })}
        <p class="switcher-keys" aria-hidden="true">
            {Switcher::HINTS
                .map(|(key, deed)| view! { <span><kbd>{key}</kbd> {deed}</span> })
                .collect_view()}
        </p>
        <span class="unseen" role="status">
            {move || in_words.get()}
        </span>
    }
}

fn id_of(list: &str, index: usize) -> String {
    format!("{list}-{index}")
}

#[component]
pub fn PlaceList(
    id: String,
    #[prop(into)] rows: Signal<Vec<SwitcherRow>>,
    #[prop(into)] groups: Signal<Vec<(&'static str, Range<usize>)>>,
    #[prop(into)] reached: Signal<Option<usize>>,
    #[prop(into)] on_take: Callback<usize>,
) -> impl IntoView {
    let list_id = id.clone();
    let list = move || {
        let rows = rows.get();

        groups
            .get()
            .into_iter()
            .enumerate()
            .map(|(group, (title, within))| {
                let heading = format!("{list_id}-group-{group}");
                let labelled_by = heading.clone();
                let options = within
                    .filter_map(|index| {
                        let row = rows.get(index)?.clone();

                        Some(view! {
                            <Place
                                id=id_of(&list_id, index)
                                row
                                is_reached=Memo::new(move |_| reached.get() == Some(index))
                                on_take=move |()| on_take.run(index)
                            />
                        })
                    })
                    .collect_view();

                view! {
                    <div role="group" aria-labelledby=labelled_by>
                        <div class="switcher-group" role="presentation" id=heading>
                            {title}
                        </div>
                        {options}
                    </div>
                }
            })
            .collect_view()
    };

    view! {
        <div
            class="switcher-list"
            role="listbox"
            id=id
            aria-label=Switcher::LIST
            on:mousedown=move |event| event.prevent_default()
        >
            {list}
        </div>
    }
}

#[component]
fn Place(
    id: String,
    row: SwitcherRow,
    is_reached: Memo<bool>,
    #[prop(into)] on_take: Callback<()>,
) -> impl IntoView {
    let option = NodeRef::<html::Div>::new();

    Effect::new(move |_| {
        if let Some(option) = option.get().filter(|_| is_reached.get()) {
            let nearest = ScrollIntoViewOptions::new();

            nearest.set_block(ScrollLogicalPosition::Nearest);
            option.scroll_into_view_with_scroll_into_view_options(&nearest);
        }
    });

    view! {
        <div
            class="switcher-row"
            role="option"
            id=id
            aria-selected=move || if is_reached.get() { "true" } else { "false" }
            node_ref=option
            on:click=move |_| on_take.run(())
        >
            <Glyph icon=row.icon />
            <span class="switcher-title">{row.title}</span>
            <span class="switcher-detail">{row.detail}</span>
            <kbd class="switcher-enter" aria-hidden="true">
                "↵"
            </kbd>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tiller_client::{FilePath, Page};

    use super::*;
    use crate::bench::Bench;

    fn desk(bench: &Bench, dialogs: OpenDialogs) -> SwitcherDesk {
        SwitcherDesk::new(
            bench.link,
            Router::that_stays_at_home(),
            Printers::only_this_and(&[("Voron", "http://voron.local")]),
            dialogs,
        )
    }

    fn is_open(desk: SwitcherDesk) -> bool {
        desk.switcher.with_untracked(Option::is_some)
    }

    #[test]
    fn control_or_command_and_k_switch_and_no_other_chord_does() {
        let control = Stroke {
            key: "k",
            code: "KeyK",
            is_with_control_or_command: true,
            is_with_another: false,
        };
        let with_caps_lock = Stroke {
            key: "K",
            ..control
        };
        let in_another_script = Stroke {
            key: "л",
            ..control
        };
        let alone = Stroke {
            is_with_control_or_command: false,
            ..control
        };
        let with_shift = Stroke {
            is_with_another: true,
            ..control
        };
        let another_letter = Stroke {
            key: "j",
            code: "KeyJ",
            ..control
        };

        for stroke in [control, with_caps_lock, in_another_script] {
            assert!(stroke.switches(), "{stroke:?}");
        }

        for stroke in [alone, with_shift, another_letter] {
            assert!(!stroke.switches(), "{stroke:?}");
        }
    }

    #[test]
    fn the_key_opens_it_and_closes_it_again() {
        let bench = Bench::beside_tillerd(json!({}));
        let desk = desk(&bench, OpenDialogs::default());

        assert!(!is_open(desk));

        desk.toggle();

        assert!(is_open(desk));

        desk.toggle();

        assert!(!is_open(desk));
    }

    #[test]
    fn it_stays_shut_over_a_question() {
        let bench = Bench::with(json!({}));
        let desk = desk(&bench, OpenDialogs::with_a_question());

        desk.toggle();
        desk.open();

        assert!(!is_open(desk));
    }

    #[test]
    fn enter_follows_the_row_that_is_reached_and_a_held_one_does_not() {
        let bench = Bench::with(json!({}));
        let desk = desk(&bench, OpenDialogs::default());

        desk.open();
        desk.typed("mesh");

        assert_eq!(
            desk.press("Enter", false),
            Pressed::Took(Way::Here(Route::path_to(Page::BedMesh)))
        );
        assert_eq!(desk.press("Enter", true), Pressed::Moved);

        desk.typed("voron");

        assert_eq!(
            desk.press("Enter", false),
            Pressed::Took(Way::Away("http://voron.local".to_owned()))
        );

        desk.typed("");

        assert_eq!(desk.press("ArrowDown", false), Pressed::Moved);
        assert_eq!(
            desk.press("Enter", false),
            Pressed::Took(Way::Here(Route::path_to(Page::Queue)))
        );
        assert_eq!(desk.press("a", false), Pressed::NotOurs);
    }

    #[test]
    fn every_destination_has_an_address_the_router_knows() {
        let file = FilePath::of_a_gcode("parts/a b.gcode").unwrap();

        for destination in [
            Destination::Page(Page::Console),
            Destination::AllPrinters,
            Destination::KlipperSetup,
            Destination::File(file.clone()),
            Destination::Toolpaths(file),
            Destination::Camera("5f0c".to_owned()),
        ] {
            let Way::Here(path) = way_to(&destination) else {
                panic!("{destination:?} leads away");
            };

            assert_eq!(
                place_of(&Route::of(&path)),
                Some(destination.clone()),
                "{path}"
            );
        }
    }

    #[test]
    fn the_rows_stand_under_their_groups_with_one_marked_and_said_to_be_reached() {
        let bench = Bench::with(json!({}));
        let desk = desk(&bench, OpenDialogs::default());
        let _it_may_be_there_already = any_spawner::Executor::init_futures_executor();

        provide_context(desk);
        desk.open();

        let html = view! { <Places /> }.to_html();

        assert!(html.contains("role=\"combobox\""), "{html}");
        assert!(html.contains(">Pages<"), "{html}");
        assert!(html.contains(">Printers<"), "{html}");
        assert_eq!(html.matches("aria-selected=\"true\"").count(), 1, "{html}");
        assert!(html.contains("Voron"), "{html}");

        desk.typed("zzzz");

        let html = view! { <Places /> }.to_html();

        assert!(html.contains("Nothing found"), "{html}");
    }
}
