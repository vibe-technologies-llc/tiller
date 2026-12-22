use serde_json::json;

use crate::{
    klipper::{Motion, Stroke},
    printer::{Call, Printer, Rect, Tool},
    render::render,
};

fn purge(printer: &Printer, call: &Call) -> Motion {
    let rendered = render(printer, call);

    assert!(rendered.purged(), "{rendered:?}");

    Motion::run(printer, &rendered.gcode).unwrap()
}

#[test]
fn the_active_extruder_sets_the_numbers() {
    let mut printer = Printer::cartesian(300.0, 300.0);
    let mut second = Tool::with_nozzle("extruder1", 0.8);

    second.filament = 2.85;
    printer.tools[0].can_extrude = false;
    printer.tools.push(second);
    printer.active_tool = "extruder1";

    let motion = purge(&printer, &Call::with(&[("FLOW", "10")]));
    let volume = motion.pushed() * printer.tool().filament_area();
    let seconds: f64 = motion.deposits().map(Stroke::seconds).sum();

    assert!((motion.pushed() - 30.0).abs() < 0.001);
    assert!((volume / seconds - 10.0).abs() < 0.1);
}

#[test]
fn a_retracted_start_is_made_up_for_in_one_place_and_in_pushes_klipper_takes() {
    let printer = Printer::cartesian(235.0, 235.0);

    let motion = purge(&printer, &Call::with(&[("TIP_DISTANCE", "120")]));
    let still: Vec<f64> = motion
        .deposits()
        .take_while(|stroke| !stroke.moves_sideways())
        .map(Stroke::filament)
        .collect();

    assert_eq!(still.len(), 3);
    assert!((still.iter().sum::<f64>() - 120.0).abs() < 0.001);
    assert!((motion.pushed() - 150.0).abs() < 0.001);
}

#[test]
fn a_blob_grows_under_a_rising_nozzle_in_one_place() {
    let printer = Printer::cartesian(235.0, 235.0);

    let motion = purge(
        &printer,
        &Call::with(&[("STYLE", "blob"), ("LENGTH", "80")]),
    );
    let heights: Vec<f64> = motion.deposits().map(|stroke| stroke.to[2]).collect();
    let area = motion.deposit_area();

    assert_eq!(area.minimum, area.maximum);
    assert_eq!(heights.len(), 2);
    assert!(heights.is_sorted());
    assert!(heights[1] > 3.0);
}

#[test]
fn a_purge_ends_with_a_retract_a_wipe_and_a_hop() {
    let printer = Printer::cartesian(235.0, 235.0);

    for style in ["line", "blob"] {
        let motion = purge(&printer, &Call::with(&[("STYLE", style)]));
        let [.., retract, wipe, hop] = motion.strokes.as_slice() else {
            panic!("too few moves");
        };

        assert!((retract.filament() + 0.5).abs() < 0.001);
        assert!(retract.travel().abs() < 0.001);
        assert!(wipe.moves_sideways() && wipe.filament() == 0.0);
        assert!(wipe.speed > 100.0);
        assert!((hop.to[2] - hop.from[2] - 2.0).abs() < 0.001);
    }
}

#[test]
fn no_retract_is_sent_when_none_is_wanted() {
    let printer = Printer::cartesian(235.0, 235.0);

    let motion = purge(&printer, &Call::with(&[("RETRACT", "0")]));

    assert!(motion.pulled().abs() < f64::EPSILON);
}

#[test]
fn firmware_retraction_makes_no_difference() {
    let plain = Printer::cartesian(235.0, 235.0);
    let mut retracting = plain.clone();

    retracting.extras.insert(
        "firmware_retraction".to_owned(),
        json!({"retract_length": 0.8, "retract_speed": 35.0}),
    );

    assert_eq!(
        render(&plain, &Call::default()),
        render(&retracting, &Call::default())
    );
}

#[test]
fn a_line_too_long_for_the_bed_is_folded() {
    let printer = Printer::cartesian(100.0, 100.0);

    let motion = purge(&printer, &Call::with(&[("LENGTH", "60")]));
    let area = motion.deposit_area();
    let longest = motion.deposits().map(Stroke::travel).fold(0.0, f64::max);

    assert!((motion.pushed() - 60.0).abs() < 0.001);
    assert!(area.maximum[1] - area.minimum[1] > 1.0);
    assert!(longest <= 90.0);
}

#[test]
fn a_travel_starts_by_rising_clear_of_the_bed() {
    let mut printer = Printer::cartesian(235.0, 235.0);

    printer.gcode.position[2] = 0.0;

    let motion = purge(&printer, &Call::default());

    assert!(!motion.strokes[0].moves_sideways());
    assert!((motion.strokes[0].to[2] - 2.8).abs() < 0.001);
}

#[test]
fn a_nozzle_that_is_already_high_comes_down_only_beside_the_part() {
    let part = Rect::new([80.0, 80.0], [150.0, 150.0]);
    let mut printer = Printer::cartesian(235.0, 235.0).with_parts(&[part]);

    printer.gcode.position[2] = 60.0;

    let motion = purge(&printer, &Call::default());
    let travel = motion
        .strokes
        .iter()
        .find(|stroke| stroke.moves_sideways())
        .unwrap();

    assert!((travel.lowest() - 60.0).abs() < 0.001);
}
