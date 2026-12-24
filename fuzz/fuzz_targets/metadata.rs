#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tiller_fuzz::{Dripping, assert_a_summary_is_sane};
use tiller_gcode::{miniature_of, read_metadata};

fuzz_target!(|gcode: &[u8]| {
    let at_once = read_metadata(Cursor::new(gcode)).unwrap();
    let in_pieces = read_metadata(Dripping::of(gcode)).unwrap();

    assert_eq!(at_once, in_pieces);
    assert_a_summary_is_sane(&at_once, gcode.len());

    miniature_of(&at_once.thumbnails);
});
