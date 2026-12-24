use std::time::Duration;

use super::{PastPrint, weight::Scales};
use crate::{Session, Tone, calendar::day_and_time, format, format::UNKNOWN};

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct PrintRow {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub outcome: &'static str,
    pub tone: Tone,
    pub when: String,
    pub how_long: String,
    pub length: String,
    pub weight: String,
    pub picture: Option<String>,
    pub is_under_way: bool,
    pub in_words: String,
}

impl PrintRow {
    pub const HEADINGS: [&str; 6] = [
        "Print",
        "Outcome",
        "Began",
        "Printed for",
        "Filament",
        "Weight",
    ];

    pub fn of(
        session: &Session,
        print: &PastPrint,
        pixels: u32,
        now: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Self {
        let when = day_and_time(print.began, now, session.units().clock, seconds_east);
        let name = print.name().to_owned();
        let outcome = print.outcome.words();

        if print.is_under_way() {
            return Self {
                in_words: format!("{name}. {outcome}. Began {when}"),
                how_long: UNKNOWN.to_owned(),
                length: UNKNOWN.to_owned(),
                weight: UNKNOWN.to_owned(),
                id: print.id.clone(),
                folder: print.folder().to_owned(),
                tone: print.outcome.tone(),
                is_under_way: true,
                picture: print.picture(pixels),
                name,
                outcome,
                when,
            };
        }

        let how_long = format::duration(print.printed_for);
        let length = format::length(print.filament);
        let weighed = Scales::of(session).weigh(print);
        let weight = weighed.words();

        let told_weight = weighed
            .grams()
            .map_or_else(String::new, |_| format!(", {weight}"));

        Self {
            in_words: format!(
                "{name}. {outcome}. {when}. Printed for {how_long}, {length} of \
                 filament{told_weight}"
            ),
            id: print.id.clone(),
            folder: print.folder().to_owned(),
            tone: print.outcome.tone(),
            is_under_way: false,
            picture: print.picture(pixels),
            name,
            outcome,
            when,
            how_long,
            length,
            weight,
        }
    }
}
