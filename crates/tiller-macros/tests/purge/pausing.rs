use std::collections::{BTreeMap, HashMap};

use proptest::{prelude::*, sample::select};
use serde_json::{Value, json};
use tiller_macros::{PAUSE, SHIPPED};

use crate::{
    jinja2::{assert_rendered_alike, is_importable},
    klipper::{Motion, Refusal, Stroke},
    printer::{Call, GcodeState, Printer, Rect},
    render::{is_a_macro, render_macro},
    section::MacroSection,
    soundness::{ROUNDING, assert_plain_numbers, assert_restored, printers, thorough},
};

const PLACES: [&str; 7] = [
    "back",
    "back_left",
    "back_right",
    "front",
    "front_left",
    "front_right",
    "custom",
];
const EXACT: f64 = 0.000_000_1;

#[derive(Debug, PartialEq)]
enum Trouble {
    Refused(String),
    Impossible(Refusal),
}

#[derive(Clone)]
struct Klipper {
    printer: Printer,
    variables: BTreeMap<String, Value>,
    saved: HashMap<String, GcodeState>,
    strokes: Vec<Stroke>,
    said: Vec<String>,
    commands: Vec<String>,
    is_heating: bool,
    is_cooling_the_part: bool,
}

impl Klipper {
    fn printing(printer: Printer) -> Self {
        let mut klipper = Self {
            printer,
            variables: BTreeMap::new(),
            saved: HashMap::new(),
            strokes: Vec::new(),
            said: Vec::new(),
            commands: Vec::new(),
            is_heating: true,
            is_cooling_the_part: true,
        };

        klipper.set_paused(false);
        klipper
    }

    fn with(mut self, settings: &[(&str, Value)]) -> Self {
        for (name, value) in settings {
            self.variables.insert((*name).to_owned(), value.clone());
        }

        self
    }

    fn is_paused(&self) -> bool {
        self.printer.extras["pause_resume"]["is_paused"] == json!(true)
    }

    fn set_paused(&mut self, is_paused: bool) {
        self.printer
            .extras
            .insert("pause_resume".to_owned(), json!({"is_paused": is_paused}));
    }

    fn position(&self) -> [f64; 4] {
        self.printer.gcode.position
    }

    fn heat(&mut self, is_hot: bool) {
        for tool in &mut self.printer.tools {
            tool.can_extrude = is_hot;
        }
    }

    fn variable(&self, name: &str) -> Value {
        self.variables
            .get(name)
            .cloned()
            .unwrap_or_else(|| MacroSection::read(PAUSE).variables()[name].clone())
    }

    fn remembers_nothing(&self) -> bool {
        self.variable("pulled_mm") == json!(0.0)
            && self.variable("pulled_from") == json!("")
            && self.variable("way_back") == json!([])
            && self.variable("left_object") == json!("")
    }

    fn does(&mut self, line: &str) -> Vec<Stroke> {
        self.strokes.clear();
        self.commands.clear();
        self.said.clear();
        self.run(line).unwrap();
        self.strokes.clone()
    }

    fn run(&mut self, line: &str) -> Result<(), Trouble> {
        let (name, rest) = line.split_once(' ').unwrap_or((line, ""));

        if !is_a_macro(name) {
            self.commands.push(line.to_owned());
            return self.builtin(name, rest);
        }

        let call = Call {
            params: rest
                .split_whitespace()
                .map(|word| word.split_once('=').unwrap())
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            variables: self.variables.clone(),
        };
        let rendered = render_macro(name, &self.printer, &call);

        assert_plain_numbers(&rendered);
        self.said.extend(rendered.messages);

        if let Some(words) = rendered.refusal {
            return Err(Trouble::Refused(words));
        }

        rendered.gcode.iter().try_for_each(|line| self.run(line))
    }

    fn builtin(&mut self, name: &str, rest: &str) -> Result<(), Trouble> {
        match name {
            "TILLER_PAUSE_BASE" => self.pause(),
            "TILLER_RESUME_BASE" => return self.resume(rest),

            "TILLER_CANCEL_PRINT_BASE" => {
                self.set_paused(false);
                self.printer.job = "cancelled";
            }

            "CLEAR_PAUSE" => self.set_paused(false),
            "TURN_OFF_HEATERS" => self.is_heating = false,
            "M107" => self.is_cooling_the_part = false,
            "EXCLUDE_OBJECT_END" => self.set_object(Value::Null),

            "EXCLUDE_OBJECT_START" => {
                self.set_object(json!(rest.trim_start_matches("NAME=").trim_matches('"')));
            }

            "SET_GCODE_VARIABLE" => self.set_variable(rest),
            _ => return self.moves(&format!("{name} {rest}")),
        }

        Ok(())
    }

    fn pause(&mut self) {
        if self.is_paused() {
            self.said.push("Print already paused".to_owned());
            return;
        }

        self.saved
            .insert("PAUSE_STATE".to_owned(), self.printer.gcode.clone());
        self.set_paused(true);

        if self.printer.job == "printing" {
            self.printer.job = "paused";
        }
    }

    fn resume(&mut self, rest: &str) -> Result<(), Trouble> {
        if !self.is_paused() {
            self.said
                .push("Print is not paused, resume aborted".to_owned());
            return Ok(());
        }

        let speed = rest.strip_prefix("VELOCITY=").unwrap_or("50.0000");

        self.moves(&format!(
            "RESTORE_GCODE_STATE NAME=PAUSE_STATE MOVE=1 MOVE_SPEED={speed}"
        ))?;
        self.set_paused(false);
        self.printer.job = "printing";
        Ok(())
    }

    fn set_object(&mut self, object: Value) {
        self.printer
            .extras
            .get_mut("exclude_object")
            .expect("no object was labelled")["current_object"] = object;
    }

    fn set_variable(&mut self, rest: &str) {
        let (place, value) = rest.split_once(" VALUE=").unwrap();
        let name = place
            .strip_prefix("MACRO=_TILLER_STEP_ASIDE VARIABLE=")
            .unwrap();
        let literal = value.trim_matches('"').replace('\'', "\"");

        assert!(MacroSection::read(PAUSE).variables().contains_key(name));

        self.variables
            .insert(name.to_owned(), serde_json::from_str(&literal).unwrap());
    }

    fn moves(&mut self, line: &str) -> Result<(), Trouble> {
        let motion = Motion::run_after(
            &self.printer,
            &[line.trim_end().to_owned()],
            std::mem::take(&mut self.saved),
        )
        .map_err(Trouble::Impossible)?;

        self.printer.gcode = motion.state;
        self.saved = motion.saved;
        self.strokes.extend(motion.strokes);
        Ok(())
    }

    fn goes_on_printing(&mut self) {
        self.printer.file_position += 5000;
    }
}

fn bed() -> Printer {
    Printer::cartesian(235.0, 235.0)
}

fn round_bed() -> Printer {
    let mut printer = Printer::delta(110.0);

    printer.gcode.position = [-31.0, 42.0, 12.4, 88.0];
    printer
}

fn awkward(mut printer: Printer) -> Printer {
    let state = &mut printer.gcode;

    state.base = [7.0, -9.0, 0.13, 61.0];
    state.absolute_coordinates = false;
    state.absolute_extrude = false;
    state.speed_factor = 1.3 / 60.0;
    state.extrude_factor = 0.93;
    printer
}

fn at_height(mut printer: Printer, height: f64) -> Printer {
    printer.gcode.position[2] = height;
    printer
}

fn pulled(strokes: &[Stroke]) -> f64 {
    strokes
        .iter()
        .map(|stroke| (-stroke.filament()).max(0.0))
        .sum()
}

fn pushed(strokes: &[Stroke]) -> f64 {
    strokes
        .iter()
        .map(|stroke| stroke.filament().max(0.0))
        .sum()
}

fn assert_back(before: &GcodeState, klipper: &Klipper) {
    let after = &klipper.printer.gcode;

    assert_restored(before, after);

    for axis in 0..4 {
        assert!(
            (before.position[axis] - after.position[axis]).abs() < EXACT,
            "{before:?} {after:?}"
        );
    }
}

fn assert_cancelled(klipper: &Klipper) {
    assert_eq!(klipper.printer.job, "cancelled");
    assert!(!klipper.is_paused());
    assert!(!klipper.is_heating);
    assert!(!klipper.is_cooling_the_part);
    assert!(klipper.remembers_nothing());
}

fn refusal_of(klipper: &mut Klipper, line: &str) -> String {
    let strokes = klipper.strokes.len();

    match klipper.run(line) {
        Err(Trouble::Refused(words)) => {
            assert_eq!(klipper.strokes.len(), strokes);
            words
        }

        other => panic!("a refusal was expected: {other:?}"),
    }
}

#[test]
fn a_pause_pulls_back_lifts_and_parks_at_the_back_and_leaves_the_heaters_on() {
    let mut klipper = Klipper::printing(bed());

    let strokes = klipper.does("PAUSE");

    let [back, up, aside] = strokes[..] else {
        panic!("three moves were expected: {strokes:?}");
    };

    assert!(klipper.is_paused());
    assert!(klipper.is_heating && klipper.is_cooling_the_part);
    assert!((back.filament() + 1.0).abs() < ROUNDING && back.travel() == 0.0);
    assert!(!up.moves_sideways() && (up.to[2] - 20.0).abs() < ROUNDING);
    assert!((aside.lowest() - 20.0).abs() < ROUNDING);
    assert_eq!(klipper.commands[0], "TILLER_PAUSE_BASE");
    assert_eq!(
        klipper.position().map(f64::round),
        [118.0, 233.0, 20.0, -1.0]
    );
}

#[test]
fn a_resume_goes_back_above_the_print_first_and_pushes_there_before_it_comes_down() {
    let mut klipper = Klipper::printing(bed());

    klipper.does("PAUSE");

    let strokes = klipper.does("RESUME VELOCITY=80");

    let [across, push, down] = strokes[..] else {
        panic!("three moves were expected: {strokes:?}");
    };

    assert!((across.lowest() - 20.0).abs() < ROUNDING);
    assert!((across.speed - 80.0).abs() < ROUNDING);
    assert!((push.filament() - 1.0).abs() < ROUNDING);
    assert!((down.to[2] - 10.0).abs() < EXACT);
    assert!((down.speed - 80.0).abs() < ROUNDING);
    assert!(
        klipper
            .commands
            .contains(&"TILLER_RESUME_BASE VELOCITY=80.0000".to_owned())
    );
}

#[test]
fn a_pause_and_a_resume_come_back_to_the_very_place_with_every_mode_as_it_was() {
    let machines = [
        bed(),
        awkward(bed()),
        round_bed(),
        awkward(round_bed()),
        at_height(bed(), 249.5),
        awkward(at_height(bed(), 250.0)),
        at_height(round_bed(), 218.0),
        awkward(at_height(round_bed(), 219.5)),
    ];

    for printer in machines {
        let before = printer.gcode.clone();
        let mut klipper = Klipper::printing(printer);

        let aside = klipper.does("PAUSE");

        assert_restored(&before, &klipper.printer.gcode);

        assert!((pulled(&aside) - 1.0).abs() < ROUNDING);

        let back = klipper.does("RESUME");

        assert!((pushed(&back) - 1.0).abs() < ROUNDING);
        assert!(!klipper.is_paused());
        assert_eq!(klipper.printer.job, "printing");
        assert!(klipper.remembers_nothing());

        assert_back(&before, &klipper);
    }
}

#[test]
fn an_unhomed_printer_is_paused_and_resumed_without_a_move() {
    let mut printer = bed();

    printer.homed_axes = "xy";

    let before = printer.gcode.clone();
    let mut klipper = Klipper::printing(printer);

    assert!(klipper.does("PAUSE").is_empty());
    assert!(klipper.is_paused());
    assert!(klipper.said[0].contains("not all axes are homed"));

    assert!(klipper.does("RESUME").is_empty());
    assert!(!klipper.is_paused());

    assert_back(&before, &klipper);
}

#[test]
fn a_cold_nozzle_is_parked_and_brought_back_without_moving_filament() {
    let mut klipper = Klipper::printing(bed());

    let before = klipper.printer.gcode.clone();

    klipper.heat(false);

    let aside = klipper.does("PAUSE");

    assert!(aside.iter().any(Stroke::moves_sideways));
    assert!(pulled(&aside) < EXACT);

    klipper.heat(true);

    let back = klipper.does("RESUME");

    assert!(pushed(&back) < EXACT);

    assert_back(&before, &klipper);
}

#[test]
fn a_resume_is_refused_until_the_nozzle_is_hot_enough_to_push_back_what_was_pulled() {
    let mut klipper = Klipper::printing(bed());

    let before = klipper.printer.gcode.clone();

    klipper.does("PAUSE");
    klipper.heat(false);

    let words = refusal_of(&mut klipper, "RESUME");

    assert!(words.contains("extruder is too cold"), "{words}");
    assert!(klipper.is_paused());

    klipper.heat(true);
    klipper.does("RESUME");

    assert_back(&before, &klipper);
}

#[test]
fn a_resume_is_refused_after_the_motors_were_off_until_the_axes_are_homed_again() {
    let mut klipper = Klipper::printing(bed());

    let before = klipper.printer.gcode.clone();

    klipper.does("PAUSE");
    klipper.printer.homed_axes = "";

    let words = refusal_of(&mut klipper, "RESUME");

    assert!(words.contains("motors were off"), "{words}");
    assert!(klipper.is_paused());

    klipper.printer.homed_axes = "xyz";
    klipper.does("RESUME");

    assert_back(&before, &klipper);
}

#[test]
fn a_velocity_that_is_none_is_refused_before_anything_moves() {
    let mut klipper = Klipper::printing(bed());

    klipper.does("PAUSE");

    for velocity in ["0", "-5", "nan", "inf", "fast"] {
        let words = refusal_of(&mut klipper, &format!("RESUME VELOCITY={velocity}"));

        assert!(words.contains("VELOCITY must be"), "{words}");
        assert!(klipper.is_paused());
    }
}

#[test]
fn a_second_pause_does_nothing_further() {
    let mut klipper = Klipper::printing(bed());

    let before = klipper.printer.gcode.clone();

    klipper.does("PAUSE");

    let parked = klipper.position();
    let strokes = klipper.does("PAUSE");

    assert!(strokes.is_empty());
    assert_eq!(klipper.said, ["Print already paused"]);
    assert_eq!(klipper.position(), parked);

    klipper.does("RESUME");

    assert_back(&before, &klipper);
}

#[test]
fn a_second_pause_in_the_same_line_of_the_file_does_nothing_further_either() {
    let mut klipper = Klipper::printing(bed());

    let before = klipper.printer.gcode.clone();

    klipper.does("PAUSE");
    klipper.printer.job = "printing";

    assert!(klipper.does("PAUSE").is_empty());

    klipper.does("RESUME");

    assert_back(&before, &klipper);
}

#[test]
fn a_print_that_runs_though_klipper_still_says_paused_is_paused_like_any_other() {
    let mut klipper = Klipper::printing(bed());

    klipper.printer.job = "standby";
    klipper.printer.file_position = 0;
    klipper.does("PAUSE");

    klipper.printer.job = "printing";
    klipper.printer.gcode.position = [60.0, 60.0, 40.0, 500.0];
    klipper.goes_on_printing();

    let before = klipper.printer.gcode.clone();
    let mut resumed = klipper.clone();
    let mut cancelled = klipper.clone();

    assert!(resumed.does("RESUME").is_empty());
    assert_eq!(resumed.said, ["Print is not paused, resume aborted"]);

    let strokes = cancelled.does("CANCEL_PRINT");

    assert!((pulled(&strokes) - 1.0).abs() < ROUNDING);
    assert!((cancelled.position()[2] - 50.0).abs() < ROUNDING);

    assert_cancelled(&cancelled);

    klipper.does("PAUSE");

    assert_eq!(klipper.printer.job, "paused");
    assert!((klipper.position()[2] - 50.0).abs() < ROUNDING);

    klipper.does("RESUME");

    assert_back(&before, &klipper);
}

#[test]
fn a_cancel_while_printing_switches_the_heat_off_before_it_lifts_and_parks() {
    for printer in [bed(), awkward(bed()), round_bed(), awkward(round_bed())] {
        let before = printer.gcode.clone();
        let mut klipper = Klipper::printing(printer);

        let strokes = klipper.does("CANCEL_PRINT");

        assert_cancelled(&klipper);
        assert_restored(&before, &klipper.printer.gcode);

        assert_eq!(
            klipper.commands[..3],
            ["TILLER_CANCEL_PRINT_BASE", "TURN_OFF_HEATERS", "M107"]
        );
        assert!((pulled(&strokes) - 1.0).abs() < ROUNDING);
        assert!((klipper.position()[2] - before.position[2] - 10.0).abs() < ROUNDING);
        assert!(klipper.position()[1] > klipper.printer.axis_maximum[1] - 2.1);
    }
}

#[test]
fn a_cancel_out_of_a_pause_neither_pulls_nor_lifts_a_second_time() {
    let mut klipper = Klipper::printing(bed());

    klipper.does("PAUSE");

    let parked = klipper.position();
    let strokes = klipper.does("CANCEL_PRINT");

    assert!(strokes.is_empty(), "{strokes:?}");
    assert_eq!(klipper.position(), parked);

    assert_cancelled(&klipper);
}

#[test]
fn a_cancel_out_of_a_pause_lifts_again_where_the_nozzle_was_moved_down_meanwhile() {
    let mut klipper = Klipper::printing(bed());

    klipper.does("PAUSE");
    klipper.printer.gcode.position[..3].copy_from_slice(&[90.0, 90.0, 11.0]);

    let strokes = klipper.does("CANCEL_PRINT");

    assert!(!strokes[0].moves_sideways());
    assert!((klipper.position()[2] - 20.0).abs() < ROUNDING);
    assert!(pulled(&strokes) < EXACT);

    assert_cancelled(&klipper);
}

#[test]
fn a_cancel_after_a_cold_pause_pulls_once_the_nozzle_is_hot() {
    let mut klipper = Klipper::printing(bed());

    klipper.heat(false);
    klipper.does("PAUSE");
    klipper.heat(true);

    let strokes = klipper.does("CANCEL_PRINT");

    assert!((pulled(&strokes) - 1.0).abs() < ROUNDING);

    assert_cancelled(&klipper);
}

#[test]
fn a_cancel_always_cancels_unhomed_cold_idle_and_after_the_motors_were_off() {
    let mut unhomed = Klipper::printing(bed());
    let mut cold = Klipper::printing(bed());
    let mut idle = Klipper::printing(bed());
    let mut let_go = Klipper::printing(bed());

    unhomed.printer.homed_axes = "";
    cold.heat(false);
    idle.printer.job = "standby";
    let_go.does("PAUSE");
    let_go.printer.homed_axes = "";
    let_go.heat(false);

    assert!(unhomed.does("CANCEL_PRINT").is_empty());
    assert!(pulled(&cold.does("CANCEL_PRINT")) < EXACT);
    assert!(cold.position()[2] > 19.9);

    idle.does("CANCEL_PRINT");

    assert!(let_go.does("CANCEL_PRINT").is_empty());

    for klipper in [&unhomed, &cold, &idle, &let_go] {
        assert_cancelled(klipper);
    }
}

#[test]
fn the_next_print_after_a_cancel_knows_nothing_of_the_pause_before() {
    let mut klipper = Klipper::printing(bed());

    klipper.does("PAUSE");
    klipper.does("CANCEL_PRINT");
    klipper.printer.job = "printing";
    klipper.printer.file_position = 700;
    klipper.printer.gcode = awkward(at_height(bed(), 3.0)).gcode;

    let before = klipper.printer.gcode.clone();
    let mut untouched = Klipper::printing(klipper.printer.clone());

    let ours = klipper.does("PAUSE");
    let theirs = untouched.does("PAUSE");

    assert_eq!(format!("{ours:?}"), format!("{theirs:?}"));

    klipper.does("RESUME");

    assert_back(&before, &klipper);
}

#[test]
fn filament_pulled_out_of_one_extruder_is_not_pushed_into_another() {
    let mut printer = bed();

    let mut second = printer.tools[0].clone();

    second.name = "extruder1";
    printer.tools.push(second);

    let mut klipper = Klipper::printing(printer);

    klipper.does("PAUSE");
    klipper.printer.active_tool = "extruder1";

    let strokes = klipper.does("RESUME");

    assert!(pushed(&strokes) < EXACT);
    assert!(klipper.said[0].contains("out of extruder is not pushed back"));
    assert!(!klipper.is_paused());
}

#[test]
fn a_nozzle_that_skips_an_excluded_object_is_lifted_and_goes_on_skipping_it_afterwards() {
    let mut printer = bed();

    printer.extras.insert(
        "exclude_object".to_owned(),
        json!({"objects": [], "excluded_objects": ["PART_1"], "current_object": "PART_1"}),
    );

    let mut klipper = Klipper::printing(printer);

    klipper.does("PAUSE");

    assert_eq!(klipper.commands[6], "EXCLUDE_OBJECT_END");

    klipper.does("RESUME");

    assert_eq!(
        klipper.printer.extras["exclude_object"]["current_object"],
        "PART_1"
    );

    klipper.does("CANCEL_PRINT");

    assert_eq!(
        klipper.printer.extras["exclude_object"]["current_object"],
        Value::Null
    );
}

#[test]
fn a_nozzle_where_a_delta_narrows_stays_where_it_is_and_still_pauses_and_cancels() {
    for kinematics in ["delta", "rotary_delta"] {
        let mut printer = round_bed();

        printer.kinematics = kinematics;
        printer.gcode.position = [0.0, 0.0, 260.0, 7.0];

        if kinematics == "rotary_delta" {
            printer.cone_start_z = None;
        }

        let before = printer.gcode.clone();
        let mut klipper = Klipper::printing(printer);

        assert!(
            klipper
                .does("PAUSE")
                .iter()
                .all(|stroke| stroke.travel() < EXACT)
        );
        assert!(klipper.said[0].contains("no room to go aside"));

        klipper.does("RESUME");
        assert_back(&before, &klipper);
        klipper.does("CANCEL_PRINT");
        assert_cancelled(&klipper);
    }
}

#[test]
fn each_park_place_is_where_its_name_says() {
    let at = |printer: Printer, place: &str| {
        let mut klipper = Klipper::printing(printer).with(&[
            ("park_place", json!(place)),
            ("park_x", json!(30.0)),
            ("park_y", json!(500.0)),
        ]);

        klipper.does("PAUSE");

        let [x, y, ..] = klipper.position();

        [x, y].map(f64::round)
    };
    let small = || Printer::cartesian(200.0, 100.0);

    assert_eq!(at(small(), "back"), [100.0, 98.0]);
    assert_eq!(at(small(), "Front"), [100.0, 2.0]);
    assert_eq!(at(small(), "back_left"), [2.0, 98.0]);
    assert_eq!(at(small(), "front_right"), [198.0, 2.0]);
    assert_eq!(at(small(), "custom"), [30.0, 98.0]);
    assert_eq!(at(round_bed(), "back"), [0.0, 108.0]);
    assert_eq!(at(round_bed(), "front_left"), [-76.0, -76.0]);
}

#[test]
fn a_setting_that_is_none_is_told_and_never_keeps_a_print_from_pausing() {
    for (name, value) in [
        ("lift_mm", json!(-4.0)),
        ("retract_mm", json!("much")),
        ("travel_mm_per_s", json!(0)),
        ("lift_mm_per_s", json!(9000)),
        ("retract_mm_per_s", json!("")),
        ("park_x", json!(1e9)),
        ("park_place", json!("ceiling")),
    ] {
        let mut klipper = Klipper::printing(bed()).with(&[(name, value)]);
        let mut usual = Klipper::printing(bed());
        let before = klipper.printer.gcode.clone();

        let strokes = klipper.does("PAUSE");
        let usual = usual.does("PAUSE");

        assert_eq!(format!("{strokes:?}"), format!("{usual:?}"), "{name}");
        assert_eq!(klipper.said.len(), 1);
        assert!(klipper.said[0].contains(name), "{:?}", klipper.said);

        klipper.does("RESUME");
        assert_back(&before, &klipper);
    }
}

#[test]
fn the_installer_carries_over_every_setting_the_macro_takes_and_none_of_its_memory() {
    let memory = [
        "pulled_mm",
        "pulled_from",
        "way_back",
        "left_object",
        "paused_at",
    ];

    let settings = (SHIPPED[2].settings)();
    let mut carried = settings
        .iter()
        .map(|setting| setting.variable.to_owned())
        .collect::<Vec<_>>();
    let mut taken = MacroSection::read(PAUSE)
        .variables()
        .into_keys()
        .filter(|name| !memory.contains(&name.as_str()))
        .collect::<Vec<_>>();

    carried.sort();
    taken.sort();

    assert_eq!(carried, taken);

    for setting in settings {
        for (text, is_taken) in [("-3000", false), ("1", true), ("99999", false)] {
            let is_carried = setting.read(text).is_some();

            if setting.variable == "park_place" {
                continue;
            }

            let mut klipper = Klipper::printing(bed())
                .with(&[(setting.variable, serde_json::from_str(text).unwrap())]);

            klipper.does("PAUSE");

            assert_eq!(is_carried, is_taken, "{} {text}", setting.variable);
            assert_eq!(klipper.said.is_empty(), is_taken, "{:?}", klipper.said);
        }
    }

    for place in PLACES {
        assert!((SHIPPED[2].settings)()[0].read(place).is_some());
    }
}

#[test]
fn the_real_jinja2_renders_the_same_pauses() {
    if !is_importable() {
        eprintln!("skipped: python3 cannot import jinja2");
        return;
    }

    let mut cold = awkward(bed());
    let mut unhomed = bed();
    let mut rotary = round_bed();
    let mut skipping = bed().with_parts(&[Rect::new([20.0; 2], [40.0; 2])]);
    let mut without_a_card = bed();

    cold.tools[0].can_extrude = false;
    unhomed.homed_axes = "x";
    rotary.kinematics = "rotary_delta";
    rotary.cone_start_z = None;
    skipping.objects = None;
    skipping.extras.insert(
        "exclude_object".to_owned(),
        json!({"objects": [], "excluded_objects": ["A"], "current_object": "A"}),
    );
    without_a_card.filename = None;

    let machines = [
        bed(),
        cold,
        unhomed,
        rotary,
        skipping,
        without_a_card,
        awkward(round_bed()),
        at_height(round_bed(), 260.0),
        at_height(bed(), 249.7),
    ];

    let memories = [
        Call::default(),
        Call::default()
            .set("pulled_mm", 1.0)
            .set("pulled_from", "extruder")
            .set("way_back", json!([20.0, 30.0, 25.5]))
            .set("left_object", "A")
            .set("paused_at", 1200),
        Call::default()
            .set("pulled_mm", 0.8)
            .set("pulled_from", "extruder1")
            .set("way_back", json!([20.0, 30.0, 25.5]))
            .set("lift_mm", "high")
            .set("travel_mm_per_s", -3),
    ];

    let mut cases = Vec::new();

    for machine in machines {
        for printer in machine
            .paused_in_every_way()
            .into_iter()
            .chain([machine.clone()])
        {
            for memory in &memories {
                for (name, params) in [
                    ("PAUSE", &[][..]),
                    ("RESUME", &[]),
                    ("RESUME", &[("VELOCITY", "35.5")]),
                    ("RESUME", &[("VELOCITY", "nan")]),
                    ("CANCEL_PRINT", &[]),
                    ("_TILLER_FORGET_PAUSE", &[]),
                    ("_TILLER_STEP_ASIDE", &[("FOR", "PAUSE")]),
                    (
                        "_TILLER_STEP_ASIDE",
                        &[("FOR", "CANCEL_PRINT"), ("WAY_Z", "33.25"), ("PULLED", "1")],
                    ),
                ] {
                    let call = Call {
                        variables: memory.variables.clone(),
                        ..Call::with(params)
                    };

                    cases.push((name, printer.clone(), call));
                }
            }
        }

        for place in PLACES.into_iter().chain(["nowhere"]) {
            cases.push((
                "_TILLER_STEP_ASIDE",
                machine.clone(),
                Call::default().set("park_place", place).set("park_x", 12.5),
            ));
        }
    }

    assert_rendered_alike(PAUSE, &cases);
}

fn anywhere() -> impl Strategy<Value = Printer> {
    (
        printers(),
        [0.0..1.0, 0.0..std::f64::consts::TAU, 0.0..1.0],
        any::<bool>(),
    )
        .prop_map(|(mut printer, [share, angle, height], is_high)| {
            let top = printer.axis_maximum[2];
            let z = if is_high {
                top - height * 15.0
            } else {
                height * top
            };

            printer.gcode.position[2] = z;

            if printer.is_round() {
                let narrowed = match printer.cone_start_z {
                    Some(start) => printer.axis_maximum[0] - (z - start).max(0.0) * 20.0,
                    None if printer.kinematics == "rotary_delta" => top - z,
                    None => printer.axis_maximum[0],
                };
                let away = narrowed.clamp(0.0, printer.axis_maximum[0]) * share * 0.999;

                printer.gcode.position[0] = away * angle.cos();
                printer.gcode.position[1] = away * angle.sin();
            }

            printer
        })
}

fn any_settings() -> impl Strategy<Value = Vec<(&'static str, Value)>> {
    (
        select(PLACES.to_vec()),
        [-600.0..600.0, -600.0..600.0],
        prop_oneof![Just(0.0), 0.0..500.0],
        prop_oneof![Just(0.0), 0.0..20.0],
        [1.0..1000.0, 1.0..200.0, 1.0..200.0],
    )
        .prop_map(|(place, custom, lift, retract, speeds)| {
            vec![
                ("park_place", json!(place)),
                ("park_x", json!(custom[0])),
                ("park_y", json!(custom[1])),
                ("lift_mm", json!(lift)),
                ("retract_mm", json!(retract)),
                ("travel_mm_per_s", json!(speeds[0])),
                ("lift_mm_per_s", json!(speeds[1])),
                ("retract_mm_per_s", json!(speeds[2])),
            ]
        })
}

proptest! {
    #![proptest_config(thorough())]

    #[test]
    fn whatever_the_machine_a_pause_and_a_resume_stay_inside_it_and_end_where_they_began(
        printer in anywhere(),
        settings in any_settings(),
        is_hot in any::<bool>(),
    ) {
        let before = printer.gcode.clone();
        let mut klipper = Klipper::printing(printer).with(&settings);

        klipper.heat(is_hot);

        let aside = klipper.does("PAUSE");

        assert!(klipper.is_paused());
        assert_restored(&before, &klipper.printer.gcode);

        let back = klipper.does("RESUME");

        assert!(!klipper.is_paused());
        assert!((pulled(&aside) - pushed(&back)).abs() < EXACT);
        assert_back(&before, &klipper);

        for stroke in aside.iter().chain(&back) {
            assert!(stroke.lowest() >= before.position[2] - ROUNDING);
        }
    }

    #[test]
    fn whatever_the_machine_a_cancel_stays_inside_it_and_cancels(
        printer in anywhere(),
        settings in any_settings(),
        is_hot in any::<bool>(),
        is_paused in any::<bool>(),
        is_homed in any::<bool>(),
    ) {
        let before = printer.gcode.clone();
        let mut klipper = Klipper::printing(printer).with(&settings);

        klipper.heat(is_hot);

        let mut strokes = if is_paused { klipper.does("PAUSE") } else { Vec::new() };
        let once = settings[4].1.as_f64().unwrap();

        klipper.printer.homed_axes = if is_homed { "xyz" } else { "z" };
        strokes.extend(klipper.does("CANCEL_PRINT"));

        assert_cancelled(&klipper);
        assert_restored(&before, &klipper.printer.gcode);
        assert!(pulled(&strokes) <= once + ROUNDING);

        for stroke in strokes {
            assert!(stroke.lowest() >= before.position[2] - ROUNDING);
        }
    }
}
