use std::mem;

use super::{
    dry_run::{DryRun, Kind},
    finding::Finding,
    given::Given,
    notes::Notes,
    own_tests::Tests,
    printer::Printer,
    reading::Reader,
};
use crate::{
    language::{LineState, Reference, syntax::Line},
    lines::LONGEST_LINE,
};

const MOST_TOLD: usize = 200;

#[must_use]
pub fn check_lines(
    gcode: &[u8],
    reference: &Reference,
    printer: &Printer,
    tests: Tests,
) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut starts_at = 0;

    let mut notes = Notes::new(tests);
    let mut reader = Reader::new(reference, printer);
    let mut dry_run = DryRun::new(Kind::Macro, reference, printer, &[]);

    for (number, whole) in (1..).zip(gcode.split_inclusive(|byte| *byte == b'\n')) {
        let line = whole.strip_suffix(b"\n").unwrap_or(whole);

        notes.begin(number, starts_at);
        starts_at += whole.len() as u64;

        if line.len() > LONGEST_LINE {
            continue;
        }

        let read = Line::read(line, LineState::FILE);

        for statement in &read.statements {
            let given = Given::of(line, &read, statement);
            let effect = reader.statement(&given, &mut notes);

            dry_run.forget_everything();
            dry_run.statement(effect, &given, &mut notes);
        }

        found.append(&mut mem::take(&mut notes.findings).list);

        if found.len() >= MOST_TOLD {
            break;
        }
    }

    found
}
