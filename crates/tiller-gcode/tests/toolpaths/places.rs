use crate::decode;

const GCODE: &str =
    "M83\n;LAYER_CHANGE\nG1 X0 Y0 Z.2\nG1 X9 E1\nG1 Y9 E1\n;LAYER_CHANGE\nG1 Z.4\nG1 X0 E1\n";

fn end_of(line: &str) -> u64 {
    (GCODE.find(line).unwrap() + line.len() + 1) as u64
}

#[test]
fn a_place_in_the_file_is_a_layer_and_how_much_of_it_is_done() {
    let paths = decode(GCODE);

    let halfway = paths.place_at(end_of("G1 X9 E1")).unwrap();
    let within_the_next_line = paths.place_at(end_of("G1 X9 E1") + 3).unwrap();
    let above = paths.place_at(end_of("G1 Z.4")).unwrap();
    let at_the_end = paths.place_at(u64::MAX).unwrap();

    assert_eq!((halfway.layer, halfway.at), (0, Some([9.0, 0.0, 0.2])));
    assert_eq!(within_the_next_line, halfway);
    assert_eq!((above.layer, above.at), (1, Some([9.0, 9.0, 0.4])));
    assert_eq!(at_the_end.at, Some([0.0, 9.0, 0.4]));

    let done = |place: tiller_gcode::PathPlace| {
        paths
            .steps(place.layer)
            .filter(|step| step.ends_at <= place.printed_to)
            .count()
    };

    assert_eq!([halfway, above, at_the_end].map(done), [1, 1, 2]);
}

#[test]
fn before_the_first_move_nothing_is_printed_and_without_layers_there_is_no_place() {
    let first = decode(GCODE).place_at(0).unwrap();

    assert_eq!((first.layer, first.printed_to, first.at), (0, 0, None));
    assert_eq!(decode("").place_at(5), None);
}
