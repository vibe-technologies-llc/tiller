use std::ops::Range;

use leptos::{ev, html, prelude::*};
use tiller_client::{
    Day, FoundPrints, HistoryBlank, PrintOrder, PrintRow, PrintSearch, Span, Statistics,
};

use super::{HistoryView, NothingToShow, follow_the_news, importing::ImportButton, now_and_east};
use crate::{
    browser::screen_pixels,
    link::{Link, expect_link},
    pane::Pane,
    parts::{
        button::{Button, Look},
        figures::Figures,
        icon::{Glyph, Icon},
        menu::{Menu, MenuDeed, MenuItem},
        picture::Picture,
        toned,
    },
    routes::{Route, Router},
};

const ROW: f64 = 60.0;
const NARROW_ROW: f64 = 80.0;
const NARROW: i32 = 720;
const ROWS_BEFORE_IT_IS_MEASURED: usize = 20;
const ROWS_READ_AHEAD: usize = 60;
const FIGURES_AT_A_GLANCE: usize = 5;

pub type ShownRows = Vec<(usize, PrintRow)>;

#[derive(Clone, Copy)]
pub struct Search {
    pub wanted: Signal<PrintSearch>,
    pub today: Signal<Day>,
}

pub fn find(link: Link, search: Search) -> Memo<FoundPrints> {
    let news = follow_the_news(link);

    Memo::new(move |_| {
        let (now, east) = now_and_east();

        news.get();
        search.today.track();
        link.read(|session| search.wanted.read().find(session.prints(), now, east))
    })
}

pub fn follow_the_rows(
    link: Link,
    found: Memo<FoundPrints>,
    today: Signal<Day>,
    window: Signal<Range<usize>>,
    pixels: u32,
) -> Memo<ShownRows> {
    let news = follow_the_news(link);

    Memo::new(move |_| {
        let (now, east) = now_and_east();

        news.get();
        today.track();
        link.read(|session| {
            let found = found.read();
            let window = window.get();

            found
                .prints
                .iter()
                .enumerate()
                .skip(window.start)
                .take(window.len())
                .map(|(index, print)| (index, PrintRow::of(session, print, pixels, now, east)))
                .collect()
        })
    })
}

#[component]
pub fn Prints(today: Memo<Day>) -> impl IntoView {
    let link = expect_link();
    let view = expect_context::<HistoryView>();

    let search = Search {
        wanted: view.search.into(),
        today: today.into(),
    };
    let found = find(link, search);
    let words = Memo::new(move |_| found.read().words.clone());
    let news = follow_the_news(link);

    let blank = Memo::new(move |_| {
        news.get();

        let count = found.read().prints.len();

        view.search
            .with(|search| link.read(|session| HistoryBlank::of(session, search, count)))
    });

    let inside = move || match blank.get() {
        Some(blank) => view! { <NothingToShow blank /> }.into_any(),
        None => view! { <PrintList found today /> }.into_any(),
    };

    view! {
        <AtAGlance today />
        <Filters />
        <p class="prints-count" role="status">
            {move || blank.read().is_none().then(|| words.get())}
        </p>
        {inside}
    }
}

#[component]
fn AtAGlance(today: Memo<Day>) -> impl IntoView {
    let link = expect_link();

    Effect::new(move |_| link.read_prints(Span::Month.reach(today.get())));

    let news = follow_the_news(link);
    let figures = Memo::new(move |_| {
        let (now, east) = now_and_east();

        news.get();
        today.track();
        link.read(|session| {
            let statistics = Statistics::of(session, Span::Month, now, east);

            if statistics.is_whole {
                statistics.figures[..FIGURES_AT_A_GLANCE].to_vec()
            } else {
                Vec::new()
            }
        })
    });

    move || {
        (!figures.read().is_empty()).then(|| {
            view! {
                <section class="card glance" aria-labelledby="glance">
                    <h2 id="glance">"The last 30 days"</h2>
                    <Figures figures />
                </section>
            }
        })
    }
}

#[component]
fn Filters() -> impl IntoView {
    let search = expect_context::<HistoryView>().search;

    let choice = |label: &str, index, is_current| MenuItem {
        label: label.to_owned(),
        icon: None,
        does: MenuDeed::Choose(index),
        is_current,
        refused: None,
    };
    let endings = move || {
        PrintSearch::ENDINGS
            .into_iter()
            .enumerate()
            .map(|(index, ending)| {
                choice(
                    PrintSearch::ending_label(ending),
                    index,
                    search.read().ending == ending,
                )
            })
            .collect::<Vec<_>>()
    };
    let spans = move || {
        Span::ALL
            .into_iter()
            .enumerate()
            .map(|(index, span)| choice(span.label(), index, search.read().span == span))
            .collect::<Vec<_>>()
    };
    let orders = move || {
        PrintOrder::ALL
            .into_iter()
            .enumerate()
            .map(|(index, order)| choice(order.label(), index, search.read().order == order))
            .collect::<Vec<_>>()
    };

    let is_narrowed = Memo::new(move |_| search.read().is_narrowed());

    view! {
        <div class="filters" role="search">
            <input
                class="search"
                type="search"
                aria-label="Search by file, material, slicer or person"
                placeholder="Search"
                autocomplete="off"
                spellcheck="false"
                prop:value=move || search.read().text.clone()
                on:input=move |event| {
                    let text = event_target_value(&event);
                    search.update(|search| search.text = text);
                }
            />
            <Menu
                label="Outcome"
                class="button"
                items=Signal::derive(endings)
                on_choose=move |index: usize| {
                    search.update(|search| search.ending = PrintSearch::ENDINGS[index]);
                }
            >
                <span>{move || PrintSearch::ending_label(search.read().ending)}</span>
                <Glyph icon=Icon::Down />
            </Menu>
            <Menu
                label="Time"
                class="button"
                items=Signal::derive(spans)
                on_choose=move |index: usize| {
                    search.update(|search| search.span = Span::ALL[index]);
                }
            >
                <span>{move || search.read().span.label()}</span>
                <Glyph icon=Icon::Down />
            </Menu>
            <Menu
                label="Order"
                class="button"
                items=Signal::derive(orders)
                on_choose=move |index: usize| {
                    search.update(|search| search.order = PrintOrder::ALL[index]);
                }
            >
                <span>{move || search.read().order.label()}</span>
                <Glyph icon=Icon::Down />
            </Menu>
            <Show when=move || is_narrowed.get()>
                <Button
                    label="Show all"
                    look=Look::Bare
                    on_press=move |()| {
                        search
                            .update(|search| {
                                *search = PrintSearch {
                                    order: search.order,
                                    ..PrintSearch::default()
                                };
                            });
                    }
                />
            </Show>
            <ImportButton />
        </div>
    }
}

#[component]
fn PrintList(found: Memo<FoundPrints>, today: Memo<Day>) -> impl IntoView {
    let link = expect_link();
    let pane = expect_context::<Pane>();
    let router = expect_context::<Router>();
    let view = expect_context::<HistoryView>();

    let list = NodeRef::<html::Ul>::new();
    let is_narrow = RwSignal::new(false);
    let window = RwSignal::new(0..ROWS_BEFORE_IT_IS_MEASURED);
    let count = Memo::new(move |_| found.read().prints.len());

    let row = Signal::derive(move || if is_narrow.get() { NARROW_ROW } else { ROW });
    let rows = follow_the_rows(link, found, today.into(), window.into(), screen_pixels(48));

    let measure = move || {
        let Some(list) = list.get() else {
            return;
        };
        let narrow = list.client_width() < NARROW;

        if narrow != is_narrow.get_untracked() {
            is_narrow.set(narrow);
        }

        let in_sight = pane.sight_of(&list, row.get()).rows(count.get());

        if in_sight != window.get_untracked() {
            window.set(in_sight);
        }
    };

    Effect::new(move |_| {
        pane.follow_the_scrolling();
        measure();
    });

    Effect::new(move |_| {
        let wanted = window.read().end + ROWS_READ_AHEAD;

        link.read_prints(view.search.read().reach(wanted, today.get()));
    });

    request_animation_frame(move || {
        let left_at = view.left_at.try_update_value(std::mem::take);

        if let Some(place) = left_at.filter(|place| *place > 0) {
            pane.scroll_to(place);
        }
    });

    let on_resize = window_event_listener(ev::resize, move |_| measure());

    on_cleanup(move || {
        on_resize.remove();

        if matches!(router.route_untracked(), Route::Print(_)) {
            view.left_at.set_value(pane.last_place());
        }
    });

    let headings = PrintRow::HEADINGS
        .map(|heading| view! { <span>{heading}</span> })
        .collect_view();
    let whole = move || format!("--row:{}px;--rows:{}", row.get(), count.get());

    view! {
        <div class="prints" data-narrow=is_narrow>
            <div class="prints-head" aria-hidden="true">
                {headings}
            </div>
            <ul class="prints-list" aria-label="Prints" node_ref=list style=whole>
                <For each=move || rows.get() key=|row| row.clone() let((index, row))>
                    <li
                        style=format!("--at:{index}")
                        aria-setsize=count
                        aria-posinset=index + 1
                    >
                        <PrintLine row />
                    </li>
                </For>
            </ul>
        </div>
    }
}

#[component]
pub fn PrintLine(row: PrintRow) -> impl IntoView {
    view! {
        <a
            class="past-print"
            href=Route::path_to_print(&row.id)
            aria-label=row.in_words
            data-under-way=row.is_under_way
        >
            <span class="past-picture">
                <Picture path=row.picture />
            </span>
            <span class="past-name">
                <span class="past-file">{row.name}</span>
                <span class="past-folder">{row.folder}</span>
            </span>
            <span class="past-outcome state" data-tone=toned(row.tone)>
                {row.outcome}
            </span>
            <span class="past-when figures">{row.when}</span>
            <span class="past-long number">{row.how_long}</span>
            <span class="past-length number">{row.length}</span>
            <span class="past-weight number">{row.weight}</span>
        </a>
    }
}
