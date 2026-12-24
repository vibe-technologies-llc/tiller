use serde_json::Value;
use tiller_theme::Colour;

use super::colour::{Dye, dyes};
use crate::format;

const COMBINING: std::ops::RangeInclusive<char> = '\u{300}'..='\u{36f}';

const ACCENTED: [(&str, &str); 24] = [
    ("àáâãäåāăą", "a"),
    ("çćĉċč", "c"),
    ("ďđ", "d"),
    ("èéêëēĕėęě", "e"),
    ("ĝğġģ", "g"),
    ("ĥħ", "h"),
    ("ìíîïĩīĭįı", "i"),
    ("ĵ", "j"),
    ("ķ", "k"),
    ("ĺļľŀł", "l"),
    ("ñńņň", "n"),
    ("òóôõöøōŏő", "o"),
    ("ŕŗř", "r"),
    ("śŝşšș", "s"),
    ("ţťŧț", "t"),
    ("ùúûüũūŭůűų", "u"),
    ("ŵ", "w"),
    ("ýÿŷ", "y"),
    ("źżž", "z"),
    ("ß", "ss"),
    ("æ", "ae"),
    ("œ", "oe"),
    ("þ", "th"),
    ("ð", "d"),
];

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Spool {
    pub id: i64,
    vendor: Option<String>,
    name: Option<String>,
    material: Option<String>,
    location: Option<String>,
    dyes: Vec<Dye>,
    remaining: Option<f64>,
    initial: Option<f64>,
    pub is_archived: bool,
    searched: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownSpool {
    pub id: i64,
    pub number: String,
    pub title: String,
    pub material: Option<String>,
    pub location: Option<String>,
    pub colours: Vec<Colour>,
    pub colour_words: Option<String>,
    pub left: Option<String>,
    pub share: Option<f64>,
}

impl ShownSpool {
    pub fn about(&self) -> String {
        [
            Some(self.number.as_str()),
            self.material.as_deref(),
            self.colour_words.as_deref(),
            self.location.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
    }
}

impl Spool {
    pub fn read(told: &Value) -> Option<Self> {
        let id = told.get("id")?.as_i64()?;
        let filament = &told["filament"];
        let word = |value: &Value| {
            value
                .as_str()
                .map(str::trim)
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
        };
        let weight = |value: &Value| {
            value
                .as_f64()
                .filter(|grams| grams.is_finite())
                .map(|grams| grams.max(0.0))
        };

        let mut spool = Self {
            id,
            vendor: word(&filament["vendor"]["name"]),
            name: word(&filament["name"]),
            material: word(&filament["material"]),
            location: word(&told["location"]),
            dyes: dyes(
                filament["color_hex"].as_str(),
                filament["multi_color_hexes"].as_str(),
            ),
            remaining: weight(&told["remaining_weight"]),
            initial: weight(&told["initial_weight"]).or_else(|| weight(&filament["weight"])),
            is_archived: told["archived"].as_bool().unwrap_or_default(),
            searched: String::new(),
        };

        spool.searched = spool.words_to_search();

        Some(spool)
    }

    fn words_to_search(&self) -> String {
        let number = format!("#{}", self.id);
        let colours = self.dyes.iter().map(|dye| dye.name);

        let words: Vec<_> = [&self.vendor, &self.name, &self.material, &self.location]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .chain([number.as_str()])
            .chain(colours)
            .collect();

        plain(&words.join("\n"))
    }

    pub fn has(&self, wanted: &[String]) -> bool {
        wanted
            .iter()
            .all(|word| self.searched.contains(word.as_str()))
    }

    pub fn shown(&self) -> ShownSpool {
        let number = format!("#{}", self.id);
        let title: Vec<_> = [&self.vendor, &self.name]
            .into_iter()
            .flatten()
            .map(String::as_str)
            .collect();
        let mut names: Vec<_> = self.dyes.iter().map(|dye| dye.name).collect();

        names.dedup();

        ShownSpool {
            id: self.id,
            title: if title.is_empty() {
                format!("Spool {number}")
            } else {
                title.join(" ")
            },
            number,
            material: self.material.clone(),
            location: self.location.clone(),
            colours: self.dyes.iter().map(|dye| dye.colour).collect(),
            colour_words: (!names.is_empty()).then(|| names.join(" and ")),
            left: self
                .remaining
                .map(|grams| format!("{} left", format::weight(grams))),
            share: self
                .remaining
                .zip(self.initial.filter(|initial| *initial > 0.0))
                .map(|(left, initial)| (left / initial).clamp(0.0, 1.0)),
        }
    }
}

pub(super) fn plain(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());

    for letter in text.to_lowercase().chars() {
        if COMBINING.contains(&letter) {
            continue;
        }

        match ACCENTED.iter().find(|(from, _)| from.contains(letter)) {
            Some((_, to)) => plain.push_str(to),
            None => plain.push(letter),
        }
    }

    plain
}
