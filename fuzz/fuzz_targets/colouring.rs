#![no_main]

use std::{ops::Range, sync::LazyLock};

use libfuzzer_sys::fuzz_target;
use tiller_gcode::language::{LineState, Meaning, OwnInstruction, Reference};

static REFERENCE: LazyLock<Reference> = LazyLock::new(|| {
    Reference::new([
        OwnInstruction::new("print_start", None),
        OwnInstruction::new("M600", Some("Change the filament".to_owned())),
    ])
});

fn assert_ends_where_characters_do(line: &[u8], range: &Range<usize>) {
    if let Ok(line) = str::from_utf8(line) {
        assert!(line.get(range.clone()).is_some(), "{range:?} in {line:?}");
    } else {
        assert!(line.get(range.clone()).is_some(), "{range:?} in {line:?}");
    }
}

fn colour(line: &[u8], before: LineState) -> LineState {
    let (spans, after) = REFERENCE.colour(line, before);
    let mut end = 0;

    for span in spans {
        assert_eq!(span.range.start, end);
        assert!(!span.range.is_empty());

        assert_ends_where_characters_do(line, &span.range);

        if span.meaning == Meaning::Blank {
            let blank = &line[span.range.clone()];

            assert!(
                str::from_utf8(blank)
                    .unwrap()
                    .chars()
                    .all(|sign| { sign.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&sign) })
            );
        }

        end = span.range.end;
    }

    assert_eq!(end, line.len());
    assert_eq!(after, before.after(line));

    after
}

fn explain(line: &[u8], before: LineState) {
    let places = line.len() / 16 + 1;

    for at in (0..=line.len()).step_by(places) {
        if let Some(explained) = REFERENCE.explain(line, before, at) {
            assert_ends_where_characters_do(line, &explained.range);
        }
    }
}

fuzz_target!(|text: &[u8]| {
    for first in [
        LineState::FILE,
        LineState::MACRO,
        LineState::configuration(),
    ] {
        text.split_inclusive(|byte| *byte == b'\n')
            .fold(first, |before, line| {
                explain(line, before);

                let after = colour(line, before);

                if first == LineState::FILE && LineState::is_settled_by(line) {
                    assert_eq!(after, LineState::FILE);
                }

                after
            });
    }
});
