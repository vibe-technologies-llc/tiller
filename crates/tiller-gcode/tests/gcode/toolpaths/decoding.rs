use tiller_gcode::{LineKind, ToolpathDecoder};

use super::{PLENTY, decode, printed, steps};

#[test]
fn every_step_has_its_ends_its_speed_its_kind_and_its_tool() {
    let paths = decode(
        "G28\nG90\nM83\nT1\nG1 Z0.2 F600\nG0 X10 Y20 F9000\n;TYPE:External perimeter\nG1 X30.125 \
         E.5 F1800\n;TYPE:Internal infill\nG1 Y25.5 E.2 F4800\n",
    );

    let steps = steps(&paths);

    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].from, [10.0, 20.0, 0.2]);
    assert_eq!(steps[0].to, [30.125, 20.0, 0.2]);
    assert_eq!((steps[0].kind, steps[0].tool), (LineKind::OuterWall, 1));
    assert!((steps[0].speed - 30.0).abs() < f64::EPSILON);
    assert_eq!(steps[1].to, [30.125, 25.5, 0.2]);
    assert_eq!(steps[1].kind, LineKind::SparseInfill);
    assert!((steps[1].speed - 80.0).abs() < f64::EPSILON);
}

#[test]
fn a_travel_and_a_retraction_print_nothing() {
    let paths =
        decode("G1 X0 Y0 Z.2\nM83\nG1 X10 E1\nG1 E-1\nG1 X20\nG1 E1\nG1 X21 E-.1\nG1 X30 E1\n");

    let prints: Vec<_> = steps(&paths).iter().map(|step| step.prints).collect();

    assert_eq!(prints, [true, false, false, true]);
}

#[test]
fn relative_moves_absolute_extrusion_and_new_origins_end_where_klipper_ends() {
    let paths = decode(
        "G90\nM82\nG92 E0\nG1 X100 Y100 Z.3\nG1 X110 E2\nG91\nG1 X-5 Y5 E2.5\nG90\nG92 X0 Y0 E0\n\
         G1 X1 Y1 E1\nG92 E5\nG1 X2 E4\n",
    );

    assert_eq!(
        printed(&paths),
        [
            ([100.0, 100.0, 0.3], [110.0, 100.0, 0.3]),
            ([110.0, 100.0, 0.3], [105.0, 105.0, 0.3]),
            ([105.0, 105.0, 0.3], [106.0, 106.0, 0.3]),
        ]
    );
}

#[test]
fn firmware_retraction_moves_nothing_and_loses_nothing() {
    let with = decode("M83\nG1 X0 Y0 Z.2\nG1 X5 E1\nG10\nG1 X9\nG11\nG1 X12 E1\n");
    let without = decode("M83\nG1 X0 Y0 Z.2\nG1 X5 E1\nG1 X9\nG1 X12 E1\n");

    assert_eq!(printed(&with), printed(&without));
    assert_eq!(steps(&with).len(), 3);
}

#[test]
fn an_arc_becomes_a_line_that_never_leaves_it_and_ends_where_it_ends() {
    let paths = decode("M83\nG1 X60 Y50 Z.2\nG2 X50 Y40 I-10 J0 E1\nG3 X50 Y40 J10 Z.4 E3\n");

    let steps = steps(&paths);
    let quarter: Vec<_> = steps
        .iter()
        .filter(|step| step.ends_at == steps[0].ends_at)
        .collect();

    let circle = &steps[quarter.len()..];

    let off = |point: [f64; 3]| ((point[0] - 50.0).hypot(point[1] - 50.0) - 10.0).abs();
    let middle = |step: &tiller_gcode::Step| {
        [0, 1, 2].map(|axis| f64::midpoint(step.from[axis], step.to[axis]))
    };

    assert_eq!(quarter.last().unwrap().to, [50.0, 40.0, 0.2]);
    assert_eq!(circle.last().unwrap().to, [50.0, 40.0, 0.4]);
    assert!(
        quarter
            .iter()
            .all(|step| step.to[0] > 49.9 && step.to[1] < 50.1)
    );
    assert!(circle.len() > 3 * quarter.len());
    assert!(steps.iter().all(|step| off(step.to) < 0.001));
    assert!(steps.iter().all(|step| off(middle(step)) < 0.011));
}

#[test]
fn a_place_nobody_knows_is_not_drawn_from() {
    let paths =
        decode("M83\nG1 X10 E1\nG1 Y10 E1\nG1 X20 E1\nG28 X\nG1 Y30 E1\nG1 X5 E1\nG1 X6 E1\n");

    assert_eq!(
        printed(&paths),
        [
            ([10.0, 10.0, 0.0], [20.0, 10.0, 0.0]),
            ([5.0, 30.0, 0.0], [6.0, 30.0, 0.0]),
        ]
    );
}

#[test]
fn a_named_extruder_is_a_tool_and_what_is_no_tool_is_passed_over() {
    let paths = decode(
        "M83\nG1 X0 Y0 Z.2\nG1 X1 E1\nT3\nG1 X2 E1\nT1000\nT255\nG1 X3 E1\nACTIVATE_EXTRUDER \
         EXTRUDER=extruder1\nG1 X4 E1\nACTIVATE_EXTRUDER EXTRUDER=extruder\nG1 X5 E1\n",
    );

    let tools: Vec<_> = steps(&paths).iter().map(|step| step.tool).collect();

    assert_eq!(tools, [0, 3, 3, 1, 0]);
}

#[test]
fn it_makes_no_difference_in_which_pieces_a_file_arrives() {
    let gcode = "M83\r\nG1 X1 Y2 Z.2\r\n;LAYER_CHANGE\r\nG1 X3.5 E1\r\n;LAYER_CHANGE\r\nG1 Z.4\r\nG3 \
                 X9 Y9 I2 J3 E4";
    let whole = decode(gcode);

    for size in 1..24 {
        let mut decoder = ToolpathDecoder::holding_at_most(PLENTY);

        for piece in gcode.as_bytes().chunks(size) {
            decoder.read(piece);
        }

        let paths = decoder.finish();

        assert_eq!(steps(&paths), steps(&whole), "{size}");
        assert_eq!(paths.layers(), whole.layers(), "{size}");
    }
}

#[test]
fn what_is_printed_is_counted_by_kind_by_tool_and_by_speed() {
    let paths = decode(
        "M83\nG1 X0 Y0 Z.2 F6000\n;TYPE:Skirt\nG1 X30 E1 F1200\nG1 X50\n;TYPE:Bridge infill\nT1\nG1 \
         X60 E1 F2400\n",
    );

    let tally = paths.tally();

    assert_eq!(
        tally.kinds().collect::<Vec<_>>(),
        [(LineKind::Overhang, 10.0), (LineKind::Adhesion, 30.0)]
    );
    assert_eq!(tally.tools().collect::<Vec<_>>(), [(0, 30.0), (1, 10.0)]);
    assert_eq!(
        tally.speeds().collect::<Vec<_>>(),
        [(20.0, 30.0), (40.0, 10.0)]
    );
}
