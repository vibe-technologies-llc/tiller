use std::{
    collections::BTreeSet,
    io::{self, ErrorKind},
    mem,
    ops::ControlFlow,
};

use super::{
    dry_run::{DryRun, Kind},
    finding::{Certainty, Fix},
    given::Given,
    notes::Notes,
    own_tests::Tests,
    printer::Printer,
    problem::Problem,
    reading::{Effect, Reader},
    report::{Read, Report, TriedOut},
};
use crate::{
    GcodeError,
    language::{
        Edit, LineState, Reference,
        syntax::{Form, Line},
    },
    lines::LONGEST_LINE,
};

const PIECE: usize = 256 * 1024;
const MOST_NAMED: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub lines: u64,
    pub bytes: u64,
}

#[derive(Debug)]
pub struct Checker<'a> {
    reader: Reader<'a>,
    dry_run: DryRun<'a>,
    notes: Notes,
    knows_the_printer: bool,
    not_followed: BTreeSet<String>,
    begun: Vec<u8>,
    is_too_long: bool,
    read: Read,
    starts_at: u64,
}

impl<'a> Checker<'a> {
    pub fn new(reference: &'a Reference, printer: &'a Printer, tests: Tests) -> Self {
        Self {
            reader: Reader::new(reference, printer),
            dry_run: DryRun::new(Kind::File, reference, printer, &tests.own),
            notes: Notes::new(tests),
            knows_the_printer: printer.is_known(),
            not_followed: BTreeSet::new(),
            begun: Vec::new(),
            is_too_long: false,
            read: Read::default(),
            starts_at: 0,
        }
    }

    pub fn progress(&self) -> Progress {
        Progress {
            lines: self.read.lines,
            bytes: self.read.bytes,
        }
    }

    pub fn read(&mut self, piece: &[u8]) {
        for part in piece.split_inclusive(|byte| *byte == b'\n') {
            self.read.bytes += part.len() as u64;

            match part.strip_suffix(b"\n") {
                Some(line) => self.end_a_line(line),
                None => self.keep(part),
            }
        }
    }

    fn keep(&mut self, part: &[u8]) {
        if self.is_too_long || self.begun.len() + part.len() > LONGEST_LINE {
            self.is_too_long = true;
            self.begun.clear();
        } else {
            self.begun.extend_from_slice(part);
        }
    }

    fn end_a_line(&mut self, rest: &[u8]) {
        if !self.is_too_long && self.begun.is_empty() && rest.len() <= LONGEST_LINE {
            self.line(rest);
        } else {
            self.keep(rest);

            if self.is_too_long {
                self.pass_over_a_line();
            } else {
                let mut line = mem::take(&mut self.begun);

                self.line(&line);
                line.clear();
                self.begun = line;
            }
        }

        self.is_too_long = false;
        self.starts_at = self.read.bytes;
    }

    fn pass_over_a_line(&mut self) {
        self.read.lines += 1;
        self.read.lines_too_long += 1;
    }

    fn line(&mut self, line: &[u8]) {
        self.read.lines += 1;

        if has_no_code(line) {
            return;
        }

        self.notes.begin(self.read.lines, self.starts_at);

        let read = Line::read(line, LineState::FILE);

        for statement in &read.statements {
            let given = Given::of(line, &read, statement);
            let effect = self.reader.statement(&given, &mut self.notes);

            if matches!(effect, Effect::Macro | Effect::AnythingAtAll)
                && self.not_followed.len() < MOST_NAMED
                && !self.not_followed.contains(&*given.name)
            {
                self.not_followed.insert(given.name.clone().into_owned());
            }

            self.dry_run.statement(effect, &given, &mut self.notes);
        }
    }

    fn line_that_is_not_ended(&mut self) {
        let line = mem::take(&mut self.begun);

        self.read.lines += 1;

        if has_no_code(&line) {
            return;
        }

        self.notes.begin(self.read.lines, self.starts_at);

        let read = Line::read(&line, LineState::FILE);

        let Some(statement) = read
            .statements
            .iter()
            .find(|statement| statement.form != Form::Nothing)
        else {
            return;
        };

        self.notes.add_with(
            Problem::LastLineNotEnded,
            Certainty::Certain,
            statement.range.clone(),
            Some(Fix {
                label: "End the line".into(),
                edit: Edit {
                    range: line.len()..line.len(),
                    text: "\n".to_owned(),
                },
            }),
        );
    }

    #[must_use]
    pub fn finish(mut self) -> Report {
        if self.is_too_long {
            self.pass_over_a_line();
        } else if !self.begun.is_empty() {
            self.line_that_is_not_ended();
        }

        self.dry_run.finish(&mut self.notes);
        self.read.is_complete = true;

        self.report()
    }

    #[must_use]
    pub fn stop(self) -> Report {
        self.report()
    }

    fn report(self) -> Report {
        Report::of(
            self.notes,
            self.read,
            Kind::File,
            TriedOut::IsAFile,
            self.knows_the_printer,
            self.not_followed.into_iter().collect(),
        )
    }
}

fn has_no_code(line: &[u8]) -> bool {
    line.iter()
        .find(|byte| !byte.is_ascii_whitespace())
        .is_none_or(|first| *first == b';')
}

pub fn check_file(
    mut gcode: impl io::Read,
    reference: &Reference,
    printer: &Printer,
    tests: Tests,
    mut on_progress: impl FnMut(Progress) -> ControlFlow<()>,
) -> Result<Report, GcodeError> {
    let mut checker = Checker::new(reference, printer, tests);
    let mut piece = vec![0; PIECE];

    loop {
        let length = match gcode.read(&mut piece) {
            Ok(0) => return Ok(checker.finish()),
            Ok(length) => length,
            Err(failed) if failed.kind() == ErrorKind::Interrupted => continue,
            Err(failed) => return Err(failed.into()),
        };

        checker.read(&piece[..length]);

        if on_progress(checker.progress()).is_break() {
            return Ok(checker.stop());
        }
    }
}
