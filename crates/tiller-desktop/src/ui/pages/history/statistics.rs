use gpui::{
    AnyElement, Context, Div, Entity, IntoElement, Render, Subscription, Window, div, prelude::*,
    px,
};
use tiller_client::{HistoryBlank, PriceForm, PrintSearch, Span, Statistics};

use super::{nothing_to_show, on_news, prices::ask_for_the_prices, today};
use crate::{
    clock::{seconds_east, since_the_epoch},
    ui::{
        controls::Controls,
        parts::{
            bar_chart::BarChart,
            button::{Button, Look},
            card::Card,
            choice::Choice,
            figures::Figures,
            ranking::Ranking,
        },
        skin::Skin,
    },
};

const FILAMENT_LINE: usize = 0;
const HOURS_LINE: usize = 1;
const TWO_COLUMNS_FROM: f32 = 1200.0;
const COLUMNS: u16 = 7;
const FIGURES_IN_ONE_ROW: usize = 7;
const NARROW_COLUMNS: u16 = 4;
const COLUMNS_OF_ALL_TIME: u16 = 3;
const GAP: f32 = 20.0;

pub struct StatisticsPanel {
    controls: Controls,
    span: Span,
    statistics: Statistics,
    reading: Option<String>,
    blank: Option<HistoryBlank>,
    no_prices: Option<String>,
    filament: Entity<BarChart>,
    hours: Entity<BarChart>,
    _following: Subscription,
}

impl StatisticsPanel {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        let statistics = Statistics::default();
        let chart = |label: &'static str, line, cx: &mut Context<Self>| {
            let nothing = statistics.filament.clone();

            cx.new(|cx| BarChart::new(label, line, nothing, cx))
        };

        let mut panel = Self {
            filament: chart("Filament", FILAMENT_LINE, cx),
            hours: chart("Hours printed", HOURS_LINE, cx),
            _following: on_news(&controls.connection, cx, Self::look_again),
            controls,
            span: Span::Month,
            statistics,
            reading: None,
            blank: None,
            no_prices: None,
        };

        panel.choose(Span::Month, cx);
        panel
    }

    pub fn look_again(&mut self, cx: &mut Context<Self>) {
        let now = since_the_epoch();
        let connection = self.controls.connection.read(cx);

        let (reading, blank, no_prices, statistics) = connection.read(|session| {
            let statistics = Statistics::of(session, self.span, now, seconds_east);
            let history = session.prints();

            (
                statistics.reading(history),
                HistoryBlank::of(session, &PrintSearch::default(), history.prints().len()),
                PriceForm::why_not(session),
                statistics,
            )
        });

        self.filament.update(cx, |chart, cx| {
            chart.show(statistics.filament.clone(), cx);
        });
        self.hours
            .update(cx, |chart, cx| chart.show(statistics.hours.clone(), cx));
        self.statistics = statistics;
        self.reading = reading;
        self.blank = blank;
        self.no_prices = no_prices;
        cx.notify();
    }

    fn choose(&mut self, span: Span, cx: &mut Context<Self>) {
        self.span = span;
        self.controls
            .connection
            .read(cx)
            .read_prints(span.reach(today()));
        self.look_again(cx);
    }

    fn numbers(&self, is_wide: bool, skin: Skin) -> AnyElement {
        let statistics = &self.statistics;
        let figures = div()
            .p(px(16.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.panel)
            .child(Figures::new(
                statistics.figures.clone(),
                if is_wide && statistics.figures.len() <= FIGURES_IN_ONE_ROW {
                    COLUMNS
                } else {
                    NARROW_COLUMNS
                },
            ));

        if statistics.is_empty {
            return stacked()
                .child(figures)
                .child(
                    div()
                        .text_color(skin.muted)
                        .child("No print ended in this time."),
                )
                .into_any_element();
        }

        let chart = |title: &'static str, chart: &Entity<BarChart>| {
            let grain = div()
                .pr(px(8.0))
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(format!("By {}", statistics.filament.grain));

            Card::new(title).tool(grain).child(chart.clone())
        };
        let ranks = |title: &'static str, ranked: &Vec<_>| {
            Card::new(title).child(Ranking::new(title, ranked.clone()))
        };
        let controls = self.controls.clone();
        let prices = Button::new("prices", PriceForm::OPEN)
            .look(Look::Bare)
            .refused(self.no_prices.clone())
            .on_press(move |window, cx| ask_for_the_prices(&controls, window, cx));
        let all_time = Card::new("Since the server counts")
            .child(Figures::new(
                statistics.all_time.clone(),
                COLUMNS_OF_ALL_TIME,
            ))
            .child(
                div()
                    .text_color(skin.muted)
                    .child(Statistics::ABOUT_ALL_TIME),
            );
        let notes = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .text_size(px(13.0))
            .text_color(skin.muted)
            .children(statistics.notes.clone());

        stacked()
            .child(figures)
            .child(side_by_side(
                is_wide,
                chart("Filament", &self.filament),
                Some(chart("Hours printed", &self.hours)),
            ))
            .child(side_by_side(
                is_wide,
                ranks("How prints ended", &statistics.endings),
                Some(ranks("Filament by material", &statistics.materials).tool(prices)),
            ))
            .child(side_by_side(
                is_wide,
                ranks("Printed most", &statistics.files),
                (!statistics.all_time.is_empty()).then_some(all_time),
            ))
            .child(notes)
            .into_any_element()
    }
}

fn stacked() -> Div {
    div().flex().flex_col().gap(px(GAP))
}

fn side_by_side(is_wide: bool, one: Card, other: Option<Card>) -> Div {
    let column = || {
        div().min_w_0().map(|column| {
            if is_wide {
                column.flex_1()
            } else {
                column.w_full()
            }
        })
    };

    div()
        .flex()
        .items_start()
        .gap(px(GAP))
        .when(!is_wide, Styled::flex_col)
        .child(column().child(one))
        .child(column().children(other))
}

impl Render for StatisticsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_wide = window.viewport_size().width >= px(TWO_COLUMNS_FROM);
        let panel = cx.entity();
        let selected = Span::ALL
            .into_iter()
            .position(|span| span == self.span)
            .unwrap_or_default();
        let spans = Choice::new(
            "span",
            "Time",
            Span::ALL.map(Span::label),
            selected,
            move |index, _, cx| panel.update(cx, |panel, cx| panel.choose(Span::ALL[index], cx)),
        )
        .segmented();
        let when = self
            .reading
            .clone()
            .unwrap_or_else(|| self.statistics.when.clone());

        let below = match &self.blank {
            Some(blank) => nothing_to_show(blank, &self.controls.connection).into_any_element(),
            None => self.numbers(is_wide, skin),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(12.0))
                    .child(spans)
                    .child(div().text_color(skin.muted).child(when)),
            )
            .child(below)
    }
}
