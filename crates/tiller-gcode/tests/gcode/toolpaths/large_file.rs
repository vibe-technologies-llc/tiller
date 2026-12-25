use std::fmt::Write as _;

use tiller_gcode::{Simplified, ToolpathDecoder};

use super::{PLENTY, decode, decode_within, printed, steps};

fn round_and_round(layers: u32, corners: u32) -> String {
    let mut gcode = "M83\nG1 X100 Y100 F9000\n".to_owned();

    for layer in 1..=layers {
        writeln!(
            gcode,
            ";LAYER_CHANGE\nG1 Z{:.2}\nG1 X150 Y100",
            f64::from(layer) * 0.2
        )
        .unwrap();

        for corner in 1..=corners {
            let angle = f64::from(corner) / f64::from(corners) * std::f64::consts::TAU;

            writeln!(
                gcode,
                "G1 X{:.3} Y{:.3} E.01234 F{}",
                50.0_f64.mul_add(angle.cos(), 100.0),
                50.0_f64.mul_add(angle.sin(), 100.0),
                1800 + corner % 7
            )
            .unwrap();
        }
    }

    gcode
}

#[test]
fn a_file_takes_a_third_of_its_size_or_less_and_nothing_is_left_out_of_it() {
    let gcode = round_and_round(60, 500);
    let paths = decode(&gcode);

    assert_eq!(paths.layers().len(), 60);
    assert_eq!(printed(&paths).len(), 30_000);
    assert_eq!(paths.simplified(), Simplified::default());
    assert!(paths.bytes_held() * 3 < gcode.len());
}

#[test]
fn where_there_is_no_room_corners_are_joined_that_nobody_sees_and_it_says_so() {
    let gcode = round_and_round(60, 2000);
    let whole = decode_within(gcode.as_bytes(), PLENTY);
    let most = whole.bytes_held() / 6;

    let paths = decode_within(gcode.as_bytes(), most);

    let simplified = paths.simplified();
    let within = simplified.joined_within.unwrap();

    assert!(paths.bytes_held() <= most);
    assert_eq!(paths.layers().len(), 60);
    assert!(!simplified.ends_early);
    assert!(within <= 0.2, "{within}");
    assert!(
        printed(&paths)
            .iter()
            .flat_map(|(from, to)| [from, to])
            .all(|[x, y, _]| ((x - 100.0).hypot(y - 100.0) - 50.0).abs() < within + 0.001)
    );
}

#[test]
fn what_cannot_be_simplified_ends_early_and_says_so() {
    let mut gcode = "M83\nG1 X0 Y0 Z.2\n".to_owned();

    for layer in 0..4000 {
        writeln!(
            gcode,
            ";LAYER:{layer}\nG1 Z{layer}\nG1 X200 Y{} E1\nG1 X0 E1",
            layer % 100
        )
        .unwrap();
    }

    let mut decoder = ToolpathDecoder::holding_at_most(100_000);

    decoder.read(gcode.as_bytes());

    assert!(decoder.is_full());

    let paths = decoder.finish();

    assert!(paths.simplified().ends_early);
    assert!((200..4000).contains(&paths.layers().len()));
    assert!(steps(&paths).len() > 400);
}
