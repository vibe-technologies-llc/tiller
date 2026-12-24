mod held;

use leptos::{
    ev::{self, PointerEvent},
    html,
    prelude::*,
};
use tiller_client::{
    Action, Arranging, CardRow, ColumnOnScreen, ColumnWidth, DashboardCard, DashboardColumn,
    DropPlace,
};
use wasm_bindgen::JsCast as _;
use web_sys::{Element, HtmlElement};

use self::held::Held;
use crate::{
    controls::{ActionButton, Controls},
    link::{Feed, Link, Outcome, Sent, expect_link},
    pane::Pane,
    parts::{
        button::{Button, IconButton, Look},
        choice::Choice,
        icon::{Glyph, Icon},
    },
};

const GRIP: &str = ".arranged-grip";
const ITS_OWN: &str = "button";
const MOUSE: &str = "mouse";
const MAIN_BUTTON: i16 = 0;

type Lists = [NodeRef<html::Div>; 2];

#[derive(Clone, Copy)]
pub struct Arranger {
    link: Link,
    pane: Pane,
    controls: Controls,
    pub arranging: Memo<Arranging>,
    lists: Lists,
    held: RwSignal<Option<Held>>,
    sent: RwSignal<Option<Sent>>,
    pressed: RwSignal<Option<(DashboardCard, Option<usize>)>>,
    said: RwSignal<String>,
}

fn id_of_a_deed(card: DashboardCard, deed: usize) -> String {
    format!("arranged-{}-{deed}", card.name())
}

fn is_within(event: &PointerEvent, what: &str) -> bool {
    event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok())
        .and_then(|target| target.closest(what).ok().flatten())
        .is_some()
}

impl Arranger {
    pub fn new(link: Link, pane: Pane, controls: Controls) -> Self {
        Self {
            link,
            pane,
            controls,
            arranging: link.follow(Feed::Printer, Arranging::of),
            lists: [NodeRef::new(), NodeRef::new()],
            held: RwSignal::new(None),
            sent: RwSignal::new(None),
            pressed: RwSignal::new(None),
            said: RwSignal::default(),
        }
    }

    pub fn press(self, card: DashboardCard, deed: usize) {
        let action = self.arranging.with_untracked(|arranging| {
            arranging
                .row(card)
                .and_then(|row| Some(row.deeds.get(deed)?.action.clone()))
        });

        if let Some(action) = action {
            self.send(&action, card, Some(deed));
        }
    }

    pub fn drop_at(self, card: DashboardCard, place: DropPlace) {
        let action = self
            .arranging
            .with_untracked(|arranging| arranging.dropped(card, place));

        if let Some(action) = action {
            self.send(&action, card, None);
        }
    }

    fn send(self, action: &Action, card: DashboardCard, deed: Option<usize>) {
        let is_waiting = self
            .sent
            .read_untracked()
            .as_ref()
            .is_some_and(|sent| sent.outcome().is_none());

        if !is_waiting {
            self.pressed.set(Some((card, deed)));
            self.controls.press(action, self.sent);
        }
    }

    fn say_what_became_of_it(self) {
        let outcome = self.link.outcome(self.sent.into());

        Effect::new(move |_| {
            if outcome.get() != Outcome::Done {
                return;
            }

            let Some((card, deed)) = self.pressed.get_untracked() else {
                return;
            };

            self.pressed.set(None);
            self.said.set(self.arranging.with(|arranging| {
                arranging
                    .row(card)
                    .map_or_default(|row| row.in_words.clone())
            }));

            if let Some(deed) = deed {
                request_animation_frame(move || focus_the_deed(card, deed));
            }
        });
    }

    fn row_height(self) -> f64 {
        self.lists
            .iter()
            .find_map(|list| list.get_untracked()?.query_selector(".arranged").ok()?)
            .map_or(1.0, |row| row.get_bounding_client_rect().height())
    }

    fn drop_place(self) -> Option<DropPlace> {
        let (x, y) = self.held.read().as_ref().filter(|held| held.is_meant())?.at;
        let columns = DashboardColumn::ALL.map(|column| {
            self.list_of(column).get_untracked().map_or_default(|list| {
                let edge = list.get_bounding_client_rect();

                ColumnOnScreen {
                    left: edge.left(),
                    top: edge.top(),
                    width: edge.width(),
                    height: edge.height(),
                    rows: self
                        .arranging
                        .with_untracked(|arranging| arranging.column(column).len()),
                }
            })
        });

        Some(DropPlace::nearest_to(x, y, columns, self.row_height()))
    }

    fn list_of(self, column: DashboardColumn) -> NodeRef<html::Div> {
        let [first, second] = self.lists;

        match column {
            DashboardColumn::First => first,
            DashboardColumn::Second => second,
        }
    }

    fn grab(self, event: &PointerEvent, card: DashboardCard) {
        let is_by_the_grip = is_within(event, GRIP);
        let is_by_the_mouse = event.pointer_type() == MOUSE && !is_within(event, ITS_OWN);
        let is_refused = self
            .arranging
            .with_untracked(|arranging| arranging.refused.is_some());

        if event.button() == MAIN_BUTTON
            && event.is_primary()
            && !is_refused
            && (is_by_the_grip || is_by_the_mouse)
        {
            self.held.set(Some(Held::begun(
                card,
                event.pointer_id(),
                (event.client_x().into(), event.client_y().into()),
                self.scrolled(),
            )));
        }
    }

    fn scrolled(self) -> f64 {
        self.pane
            .node
            .get_untracked()
            .map_or_default(|node| node.scroll_top().into())
    }

    fn is_dragging(self) -> bool {
        self.held
            .try_with_untracked(|held| held.as_ref().is_some_and(Held::is_meant))
            .unwrap_or(false)
    }

    fn drag_to(self, at: (f64, f64)) {
        let was_dragging = self.is_dragging();
        let scrolled = self.scrolled();

        self.held.update(|held| {
            if let Some(held) = held {
                held.moved_to(at, scrolled);
            }
        });

        if !was_dragging && self.is_dragging() {
            self.pull_along();
        }
    }

    fn pull_along(self) {
        if !self.is_dragging() {
            return;
        }

        let at = self
            .held
            .with_untracked(|held| held.as_ref().map(|held| held.at));

        if let Some(at) = at
            && self.pane.pull(at.1)
        {
            self.drag_to(at);
        }

        request_animation_frame(move || self.pull_along());
    }

    fn let_go(self) {
        let place = untrack(move || self.drop_place());
        let card = self
            .held
            .with_untracked(|held| held.as_ref().map(|held| held.card));

        self.held.set(None);

        if let (Some(card), Some(place)) = (card, place) {
            self.drop_at(card, place);
        }
    }

    fn follow_the_pointer(self) {
        let is_the_one = move |event: &PointerEvent| {
            self.held
                .read_untracked()
                .as_ref()
                .is_some_and(|held| held.pointer == event.pointer_id())
        };

        let listeners = [
            window_event_listener(ev::pointermove, move |event| {
                if is_the_one(&event) {
                    self.drag_to((event.client_x().into(), event.client_y().into()));
                }
            }),
            window_event_listener(ev::pointerup, move |event| {
                if is_the_one(&event) {
                    self.let_go();
                }
            }),
            window_event_listener(ev::pointercancel, move |event| {
                if is_the_one(&event) {
                    self.held.set(None);
                }
            }),
            window_event_listener(ev::keydown, move |event| {
                if event.key() == "Escape" && self.held.read_untracked().is_some() {
                    self.held.set(None);
                }
            }),
        ];

        on_cleanup(move || {
            for listener in listeners {
                listener.remove();
            }
        });
    }
}

fn focus_the_deed(card: DashboardCard, deed: usize) {
    let button = document()
        .query_selector(&format!("#{} button", id_of_a_deed(card, deed)))
        .ok()
        .flatten()
        .and_then(|button| button.dyn_into::<HtmlElement>().ok());

    if let Some(button) = button {
        let _it_is_only_focus = button.focus();
    }
}

#[component]
pub fn ArrangeTheDashboard(#[prop(into)] on_done: Callback<()>) -> impl IntoView {
    let link = expect_link();
    let arranger = Arranger::new(link, expect_context(), expect_context());
    let arranging = arranger.arranging;

    link.read_settings();
    arranger.follow_the_pointer();
    arranger.say_what_became_of_it();

    let refused = Memo::new(move |_| arranging.read().refused.clone());
    let width = Memo::new(move |_| {
        let width = arranging.read().width;

        ColumnWidth::ALL
            .iter()
            .position(|one| *one == width)
            .unwrap_or_default()
    });
    let widen = move |index: usize| {
        if let Some(width) = ColumnWidth::ALL.get(index) {
            link.press(&Arranging::widen(*width));
        }
    };
    let drop_place = Memo::new(move |_| arranger.drop_place());

    view! {
        <div class="arranging">
            <div class="page-head">
                <h1>{Arranging::TITLE}</h1>
                <div class="cluster">
                    <ActionButton action=Arranging::as_usual() look=Look::Bare />
                    <Button
                        label=Arranging::DONE
                        look=Look::Primary
                        on_press=move |()| on_done.run(())
                    />
                </div>
            </div>
            <p class="quiet">{Arranging::ABOUT}</p>
            <p class="field-problem">{refused}</p>
            <div class="arranging-columns">
                {DashboardColumn::ALL
                    .map(|column| view! { <Column arranger column drop_place /> })
                    .collect_view()}
            </div>
            <div class="units">
                <Choice
                    label=Arranging::WIDTH
                    names=ColumnWidth::ALL.map(|width| width.label().to_owned()).into()
                    chosen=width
                    refused
                    on_choose=widen
                />
            </div>
            <p class="unseen" role="status">
                {arranger.said}
            </p>
        </div>
    }
}

#[component]
fn Column(
    arranger: Arranger,
    column: DashboardColumn,
    drop_place: Memo<Option<DropPlace>>,
) -> impl IntoView {
    let cards = Memo::new(move |_| {
        arranger.arranging.with(|arranging| {
            arranging
                .column(column)
                .iter()
                .map(|row| row.card)
                .collect::<Vec<_>>()
        })
    });
    let gap = Memo::new(move |_| {
        drop_place
            .get()
            .filter(|place| place.column == column)
            .map(|place| place.gap)
    });

    view! {
        <section class="card" aria-label=column.title()>
            <header class="card-head">
                <h2>{column.title()}</h2>
            </header>
            <div class="arranged-list" node_ref=arranger.list_of(column)>
                <For each=move || cards.get() key=|card| *card let(card)>
                    <Row arranger card />
                </For>
                <Show when=move || cards.read().is_empty()>
                    <p class="quiet arranged-nothing">{Arranging::EMPTY}</p>
                </Show>
                {move || {
                    gap.get()
                        .map(|gap| view! { <div class="arranged-gap" style=format!("--gap:{gap}") /> })
                }}
            </div>
        </section>
    }
}

#[component]
fn Row(arranger: Arranger, card: DashboardCard) -> impl IntoView {
    let found = move || {
        arranger
            .arranging
            .with(|arranging| arranging.row(card).cloned())
    };
    let Some(first) = untrack(found) else {
        return ().into_any();
    };

    let row = Memo::new(move |last: Option<&CardRow>| {
        found().unwrap_or_else(|| last.unwrap_or(&first).clone())
    });
    let held_by = Memo::new(move |_| {
        arranger
            .held
            .read()
            .as_ref()
            .filter(|held| held.card == card && held.is_meant())
            .map(Held::moved_by)
    });

    view! {
        <ArrangedCard
            row
            held_by
            on_deed=move |deed| arranger.press(card, deed)
            on:pointerdown=move |event| arranger.grab(&event, card)
        />
    }
    .into_any()
}

#[component]
pub fn ArrangedCard(
    #[prop(into)] row: Signal<CardRow>,
    #[prop(into)] held_by: Signal<Option<(f64, f64)>>,
    #[prop(into)] on_deed: Callback<usize>,
) -> impl IntoView {
    let card = row.with_untracked(|row| row.card);
    let deeds = row.with_untracked(|row| row.deeds.len());

    let deed = move |index: usize| {
        let read = move |look: fn(&tiller_client::OfferedCardDeed) -> String| {
            Memo::new(move |_| row.with(|row| look(&row.deeds[index])))
        };
        let icon = Memo::new(move |_| row.with(|row| row.deeds[index].icon));
        let refused = Memo::new(move |_| row.with(|row| row.deeds[index].refused.clone()));

        view! {
            <span id=id_of_a_deed(card, index)>
                <IconButton
                    label=read(|deed| deed.label.clone())
                    icon
                    refused
                    on_press=move |()| on_deed.run(index)
                />
            </span>
        }
    };

    view! {
        <div
            class="arranged"
            role="group"
            aria-label=move || row.read().in_words.clone()
            data-hidden=move || row.read().is_hidden
            data-held=move || held_by.read().is_some()
            style=move || {
                held_by.get().map(|(x, y)| format!("transform:translate({x}px,{y}px)"))
            }
        >
            <span class="arranged-grip" aria-hidden="true">
                <Glyph icon=Icon::Grip />
            </span>
            <span class="arranged-name">
                <span>{card.title()}</span>
                <span class="quiet">{move || row.read().note}</span>
            </span>
            {(0..deeds).map(deed).collect_view()}
        </div>
    }
}
