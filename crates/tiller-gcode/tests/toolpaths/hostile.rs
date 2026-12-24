use proptest::{collection::vec, prelude::*};
use tiller_gcode::{Step, ToolpathDecoder};

use crate::{decode_within, steps};

const TIGHT: usize = 24 * 1024;
const LARGEST_PIECE: usize = 40 * 1024;

fn line() -> impl Strategy<Value = String> {
    let number = || {
        prop_oneof![
            4 => (-30_000_i32..30_000).prop_map(|value| format!("{}", f64::from(value) / 100.0)),
            1 => prop_oneof![
                Just("1e9".to_owned()),
                Just("-9999999".to_owned()),
                Just("99999999999999999999".to_owned()),
                Just("-".to_owned()),
                Just(".".to_owned()),
                Just(String::new()),
                Just("0".to_owned()),
            ],
        ]
    };
    let word = (prop::sample::select(b"XYZEFIJKRPS".to_vec()), number())
        .prop_map(|(letter, number)| format!(" {}{number}", char::from(letter)));
    let name = prop::sample::select(vec![
        "G0", "G1", "G1", "G1", "G2", "G3", "G10", "G11", "G17", "G18", "G28", "G90", "G91", "G92",
        "M82", "M83", "T0", "T1", "T300", "PRINT",
    ]);
    let move_of_any_kind =
        (name, vec(word, 0..6)).prop_map(|(name, words)| format!("{name}{}", words.concat()));
    let mark = prop::sample::select(vec![
        ";LAYER_CHANGE",
        ";LAYER:7",
        ";TYPE:Skirt",
        ";TYPE:Custom",
        "; FEATURE: \u{142}",
        "",
        ";",
    ])
    .prop_map(str::to_owned);

    prop_oneof![6 => move_of_any_kind, 1 => mark]
}

fn is_whole(step: &Step) -> bool {
    step.from
        .iter()
        .chain(&step.to)
        .chain([&step.speed])
        .all(|number| number.is_finite())
}

proptest! {
    #[test]
    fn no_line_brings_it_down_and_every_step_follows_the_one_before(
        lines in vec(line(), 0..400)
    ) {
        let gcode = lines.join("\n");

        let paths = decode_within(gcode.as_bytes(), usize::MAX);

        prop_assert!(steps(&paths).iter().all(is_whole));

        let mut last = 0;

        for step in steps(&paths) {
            prop_assert!(step.ends_at >= last && step.ends_at <= gcode.len() as u64 + 1);
            last = step.ends_at;
        }

        for layer in paths.layers() {
            prop_assert!(layer.begins_at < layer.ends_at);
        }

        for position in (0..gcode.len() as u64 + 2).step_by(37) {
            let place = paths.place_at(position);

            prop_assert_eq!(place.is_some(), !paths.is_empty());
            prop_assert!(place.is_none_or(|place| place.printed_to <= position));
        }
    }

    #[test]
    fn any_bytes_are_read_without_a_panic(bytes in vec(any::<u8>(), 0..2000)) {
        let paths = decode_within(&bytes, TIGHT);

        prop_assert!(steps(&paths).iter().all(is_whole));
    }

    #[test]
    fn it_never_holds_more_than_it_was_told_to(
        lines in vec(line(), 1..120),
        times in 1_usize..120
    ) {
        let gcode = lines.join("\n") + "\n";
        let mut decoder = ToolpathDecoder::holding_at_most(TIGHT);

        for _ in 0..times {
            decoder.read(gcode.as_bytes());
            prop_assert!(decoder.bytes_held() <= TIGHT + 2 * LARGEST_PIECE);
        }

        let paths = decoder.finish();

        prop_assert!(paths.bytes_held() <= TIGHT + 2 * LARGEST_PIECE);
    }
}

#[test]
fn a_line_without_an_end_is_passed_over_and_not_kept() {
    let mut decoder = ToolpathDecoder::holding_at_most(TIGHT);

    for _ in 0..100 {
        decoder.read(&vec![b'X'; 64 * 1024]);

        assert!(decoder.bytes_held() < 1024);
    }

    decoder.read(b"\nM83\nG1 X1 Y1\nG1 X2 E1\n");

    assert_eq!(steps(&decoder.finish()).len(), 1);
}

#[test]
fn a_piece_that_thinning_makes_longer_is_counted_for_what_it_is() {
    let gcode = "M83\n".to_owned() + &"G1 X0.1 Y0 F100 E1\nG1 X0 Y0 F500 E1\n".repeat(4000);

    let paths = decode_within(gcode.as_bytes(), TIGHT);

    assert!(paths.bytes_held() <= TIGHT + 2 * LARGEST_PIECE);
    assert_ne!(steps(&paths).len(), 0);
}
