#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use tiller_fuzz::assert_a_summary_is_sane;
use tiller_gcode::read_metadata;

const HEAD: &[u8] = b"; print_sequence = by object\n\
    EXCLUDE_OBJECT_DEFINE NAME=a POLYGON=[[0,0],[50,0],[50,50],[0,50]]\n\
    EXCLUDE_OBJECT_DEFINE NAME=b POLYGON=[[100,0],[150,0],[150,50],[100,50]]\n\
    EXCLUDE_OBJECT_START NAME=a\n";
const NEXT_PART: &str = "\n====\n";
const LENGTH_OF_A_PART: usize = 300 * 1024;

fn printed(lines: &str) -> Vec<u8> {
    let lines = format!("{lines}\n");

    lines
        .repeat(LENGTH_OF_A_PART / lines.len() + 1)
        .into_bytes()
}

fuzz_target!(|parts: &str| {
    let gcode = [HEAD.to_vec()]
        .into_iter()
        .chain(parts.splitn(2, NEXT_PART).map(printed))
        .collect::<Vec<_>>()
        .concat();

    let summary = read_metadata(Cursor::new(&gcode)).unwrap();

    assert_a_summary_is_sane(&summary, gcode.len());
});
