use super::*;

const WHOLE_PATH: [[f64; 2]; 9] = [
    [10.0, 10.0],
    [110.0, 10.0],
    [210.0, 10.0],
    [210.0, 110.0],
    [110.0, 110.0],
    [10.0, 110.0],
    [10.0, 210.0],
    [110.0, 210.0],
    [210.0, 210.0],
];
const AROUND_A_PART: [[f64; 2]; 9] = [
    [95.0, 85.0],
    [125.0, 85.0],
    [155.0, 85.0],
    [155.0, 140.0],
    [125.0, 140.0],
    [95.0, 140.0],
    [95.0, 195.0],
    [125.0, 195.0],
    [155.0, 195.0],
];
const OUR_MACROS: &str = include_str!("../../../../../klipper/tiller-purge.cfg");
const COMPLETE: &str = "// Mesh Bed Leveling Complete";
const READY: &str = "// Klipper state: Ready";
const A_SECOND: Duration = Duration::from_secs(1);

impl Bench {
    fn without_a_mesh() -> Self {
        Self::with_settings(&json!({}))
    }

    fn with_settings(more: &Value) -> Self {
        let mut status = printer("printing");

        status["bed_mesh"] = cleared();

        for (section, settings) in more.as_object().unwrap() {
            status["configfile"]["settings"][section] = settings.clone();
        }

        let mut bench = Self::live(status);

        bench.says(READY);
        bench
    }

    fn probes(&mut self, places: &[[f64; 2]]) -> Vec<Option<String>> {
        places
            .iter()
            .map(|place| {
                self.says(&probed(*place));
                self.words()
            })
            .collect()
    }

    fn words(&self) -> Option<String> {
        Measuring::of(&self.session).map(|measuring| measuring.words)
    }

    fn share(&self) -> Option<f64> {
        Measuring::of(&self.session).and_then(|measuring| measuring.share)
    }

    fn waits(&mut self, time: Duration) {
        self.now += time;
        self.session.tick(self.now);
    }
}

fn probed([x, y]: [f64; 2]) -> String {
    format!("// probe: at {x:.3},{y:.3} bed will contact at z=0.101000")
}

fn words(all: [&str; 9]) -> Vec<Option<String>> {
    all.map(|words| (!words.is_empty()).then(|| words.to_owned()))
        .into()
}

fn stored(ago: Duration, message: &str) -> Value {
    json!({
        "message": message,
        "time": NOW.saturating_sub(ago).as_secs_f64(),
        "type": "response"
    })
}

fn stored_run(ago: Duration, places: &[[f64; 2]]) -> Vec<Value> {
    std::iter::once(stored(ago, READY))
        .chain(places.iter().map(|place| stored(ago, &probed(*place))))
        .collect()
}

#[test]
fn a_measurement_of_a_macro_is_counted_to_its_end() {
    let mut bench = Bench::live(printer("printing"));

    bench.says("echo: Heating the bed");
    bench.report(&json!({"bed_mesh": cleared()}));

    let told = bench.probes(&WHOLE_PATH);

    assert_eq!(
        told,
        words([
            "",
            "2 of 9 points",
            "3 of 9 points",
            "4 of 9 points",
            "5 of 9 points",
            "6 of 9 points",
            "7 of 9 points",
            "8 of 9 points",
            "9 of 9 points"
        ])
    );
    assert_eq!(bench.share(), Some(1.0));
    assert_eq!(
        MeshBlank::of(&bench.session).unwrap().words,
        "9 of 9 points."
    );

    bench.session.take_changes();
    bench.says(COMPLETE);
    bench.says("// Bed Mesh state has been saved to profile [default]");

    assert!(!bench.session.take_changes().is_about(Topic::Mesh));
    assert_eq!(bench.words().unwrap(), "9 of 9 points");

    bench.report(&json!({"bed_mesh": loaded("default", LOW_FRONT_LEFT)}));

    assert!(bench.session.take_changes().is_about(Topic::Mesh));
    assert_eq!(bench.words(), None);
}

#[test]
fn a_mesh_that_never_comes_is_not_waited_for_and_the_next_measurement_begins_anew() {
    let mut bench = Bench::without_a_mesh();

    bench.probes(&WHOLE_PATH);
    bench.says(COMPLETE);
    bench.waits(Duration::from_secs(2));

    assert_eq!(bench.words(), None);

    bench.probes(&AROUND_A_PART);

    assert_eq!(bench.words().unwrap(), "9 points");

    bench.says(COMPLETE);
    bench.session.take_changes();
    bench.probes(&WHOLE_PATH[..1]);

    assert_eq!(bench.words(), None);
    assert!(bench.session.take_changes().is_about(Topic::Mesh));

    bench.probes(&WHOLE_PATH[1..3]);

    assert_eq!(bench.words().unwrap(), "3 of 9 points");
}

#[test]
fn the_mesh_that_is_there_ends_it_whether_it_or_the_word_comes_first() {
    let mut bench = Bench::live(printer("printing"));

    bench.probes(&WHOLE_PATH[..4]);

    assert_eq!(bench.words(), None);

    bench.session.take_changes();
    bench.report(&json!({"bed_mesh": cleared()}));

    assert!(bench.session.take_changes().is_about(Topic::Mesh));
    assert_eq!(bench.words().unwrap(), "4 of 9 points");

    bench.report(&json!({"bed_mesh": loaded("default", LOW_FRONT_LEFT)}));
    bench.report(&json!({"bed_mesh": cleared()}));

    assert_eq!(bench.words(), None);

    bench.says(COMPLETE);
    bench.probes(&WHOLE_PATH[..2]);

    assert_eq!(bench.words().unwrap(), "2 of 9 points");
}

#[test]
fn an_adaptive_measurement_is_counted_without_a_total() {
    let announcements: [&[&str]; 3] = [
        &[
            "// Found 2 objects",
            "// Original mesh bounds: ((10.0, 10.0),(210.0, 210.0))",
            "// Original probe count: (3,3)",
            "// Adapted mesh bounds: ([95.0, 85.0],[155.0, 195.0])",
            "// Ratio: (0.3, 0.55)",
            "// Adapted probe count: (3,3)",
        ],
        &["// TILLER_MESH: probing around the part, from 95.0,85.0 to 155.0,195.0"],
        &[
            "// Adapted probe count: (3,3)",
            "// Generating new points...",
            "// bed_mesh: generated points\n// Index |  Tool Adjusted  |   Probe",
            "//   0   | (95.0, 85.0)  | (95.0, 85.0)",
        ],
    ];

    for announcement in announcements {
        let mut bench = Bench::without_a_mesh();

        for line in announcement {
            bench.says(line);
        }

        assert_eq!(bench.words(), None, "{announcement:?}");
        assert_eq!(
            bench.probes(&AROUND_A_PART),
            words([
                "1 point", "2 points", "3 points", "4 points", "5 points", "6 points", "7 points",
                "8 points", "9 points"
            ]),
            "{announcement:?}"
        );
        assert_eq!(bench.share(), None);

        bench.says(COMPLETE);
        bench.report(&json!({"bed_mesh": loaded("adaptive-1", LOW_FRONT_LEFT)}));

        assert_eq!(bench.words(), None);
    }
}

#[test]
fn an_adaptive_measurement_that_begins_as_the_whole_one_would_has_no_total_either() {
    let mut bench = Bench::without_a_mesh();

    bench.says("// Adapted probe count: (3,3)");
    bench.probes(&WHOLE_PATH[..4]);

    assert_eq!(bench.words().unwrap(), "4 points");
}

#[test]
fn an_area_nobody_spoke_of_is_known_by_its_rows() {
    let mut bench = Bench::without_a_mesh();

    let told = bench.probes(&AROUND_A_PART);

    assert_eq!(
        told,
        words([
            "", "", "", "", "5 points", "6 points", "7 points", "8 points", "9 points"
        ])
    );
}

#[test]
fn a_total_that_turns_out_wrong_is_taken_back() {
    let mut bench = Bench::without_a_mesh();

    bench.probes(&WHOLE_PATH[..3]);

    assert_eq!(bench.words().unwrap(), "3 of 9 points");

    bench.probes(&[[210.0, 60.0]]);

    assert_eq!(bench.words().unwrap(), "4 points");
    assert_eq!(bench.share(), None);
}

#[test]
fn a_probe_used_for_something_else_is_not_taken_for_a_measurement() {
    let corners = [[10.0, 10.0], [210.0, 10.0], [210.0, 210.0], [10.0, 210.0]];
    let six_screws = [
        [30.0, 30.0],
        [110.0, 30.0],
        [190.0, 30.0],
        [190.0, 190.0],
        [110.0, 190.0],
        [30.0, 190.0],
    ];
    let six_named = json!({"screws_tilt_adjust": {
        "screw1": six_screws[0], "screw1_name": "front left", "screw2": six_screws[1],
        "screw3": six_screws[2], "screw4": six_screws[3], "screw5": six_screws[4],
        "screw6": six_screws[5]
    }});
    let along_the_front = [[10.0, 10.0], [110.0, 10.0], [210.0, 10.0]];
    let around_the_middle = [
        [0.0, 0.0],
        [0.0, 95.0],
        [-77.942, 45.0],
        [-73.612, -42.5],
        [0.0, -70.0],
        [64.952, -37.5],
        [69.282, 40.0],
    ];

    let others: [(&str, Value, &[[f64; 2]], &str); 6] = [
        (
            "Z_TILT_ADJUST",
            json!({"z_tilt": {"points": along_the_front}}),
            &along_the_front,
            "// Making the following Z adjustments:\n// stepper_z = 0.010000",
        ),
        (
            "QUAD_GANTRY_LEVEL",
            json!({"quad_gantry_level": {"points": corners}}),
            &corners,
            "// Actuator Positions:\n// z: 0.010000 z1: 0.010000",
        ),
        (
            "SCREWS_TILT_CALCULATE",
            six_named,
            &six_screws,
            "// 01:20 means 1 full turn and 20 minutes, CW=clockwise, CCW=counter-clockwise",
        ),
        (
            "BED_TILT_CALIBRATE",
            json!({"bed_tilt": {"points": six_screws}}),
            &six_screws,
            "// The above parameters have been applied to the current\n// session.",
        ),
        (
            "DELTA_CALIBRATE",
            json!({"delta_calibrate": {"radius": 100.0}}),
            &around_the_middle,
            "// The SAVE_CONFIG command will update the printer config file",
        ),
        ("PROBE_CALIBRATE", json!({}), &[[10.0, 10.0]], {
            "// Starting manual Z probe. Use TESTZ to adjust position."
        }),
    ];

    for (command, settings, places, last_word) in others {
        let mut bench = Bench::with_settings(&settings);

        bench.session.take_changes();

        for _ in 0..3 {
            let told = bench.probes(places);

            assert!(told.iter().all(Option::is_none), "{command}: {told:?}");

            bench.says(last_word);
        }

        assert_eq!(bench.words(), None, "{command}");
        assert!(
            !bench.session.take_changes().is_about(Topic::Mesh),
            "{command}"
        );

        bench.probes(&WHOLE_PATH[..4]);

        assert_eq!(bench.words().unwrap(), "4 of 9 points", "{command}");
    }
}

#[test]
fn single_probes_and_probes_of_one_place_are_not_taken_for_a_measurement() {
    let mut bench = Bench::without_a_mesh();

    for place in WHOLE_PATH {
        bench.probes(&[place]);
        bench.says("// Result: at 10.000,10.000 estimate contact at z=0.101000");
    }

    assert_eq!(bench.words(), None);

    bench.says("// PROBE_ACCURACY at X:10.000 Y:10.000 Z:5.000 (samples=10 retract=2.000)");

    let told = bench.probes(&[WHOLE_PATH[0]; 10]);

    assert!(told.iter().all(Option::is_none));

    bench.says("// probe accuracy results: maximum 0.1, minimum 0.1, range 0.0");

    for (number, place) in WHOLE_PATH[..3].iter().enumerate() {
        bench.says(&format!(
            "// AXIS_TWIST_COMPENSATION_CALIBRATE: Probing point {} of 3",
            number + 1
        ));
        bench.probes(&[*place]);
    }

    bench.says("// probe: open");

    assert_eq!(bench.words(), None);
}

#[test]
fn a_row_of_places_alone_is_not_enough() {
    let mut bench = Bench::without_a_mesh();

    let row: Vec<_> = (0..9)
        .map(|step| [f64::from(step).mul_add(20.0, 25.0), 90.0])
        .collect();
    let told = bench.probes(&row);

    assert!(told.iter().all(Option::is_none), "{told:?}");
}

#[test]
fn a_place_probed_several_times_and_a_probe_that_tries_again_count_once() {
    let mut bench = Bench::without_a_mesh();

    for [x, y] in &WHOLE_PATH[..3] {
        bench.probes(&[[*x, *y]]);
        bench.says("// Probe samples exceed tolerance. Retrying...");
        bench.probes(&[[x + 0.002, *y]]);
        bench.says("// Failed to verify BLTouch probe is raised; retrying.");
    }

    assert_eq!(bench.words().unwrap(), "3 of 9 points");
}

#[test]
fn an_older_klipper_tells_of_the_nozzle_and_is_understood() {
    let mut bench = Bench::with_settings(&json!({
        "probe": {"x_offset": -25.0, "y_offset": 12.5, "z_offset": 1.5}
    }));

    for [x, y] in &WHOLE_PATH[..5] {
        bench.says(&format!(
            "// probe at {:.3},{:.3} is z=0.100000",
            x + 25.0,
            y - 12.5
        ));
    }

    assert_eq!(bench.words().unwrap(), "5 of 9 points");
}

#[test]
fn a_refusal_and_a_klipper_that_stops_or_goes_end_it() {
    let ends: [fn(&mut Bench); 5] = [
        |bench| bench.says("!! No trigger on probe after full movement"),
        |bench| bench.report(&json!({"webhooks": {"state": "shutdown", "state_message": "M112"}})),
        |bench| bench.hear(&json!({"jsonrpc": "2.0", "method": "notify_klippy_disconnected"})),
        |bench| bench.session.closed(),
        |bench| bench.says(READY),
    ];

    for (number, end) in ends.into_iter().enumerate() {
        let mut bench = Bench::without_a_mesh();

        bench.probes(&WHOLE_PATH[..4]);

        assert!(bench.words().is_some());

        bench.session.take_changes();
        end(&mut bench);

        assert_eq!(bench.words(), None, "{number}");
        assert!(
            bench.session.take_changes().is_about(Topic::Mesh),
            "{number}"
        );
    }
}

#[test]
fn a_measurement_that_falls_silent_is_given_up_at_the_moment_the_session_names() {
    let mut bench = Bench::without_a_mesh();

    bench.probes(&WHOLE_PATH[..4]);

    let due = bench.session.next_tick().unwrap();

    assert!(due <= bench.now + Duration::from_mins(1));

    bench.waits(Duration::from_secs(59));

    assert_eq!(bench.words().unwrap(), "4 of 9 points");

    bench.session.take_changes();
    bench.waits(A_SECOND);

    assert_eq!(bench.words(), None);
    assert!(bench.session.take_changes().is_about(Topic::Mesh));

    bench.probes(&WHOLE_PATH[4..]);

    assert_eq!(bench.words(), None);
}

#[test]
fn a_scan_tells_no_points_and_so_no_number_is_shown() {
    let mut bench = Bench::without_a_mesh();

    bench.says("// Beginning rapid surface scan at height 2.00...");
    bench.says("// Sample hit distance +/- 1.0000mm, time window +/- ms 3.3333");
    bench.waits(Duration::from_mins(5));

    let measuring = Measuring::of(&bench.session).unwrap();

    assert_eq!(
        measuring.words,
        "The probe goes over the whole area without a stop"
    );
    assert_eq!(measuring.share, None);

    bench.says(COMPLETE);
    bench.waits(Duration::from_secs(2));

    assert_eq!(bench.words(), None);
}

#[test]
fn a_fast_scan_pressed_here_stays_one_until_its_answer() {
    let mut bench = Bench::live(printer("standby"));

    let (id, _) = bench.press(MeshDeed::Measure {
        profile: "default".to_owned(),
        way: ProbeWay::FastScan,
    });

    bench.says("// Beginning rapid surface scan at height 2.00...");

    let scanning = bench.words().unwrap();

    bench.says(COMPLETE);

    assert!(scanning.contains("without a stop"));
    assert_eq!(bench.words().unwrap(), scanning);

    bench.answer(&id, &json!("ok"));

    assert_eq!(bench.words(), None);
}

#[test]
fn cartographer_and_scanner_progress_matches_what_each_plugin_prints() {
    let with_section = |section: &str, is_round: bool| {
        let mut status = printer("standby");

        status["bed_mesh"] = cleared();
        status["configfile"]["settings"]
            .as_object_mut()
            .unwrap()
            .remove("probe");
        status["configfile"]["settings"][section] = json!({"x_offset": 0.0, "y_offset": 0.0});

        if is_round {
            status["configfile"]["settings"]["bed_mesh"] = json!({
                "mesh_radius": 100.0,
                "mesh_origin": [0.0, 0.0],
                "round_probe_count": 5
            });
        }

        Bench::live(status)
    };

    let mut cartographer = with_section("cartographer", false);

    let (id, _) = cartographer.press(MeshDeed::Measure {
        profile: "default".to_owned(),
        way: ProbeWay::Scan,
    });
    let measuring = Measuring::of(&cartographer.session).unwrap();

    assert_eq!(
        measuring.words,
        "The probe goes over the whole area without a stop"
    );
    assert_eq!(measuring.share, None);

    cartographer.answer(&id, &json!("ok"));

    assert_eq!(cartographer.words(), None);

    let mut cartographer_elsewhere = with_section("cartographer", false);

    cartographer_elsewhere.says("Interpolating 2 faulty points");

    assert_eq!(cartographer_elsewhere.words(), None);

    cartographer_elsewhere
        .says("// TILLER_MESH: probing around the part, from 40.0,40.0 to 120.0,120.0");

    assert_eq!(
        cartographer_elsewhere.words().unwrap(),
        "The probe goes over the whole area without a stop"
    );

    cartographer_elsewhere.report(&json!({"bed_mesh": loaded("tiller_part", LOW_FRONT_LEFT)}));

    assert_eq!(cartographer_elsewhere.words(), None);

    let mut scanner = with_section("scanner", false);

    scanner.says("// Sampled 420 total points over 1 runs");
    scanner.says("// Samples binned in 25 clusters");
    scanner.says("// Mesh calibration complete");

    assert_eq!(scanner.words(), None);

    scanner.says("// TILLER_MESH: probing around the part, from 40.0,40.0 to 120.0,120.0");

    assert_eq!(
        scanner.words().unwrap(),
        "The probe goes over the whole area without a stop"
    );

    scanner.says("// Sampled 420 total points over 1 runs");
    scanner.says("// Samples binned in 25 clusters");
    scanner.says("// Mesh calibration complete");
    scanner.waits(Duration::from_secs(2));

    assert_eq!(scanner.words(), None);

    let mut round_scanner = with_section("scanner", true);

    let (id, _) = round_scanner.press(MeshDeed::Measure {
        profile: "default".to_owned(),
        way: ProbeWay::Usual,
    });

    round_scanner
        .says("// probe at 0.000,-100.000,2.000 is z=0.100000  - SKIPPED - result not added");

    assert_eq!(round_scanner.words().unwrap(), "Getting to the first point");

    round_scanner.says("// probe at 0.000,-100.000,2.000 is z=0.100000 ");
    round_scanner.says("// probe at -50.000,-50.000,2.000 is z=0.101000 ");

    assert_eq!(round_scanner.words().unwrap(), "2 of 13 points");

    round_scanner.answer(&id, &json!("ok"));

    assert_eq!(round_scanner.words(), None);
}

#[test]
fn an_app_opened_in_the_middle_reads_the_points_it_missed() {
    let mut status = printer("printing");

    status["bed_mesh"] = cleared();

    let mut bench = Bench::live_after(status.clone(), stored_run(A_SECOND, &AROUND_A_PART[..6]));

    assert_eq!(bench.words().unwrap(), "6 points");

    bench.probes(&AROUND_A_PART[5..7]);

    assert_eq!(bench.words().unwrap(), "7 points");

    bench.session.closed();

    assert_eq!(bench.words(), None);

    bench.stored = stored_run(A_SECOND, &WHOLE_PATH[..8]);
    bench.session.opened(NOW);
    bench.converse();

    assert_eq!(bench.words().unwrap(), "8 of 9 points");

    let long_ago = Bench::live_after(status, stored_run(Duration::from_hours(3), &WHOLE_PATH));

    assert_eq!(long_ago.words(), None);
}

#[test]
fn without_its_beginning_a_measurement_is_not_counted() {
    let mut status = printer("printing");

    status["bed_mesh"] = cleared();

    let mut bench = Bench::live(status);

    let told = bench.probes(&AROUND_A_PART);

    assert!(told.iter().all(Option::is_none), "{told:?}");

    bench.says(COMPLETE);
    bench.probes(&AROUND_A_PART);

    assert_eq!(bench.words().unwrap(), "9 points");
}

#[test]
fn the_one_pressed_here_is_told_from_its_first_moment_and_ends_with_its_answer() {
    let mut status = printer("standby");

    status["bed_mesh"] = cleared();

    let mut bench = Bench::live(status);

    let (id, _) = bench.press(measure("default"));

    assert_eq!(bench.words().unwrap(), "Getting to the first point");

    let told = bench.probes(&WHOLE_PATH[..2]);

    assert_eq!(told[0].as_ref().unwrap(), "1 of 9 points");
    assert_eq!(told[1].as_ref().unwrap(), "2 of 9 points");

    bench.answer(&id, &json!("ok"));

    assert_eq!(bench.words(), None);
}

#[test]
fn our_own_macro_announces_its_area_in_the_words_that_are_listened_for() {
    assert!(OUR_MACROS.contains("\"TILLER_MESH: probing around the part, from "));
}
