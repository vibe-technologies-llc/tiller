#![no_main]

use std::sync::LazyLock;

use libfuzzer_sys::fuzz_target;
use tiller_gcode::language::{OwnInstruction, Reference};

const MOST_FOUND: usize = 8;

static REFERENCE: LazyLock<Reference> = LazyLock::new(|| {
    Reference::new([
        OwnInstruction::new("print_start", None),
        OwnInstruction::new("M600", Some("Change the filament".to_owned())),
    ])
});

fuzz_target!(|words: &str| {
    let found = REFERENCE.find(words, MOST_FOUND);
    let fewer = REFERENCE.find(words, MOST_FOUND / 2);

    assert!(found.len() <= MOST_FOUND);
    assert!(found.starts_with(&fewer));

    if let Some(named) = REFERENCE.entry(words) {
        assert_eq!(found.first(), Some(&named));
    }
});
