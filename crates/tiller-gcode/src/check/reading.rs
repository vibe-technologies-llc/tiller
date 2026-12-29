use std::{borrow::Cow, collections::HashMap, ops::Range};

use super::{
    finding::{Certainty, Fix},
    given::Given,
    limits::Limits,
    notes::Notes,
    printer::Printer,
    problem::Problem,
};
use crate::language::{
    Absent, Edit, Entry, Instruction, Reference,
    colouring::{Meaning, meaning_of_value},
    search,
    syntax::{Fault, Form, Word},
    units,
};

const MOST_REMEMBERED: usize = 256;
const SHORTEST_GUESSED: usize = 4;
const SHORT: usize = 6;
const TYPOS_IN_A_SHORT_ONE: usize = 1;
const TYPOS_IN_A_LONG_ONE: usize = 2;
const LONGEST_SHOWN: usize = 40;

const TAKES_ANYTHING: [&str; 1] = ["EXCLUDE_OBJECT_DEFINE"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    Known(&'static Instruction),
    KnownButReplaced(&'static Instruction),
    Macro,
    AnythingAtAll,
    Nothing,
}

#[derive(Debug)]
pub struct Reader<'a> {
    reference: &'a Reference,
    printer: &'a Printer,
    guesses: HashMap<String, Option<String>>,
    latest: Option<(String, &'static Instruction)>,
}

impl<'a> Reader<'a> {
    pub fn new(reference: &'a Reference, printer: &'a Printer) -> Self {
        Self {
            reference,
            printer,
            guesses: HashMap::new(),
            latest: None,
        }
    }

    pub fn statement(&mut self, given: &Given<'_>, notes: &mut Notes) -> Effect {
        match given.form() {
            Form::Nothing => return Effect::Nothing,
            Form::Templated => return Effect::AnythingAtAll,
            Form::Unreadable => return unreadable(given, notes),
            Form::Lettered | Form::Spelled | Form::WithText => {}
        }

        if let Some((_, known)) = self.latest.as_ref().filter(|(name, _)| *name == given.name) {
            return known_and_there(given, known, notes);
        }

        let entry = self.reference.entry_of(given.line, given.statement);

        if self.printer.has_macro(&given.name) {
            read_words(given, None, notes);

            return match entry {
                Some(Entry::Known(known)) if known.is_taken_by_klipper() => {
                    Effect::KnownButReplaced(known)
                }

                _ => Effect::Macro,
            };
        }

        match entry {
            Some(Entry::Known(known)) if known.is_taken_by_klipper() => {
                self.known(given, known, notes)
            }

            Some(Entry::Own(_)) => {
                read_words(given, None, notes);
                Effect::Macro
            }

            _ if self.printer.knows(&given.name) => {
                read_words(given, None, notes);
                Effect::AnythingAtAll
            }

            Some(Entry::Known(foreign)) => self.foreign(given, foreign, notes),
            None => self.unknown(given, notes),
        }
    }

    fn known(
        &mut self,
        given: &Given<'_>,
        known: &'static Instruction,
        notes: &mut Notes,
    ) -> Effect {
        if let Some(section) = self.missing_section(given, known) {
            if !is_passed_over_quietly(given) {
                notes.add(
                    Problem::MissingSection {
                        name: known.name.to_owned(),
                        section,
                    },
                    Certainty::Certain,
                    given.statement.name.clone(),
                );
            }

            return Effect::Nothing;
        }

        self.latest = Some((given.name.clone().into_owned(), known));

        known_and_there(given, known, notes)
    }

    fn missing_section(&self, given: &Given<'_>, known: &'static Instruction) -> Option<String> {
        if self.printer.surely_lacks(&given.name)
            && let Some(section) = known.needs_key()
        {
            return Some(section);
        }

        let limits = self.printer.limits()?;

        if known
            .needed_sections()
            .any(|section| matches!(section, "cartographer" | "scanner"))
        {
            let is_there = known
                .needed_sections()
                .any(|section| limits.has_section(section));

            return (!is_there).then(|| known.needs_key().unwrap_or_default());
        }

        let section = section_that_must_be_there(known.name)?;

        let is_there = if section == "force_move" {
            limits.can_force_moves
        } else {
            limits.has_section(section)
        };

        (!is_there).then(|| section.to_owned())
    }

    fn foreign(
        &self,
        given: &Given<'_>,
        foreign: &'static Instruction,
        notes: &mut Notes,
    ) -> Effect {
        let name = given.name.clone().into_owned();
        let range = given.statement.name.clone();
        let instead = foreign.instead.to_owned();

        if foreign.is_refused {
            notes.add(
                Problem::RefusedInstruction { name, instead },
                Certainty::Certain,
                range,
            );

            return Effect::Nothing;
        }

        let may_be_a_macro = self.printer.may_know(&name);

        if !foreign.is_dispensable && name != "T0" {
            let certainty = if may_be_a_macro {
                Certainty::Possible
            } else {
                Certainty::Certain
            };

            notes.add(
                Problem::OtherPrintersInstruction { name, instead },
                certainty,
                range,
            );
        }

        if may_be_a_macro {
            Effect::AnythingAtAll
        } else {
            Effect::Nothing
        }
    }

    fn unknown(&mut self, given: &Given<'_>, notes: &mut Notes) -> Effect {
        let range = given.statement.name.clone();
        let name = given.name.clone().into_owned();
        let meant = self.reference.without_leading_zeros(&name);

        if let Some(meant) = meant
            && self
                .reference
                .known(meant)
                .is_some_and(Instruction::is_taken_by_klipper)
        {
            notes.add_with(
                Problem::MisnumberedInstruction {
                    name,
                    meant: meant.to_owned(),
                },
                Certainty::Certain,
                range.clone(),
                Some(written_as(range, meant.to_owned())),
            );

            return Effect::Nothing;
        }

        let nearest = self.nearest_instruction(&name);

        let is_surely_unknown = self.printer.surely_lacks(&name);
        let is_worth_telling =
            nearest.is_some() || self.printer.is_known() || given.form() != Form::Spelled;

        if is_worth_telling || is_surely_unknown {
            let certainty = if is_surely_unknown {
                Certainty::Certain
            } else {
                Certainty::Possible
            };

            notes.add_with(
                Problem::UnknownInstruction {
                    name,
                    nearest: nearest.clone(),
                },
                certainty,
                range.clone(),
                nearest.map(|nearest| written_as(range, nearest)),
            );
        }

        if is_surely_unknown {
            Effect::Nothing
        } else {
            read_words(given, None, notes);
            Effect::AnythingAtAll
        }
    }

    fn nearest_instruction(&mut self, name: &str) -> Option<String> {
        if let Some(known) = self.guesses.get(name) {
            return known.clone();
        }

        if self.guesses.len() >= MOST_REMEMBERED {
            return None;
        }

        let known = self
            .reference
            .instructions()
            .filter(|known| known.is_taken_by_klipper())
            .map(|known| known.name)
            .filter(|name| form_is_spelled(name));

        let own = self
            .reference
            .own_instructions()
            .iter()
            .map(|own| own.name.as_str());

        let nearest = form_is_spelled(name)
            .then(|| nearest_of(name, known.chain(own).chain(self.printer.names())))
            .flatten()
            .map(|nearest| nearest.to_uppercase());

        self.guesses.insert(name.to_owned(), nearest.clone());

        nearest
    }
}

fn known_and_there(given: &Given<'_>, known: &'static Instruction, notes: &mut Notes) -> Effect {
    read_words(given, Some(known), notes);
    read_parameters(given, known, notes);

    Effect::Known(known)
}

fn form_is_spelled(name: &str) -> bool {
    !name.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
}

fn section_that_must_be_there(name: &str) -> Option<&'static str> {
    Some(match name {
        "G2" | "G3" | "G17" | "G18" | "G19" => "gcode_arcs",
        "G10" | "G11" | "SET_RETRACTION" | "GET_RETRACTION" => "firmware_retraction",
        "M140" | "M190" => "heater_bed",
        "M106" => "fan",
        "FORCE_MOVE" | "SET_KINEMATIC_POSITION" => "force_move",
        name if name.starts_with("BED_MESH_") => "bed_mesh",
        _ => return None,
    })
}

fn is_passed_over_quietly(given: &Given<'_>) -> bool {
    match &*given.name {
        "M105" | "M21" | "M107" | "G17" => true,
        "M140" => given.number("S").or(0.0).known() == Some(0.0),
        "M106" => given.number("S").known() == Some(0.0),
        _ => false,
    }
}

fn unreadable(given: &Given<'_>, notes: &mut Notes) -> Effect {
    if given.read.has_statement_tags() {
        return Effect::AnythingAtAll;
    }

    let name = given.statement.name.clone();

    if given.line[name.clone()].starts_with(b"#") {
        let hash = name.start..name.start + 1;

        notes.add_with(
            Problem::CommentWithHash,
            Certainty::Certain,
            given.range(),
            Some(Fix {
                label: Cow::Borrowed("Begin the comment with a semicolon"),
                edit: Edit {
                    range: hash,
                    text: ";".to_owned(),
                },
            }),
        );
    } else {
        notes.add(
            Problem::NotAnInstruction {
                written: shortened(given.shown(&name)),
            },
            Certainty::Certain,
            given.range(),
        );
    }

    Effect::Nothing
}

fn read_words(given: &Given<'_>, known: Option<&'static Instruction>, notes: &mut Notes) {
    if known.is_none() && given.form() != Form::Spelled {
        return;
    }

    let entry = known.map(Entry::Known);

    for word in &given.statement.words {
        if meaning_of_value(given.line, given.read, entry, word) != Meaning::Refused {
            continue;
        }

        let (problem, fix) = trouble_with(given, word);

        notes.add_with(problem, Certainty::Certain, word.range.clone(), fix);
    }
}

fn trouble_with(given: &Given<'_>, word: &Word) -> (Problem, Option<Fix>) {
    let name = given.name.clone().into_owned();

    match word.fault {
        Some(Fault::NoEqualsSign) => {
            let written = shortened(given.shown(&word.range));

            (Problem::NoEqualsSign { name, written }, None)
        }

        Some(Fault::OpenQuote) => (Problem::OpenQuote { name }, None),

        None if word.value.is_empty() => {
            let parameter = shown_upper(given, &word.name);

            (Problem::NoValue { name, parameter }, None)
        }

        None => {
            let value = given.value_of(word);

            let problem = Problem::NotANumber {
                name,
                parameter: shown_upper(given, &word.name),
                written: shortened(value.clone().into_owned()),
            };

            let with_a_point = value.replacen(',', ".", 1);
            let is_a_comma = value.contains(',') && units::number(&with_a_point).is_some();

            let fix = is_a_comma.then(|| written_as(word.value.clone(), with_a_point));

            (problem, fix)
        }
    }
}

fn written_as(range: Range<usize>, text: String) -> Fix {
    Fix {
        label: Cow::Owned(format!("Write {text}")),
        edit: Edit { range, text },
    }
}

fn shown_upper(given: &Given<'_>, range: &Range<usize>) -> String {
    given.shown(range).to_uppercase()
}

fn shortened(text: String) -> String {
    if text.chars().count() <= LONGEST_SHOWN {
        return text;
    }

    text.chars().take(LONGEST_SHOWN).chain(['…']).collect()
}

pub fn nearest_of<'n>(written: &str, known: impl Iterator<Item = &'n str>) -> Option<String> {
    let length = written.chars().count();

    if length < SHORTEST_GUESSED {
        return None;
    }

    let allowed = if length < SHORT {
        TYPOS_IN_A_SHORT_ONE
    } else {
        TYPOS_IN_A_LONG_ONE
    };

    let written = written.to_uppercase();

    known
        .filter_map(|name| {
            let typos = search::typos_between(&written, &name.to_uppercase(), allowed)?;

            Some((typos, name))
        })
        .filter(|(typos, _)| *typos > 0)
        .min()
        .map(|(_, name)| name.to_owned())
}

pub fn nearest_heater(written: &str, limits: &Limits) -> Option<String> {
    nearest_of(written, limits.heaters.keys().map(String::as_str))
}

fn read_parameters(given: &Given<'_>, known: &'static Instruction, notes: &mut Notes) {
    let has_templates = !given.read.templates.is_empty();

    for parameter in known.parameters() {
        if parameter.absent == Absent::Refused
            && !has_templates
            && given.word(parameter.name).is_none()
        {
            notes.add(
                Problem::MissingParameter {
                    name: known.name.to_owned(),
                    parameter: parameter.name.to_owned(),
                },
                Certainty::Certain,
                given.range(),
            );
        }
    }

    if given.form() != Form::Spelled
        || known.is_taken_as_written
        || TAKES_ANYTHING.contains(&known.name)
    {
        return;
    }

    for word in &given.statement.words {
        if word.fault.is_some() || given.is_templated(&word.name) || word.name.is_empty() {
            continue;
        }

        let written = shown_upper(given, &word.name);

        if known.parameter(&written).is_some() {
            continue;
        }

        let nearest = nearest_of(
            &written,
            known
                .parameters()
                .map(|parameter| parameter.name)
                .filter(|name| !name.ends_with('*')),
        );

        notes.add_with(
            Problem::UnknownParameter {
                name: known.name.to_owned(),
                parameter: written,
                nearest: nearest.clone(),
            },
            Certainty::Certain,
            word.name.clone(),
            nearest.map(|nearest| written_as(word.name.clone(), nearest)),
        );
    }
}
