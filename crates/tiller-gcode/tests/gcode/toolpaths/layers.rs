use tiller_gcode::{Bounds, Toolpaths};

use super::decode;

fn heights(paths: &Toolpaths) -> Vec<f64> {
    paths.layers().iter().map(|layer| layer.height).collect()
}

#[test]
fn a_slicers_marks_part_the_layers_and_a_lift_does_not() {
    let paths = decode(
        "M83\n;LAYER_CHANGE\n;Z:0.2\nG1 Z.2\nG1 X0 Y0\nG1 X9 E1\nG1 Z.6\nG1 X0\nG1 Z.2\nG1 X5 E1\n\
         ;LAYER_CHANGE\n;Z:0.4\nG1 Z.4\nG1 X9 E1\n",
    );

    assert_eq!(heights(&paths), [0.2, 0.4]);
}

#[test]
fn what_is_printed_before_the_first_mark_belongs_to_the_first_layer() {
    let paths = decode(
        "M83\nG1 X0 Y0 Z.8\nG1 X200 E9\nG1 Z.3\nG1 X0 E9\n;LAYER:0\nG1 X50 Y50 Z.2\nG1 X60 E1\n\
         ;LAYER:1\nG1 Z.4\nG1 X50 E1\n",
    );

    let expected = Bounds {
        minimum: [50.0, 50.0],
        maximum: [60.0, 50.0],
    };

    assert_eq!(heights(&paths), [0.2, 0.4]);
    assert_eq!(paths.steps(0).filter(|step| step.prints).count(), 3);
    assert_eq!(paths.bounds(), Some(expected));
}

#[test]
fn without_marks_a_layer_begins_where_something_is_printed_at_another_height() {
    let paths = decode(
        "M83\nG1 X0 Y0 Z.2\nG1 X9 E1\nG1 Z5\nG1 X0\nG1 Z.2\nG1 Y1 E1\nG1 Z.4\nG1 X9 E1\nG1 X0 Z.41 \
         E1\nG1 Z.6\nG1 X9 E1\nG1 Z50\n",
    );

    assert_eq!(heights(&paths), [0.2, 0.4, 0.6]);
}

#[test]
fn a_mark_with_nothing_printed_after_it_makes_no_layer() {
    let paths = decode(
        ";LAYER_CHANGE\n;LAYER_CHANGE\nM83\nG1 X0 Y0 Z.2\nG1 X9 E1\n;LAYER_CHANGE\nG1 Z.4\n\
         ;LAYER_CHANGE\nG1 X0 E1\n;LAYER_CHANGE\n",
    );

    assert_eq!(heights(&paths), [0.2, 0.4]);
}

#[test]
fn a_file_that_moves_nothing_has_no_layers() {
    for gcode in ["", "M104 S200\n", ";LAYER_CHANGE\n;TYPE:Skirt\n", "G1 E5\n"] {
        assert!(decode(gcode).is_empty(), "{gcode}");
    }
}

#[test]
fn own_code_does_not_widen_the_print() {
    let paths = decode(
        "M83\n;LAYER_CHANGE\n;TYPE:Custom\nG1 X0 Y0 Z.2\nG1 X250 E9\n;TYPE:Perimeter\nG1 X100 Y100\n\
         G1 X120 Y130 E1\n",
    );

    let bounds = paths.bounds().unwrap();

    assert_eq!(bounds.minimum, [100.0, 100.0]);
    assert_eq!(bounds.maximum, [120.0, 130.0]);
}
