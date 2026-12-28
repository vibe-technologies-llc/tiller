use gpui::{
    Context, Entity, FontWeight, IntoElement, Render, ScrollHandle, Subscription, Window, div,
    prelude::*, px,
};
use tiller_client::{
    Figure, FoundPrints, HistoryBlank, PrintImport, PrintOrder, PrintSearch, Session, Span,
    Statistics,
};

use super::{
    importing, nothing_to_show, on_news,
    print_list::{PrintList, Reached},
    today,
};
use crate::{
    clock::{seconds_east, since_the_epoch},
    connection::Connection,
    ui::{
        controls::Controls,
        parts::{
            button::{Button, Look},
            figures::Figures,
            icon::{Glyph, Icon},
            menu::{Menu, MenuItem, Trigger},
            text_field::{TextField, TextFieldEvent},
        },
        skin::{Sheet as _, Skin},
    },
};

const ROWS_READ_AHEAD: usize = 60;
const ROWS_READ_AT_FIRST: usize = 80;
const FIGURES_AT_A_GLANCE: usize = 5;
const COLUMNS_AT_A_GLANCE: u16 = 5;
const SEARCH: f32 = 280.0;
const NARROWEST_SEARCH: f32 = 160.0;

pub struct Prints {
    controls: Controls,
    connection: Entity<Connection>,
    pub list: Entity<PrintList>,
    search: Entity<PrintSearch>,
    text: Entity<TextField>,
    ending: Entity<Menu>,
    span: Entity<Menu>,
    order: Entity<Menu>,
    found: FoundPrints,
    figures: Vec<Figure>,
    blank: Option<HistoryBlank>,
    rows_wanted: usize,
    _following: [Subscription; 4],
}

impl Prints {
    pub fn new(
        controls: &Controls,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = controls.connection.clone();
        let search = cx.new(|_| PrintSearch::default());
        let list =
            cx.new(|cx| PrintList::new(connection.clone(), scroll, FoundPrints::default(), cx));
        let text = cx.new(|cx| {
            TextField::new(
                "Search by file, material, slicer or person",
                "Search",
                window,
                cx,
            )
        });

        let menu = |label: &'static str,
                    face: fn(&PrintSearch) -> &'static str,
                    window: &mut Window,
                    cx: &mut Context<Self>| {
            let search = search.clone();
            let draw_face = move |_: &mut Window, cx: &mut gpui::App| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .whitespace_nowrap()
                    .child(face(search.read(cx)))
                    .child(Glyph::new(Icon::Down))
                    .into_any_element()
            };

            cx.new(|cx| Menu::new(label, Trigger::Button, draw_face, window, cx))
        };
        let following = [
            on_news(&connection, cx, Self::look_again),
            cx.observe(&search, |prints, _, cx| {
                prints.offer_the_choices(cx);
                prints.read(cx);
                prints.look_again(cx);
            }),
            cx.subscribe(&text, |prints, text, event, cx| {
                if *event == TextFieldEvent::Changed {
                    let text = text.read(cx).text().to_owned();

                    prints.change(cx, |search| search.text = text);
                }
            }),
            cx.subscribe(&list, |prints, _, Reached(rows), cx| {
                prints.rows_wanted = rows + ROWS_READ_AHEAD;
                prints.read(cx);
            }),
        ];

        let mut prints = Self {
            ending: menu(
                "Outcome",
                |search| PrintSearch::ending_label(search.ending),
                window,
                cx,
            ),
            span: menu("Time", |search| search.span.label(), window, cx),
            order: menu("Order", |search| search.order.label(), window, cx),
            controls: controls.clone(),
            connection,
            list,
            search,
            text,
            found: FoundPrints::default(),
            figures: Vec::new(),
            blank: None,
            rows_wanted: ROWS_READ_AT_FIRST,
            _following: following,
        };

        prints.offer_the_choices(cx);
        prints.read(cx);
        prints.look_again(cx);
        prints
    }

    pub fn look_again(&mut self, cx: &mut Context<Self>) {
        let now = since_the_epoch();
        let search = self.search.read(cx);

        let (found, figures, blank) = self.connection.read(cx).read(|session| {
            let found = search.find(session.prints(), now, seconds_east);
            let blank = HistoryBlank::of(session, search, found.prints.len());

            (found, at_a_glance(session), blank)
        });

        self.list
            .update(cx, |list, cx| list.show(found.clone(), cx));
        self.found = found;
        self.figures = figures;
        self.blank = blank;
        cx.notify();
    }

    fn read(&self, cx: &Context<Self>) {
        let connection = self.connection.read(cx);
        let today = today();

        connection.read_prints(Span::Month.reach(today));
        connection.read_prints(self.search.read(cx).reach(self.rows_wanted, today));
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut PrintSearch)) {
        self.search.update(cx, |search, cx| {
            change(search);
            cx.notify();
        });
    }

    fn offer_the_choices(&self, cx: &mut Context<Self>) {
        let current = self.search.read(cx).clone();
        let search = self.search.clone();
        let choice =
            |label: &'static str, is_current, change: fn(&mut PrintSearch, usize), index| {
                let search = search.clone();

                MenuItem::new(label, move |_, cx| {
                    search.update(cx, |search, cx| {
                        change(search, index);
                        cx.notify();
                    });
                })
                .current(is_current)
            };

        let endings = PrintSearch::ENDINGS
            .into_iter()
            .enumerate()
            .map(|(index, ending)| {
                choice(
                    PrintSearch::ending_label(ending),
                    ending == current.ending,
                    |search, index| search.ending = PrintSearch::ENDINGS[index],
                    index,
                )
            });
        let spans = Span::ALL.into_iter().enumerate().map(|(index, span)| {
            choice(
                span.label(),
                span == current.span,
                |search, index| search.span = Span::ALL[index],
                index,
            )
        });
        let orders = PrintOrder::ALL
            .into_iter()
            .enumerate()
            .map(|(index, order)| {
                choice(
                    order.label(),
                    order == current.order,
                    |search, index| search.order = PrintOrder::ALL[index],
                    index,
                )
            });

        for (menu, items) in [
            (&self.ending, endings.collect()),
            (&self.span, spans.collect()),
            (&self.order, orders.collect::<Vec<_>>()),
        ] {
            menu.update(cx, |menu, cx| menu.offer(items, cx));
        }
    }

    fn filters(&self, skin: Skin, window: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
        use gpui::Focusable as _;

        let is_focused = self.text.focus_handle(cx).is_focused(window);
        let is_narrowed = self.search.read(cx).is_narrowed();
        let (search, text) = (self.search.clone(), self.text.clone());

        let show_all = Button::new("show-all", "Show all")
            .look(Look::Bare)
            .on_press(move |_, cx| {
                text.update(cx, |text, cx| text.set_text(String::new(), cx));
                search.update(cx, |search, cx| {
                    *search = PrintSearch {
                        order: search.order,
                        ..PrintSearch::default()
                    };
                    cx.notify();
                });
            });

        let is_offered = self.connection.read(cx).read(PrintImport::is_offered);
        let controls = self.controls.clone();
        let import = Button::new("import-prints", PrintImport::OPEN)
            .look(Look::Bare)
            .on_press(move |window, cx| importing::open(&controls, window, cx));

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .debug_selector(|| "search".to_owned())
                    .flex()
                    .items_center()
                    .flex_1()
                    .min_w(px(NARROWEST_SEARCH))
                    .max_w(px(SEARCH))
                    .h(px(36.0))
                    .px(px(12.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(if is_focused { skin.accent } else { skin.border })
                    .bg(skin.ground)
                    .child(self.text.clone()),
            )
            .child(self.ending.clone())
            .child(self.span.clone())
            .child(self.order.clone())
            .when(is_narrowed, |filters| filters.child(show_all))
            .when(is_offered, |filters| filters.child(import))
    }
}

fn at_a_glance(session: &Session) -> Vec<Figure> {
    let statistics = Statistics::of(session, Span::Month, since_the_epoch(), seconds_east);

    if statistics.is_whole {
        statistics
            .figures
            .into_iter()
            .take(FIGURES_AT_A_GLANCE)
            .collect()
    } else {
        Vec::new()
    }
}

impl Render for Prints {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let glance = (!self.figures.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .p(px(16.0))
                .sheet(skin)
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("The last 30 days"),
                )
                .child(Figures::new(self.figures.clone(), COLUMNS_AT_A_GLANCE))
        });
        let below = match &self.blank {
            Some(blank) => nothing_to_show(blank, &self.connection).into_any_element(),
            None => self.list.clone().into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .children(glance)
            .child(self.filters(skin, window, cx))
            .when(self.blank.is_none(), |page| {
                page.child(div().text_color(skin.muted).child(self.found.words.clone()))
            })
            .child(below)
    }
}
