use leptos::prelude::*;
use tiller_client::{
    BarSeries, Day, Figure, HistoryBlank, PriceForm, PrintSearch, Ranked, Span, Statistics,
};

use super::{HistoryView, NothingToShow, follow_the_news, now_and_east, prices::PricesButton};
use crate::{
    link::{Link, expect_link},
    parts::{bar_chart::BarChart, card::Card, choice::Choice, figures::Figures, ranking::Ranking},
};

const FILAMENT_LINE: usize = 0;
const HOURS_LINE: usize = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub statistics: Statistics,
    pub reading: Option<String>,
    blank: Option<HistoryBlank>,
    no_prices: Option<String>,
}

pub fn follow_the_statistics(link: Link, span: Signal<Span>, today: Signal<Day>) -> Memo<Shown> {
    let news = follow_the_news(link);

    Memo::new(move |_| {
        let (now, east) = now_and_east();

        news.get();
        today.track();
        link.read(|session| {
            let statistics = Statistics::of(session, span.get(), now, east);
            let history = session.prints();

            Shown {
                reading: statistics.reading(history),
                blank: HistoryBlank::of(session, &PrintSearch::default(), history.prints().len()),
                no_prices: PriceForm::why_not(session),
                statistics,
            }
        })
    })
}

#[component]
pub fn StatisticsPanel(today: Memo<Day>) -> impl IntoView {
    let link = expect_link();
    let span = expect_context::<HistoryView>().span;

    Effect::new(move |_| link.read_prints(span.get().reach(today.get())));

    let shown = follow_the_statistics(link, span.into(), today.into());
    let blank = Memo::new(move |_| shown.read().blank.clone());
    let names = Span::ALL.map(|span| span.label().to_owned()).to_vec();
    let selected = Signal::derive(move || {
        Span::ALL
            .into_iter()
            .position(|known| known == span.get())
            .unwrap_or_default()
    });
    let when = move || {
        let shown = shown.read();

        match &shown.reading {
            Some(reading) => reading.clone(),
            None => shown.statistics.when.clone(),
        }
    };

    let inside = move || match blank.get() {
        Some(blank) => view! { <NothingToShow blank /> }.into_any(),
        None => view! { <Numbers shown /> }.into_any(),
    };

    view! {
        <div class="filters">
            <Choice
                label="Time"
                names
                chosen=selected
                on_choose=move |index: usize| span.set(Span::ALL[index])
                is_segmented=true
            />
            <p class="quiet figures" role="status">
                {when}
            </p>
        </div>
        {inside}
    }
}

#[component]
fn Numbers(shown: Memo<Shown>) -> impl IntoView {
    let figures = part(shown, |statistics| statistics.figures.clone());
    let filament = part(shown, |statistics| statistics.filament.clone());
    let hours = part(shown, |statistics| statistics.hours.clone());
    let endings = part(shown, |statistics| statistics.endings.clone());
    let files = part(shown, |statistics| statistics.files.clone());
    let materials = part(shown, |statistics| statistics.materials.clone());
    let notes = part(shown, |statistics| statistics.notes.clone());
    let all_time = part(shown, |statistics| statistics.all_time.clone());
    let no_prices = Memo::new(move |_| shown.read().no_prices.clone());
    let is_empty = part(shown, |statistics| statistics.is_empty);

    view! {
        <section class="card glance" aria-label=Statistics::AT_A_GLANCE>
            <Figures figures />
        </section>
        <Show
            when=move || !is_empty.get()
            fallback=|| view! { <p class="quiet">{Statistics::NONE_ENDED}</p> }
        >
            <div class="statistics">
                <Chart title=Statistics::FILAMENT series=filament line=FILAMENT_LINE />
                <Chart title=Statistics::HOURS series=hours line=HOURS_LINE />
                <Ranks title=Statistics::ENDINGS ranked=endings />
                <Ranks
                    title=Statistics::MATERIALS
                    ranked=materials
                    tools=move || view! { <PricesButton refused=no_prices /> }
                />
                <Ranks title=Statistics::FILES ranked=files />
                <AllTime figures=all_time />
            </div>
            <ul class="notes">
                {move || notes.get().into_iter().map(|note| view! { <li>{note}</li> }).collect_view()}
            </ul>
        </Show>
    }
}

fn part<T>(shown: Memo<Shown>, look: fn(&Statistics) -> T) -> Memo<T>
where
    T: PartialEq + Send + Sync + 'static,
{
    Memo::new(move |_| look(&shown.read().statistics))
}

#[component]
fn Chart(title: &'static str, series: Memo<BarSeries>, line: usize) -> impl IntoView {
    let grain = move || format!("By {}", series.read().grain);

    view! {
        <Card title tools=move || view! { <span class="card-note">{grain}</span> }>
            <BarChart label=title series line />
        </Card>
    }
}

#[component]
fn Ranks(
    title: &'static str,
    ranked: Memo<Vec<Ranked>>,
    #[prop(optional, into)] tools: ViewFnOnce,
) -> impl IntoView {
    view! {
        <Card title tools>
            <Ranking label=title ranked />
        </Card>
    }
}

#[component]
fn AllTime(figures: Memo<Vec<Figure>>) -> impl IntoView {
    view! {
        <Show when=move || !figures.read().is_empty()>
            <Card title=Statistics::ALL_TIME>
                <Figures figures />
                <p class="quiet">{Statistics::ABOUT_ALL_TIME}</p>
            </Card>
        </Show>
    }
}
