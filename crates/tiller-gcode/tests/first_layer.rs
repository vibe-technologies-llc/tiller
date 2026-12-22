use std::io::Cursor;

use tiller_gcode::{Bounds, Metadata, read_metadata};

fn read(gcode: &str) -> Metadata {
    read_metadata(Cursor::new(gcode)).unwrap().metadata
}

fn square(from: f64, to: f64) -> String {
    format!("G1 X{from} Y{from}\nG1 X{to} Y{from} E1\nG1 X{to} Y{to} E1\n")
}

fn bounds(from: f64, to: f64) -> Bounds {
    Bounds {
        minimum: [from, from],
        maximum: [to, to],
    }
}

#[test]
fn a_mark_the_owner_added_beside_the_slicers_own_does_not_end_the_layer() {
    let gcode = format!(
        "M83\n;LAYER_CHANGE\n;Z:0.2\nG1 Z0.2\n;LAYER:0\n{};LAYER_CHANGE\n;LAYER:1\nG1 Z0.4\n{}",
        square(10.0, 30.0),
        square(0.0, 90.0)
    );

    assert_eq!(read(&gcode).first_layer_bounds, Some(bounds(10.0, 30.0)));
}

#[test]
fn a_lift_between_two_parts_does_not_end_an_unmarked_layer() {
    let gcode = format!(
        "M83\nG1 Z0.2\n{}G1 Z5\nG1 X50 Y50\nG1 Z0.2\n{}G1 Z0.4\n{}",
        square(10.0, 30.0),
        square(50.0, 60.0),
        square(0.0, 90.0)
    );

    assert_eq!(read(&gcode).first_layer_bounds, Some(bounds(10.0, 60.0)));
}

#[test]
fn an_unmarked_purge_above_or_below_the_first_layer_is_forgotten() {
    for purge in [0.1, 0.5] {
        let gcode = format!(
            "M83\nG1 Z{purge}\nG1 X0 Y0\nG1 X100 Y0 E9\nG1 Z0.2\n{}G1 Z0.4\n{}",
            square(10.0, 30.0),
            square(0.0, 90.0)
        );

        assert_eq!(read(&gcode).first_layer_bounds, Some(bounds(10.0, 30.0)));
    }
}

#[test]
fn parts_printed_one_after_another_have_no_bounds_to_trust() {
    let part = format!(
        ";LAYER_CHANGE\nG1 Z0.2\n{};LAYER_CHANGE\nG1 Z0.4\n{}",
        square(10.0, 30.0),
        square(10.0, 30.0)
    );

    for setting in ["complete_objects = 1", "print_sequence = by object"] {
        let gcode = format!("M83\n{part}; {setting}\n");

        assert_eq!(read(&gcode).first_layer_bounds, None, "{setting}");
    }

    assert_eq!(
        read(&format!("M83\n{part}; complete_objects = 0\n")).first_layer_bounds,
        Some(bounds(10.0, 30.0))
    );
}

#[test]
fn a_print_of_one_layer_has_bounds() {
    let gcode = format!("M83\nG1 Z0.2\n{}M84\n", square(10.0, 30.0));

    assert_eq!(read(&gcode).first_layer_bounds, Some(bounds(10.0, 30.0)));
}

#[test]
fn a_file_that_prints_nothing_has_none() {
    for gcode in ["", "\n\n", "G28\nG1 X10 Y10\nM84\n", ";LAYER_CHANGE\n"] {
        assert_eq!(read(gcode).first_layer_bounds, None, "{gcode:?}");
    }
}
