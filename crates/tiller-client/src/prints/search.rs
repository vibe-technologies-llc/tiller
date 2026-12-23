use std::{cmp::Reverse, sync::Arc, time::Duration};

use super::{Ending, PastPrint, PrintHistory, Reach};
use crate::{Day, Span, format};

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub enum PrintOrder {
    #[default]
    Newest,
    Oldest,
    Longest,
    MostFilament,
    Name,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrintSearch {
    pub text: String,
    pub ending: Option<Ending>,
    pub span: Span,
    pub order: PrintOrder,
}

#[derive(Clone, Debug, Default)]
pub struct FoundPrints {
    pub prints: Arc<Vec<Arc<PastPrint>>>,
    pub words: String,
}

impl PrintOrder {
    pub const ALL: [Self; 5] = [
        Self::Newest,
        Self::Oldest,
        Self::Longest,
        Self::MostFilament,
        Self::Name,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Newest => "Newest first",
            Self::Oldest => "Oldest first",
            Self::Longest => "Longest first",
            Self::MostFilament => "Most filament first",
            Self::Name => "By name",
        }
    }
}

impl PartialEq for FoundPrints {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.prints, &other.prints) && self.words == other.words
    }
}

impl PrintSearch {
    pub const ENDINGS: [Option<Ending>; 4] = [
        None,
        Some(Ending::Finished),
        Some(Ending::Cancelled),
        Some(Ending::Failed),
    ];

    pub fn ending_label(ending: Option<Ending>) -> &'static str {
        ending.map_or("Any outcome", Ending::label)
    }

    pub fn is_narrowed(&self) -> bool {
        !self.text.trim().is_empty() || self.ending.is_some() || self.span != Span::All
    }

    pub fn reach(&self, rows: usize, today: Day) -> Reach {
        let needs_all_of_the_span = self.is_narrowed() || self.order != PrintOrder::Newest;

        if needs_all_of_the_span {
            self.span.reach(today)
        } else {
            Reach::newest(rows)
        }
    }

    pub fn find(
        &self,
        history: &PrintHistory,
        now: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> FoundPrints {
        let today = Day::of(now, &seconds_east);
        let wanted: Vec<_> = self
            .text
            .to_lowercase()
            .split_whitespace()
            .map(str::to_owned)
            .collect();

        let mut prints: Vec<_> = history
            .prints()
            .iter()
            .filter(|print| {
                (self.ending.is_none() || print.outcome.ending() == self.ending)
                    && print.has(&wanted)
                    && self.span.has(Day::of(print.began, &seconds_east), today)
            })
            .cloned()
            .collect();

        self.sort(&mut prints);

        FoundPrints {
            words: self.words(prints.len(), history, today),
            prints: Arc::new(prints),
        }
    }

    fn sort(&self, prints: &mut [Arc<PastPrint>]) {
        match self.order {
            PrintOrder::Newest => {}
            PrintOrder::Oldest => prints.reverse(),
            PrintOrder::Longest => prints.sort_by_key(|print| Reverse(print.printed_for)),
            PrintOrder::Name => prints.sort_by_cached_key(|print| print.name().to_lowercase()),

            PrintOrder::MostFilament => {
                prints.sort_by(|one, other| other.filament.total_cmp(&one.filament));
            }
        }
    }

    fn words(&self, found: usize, history: &PrintHistory, today: Day) -> String {
        let read = history.prints().len();
        let is_all_there = history.reaches(self.reach(usize::MAX, today));

        match (self.is_narrowed(), is_all_there) {
            (_, false) if self.order != PrintOrder::Newest || self.is_narrowed() => {
                format!("{} so far, still reading", format::counted(found, "print"))
            }

            (false, false) => format!("The newest {}", format::counted(read, "print")),

            (true, _) if history.is_whole() => {
                format!("{found} of {}", format::counted(read, "print"))
            }

            _ => format::counted(found, "print"),
        }
    }
}
