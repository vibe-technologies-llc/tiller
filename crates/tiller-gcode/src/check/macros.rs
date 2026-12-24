use serde::{Deserialize, Serialize};

use super::{
    blocks::Blocks,
    dry_run::{DryRun, Kind},
    finding::{Certainty, Finding, Place},
    given::Given,
    notes::Notes,
    own_tests::Tests,
    printer::Printer,
    problem::{Problem, TemplateTrouble},
    reading::{Effect, Reader},
    report::{Read, Report, TriedOut},
};
use crate::language::{LineState, Reference, syntax::Line};

const MOST_NAMED: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct RenderedLine {
    pub text: String,
    pub written_in_line: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rendering {
    NotHere,
    Done(Vec<RenderedLine>),
    NotUnderstood { line: Option<u64>, reason: String },
    Refused { said: String },
    Failed { reason: String },
}

#[must_use]
pub fn check_macro(
    gcode: &str,
    rendering: &Rendering,
    reference: &Reference,
    printer: &Printer,
    tests: Tests,
) -> Report {
    let mut plain = MacroReader::new(reference, printer, tests.clone());

    let source = Source::of(gcode);

    for (number, (starts_at, line)) in (1..).zip(&source.lines) {
        plain.line(number, *starts_at, line.as_bytes());
    }

    plain.end_macro();

    let mut notes = plain.notes;
    let not_followed = plain.not_followed;

    let tried_out = match rendering {
        Rendering::NotHere => TriedOut::NotHere,
        Rendering::Refused { said } => TriedOut::Refused { said: said.clone() },

        Rendering::Failed { reason } => TriedOut::Failed {
            reason: reason.clone(),
        },

        Rendering::NotUnderstood { line, reason } => {
            say_that_it_is_broken(*line, reason, &source, &mut notes);

            TriedOut::Failed {
                reason: reason.clone(),
            }
        }

        Rendering::Done(lines) => {
            let mut rendered = Notes::new(tests);

            try_out(lines, reference, printer, &mut rendered);
            add_what_is_new(rendered, &source, lines, &mut notes);

            TriedOut::WithDefaults
        }
    };

    let read = Read {
        lines: source.lines.len() as u64,
        bytes: gcode.len() as u64,
        lines_too_long: 0,
        is_complete: true,
    };

    Report::of(
        notes,
        read,
        Kind::Macro,
        tried_out,
        printer.is_known(),
        not_followed,
    )
}

fn say_that_it_is_broken(line: Option<u64>, reason: &str, source: &Source<'_>, notes: &mut Notes) {
    let is_known_to_be = notes
        .findings
        .list
        .iter()
        .any(|finding| matches!(finding.problem, Problem::BrokenTemplate(_)));

    if is_known_to_be {
        return;
    }

    let place = line.and_then(|line| source.whole_line(line));

    notes.add_at(
        Problem::BrokenTemplate(TemplateTrouble::NotUnderstood {
            reason: reason.to_owned(),
        }),
        Certainty::Possible,
        place,
        None,
    );
}

struct Source<'a> {
    lines: Vec<(u64, &'a str)>,
}

impl<'a> Source<'a> {
    fn of(gcode: &'a str) -> Self {
        let mut starts_at = 0;

        let lines = gcode
            .split_inclusive('\n')
            .map(|line| {
                let start = starts_at;

                starts_at += line.len() as u64;

                (start, line.trim_end_matches(['\r', '\n']))
            })
            .collect();

        Self { lines }
    }

    fn line(&self, number: u64) -> Option<(u64, &'a str)> {
        let place = usize::try_from(number).ok()?.checked_sub(1)?;

        self.lines.get(place).copied()
    }

    fn whole_line(&self, number: u64) -> Option<Place> {
        let (starts_at, written) = self.line(number)?;

        let start = written.len() - written.trim_start().len();
        let end = written.trim_end().len().max(start);

        Some(Place {
            line: number,
            starts_at,
            range: start..end,
        })
    }
}

#[derive(Debug)]
pub struct MacroReader<'a> {
    state: LineState,
    reader: Reader<'a>,
    dry_run: DryRun<'a>,
    blocks: Blocks,
    notes: Notes,
    not_followed: Vec<String>,
}

impl<'a> MacroReader<'a> {
    pub fn new(reference: &'a Reference, printer: &'a Printer, tests: Tests) -> Self {
        Self {
            state: LineState::MACRO,
            reader: Reader::new(reference, printer),
            dry_run: DryRun::new(Kind::Macro, reference, printer, &[]),
            blocks: Blocks::default(),
            notes: Notes::new(tests),
            not_followed: Vec::new(),
        }
    }

    pub fn line(&mut self, number: u64, starts_at: u64, line: &[u8]) {
        let read = Line::read(line, self.state);
        let notes = &mut self.notes;
        let not_followed = &mut self.not_followed;

        notes.begin(number, starts_at);
        self.blocks.line(line, &read, self.state, notes);
        self.state = read.after;

        for statement in &read.statements {
            let given = Given::of(line, &read, statement);
            let effect = self.reader.statement(&given, notes);

            if effect == Effect::Macro
                && not_followed.len() < MOST_NAMED
                && not_followed.iter().all(|known| *known != given.name)
            {
                not_followed.push(given.name.clone().into_owned());
            }

            self.dry_run.forget_everything();
            self.dry_run.statement(effect, &given, notes);
        }
    }

    pub fn end_macro(&mut self) {
        self.state = LineState::MACRO;
        std::mem::take(&mut self.blocks).finish(&mut self.notes);
    }

    pub fn finish(mut self) -> (Vec<Finding>, u64) {
        self.end_macro();
        self.notes.findings.in_order()
    }
}

fn try_out(lines: &[RenderedLine], reference: &Reference, printer: &Printer, notes: &mut Notes) {
    let mut reader = Reader::new(reference, printer);
    let mut dry_run = DryRun::new(Kind::Macro, reference, printer, &[]).never_more_than_possible();

    for (number, rendered) in (1..).zip(lines) {
        let line = rendered.text.as_bytes();
        let read = Line::read(line, LineState::FILE);

        notes.begin(number, 0);

        for statement in &read.statements {
            let given = Given::of(line, &read, statement);
            let effect = reader.statement(&given, notes);

            dry_run.statement(effect, &given, notes);
        }
    }
}

fn add_what_is_new(
    rendered: Notes,
    source: &Source<'_>,
    lines: &[RenderedLine],
    plain: &mut Notes,
) {
    let (found, left_out) = rendered.findings.in_order();

    plain.findings.left_out += left_out;

    for finding in found {
        if plain.findings.has(&finding) {
            continue;
        }

        let first = finding
            .first
            .as_ref()
            .and_then(|place| where_it_was_written(place, source, lines));

        plain.findings.add(Finding {
            certainty: Certainty::Possible,
            first,
            fix: None,
            ..finding
        });
    }
}

fn where_it_was_written(
    place: &Place,
    source: &Source<'_>,
    lines: &[RenderedLine],
) -> Option<Place> {
    let at = usize::try_from(place.line).ok()?.checked_sub(1)?;
    let rendered = lines.get(at)?;
    let whole = source.whole_line(rendered.written_in_line)?;
    let (_, written) = source.line(rendered.written_in_line)?;

    Some(if written == rendered.text {
        Place {
            range: place.range.clone(),
            ..whole
        }
    } else {
        whole
    })
}
