#![no_main]

use std::{
    collections::HashSet,
    io::{Cursor, Read as _},
};

use libfuzzer_sys::fuzz_target;
use tiller_fuzz::Dripping;
use tiller_gcode::ObjectLabels;

const DEFINED: &[u8] = b"EXCLUDE_OBJECT_DEFINE NAME=";
const STARTED: &[u8] = b"EXCLUDE_OBJECT_START NAME=";
const ENDED: &[u8] = b"EXCLUDE_OBJECT_END NAME=";

fn name_after<'a>(label: &[u8], line: &'a [u8]) -> Option<&'a [u8]> {
    line.strip_prefix(label)?
        .split(u8::is_ascii_whitespace)
        .next()
        .filter(|name| !name.is_empty())
}

fn without_labels(labelled: &[u8]) -> Vec<u8> {
    let mut defined = HashSet::new();
    let mut started = None;
    let mut written = Vec::with_capacity(labelled.len());

    for line in labelled.split_inclusive(|byte| *byte == b'\n') {
        if let Some(name) = name_after(DEFINED, line) {
            assert!(defined.insert(name.to_ascii_uppercase()));
        } else if let Some(name) = name_after(STARTED, line) {
            assert!(defined.contains(&name.to_ascii_uppercase()));
            assert_eq!(started.replace(name), None);
        } else if let Some(name) = name_after(ENDED, line) {
            assert_eq!(started.take(), Some(name));
        } else {
            written.extend_from_slice(line);
        }
    }

    assert_eq!(started, None);

    written
}

fuzz_target!(|gcode: &[u8]| {
    let labels = ObjectLabels::missing_from(Cursor::new(gcode)).unwrap();

    assert_eq!(
        ObjectLabels::missing_from(Dripping::of(gcode)).unwrap(),
        labels
    );

    let Some(labels) = labels else {
        return;
    };

    let mut labelled = Vec::new();

    labels
        .clone()
        .added_to(Cursor::new(gcode))
        .unwrap()
        .read_to_end(&mut labelled)
        .unwrap();

    let mut drip = Vec::new();

    labels
        .added_to(Dripping::of(gcode))
        .unwrap()
        .read_to_end(&mut drip)
        .unwrap();

    assert_eq!(drip, labelled);
    assert_eq!(without_labels(&labelled), gcode);
    assert_eq!(
        ObjectLabels::missing_from(Cursor::new(&labelled)).unwrap(),
        None
    );
});
