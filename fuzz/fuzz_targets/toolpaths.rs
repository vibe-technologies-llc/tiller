#![no_main]

use libfuzzer_sys::fuzz_target;
use tiller_fuzz::pieces;
use tiller_gcode::{Step, ToolpathDecoder, Toolpaths};

const TIGHT: usize = 24 * 1024;
const LARGEST_PIECE: usize = 40 * 1024;
const LONG_ENOUGH_TO_BE_THINNED: usize = 96 * 1024;

fn decode<'a>(pieces: impl IntoIterator<Item = &'a [u8]>, most: usize) -> Toolpaths {
    let mut decoder = ToolpathDecoder::holding_at_most(most);

    for piece in pieces {
        decoder.read(piece);

        assert!(decoder.bytes_held() <= most.saturating_add(2 * LARGEST_PIECE));
    }

    let paths = decoder.finish();

    assert!(paths.bytes_held() <= most.saturating_add(2 * LARGEST_PIECE));

    paths
}

fn steps(paths: &Toolpaths) -> Vec<Step> {
    (0..paths.layers().len())
        .flat_map(|layer| paths.steps(layer))
        .collect()
}

fn assert_steps_are_whole_and_in_order(paths: &Toolpaths, length: usize) {
    let mut last = 0;

    for step in steps(paths) {
        let numbers = step.from.iter().chain(&step.to).chain([&step.speed]);

        assert!(numbers.into_iter().all(|number| number.is_finite()));
        assert!(step.ends_at >= last && step.ends_at <= length as u64);

        last = step.ends_at;
    }

    for layer in paths.layers() {
        assert!(layer.begins_at < layer.ends_at);
        assert!(layer.height.is_finite());
    }

    for position in (0..=length as u64).step_by(length / 32 + 1) {
        let place = paths.place_at(position);

        assert_eq!(place.is_some(), !paths.is_empty());
        assert!(place.is_none_or(|place| place.printed_to <= position));
    }
}

fuzz_target!(|gcode: &[u8]| {
    let at_once = decode([gcode], usize::MAX);
    let in_pieces = decode(pieces(gcode), usize::MAX);

    assert_steps_are_whole_and_in_order(&at_once, gcode.len());
    assert_eq!(at_once.layers(), in_pieces.layers());
    assert_eq!(steps(&at_once), steps(&in_pieces));
    assert_eq!(at_once.bounds(), in_pieces.bounds());

    let is_worth_repeating = gcode.ends_with(b"\n") && !at_once.is_empty();

    if is_worth_repeating {
        let times = LONG_ENOUGH_TO_BE_THINNED / gcode.len() + 1;
        let thinned = decode(std::iter::repeat_n(gcode, times), TIGHT);

        assert_steps_are_whole_and_in_order(&thinned, gcode.len() * times);
    }
});
