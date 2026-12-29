mod calibrating;
mod filament;
mod foreign;
mod heating;
mod lettered;
mod motors;
mod moving;
mod printing;
mod probing;
mod shared;
mod system;

use std::{cmp::Ordering, sync::OnceLock};

use super::{own::OwnInstruction, search::Index, units::Unit};

pub(super) const ANY_NAME: &str = "*";
const NUMBERED: [&str; 2] = ["O", "T"];
const HIGHEST_NUMBERED: u32 = 32;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    Movement,
    Heating,
    Fans,
    Extrusion,
    Macro,
    Other,
    Foreign,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Absent {
    Refused,
    Nothing,
    Value(&'static str),
    AsConfigured,
    StaysAsItIs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parameter {
    pub name: &'static str,
    pub unit: Unit,
    pub meaning: &'static str,
    pub absent: Absent,
}

impl Parameter {
    const fn or(self, value: &'static str) -> Self {
        Self {
            absent: Absent::Value(value),
            ..self
        }
    }

    const fn configured(self) -> Self {
        Self {
            absent: Absent::AsConfigured,
            ..self
        }
    }

    const fn kept(self) -> Self {
        Self {
            absent: Absent::StaysAsItIs,
            ..self
        }
    }

    pub(crate) fn is_called(&self, name: &str) -> bool {
        if let Some(start) = self.name.strip_suffix(ANY_NAME) {
            return name
                .get(..start.len())
                .is_some_and(|begin| begin.eq_ignore_ascii_case(start));
        }

        self.name.eq_ignore_ascii_case(name)
    }
}

const fn must(name: &'static str, unit: Unit, meaning: &'static str) -> Parameter {
    Parameter {
        name,
        unit,
        meaning,
        absent: Absent::Refused,
    }
}

const fn may(name: &'static str, unit: Unit, meaning: &'static str) -> Parameter {
    Parameter {
        name,
        unit,
        meaning,
        absent: Absent::Nothing,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instruction {
    pub name: &'static str,
    pub family: Family,
    pub summary: &'static str,
    pub details: &'static str,
    pub example: &'static str,
    pub needs: &'static str,
    pub or_needs: &'static str,
    pub instead: &'static str,
    pub(super) effect: &'static str,
    pub(super) words: &'static str,
    pub(crate) is_taken_as_written: bool,
    pub(crate) is_refused: bool,
    pub(crate) is_dispensable: bool,
    own_parameters: &'static [Parameter],
    shared_parameters: &'static [Parameter],
}

const fn instruction(
    name: &'static str,
    family: Family,
    summary: &'static str,
    example: &'static str,
) -> Instruction {
    Instruction {
        name,
        family,
        summary,
        details: "",
        example,
        needs: "",
        or_needs: "",
        instead: "",
        effect: "",
        words: "",
        is_taken_as_written: false,
        is_refused: false,
        is_dispensable: false,
        own_parameters: &[],
        shared_parameters: &[],
    }
}

impl Instruction {
    const fn details(self, details: &'static str) -> Self {
        Self { details, ..self }
    }

    const fn needs(self, needs: &'static str) -> Self {
        Self { needs, ..self }
    }

    const fn or_needs(self, or_needs: &'static str) -> Self {
        Self { or_needs, ..self }
    }

    const fn instead(self, instead: &'static str) -> Self {
        Self { instead, ..self }
    }

    const fn effect(self, effect: &'static str) -> Self {
        Self { effect, ..self }
    }

    const fn words(self, words: &'static str) -> Self {
        Self { words, ..self }
    }

    const fn taken_as_written(self) -> Self {
        Self {
            is_taken_as_written: true,
            ..self
        }
    }

    const fn refused(self) -> Self {
        Self {
            is_refused: true,
            ..self
        }
    }

    const fn dispensable(self) -> Self {
        Self {
            is_dispensable: true,
            ..self
        }
    }

    const fn takes(self, own_parameters: &'static [Parameter]) -> Self {
        Self {
            own_parameters,
            ..self
        }
    }

    const fn and_takes(self, shared_parameters: &'static [Parameter]) -> Self {
        Self {
            shared_parameters,
            ..self
        }
    }

    pub fn parameters(&self) -> impl Iterator<Item = &'static Parameter> + use<> {
        let own = self.own_parameters;

        let shared = self
            .shared_parameters
            .iter()
            .filter(|shared| own.iter().all(|own| own.name != shared.name));

        own.iter().chain(shared)
    }

    pub fn parameter(&self, name: &str) -> Option<&'static Parameter> {
        self.parameters()
            .find(|parameter| parameter.is_called(name))
    }

    pub fn is_taken_by_klipper(&self) -> bool {
        self.family != Family::Foreign
    }

    pub fn needed_sections(&self) -> impl Iterator<Item = &'static str> + use<> {
        [self.needs, self.or_needs]
            .into_iter()
            .filter(|section| !section.is_empty())
    }

    pub fn needs_in_words(&self) -> Option<String> {
        let mut sections = self.needed_sections().map(|section| format!("[{section}]"));

        let first = sections.next()?;

        Some(match sections.next() {
            Some(second) => format!("{first} or {second}"),
            None => first,
        })
    }

    pub(crate) fn needs_key(&self) -> Option<String> {
        if self.needs.is_empty() {
            None
        } else if self.or_needs.is_empty() {
            Some(self.needs.to_owned())
        } else {
            Some(format!("{}|{}", self.needs, self.or_needs))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry<'a> {
    Known(&'static Instruction),
    Own(&'a OwnInstruction),
}

impl<'a> Entry<'a> {
    pub fn name(&self) -> &'a str {
        match self {
            Self::Known(known) => known.name,
            Self::Own(own) => &own.name,
        }
    }

    pub fn summary(&self) -> &'a str {
        match self {
            Self::Known(known) => known.summary,
            Self::Own(own) => own.summary(),
        }
    }

    pub fn family(&self) -> Family {
        match self {
            Self::Known(known) => known.family,
            Self::Own(_) => Family::Macro,
        }
    }

    pub fn example(&self) -> String {
        match self {
            Self::Known(known) => known.example.to_owned(),
            Self::Own(own) => own.example(),
        }
    }
}

#[derive(Debug)]
pub struct Reference {
    known: Vec<&'static Instruction>,
    own: Vec<OwnInstruction>,
    index: OnceLock<Index>,
}

impl Default for Reference {
    fn default() -> Self {
        Self::new([])
    }
}

impl Reference {
    pub fn new(own: impl IntoIterator<Item = OwnInstruction>) -> Self {
        let mut known: Vec<_> = tables().into_iter().flatten().collect();
        let mut own: Vec<_> = own.into_iter().collect();

        known.sort_unstable_by(|one, other| by_name(one.name, other.name));
        own.sort_unstable_by(|one, other| by_name(&one.name, &other.name));
        own.dedup_by(|one, other| one.name.eq_ignore_ascii_case(&other.name));

        own.retain(|own| {
            search_by_name(&known, |known| known.name, &own.name)
                .is_none_or(|known| !known.is_taken_by_klipper())
        });

        Self {
            known,
            own,
            index: OnceLock::new(),
        }
    }

    pub fn instructions(&self) -> impl Iterator<Item = &'static Instruction> + '_ {
        self.known.iter().copied()
    }

    pub fn own_instructions(&self) -> &[OwnInstruction] {
        &self.own
    }

    pub fn entry(&self, name: &str) -> Option<Entry<'_>> {
        let known = self.known(name);

        if let Some(known) = known
            && known.is_taken_by_klipper()
        {
            return Some(Entry::Known(known));
        }

        search_by_name(&self.own, |own| &own.name, name)
            .map(Entry::Own)
            .or(known.map(Entry::Known))
    }

    pub fn known(&self, name: &str) -> Option<&'static Instruction> {
        search_by_name(&self.known, |known| known.name, name)
            .or_else(|| self.numbered(name))
            .or_else(|| self.with_a_part(name))
            .copied()
    }

    fn numbered(&self, name: &str) -> Option<&&'static Instruction> {
        let (letter, number) = split_off_the_number(name);

        let is_numbered = NUMBERED
            .iter()
            .any(|numbered| numbered.eq_ignore_ascii_case(letter))
            && number
                .parse::<u32>()
                .is_ok_and(|number| number <= HIGHEST_NUMBERED);

        is_numbered
            .then(|| search_by_name(&self.known, |known| known.name, letter))
            .flatten()
    }

    fn with_a_part(&self, name: &str) -> Option<&&'static Instruction> {
        let (whole, _) = name.split_once('.')?;

        search_by_name(&self.known, |known| known.name, whole)
            .filter(|known| !known.is_taken_by_klipper())
    }

    pub fn find(&self, words: &str, at_most: usize) -> Vec<Entry<'_>> {
        let index = self.index.get_or_init(|| Index::of(&self.known, &self.own));

        let named = self.entry(&words.split_whitespace().collect::<Vec<_>>().join("_"));

        let by_meaning = index
            .find(words, at_most)
            .into_iter()
            .map(|place| match place.checked_sub(self.known.len()) {
                None => Entry::Known(self.known[place]),
                Some(own) => Entry::Own(&self.own[own]),
            })
            .filter(|entry| Some(*entry) != named);

        named.into_iter().chain(by_meaning).take(at_most).collect()
    }
}

fn tables() -> [&'static [Instruction]; 10] {
    [
        &calibrating::CALIBRATING,
        &filament::FILAMENT,
        &foreign::FOREIGN,
        &heating::HEATING,
        &lettered::LETTERED,
        &motors::MOTORS,
        &moving::MOVING,
        &printing::PRINTING,
        &probing::PROBING,
        &system::SYSTEM,
    ]
}

fn search_by_name<'t, T>(
    table: &'t [T],
    name_of: impl Fn(&T) -> &str,
    name: &str,
) -> Option<&'t T> {
    table
        .binary_search_by(|entry| by_name(name_of(entry), name))
        .ok()
        .map(|place| &table[place])
}

fn by_name(one: &str, other: &str) -> Ordering {
    let (one_letters, one_number) = split_off_the_number(one);
    let (other_letters, other_number) = split_off_the_number(other);

    let upper = |text: &str, at: usize| text.as_bytes()[at].to_ascii_uppercase();
    let shared = one_letters.len().min(other_letters.len());

    (0..shared)
        .map(|at| upper(one_letters, at).cmp(&upper(other_letters, at)))
        .find(|order| order.is_ne())
        .unwrap_or_else(|| one_letters.len().cmp(&other_letters.len()))
        .then_with(|| one_number.len().cmp(&other_number.len()))
        .then_with(|| one_number.cmp(other_number))
}

fn split_off_the_number(name: &str) -> (&str, &str) {
    let letters = name
        .bytes()
        .take_while(|byte| !byte.is_ascii_digit())
        .count();

    name.split_at(letters)
}
