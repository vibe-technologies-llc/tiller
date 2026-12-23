use serde_json::json;

use crate::{
    klipper::Motion,
    printer::{Call, Printer, Rect},
    render::render,
};

fn purge(printer: &Printer, call: &Call, expected: &str) -> Rect {
    let rendered = render(printer, call);

    assert!(rendered.says(expected), "{rendered:?}");

    Motion::run(printer, &rendered.gcode)
        .unwrap()
        .deposit_area()
}

#[test]
fn the_front_of_the_part_is_tried_first() {
    let part = Rect::new([80.0, 80.0], [120.0, 120.0]);
    let printer = Printer::cartesian(235.0, 235.0).with_parts(&[part]);

    let area = purge(&printer, &Call::default(), "in front of the part");
    let middle = f64::midpoint(area.minimum[0], area.maximum[0]);

    assert!((69.0..70.0).contains(&area.maximum[1]), "{area:?}");
    assert!((middle - 100.0).abs() < 0.01);
}

#[test]
fn the_other_sides_follow_when_the_front_is_taken() {
    let sides = [
        (Rect::new([80.0, 2.0], [120.0, 120.0]), "left of the part"),
        (Rect::new([2.0, 2.0], [120.0, 120.0]), "right of the part"),
        (Rect::new([2.0, 2.0], [233.0, 120.0]), "behind the part"),
    ];

    for (part, side) in sides {
        let printer = Printer::cartesian(235.0, 235.0).with_parts(&[part]);

        for style in ["line", "blob"] {
            let area = purge(&printer, &Call::with(&[("STYLE", style)]), side);

            assert!(area.gap_to(&part) >= 10.0, "{side}: {area:?}");
        }
    }
}

#[test]
fn a_full_bed_is_not_purged_and_says_so() {
    let part = Rect::new([2.0, 2.0], [233.0, 233.0]);
    let printer = Printer::cartesian(235.0, 235.0).with_parts(&[part]);

    let rendered = render(&printer, &Call::default());

    assert!(rendered.says("nothing was purged"));
    assert!(!rendered.purged());
    assert_eq!(rendered.refusal, None);
}

#[test]
fn an_excluded_object_still_counts() {
    let parts = [
        Rect::new([100.0, 40.0], [120.0, 60.0]),
        Rect::new([100.0, 100.0], [120.0, 120.0]),
    ];
    let mut printer = Printer::cartesian(235.0, 235.0).with_parts(&parts);

    printer.excluded.push("PART_0".to_owned());

    let area = purge(&printer, &Call::default(), "in front of the part");

    assert!(area.maximum[1] < 30.0);
}

#[test]
fn an_unlabelled_file_is_placed_by_the_bounds_measured_from_it() {
    let part = Rect::new([80.0, 80.0], [120.0, 120.0]);
    let printer = Printer::cartesian(235.0, 235.0);

    let labelled = printer.clone().with_parts(&[part]);
    let measured = Call::default().measured("plates/benchy.gcode", part);

    assert_eq!(
        purge(&printer, &measured, "in front of the part"),
        purge(&labelled, &Call::default(), "in front of the part")
    );
}

#[test]
fn bounds_measured_from_another_file_are_not_used() {
    let part = Rect::new([80.0, 80.0], [120.0, 120.0]);
    let printer = Printer::cartesian(235.0, 235.0);
    let mut idle = printer.clone();
    let mut without_statistics = printer.clone();
    let mut sliced_again = printer.clone();

    idle.filename = Some(String::new());
    without_statistics.filename = None;
    sliced_again.file_size += 1;

    let cases = [
        (&printer, "benchy.gcode"),
        (&printer, ""),
        (&idle, ""),
        (&without_statistics, "plates/benchy.gcode"),
        (&sliced_again, "plates/benchy.gcode"),
    ];

    for (printer, file) in cases {
        let measured = Call::default().measured(file, part);
        let area = purge(printer, &measured, "at the front edge of the bed");

        assert!((5.0..6.0).contains(&area.minimum[1]), "{area:?}");
    }
}

#[test]
fn what_was_measured_past_the_outlines_counts_with_them() {
    let part = Rect::new([80.0, 80.0], [120.0, 120.0]);
    let brim = part.grown([20.0; 4]);
    let printer = Printer::cartesian(235.0, 235.0).with_parts(&[part]);

    let area = purge(
        &printer,
        &Call::default().measured("plates/benchy.gcode", brim),
        "in front of the part",
    );

    assert!((49.0..50.0).contains(&area.maximum[1]), "{area:?}");
}

#[test]
fn outlines_past_what_was_measured_count_with_it() {
    let part = Rect::new([80.0, 80.0], [120.0, 120.0]);
    let measured = Rect::new([90.0, 100.0], [110.0, 110.0]);
    let printer = Printer::cartesian(235.0, 235.0).with_parts(&[part]);

    let area = purge(
        &printer,
        &Call::default().measured("plates/benchy.gcode", measured),
        "in front of the part",
    );

    assert!((69.0..70.0).contains(&area.maximum[1]), "{area:?}");
}

#[test]
fn a_brim_measured_in_another_file_does_not_widen_labelled_parts() {
    let part = Rect::new([80.0, 80.0], [120.0, 120.0]);
    let printer = Printer::cartesian(235.0, 235.0).with_parts(&[part]);

    let elsewhere = Call::default().measured("other.gcode", part.grown([40.0; 4]));

    assert_eq!(
        render(&printer, &elsewhere),
        render(&printer, &Call::default())
    );
}

#[test]
fn an_object_without_an_outline_leaves_only_the_front_edge() {
    let mut printer = Printer::cartesian(235.0, 235.0);

    printer.objects = Some(json!([
        {"name": "KNOWN", "polygon": [[80.0, 80.0], [120.0, 80.0], [100.0, 120.0]]},
        {"name": "UNKNOWN", "center": [40.0, 40.0]},
    ]));

    let area = purge(&printer, &Call::default(), "at the front edge of the bed");

    assert!((5.0..6.0).contains(&area.minimum[1]), "{area:?}");

    printer.objects = Some(json!([
        {"name": "KNOWN", "polygon": [[80.0, 8.0], [120.0, 8.0], [100.0, 120.0]]},
        {"name": "UNKNOWN"},
    ]));

    assert!(render(&printer, &Call::default()).says("nothing was purged"));
}

#[test]
fn an_empty_list_of_objects_is_no_label() {
    let printer = Printer::cartesian(235.0, 235.0).with_parts(&[]);

    purge(&printer, &Call::default(), "at the front edge of the bed");
}

#[test]
fn an_outline_that_is_no_number_never_reaches_the_gcode() {
    for wrong in ["nan", "inf", "-inf", "1e300", "-1e300"] {
        let mut printer = Printer::cartesian(235.0, 235.0);

        printer.objects = Some(json!([
            {"name": "BROKEN", "polygon": [[80.0, 80.0], [wrong, 90.0], [100.0, wrong]]},
        ]));

        for style in ["line", "blob"] {
            let rendered = render(&printer, &Call::with(&[("STYLE", style)]));

            Motion::run(&printer, &rendered.gcode).unwrap();

            for line in rendered.gcode {
                assert!(!line.contains("nan") && !line.contains("inf"), "{line}");
            }
        }
    }
}

#[test]
fn a_moved_origin_moves_the_bed_with_it() {
    let part = Rect::new([80.0, 80.0], [120.0, 120.0]);
    let mut printer = Printer::cartesian(235.0, 235.0).with_parts(&[part]);

    printer.gcode.base = [0.0, -70.0, 0.15, 0.0];

    let area = purge(&printer, &Call::default(), "left of the part");

    assert!(area.maximum[0] < 70.0);
    assert!(area.minimum[1] >= 5.0);
}

#[test]
fn a_delta_purges_inside_its_circle_with_or_without_a_known_part() {
    let part = Rect::new([-30.0, -30.0], [30.0, 30.0]);
    let bare = Printer::delta(100.0);

    let labelled = bare.clone().with_parts(&[part]);

    let beside = purge(&labelled, &Call::default(), "in front of the part");
    let edge = purge(&bare, &Call::default(), "at the front edge of the bed");

    assert!((-41.0..-40.0).contains(&beside.maximum[1]), "{beside:?}");
    assert!(edge.maximum[1] < -60.0, "{edge:?}");

    for corner in beside.corners().into_iter().chain(edge.corners()) {
        assert!(corner[0].hypot(corner[1]) <= 95.0);
    }
}

#[test]
fn a_delta_comes_down_out_of_its_cone_whatever_the_height_offset() {
    let mut printer = Printer::delta(100.0);

    printer.gcode.base[2] = 5.0;

    let rendered = render(&printer, &Call::default());
    let motion = Motion::run(&printer, &rendered.gcode).unwrap();

    assert!((219.0..220.0).contains(&motion.strokes[0].to[2]));
}

#[test]
fn a_rotary_delta_comes_down_before_it_travels() {
    let mut printer = Printer::delta(100.0);

    printer.kinematics = "rotary_delta";
    printer.cone_start_z = None;

    let rendered = render(&printer, &Call::default());
    let motion = Motion::run(&printer, &rendered.gcode).unwrap();

    assert!((motion.strokes[0].to[2] - 2.8).abs() < 0.001);
}
