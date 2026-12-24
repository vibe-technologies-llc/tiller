use std::{cmp::Reverse, collections::BTreeMap, time::Duration};

use super::{
    Outcome, PastPrint, PrintHistory,
    cost::{CostSum, Till},
    weight::{Scales, Weight},
};
use crate::{
    Day, FirstDay, Session, Span, Tone,
    bars::{BarSeries, Column, Unit},
    calendar::{Grain, between},
    format,
};

const AFTER_THE_GLANCE: usize = 5;
const RANKED: usize = 5;
const MATERIALS: usize = 6;
const UNKNOWN_MATERIAL: &str = "Not told by the slicer";
const OTHER_MATERIALS: &str = "Others";
const DAYS_SHOWN_ONE_BY_ONE: i64 = 31;
const DAYS_SHOWN_BY_THE_WEEK: i64 = 190;
const DAYS_SHOWN_BY_THE_MONTH: i64 = 1_860;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Statistics {
    pub when: String,
    pub figures: Vec<Figure>,
    pub endings: Vec<Ranked>,
    pub files: Vec<Ranked>,
    pub materials: Vec<Ranked>,
    pub filament: BarSeries,
    pub hours: BarSeries,
    pub notes: Vec<String>,
    pub all_time: Vec<Figure>,
    pub is_whole: bool,
    pub is_empty: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Figure {
    pub label: &'static str,
    pub value: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ranked {
    pub name: String,
    pub value: String,
    pub note: String,
    pub share: f64,
    pub tone: Option<Tone>,
}

#[derive(Default)]
struct Sums {
    prints: usize,
    finished: usize,
    printed_for: Duration,
    filament: f64,
    grams: f64,
    unweighed: usize,
    worked_out: usize,
    cost: CostSum,
}

#[derive(Default)]
struct Pile {
    prints: usize,
    printed_for: Duration,
    filament: f64,
    grams: Option<f64>,
    cost: CostSum,
}

impl Statistics {
    pub const AT_A_GLANCE: &str = "In this time";
    pub const NONE_ENDED: &str = "No print ended in this time.";
    pub const FILAMENT: &str = "Filament";
    pub const HOURS: &str = "Hours printed";
    pub const ENDINGS: &str = "How prints ended";
    pub const MATERIALS: &str = "Filament by material";
    pub const FILES: &str = "Printed most";
    pub const ALL_TIME: &str = "Since the server counts";
    pub const ABOUT_ALL_TIME: &str = "Counted by the server itself, so prints whose entry was \
                                      deleted are in it. Everything above comes from the entries.";

    pub fn of(
        session: &Session,
        span: Span,
        now: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Self {
        let history = session.prints();
        let scales = Scales::of(session);
        let till = Till::of(session);
        let today = Day::of(now, &seconds_east);

        let inside: Vec<_> = history
            .prints()
            .iter()
            .map(|print| (Day::of(print.began, &seconds_east), print))
            .filter(|(day, _)| span.has(*day, today))
            .collect();
        let ended: Vec<_> = inside
            .iter()
            .filter(|(_, print)| !print.is_under_way())
            .map(|(day, print)| (*day, print.as_ref()))
            .collect();

        let sums = Sums::of(&ended, scales, till);
        let first = span
            .first_day(today)
            .or_else(|| ended.iter().map(|(day, _)| *day).min())
            .unwrap_or(today);
        let columns = Columns::over(first, today, session.units().week);
        let (filament, hours) = columns.fill(&ended, today);

        Self {
            when: between(first, today, today),
            figures: figures(&sums, &ended, till),
            endings: endings(&ended),
            files: files(&ended),
            materials: materials(&ended, scales, till),
            filament,
            hours,
            notes: notes(&sums, inside.len() - ended.len(), till),
            all_time: all_time(history),
            is_whole: history.reaches(span.reach(today)),
            is_empty: ended.is_empty(),
        }
    }

    pub fn reading(&self, history: &PrintHistory) -> Option<String> {
        (!self.is_whole && history.problem().is_none()).then(|| {
            format!(
                "Still reading, {} so far",
                format::counted(history.prints().len(), "print")
            )
        })
    }
}

impl Sums {
    fn of(ended: &[(Day, &PastPrint)], scales: Scales, till: Option<Till>) -> Self {
        let mut sums = Self::default();

        for (_, print) in ended {
            let weight = scales.weigh(print);

            sums.prints += 1;
            sums.finished += usize::from(print.outcome == Outcome::Finished);
            sums.printed_for += print.printed_for;
            sums.filament += print.filament;
            sums.grams += weight.grams().unwrap_or_default();
            sums.unweighed += usize::from(weight == Weight::Unknown);
            sums.worked_out += usize::from(matches!(weight, Weight::WorkedOut(_)));

            if let Some(till) = till {
                sums.cost.add(till.cost(print));
            }
        }

        sums
    }
}

impl Pile {
    fn take(&mut self, print: &PastPrint, scales: Scales) {
        self.prints += 1;
        self.printed_for += print.printed_for;
        self.filament += print.filament;

        if let Some(grams) = scales.weigh(print).grams() {
            *self.grams.get_or_insert_default() += grams;
        }
    }

    fn join(&mut self, other: Self) {
        self.prints += other.prints;
        self.printed_for += other.printed_for;
        self.filament += other.filament;

        if let Some(grams) = other.grams {
            *self.grams.get_or_insert_default() += grams;
        }

        self.cost.join(other.cost);
    }

    fn words(&self, till: Option<Till>) -> String {
        let cost = till
            .map(|till| self.cost.total().words(till.currency()))
            .filter(|cost| cost != format::UNKNOWN);

        [
            self.grams.map(format::weight),
            cost,
            Some(format::counted(self.prints, "print")),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
    }
}

fn figures(sums: &Sums, ended: &[(Day, &PastPrint)], till: Option<Till>) -> Vec<Figure> {
    let longest = ended
        .iter()
        .map(|(_, print)| print)
        .max_by_key(|print| print.printed_for);
    let average = u32::try_from(sums.prints)
        .ok()
        .and_then(|prints| sums.printed_for.checked_div(prints));

    let weight = Weight::BySlicer(sums.grams);
    let weighed = sums.prints - sums.unweighed;
    let not_known = || format::UNKNOWN.to_owned();
    let cost = till.map(|till| {
        figure(
            "Cost",
            sums.cost.total().words(till.currency()),
            if sums.cost.whole == sums.prints {
                "At today's prices".to_owned()
            } else {
                format!(
                    "At least: {} of {} are priced",
                    sums.cost.whole,
                    format::counted(sums.prints, "print")
                )
            },
        )
    });

    let mut figures = vec![
        figure("Prints", sums.prints.to_string(), String::new()),
        figure(
            "Hours printed",
            format::hours(sums.printed_for),
            String::new(),
        ),
        figure(
            "Filament",
            format::total_length(sums.filament),
            String::new(),
        ),
        figure(
            "Weight",
            if weighed == 0 && sums.prints > 0 {
                not_known()
            } else {
                weight.words()
            },
            if sums.unweighed == 0 {
                String::new()
            } else {
                format!("Of {weighed} of {}", format::counted(sums.prints, "print"))
            },
        ),
        figure(
            "Finished",
            if sums.prints == 0 {
                not_known()
            } else {
                format::whole_progress(share(sums.finished, sums.prints))
            },
            if sums.prints == 0 {
                String::new()
            } else {
                format!("{} of {}", sums.finished, sums.prints)
            },
        ),
        figure(
            "Longest print",
            longest.map_or_else(not_known, |print| format::duration(print.printed_for)),
            longest.map_or_else(String::new, |print| print.name().to_owned()),
        ),
        figure(
            "Average print",
            average.map_or_else(not_known, format::duration),
            String::new(),
        ),
    ];

    figures.splice(AFTER_THE_GLANCE..AFTER_THE_GLANCE, cost);
    figures
}

fn figure(label: &'static str, value: String, note: String) -> Figure {
    Figure { label, value, note }
}

fn endings(ended: &[(Day, &PastPrint)]) -> Vec<Ranked> {
    Outcome::ALL_ENDED
        .into_iter()
        .filter_map(|outcome| {
            let count = ended
                .iter()
                .filter(|(_, print)| print.outcome == outcome)
                .count();

            (count > 0).then(|| Ranked {
                name: outcome.words().to_owned(),
                value: count.to_string(),
                note: outcome.why().to_owned(),
                share: share(count, ended.len()),
                tone: Some(outcome.tone()),
            })
        })
        .collect()
}

fn files(ended: &[(Day, &PastPrint)]) -> Vec<Ranked> {
    let mut piles: BTreeMap<&str, Pile> = BTreeMap::new();

    for (_, print) in ended {
        piles
            .entry(&print.file)
            .or_default()
            .take(print, Scales::default());
    }

    let mut ranked: Vec<_> = piles.into_iter().collect();

    ranked.sort_by_key(|(_, pile)| Reverse((pile.prints, pile.printed_for)));

    let most = ranked.first().map_or(1, |(_, pile)| pile.prints);

    ranked
        .into_iter()
        .take(RANKED)
        .map(|(file, pile)| Ranked {
            name: file.to_owned(),
            value: format!("{} ×", pile.prints),
            note: format!(
                "{}, {} of filament",
                format::hours(pile.printed_for),
                format::total_length(pile.filament)
            ),
            share: share(pile.prints, most),
            tone: None,
        })
        .collect()
}

fn materials(ended: &[(Day, &PastPrint)], scales: Scales, till: Option<Till>) -> Vec<Ranked> {
    let mut piles: BTreeMap<String, Pile> = BTreeMap::new();

    for (_, print) in ended {
        let name = print
            .material()
            .unwrap_or_else(|| UNKNOWN_MATERIAL.to_owned());

        let pile = piles.entry(name).or_default();

        pile.take(print, scales);

        if let Some(till) = till {
            pile.cost.add(till.cost(print));
        }
    }

    let mut ranked: Vec<_> = piles.into_iter().collect();

    ranked.sort_by(|(_, one), (_, other)| other.filament.total_cmp(&one.filament));

    if ranked.len() > MATERIALS {
        let mut others = Pile::default();

        for (_, pile) in ranked.drain(MATERIALS - 1..) {
            others.join(pile);
        }

        ranked.push((OTHER_MATERIALS.to_owned(), others));
    }

    let whole: f64 = ranked.iter().map(|(_, pile)| pile.filament).sum();

    ranked
        .into_iter()
        .map(|(name, pile)| Ranked {
            name,
            value: format::total_length(pile.filament),
            note: pile.words(till),
            share: if whole > 0.0 {
                pile.filament / whole
            } else {
                0.0
            },
            tone: None,
        })
        .collect()
}

fn notes(sums: &Sums, under_way: usize, till: Option<Till>) -> Vec<String> {
    let mut notes = vec![
        "A print counts on the day it began, with what it really used, also when it was cancelled."
            .to_owned(),
    ];

    if sums.worked_out > 0 {
        notes.push(format!(
            "The weight of {} is worked out from the length and the usual density of the material.",
            format::counted(sums.worked_out, "print")
        ));
    }

    if sums.unweighed > 0 {
        notes.push(format!(
            "The weight of {} is left out: the slicer told neither weight nor material.",
            format::counted(sums.unweighed, "print")
        ));
    }

    if till.is_some() {
        notes.extend(notes_on_the_cost(&sums.cost));
    }

    if under_way > 0 {
        notes.push("The print under way counts once it has ended.".to_owned());
    }

    notes
}

fn notes_on_the_cost(cost: &CostSum) -> impl Iterator<Item = String> {
    let without_a_price = cost
        .without_a_price
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");

    let at_todays = Some(
        "The cost is what the filament used costs at the prices of today, also for a print long \
         past."
            .to_owned(),
    );
    let lacking = (!without_a_price.is_empty())
        .then(|| format!("Left out of the cost, for want of a price: {without_a_price}."));
    let untold = (cost.told_too_little > 0).then(|| {
        format!(
            "The cost of {} is left out: the slicer told no weight or no material.",
            format::counted(cost.told_too_little, "print")
        )
    });
    let unshared = (cost.unknown_shares > 0).then(|| {
        format!(
            "How much of each material {} used is not known, so the cheapest of them counts.",
            format::counted(cost.unknown_shares, "print")
        )
    });

    [at_todays, lacking, untold, unshared].into_iter().flatten()
}

fn all_time(history: &PrintHistory) -> Vec<Figure> {
    let Some(totals) = history.totals() else {
        return Vec::new();
    };
    let span = |seconds| Duration::try_from_secs_f64(seconds).unwrap_or_default();

    vec![
        figure("Prints", totals.total_jobs.to_string(), String::new()),
        figure(
            "Hours printed",
            format::hours(span(totals.total_print_time)),
            String::new(),
        ),
        figure(
            "With heating and pauses",
            format::hours(span(totals.total_time)),
            String::new(),
        ),
        figure(
            "Filament",
            format::total_length(totals.total_filament_used),
            String::new(),
        ),
        figure(
            "Longest print",
            format::duration(span(totals.longest_print)),
            String::new(),
        ),
    ]
}

struct Columns {
    grain: Grain,
    starts: Vec<Day>,
}

impl Columns {
    fn over(first: Day, today: Day, week: FirstDay) -> Self {
        let first = first.min(today);
        let days = today.since(first) + 1;
        let grain = if days <= DAYS_SHOWN_ONE_BY_ONE {
            Grain::Day
        } else if days <= DAYS_SHOWN_BY_THE_WEEK {
            Grain::Week
        } else if days <= DAYS_SHOWN_BY_THE_MONTH {
            Grain::Month
        } else {
            Grain::Year
        };

        Self {
            grain,
            starts: std::iter::successors(Some(grain.start_of(first, week)), |start| {
                Some(grain.after(*start))
            })
            .take_while(|start| *start <= today)
            .collect(),
        }
    }

    fn fill(&self, ended: &[(Day, &PastPrint)], today: Day) -> (BarSeries, BarSeries) {
        let mut piles: Vec<_> = self.starts.iter().map(|_| Pile::default()).collect();

        let last = piles.len().saturating_sub(1);

        for (day, print) in ended {
            let after = self.starts.partition_point(|start| start <= day);

            piles[after.saturating_sub(1).min(last)].take(print, Scales::default());
        }

        let series = |unit, value: fn(&Pile) -> f64, shown: fn(&Pile) -> String| BarSeries {
            unit,
            grain: match self.grain {
                Grain::Day => "day",
                Grain::Week => "week",
                Grain::Month => "month",
                Grain::Year => "year",
            },
            columns: self
                .starts
                .iter()
                .zip(&piles)
                .map(|(start, pile)| Column {
                    name: self.grain.short_name(*start),
                    when: self.grain.whole_name(*start, today),
                    value: value(pile),
                    shown: shown(pile),
                    note: format::counted(pile.prints, "print"),
                })
                .collect(),
        };

        (
            series(
                Unit::Metres,
                |pile| pile.filament / 1000.0,
                |pile| format::total_length(pile.filament),
            ),
            series(
                Unit::Hours,
                |pile| pile.printed_for.as_secs_f64() / 3600.0,
                |pile| format::hours(pile.printed_for),
            ),
        )
    }
}

#[allow(clippy::cast_precision_loss)]
fn share(part: usize, whole: usize) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 / whole as f64
    }
}
