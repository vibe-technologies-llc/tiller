use proptest::{prelude::*, sample::select};
use serde_json::{Value, json};
use tiller_macros::{TIMELAPSE, time_lapse_setup};
use tiller_protocol::calls::timelapse::{ParkPosition, TimelapseSettings};

use crate::{
    jinja2::{assert_rendered_alike, is_importable},
    klipper::Motion,
    printer::{Call, Printer},
    render::{Rendered, render_macro},
    soundness::{ROUNDING, assert_plain_numbers, assert_restored, printers, thorough},
};

const TAKE_FRAME: &str = "TIMELAPSE_TAKE_FRAME";
const PLACES: [ParkPosition; 8] = [
    ParkPosition::Center,
    ParkPosition::FrontLeft,
    ParkPosition::FrontRight,
    ParkPosition::BackLeft,
    ParkPosition::BackRight,
    ParkPosition::Custom,
    ParkPosition::XOnly,
    ParkPosition::YOnly,
];

fn parking_at(place: ParkPosition) -> Call {
    Call::default()
        .set("enable", true)
        .set("park", true)
        .set("park_position", place.as_str())
}

fn asked_for_a_frame_without_moving(printer: &Printer, call: &Call) -> bool {
    render_macro(TAKE_FRAME, printer, call).gcode == ["_TIMELAPSE_NEW_FRAME HYPERLAPSE=False"]
}

fn narrows_at_this_height(printer: &Printer) -> bool {
    let from = printer.cone_start_z.unwrap_or(printer.axis_maximum[2]);

    printer.kinematics == "rotary_delta" || printer.gcode.position[2] >= from - 0.01
}

fn call_of(script: &str) -> Call {
    let words: Vec<(&str, &str)> = script
        .split(' ')
        .skip(1)
        .map(|word| word.split_once('=').unwrap())
        .collect();

    Call::with(&words)
}

#[test]
fn as_delivered_the_macro_does_nothing_at_all() {
    let rendered = render_macro(
        TAKE_FRAME,
        &Printer::cartesian(235.0, 235.0),
        &Call::default(),
    );

    assert_eq!(rendered, Rendered::default());
}

#[test]
fn the_nozzle_stays_where_it_is_unless_parking_is_turned_on() {
    let printer = Printer::cartesian(235.0, 235.0);

    assert!(asked_for_a_frame_without_moving(
        &printer,
        &Call::default().set("enable", true)
    ));
    assert!(!asked_for_a_frame_without_moving(
        &printer,
        &parking_at(ParkPosition::Center)
    ));
}

#[test]
fn the_nozzle_is_never_parked_unhomed_paused_without_a_print_or_where_a_delta_narrows() {
    let printer = Printer::cartesian(235.0, 235.0);
    let mut unhomed = printer.clone();
    let mut idle = printer.clone();
    let mut without_a_card = printer.clone();

    unhomed.homed_axes = "xy";
    idle.job = "standby";
    without_a_card.filename = None;

    let mut above_the_cone = Printer::delta(110.0);

    above_the_cone.gcode.position = [3.0, 4.0, 260.0, 7.0];

    let kept_still = printer.paused_in_every_way().into_iter().chain([
        unhomed,
        idle,
        without_a_card,
        above_the_cone,
    ]);

    for printer in kept_still {
        for place in PLACES {
            assert!(asked_for_a_frame_without_moving(
                &printer,
                &parking_at(place)
            ));
        }
    }
}

#[test]
fn a_cold_nozzle_is_parked_without_pulling_filament() {
    let mut printer = Printer::cartesian(235.0, 235.0);

    printer.tools[0].can_extrude = false;

    let rendered = render_macro(TAKE_FRAME, &printer, &parking_at(ParkPosition::BackLeft));
    let motion = Motion::run(&printer, &rendered.gcode).unwrap();

    assert!((motion.pulled() + motion.pushed()).abs() < f64::EPSILON);
    assert_eq!(motion.frames_at.len(), 1);
}

#[test]
fn the_retraction_of_the_firmware_is_made_as_plain_moves_since_nobody_can_tell_whether_it_is_retracted()
 {
    let mut printer = Printer::cartesian(235.0, 235.0);

    printer.extras.insert(
        "firmware_retraction".to_owned(),
        json!({
            "retract_length": 0.8,
            "retract_speed": 40.0,
            "unretract_extra_length": 0.1,
            "unretract_speed": 30.0,
        }),
    );

    let call = parking_at(ParkPosition::BackLeft).set("fw_retract", true);
    let rendered = render_macro(TAKE_FRAME, &printer, &call);
    let motion = Motion::run(&printer, &rendered.gcode).unwrap();

    assert!((motion.pulled() - 0.8).abs() < ROUNDING);
    assert!((motion.pushed() - 0.9).abs() < ROUNDING);
}

#[test]
fn each_place_is_where_its_name_says() {
    let printer = Printer::cartesian(200.0, 100.0);
    let at = |place| {
        let call = parking_at(place)
            .set("custom_x", 30.0)
            .set("custom_y", 500.0)
            .set("custom_dz", 5.0);
        let rendered = render_macro(TAKE_FRAME, &printer, &call);
        let [x, y, z, _] = Motion::run(&printer, &rendered.gcode).unwrap().frames_at[0];

        [x, y, z].map(f64::round)
    };

    assert_eq!(at(ParkPosition::Center), [100.0, 50.0, 11.0]);
    assert_eq!(at(ParkPosition::FrontLeft), [0.0, 0.0, 10.0]);
    assert_eq!(at(ParkPosition::BackRight), [200.0, 100.0, 10.0]);
    assert_eq!(at(ParkPosition::Custom), [30.0, 100.0, 15.0]);
    assert_eq!(at(ParkPosition::XOnly), [30.0, 50.0, 15.0]);
    assert_eq!(at(ParkPosition::YOnly), [100.0, 100.0, 15.0]);
}

#[test]
fn what_the_server_hands_over_is_taken_over_by_the_macro() {
    let settings = TimelapseSettings {
        enabled: true,
        parkhead: true,
        parkpos: ParkPosition::FrontRight,
        park_custom_pos_x: -12.5,
        park_time: 10.0,
        stream_delay_compensation: 10.0,
        ..TimelapseSettings::default()
    };

    let rendered = render_macro(
        "_SET_TIMELAPSE_SETUP",
        &Printer::cartesian(235.0, 235.0),
        &call_of(&time_lapse_setup(&settings)),
    );

    assert_eq!(rendered.refusal, None);
    assert_eq!(rendered.gcode.len(), 14);

    for expected in [
        "enable VALUE=True",
        "park VALUE=True",
        "park_position VALUE=\"'front_right'\"",
        "custom_x VALUE=-12.500",
        "hold_seconds VALUE=20.000",
        "fw_retract VALUE=False",
    ] {
        let line = format!("SET_GCODE_VARIABLE MACRO=TIMELAPSE_TAKE_FRAME VARIABLE={expected}");

        assert!(rendered.gcode.contains(&line), "{line}: {rendered:?}");
    }
}

#[test]
fn every_setting_the_server_accepts_is_accepted_by_the_macro() {
    let limits = |choose: fn(f64, f64) -> f64| {
        TimelapseSettings::default()
            .numbers()
            .map(|number| (number.setting, json!(choose(number.least, number.most))))
    };

    for extreme in [limits(|least, _| least), limits(|_, most| most)] {
        let mut told = serde_json::to_value(TimelapseSettings::default()).unwrap();

        for (setting, value) in extreme {
            told[setting] = match (&told[setting], value.as_f64()) {
                (Value::Number(before), Some(number)) if before.is_u64() => {
                    json!(format!("{number:.0}").parse::<u64>().unwrap())
                }

                _ => value,
            };
        }

        let settings: TimelapseSettings = serde_json::from_value(told).unwrap();
        let rendered = render_macro(
            "_SET_TIMELAPSE_SETUP",
            &Printer::cartesian(235.0, 235.0),
            &call_of(&time_lapse_setup(&settings)),
        );

        assert_eq!(rendered.refusal, None);
    }
}

#[test]
fn a_setting_that_is_none_is_refused_by_name() {
    let printer = Printer::cartesian(235.0, 235.0);

    for (name, value) in [
        ("ENABLE", "perhaps"),
        ("PARK_POS", "ceiling"),
        ("PARK_TIME", "nan"),
        ("PARK_TIME", "3600"),
        ("TRAVEL_SPEED", "0"),
        ("CUSTOM_POS_DZ", "-3"),
    ] {
        let rendered = render_macro(
            "_SET_TIMELAPSE_SETUP",
            &printer,
            &Call::with(&[(name, value)]),
        );

        assert!(rendered.refusal.is_some_and(|words| words.contains(name)));
    }
}

#[test]
fn the_server_is_only_ever_told_and_never_waited_for() {
    let printer = Printer::cartesian(235.0, 235.0);
    let called = |name, params: &[(&str, &str)]| {
        let rendered = render_macro(name, &printer, &Call::with(params));

        assert_eq!(rendered.gcode, Vec::<String>::new());

        rendered.called
    };

    assert_eq!(
        called("_TIMELAPSE_NEW_FRAME", &[("HYPERLAPSE", "True")]),
        [(
            "timelapse_newframe".to_owned(),
            json!({"hyperlapse": "True"})
        )]
    );
    assert_eq!(
        called("HYPERLAPSE", &[("ACTION", "start"), ("CYCLE", "12.5")]),
        [("timelapse_hyperlapse".to_owned(), json!({"cycle": 12.5}))]
    );
    assert_eq!(
        called("HYPERLAPSE", &[("ACTION", "STOP")]),
        [("timelapse_hyperlapse".to_owned(), json!({"cycle": 0}))]
    );
    assert_eq!(
        called("TIMELAPSE_RENDER", &[]),
        [("timelapse_render".to_owned(), json!({}))]
    );
}

#[test]
fn the_real_jinja2_renders_the_same_frames() {
    if !is_importable() {
        eprintln!("skipped: python3 cannot import jinja2");
        return;
    }

    let mut cold = Printer::cartesian(120.0, 120.0);
    let mut high = Printer::delta(110.0);

    cold.tools[0].can_extrude = false;
    cold.gcode.base = [10.0, -20.0, 0.12, 3.0];
    high.gcode.position = [3.0, 4.0, 260.0, 7.0];

    let printers = Printer::cartesian(235.0, 235.0)
        .paused_in_every_way()
        .into_iter()
        .chain([Printer::cartesian(235.0, 235.0), cold, high]);

    let mut cases = Vec::new();

    for printer in printers {
        for place in PLACES {
            cases.push((TAKE_FRAME, printer.clone(), parking_at(place)));
            cases.push((
                TAKE_FRAME,
                printer.clone(),
                parking_at(place).set("verbose", true).set("custom_dz", 4.5),
            ));
        }

        for (name, params) in [
            (TAKE_FRAME, vec![("HYPERLAPSE", "True")]),
            ("_TIMELAPSE_NEW_FRAME", vec![]),
            ("_TIMELAPSE_NEW_FRAME", vec![("HYPERLAPSE", "True")]),
            ("HYPERLAPSE", vec![("ACTION", "start"), ("CYCLE", "12.5")]),
            ("HYPERLAPSE", vec![("ACTION", "wait")]),
            ("HYPERLAPSE", vec![("ACTION", "START"), ("CYCLE", "nan")]),
            ("TIMELAPSE_RENDER", vec![]),
            ("_SET_TIMELAPSE_SETUP", vec![("PARK_POS", "Center")]),
            ("_SET_TIMELAPSE_SETUP", vec![("PARK_TIME", "x")]),
        ] {
            cases.push((name, printer.clone(), Call::with(&params)));
        }

        cases.push((
            "_SET_TIMELAPSE_SETUP",
            printer.clone(),
            call_of(&time_lapse_setup(&TimelapseSettings::default())),
        ));
    }

    assert_rendered_alike(TIMELAPSE, &cases);
}

proptest! {
    #![proptest_config(thorough())]

    #[test]
    fn a_parked_frame_leaves_the_print_exactly_where_it_was(
        printer in printers(),
        place in select(PLACES.to_vec()),
        custom in [-600.0..600.0, -600.0..600.0, 0.0..100.0],
        filament in [0.0..20.0, 0.0..20.0],
        held in 0.0..30.0,
    ) {
        let before = printer.gcode.position;
        let lowest = before[2];

        let call = parking_at(place)
            .set("custom_x", custom[0])
            .set("custom_y", custom[1])
            .set("custom_dz", custom[2])
            .set("retract_distance", filament[0])
            .set("extrude_distance", filament[1])
            .set("hold_seconds", held);

        let rendered = render_macro(TAKE_FRAME, &printer, &call);

        assert_plain_numbers(&rendered);

        if rendered.gcode.len() == 1 {
            assert!(narrows_at_this_height(&printer));
            return Ok(());
        }

        let motion = Motion::run(&printer, &rendered.gcode).unwrap();
        let after = motion.state.position;

        assert_restored(&printer.gcode, &motion.state);
        assert_eq!(motion.frames_at.len(), 1);
        assert!((motion.held_for - f64::min(held, 20.0)).abs() < 0.001);
        assert!((0..3).all(|axis| (before[axis] - after[axis]).abs() < 0.000_000_1));

        for stroke in motion.strokes {
            assert!(stroke.lowest() >= lowest - ROUNDING);
        }
    }
}
