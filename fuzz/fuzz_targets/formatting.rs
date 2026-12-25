#![no_main]

use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use tiller_gcode::language::{
    CommentGap, FormatOptions, Formatter, Instruction, LineState, Reference, apply,
};

use crate::klipper::{Heard, hear};

#[path = "../../crates/tiller-gcode/tests/gcode/language/klipper.rs"]
mod klipper;

static REFERENCE: LazyLock<Reference> = LazyLock::new(Reference::default);

fn options_out_of(chosen: u8, width: u8) -> FormatOptions {
    let is_set = |bit: u8| chosen & (1 << bit) != 0;

    FormatOptions {
        upper_case: is_set(0),
        single_spaces: is_set(1),
        no_indentation: is_set(2),
        comments: match chosen >> 3 & 0b11 {
            0 => CommentGap::AsWritten,
            1 => CommentGap::Spaces(width),
            _ => CommentGap::Column(width.into()),
        },
        blank_lines: is_set(5).then(|| u32::from(width % 4)),
    }
}

fn formatted(text: &[u8], options: FormatOptions, before: LineState) -> Vec<u8> {
    let edits = Formatter::new(&REFERENCE, options, before).text(text);

    assert!(
        edits
            .windows(2)
            .all(|pair| pair[0].range.end <= pair[1].range.start)
    );

    if let Ok(text) = str::from_utf8(text) {
        assert!(
            edits
                .iter()
                .all(|edit| text.get(edit.range.clone()).is_some())
        );
    }

    apply(text, &edits)
}

fn everything_klipper_hears(text: &str) -> Vec<Heard> {
    let is_klippers_own = |name: &str| {
        REFERENCE
            .known(name)
            .is_some_and(Instruction::is_taken_by_klipper)
    };

    text.split('\n')
        .map(|line| hear(line, is_klippers_own))
        .filter(|heard| *heard != Heard::Nothing)
        .collect()
}

fuzz_target!(|bytes: &[u8]| {
    let [chosen, width, text @ ..] = bytes else {
        return;
    };
    let options = options_out_of(*chosen, *width);

    for before in [LineState::FILE, LineState::MACRO] {
        let once = formatted(text, options, before);
        let twice = formatted(&once, options, before);

        assert_eq!(once, twice);

        if before == LineState::FILE
            && let (Ok(written), Ok(tidied)) = (str::from_utf8(text), str::from_utf8(&once))
        {
            assert_eq!(
                everything_klipper_hears(written),
                everything_klipper_hears(tidied)
            );
        }
    }
});
