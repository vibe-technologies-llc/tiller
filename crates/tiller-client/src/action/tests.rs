use serde_json::{Value, json};
use tiller_protocol::{
    StatusTree,
    calls::printer::{SaveConfig, ZReference},
};

use super::*;
use crate::{Klippy, LightColor};

const NO_NUMBERS: [f64; 3] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];

fn tree(value: Value) -> StatusTree {
    serde_json::from_value(value).unwrap()
}

fn klippy(state: KlippyState) -> Klippy {
    Klippy {
        state,
        message: String::new(),
    }
}

fn printer() -> Printer {
    let mut printer = Printer::default();

    printer.replace(tree(json!({
        "configfile": {"settings": {
            "extruder": {
                "min_temp": 5,
                "max_temp": 300,
                "min_extrude_temp": 170,
                "max_extrude_only_distance": 50
            },
            "temperature_fan box": {"min_temp": 0, "max_temp": 80},
            "output_pin beeper": {"pwm": true, "scale": 255.0},
            "output_pin relay": {"pwm": false},
            "output_pin stepper_vref": {"pwm": true, "scale": 2.0, "static_value": 1.3},
            "pwm_cycle_time laser": {"scale": 1.0},
            "led case": {"white_pin": "PA1"},
            "neopixel head": {"chain_count": 2, "color_order": ["GRB", "GRBW"]},
            "dotstar bed": {"chain_count": 1},
            "pca9632 panel": {"color_order": "RGBW"}
        }},
        "output_pin beeper": {"value": 0.5},
        "output_pin Relay": {"value": 1.0},
        "output_pin stepper_vref": {"value": 0.65},
        "pwm_cycle_time laser": {"value": 0.0},
        "led case": {"color_data": [[0.0, 0.0, 0.0, 0.5]]},
        "neopixel head": {"color_data": [[1.0, 0.0, 0.0, 0.7], [0.0, 0.0, 0.0, 0.7]]},
        "dotstar bed": {"color_data": [[0.0, 0.0, 0.0, 0.0]]},
        "pca9632 panel": {"color_data": [[0.0, 0.0, 0.0, 0.0]]},
        "extruder": {"temperature": 210.0, "target": 210.0, "can_extrude": true},
        "heater_generic Air Heater": {"temperature": 21.0},
        "temperature_fan box": {"temperature": 30.0, "target": 40.0, "speed": 0.2},
        "temperature_sensor pi": {"temperature": 50.0},
        "fan": {"speed": 0.0},
        "fan_generic exhaust": {"speed": 0.0},
        "heater_fan hotend": {"speed": 1.0},
        "toolhead": {
            "homed_axes": "xyz",
            "extruder": "extruder",
            "position": [100.0, 100.0, 10.0, 0.0],
            "axis_minimum": [0.0, 0.0, -2.0, 0.0],
            "axis_maximum": [235.0, 235.0, 250.0, 0.0]
        },
        "gcode_macro Load_Filament": {},
        "gcode_macro M600": {},
        "pause_resume": {"is_paused": false},
        "virtual_sdcard": {},
        "print_stats": {"filename": "", "state": "standby"},
        "exclude_object": {
            "objects": [{"name": "PART_(1)"}, {"name": "PART_2"}],
            "excluded_objects": ["PART_2"]
        }
    })));
    printer.set_klippy(klippy(KlippyState::Ready));

    printer
}

fn with(delta: Value) -> Printer {
    let mut printer = printer();

    printer.merge(tree(delta));
    printer
}

fn printing() -> Printer {
    with(json!({"print_stats": {"filename": "parts/benchy.gcode", "state": "printing"}}))
}

fn paused() -> Printer {
    with(json!({
        "print_stats": {"filename": "parts/benchy.gcode", "state": "paused"},
        "pause_resume": {"is_paused": true}
    }))
}

fn offered(action: &Action, printer: &Printer) -> Offer {
    action.offer(Phase::Live, printer)
}

fn reason(action: &Action, printer: &Printer) -> Reason {
    offered(action, printer)
        .reason()
        .unwrap_or_else(|| panic!("{action:?} is offered"))
        .clone()
}

fn gcode(action: &Action, printer: &Printer) -> String {
    match action.order(printer).unwrap() {
        Order::Gcode(script) | Order::Move { script, .. } => script,
        order => panic!("{action:?} sends {order:?}"),
    }
}

fn heat(object: &str, celsius: f64) -> Action {
    Action::SetTemperature {
        object: object.to_owned(),
        celsius,
    }
}

fn blow(object: &str, speed: f64) -> Action {
    Action::SetFan {
        object: object.to_owned(),
        speed,
    }
}

fn pin(object: &str, value: f64) -> Action {
    Action::SetPin {
        object: object.to_owned(),
        value,
    }
}

fn light(object: &str, led: Option<usize>, [red, green, blue, white]: [f64; 4]) -> Action {
    Action::SetLight {
        object: object.to_owned(),
        led,
        color: LightColor {
            red,
            green,
            blue,
            white,
        },
    }
}

fn jog(axis: Axis, millimetres: f64) -> Action {
    Action::Jog {
        axis,
        millimetres,
        speed: 50.0,
    }
}

fn extrude(millimetres: f64) -> Action {
    Action::Extrude {
        millimetres,
        speed: 5.0,
    }
}

fn retract(millimetres: f64) -> Action {
    Action::Retract {
        millimetres,
        speed: 5.0,
    }
}

fn start(file: &str) -> Action {
    Action::Start {
        file: file.to_owned(),
    }
}

fn exclude(name: &str) -> Action {
    Action::ExcludeObject {
        name: name.to_owned(),
    }
}

fn run(name: &str, arguments: &[(&str, &str)]) -> Action {
    Action::RunMacro {
        name: name.to_owned(),
        arguments: arguments
            .iter()
            .map(|(name, value)| MacroArgument {
                name: (*name).to_owned(),
                value: (*value).to_owned(),
            })
            .collect(),
    }
}

fn every_action() -> Vec<Action> {
    vec![
        Action::EmergencyStop,
        heat("extruder", 200.0),
        Action::Home(Homing::All),
        Action::Home(Homing::One(Axis::X)),
        jog(Axis::X, 1.0),
        extrude(5.0),
        retract(5.0),
        blow("fan", 0.5),
        pin("output_pin beeper", 100.0),
        light("neopixel head", None, [1.0, 0.5, 0.0, 0.0]),
        Action::SetSpeed(1.0),
        Action::SetFlow(1.0),
        Action::SetZOffset(0.0),
        Action::AdjustZOffset(0.05),
        run("M600", &[]),
        Action::Pause,
        Action::Resume,
        Action::Cancel,
        start("a.gcode"),
        exclude("PART_(1)"),
        Action::KeepZOffset,
        Action::SaveConfig,
        Action::RestartKlipper,
        Action::RestartFirmware,
    ]
}

fn tuned(mut printer: Printer) -> Printer {
    printer.merge(tree(json!({
        "configfile": {"settings": {
            "stepper_z": {"endstop_pin": "^PA1", "position_endstop": 0.5}
        }},
        "gcode_move": {"homing_origin": [0.0, 0.0, -0.05, 0.0]}
    })));
    printer
}

#[test]
fn every_action_sends_the_gcode_klipper_knows() {
    let printer = printer();
    let sent = [
        (
            heat("extruder", 215.0),
            "SET_HEATER_TEMPERATURE HEATER=extruder TARGET=215",
        ),
        (
            heat("heater_generic Air Heater", 40.5),
            "SET_HEATER_TEMPERATURE HEATER=Heater TARGET=40.5",
        ),
        (
            heat("temperature_fan box", 45.0),
            "SET_TEMPERATURE_FAN_TARGET TEMPERATURE_FAN=box TARGET=45",
        ),
        (Action::Home(Homing::All), "G28"),
        (Action::Home(Homing::One(Axis::Z)), "G28 Z"),
        (
            jog(Axis::X, -10.0),
            "SAVE_GCODE_STATE NAME=tiller_move\nG91\nG1 X-10 F3000\nRESTORE_GCODE_STATE NAME=tiller_move",
        ),
        (
            extrude(10.0),
            "SAVE_GCODE_STATE NAME=tiller_move\nM83\nG1 E10 F300\nRESTORE_GCODE_STATE NAME=tiller_move",
        ),
        (
            retract(10.0),
            "SAVE_GCODE_STATE NAME=tiller_move\nM83\nG1 E-10 F300\nRESTORE_GCODE_STATE NAME=tiller_move",
        ),
        (blow("fan", 1.0), "M106 S255"),
        (
            blow("fan_generic exhaust", 0.25),
            "SET_FAN_SPEED FAN=exhaust SPEED=0.25",
        ),
        (
            pin("output_pin beeper", 127.5),
            "SET_PIN PIN=beeper VALUE=127.5",
        ),
        (pin("output_pin Relay", 0.0), "SET_PIN PIN=Relay VALUE=0"),
        (
            pin("pwm_cycle_time laser", 0.25),
            "SET_PIN PIN=laser VALUE=0.25",
        ),
        (
            light("led case", None, [0.0, 0.0, 0.0, 1.0]),
            "SET_LED LED=case WHITE=1 SYNC=0",
        ),
        (
            light("neopixel head", None, [1.0, 0.5, 0.0, 0.25]),
            "SET_LED LED=head RED=1 GREEN=0.5 BLUE=0 WHITE=0.25 SYNC=0",
        ),
        (
            light("neopixel head", Some(0), [1.0, 0.5, 0.0, 0.0]),
            "SET_LED LED=head RED=1 GREEN=0.5 BLUE=0 INDEX=1 SYNC=0",
        ),
        (
            light("neopixel head", Some(1), [0.0, 0.0, 0.0, 1.0]),
            "SET_LED LED=head RED=0 GREEN=0 BLUE=0 WHITE=1 INDEX=2 SYNC=0",
        ),
        (Action::SetSpeed(1.25), "M220 S125"),
        (Action::SetFlow(0.95), "M221 S95"),
        (Action::SetZOffset(-0.05), "SET_GCODE_OFFSET Z=-0.05 MOVE=1"),
        (
            Action::AdjustZOffset(0.01),
            "SET_GCODE_OFFSET Z_ADJUST=0.01 MOVE=1",
        ),
        (
            run("load_filament", &[("TEMP", "215")]),
            "LOAD_FILAMENT TEMP=215",
        ),
        (run("M600", &[("X", "10")]), "M600 X10"),
    ];

    for (action, script) in sent {
        assert_eq!(gcode(&action, &printer), script);
        assert_eq!(offered(&action, &printer), Offer::Ready, "{action:?}");
    }

    assert_eq!(
        gcode(&exclude("PART_(1)"), &printing()),
        "EXCLUDE_OBJECT NAME=\"PART_(1)\""
    );
}

#[test]
fn what_moonraker_has_a_call_for_is_not_sent_as_gcode() {
    let printer = printer();
    let orders = [
        (Action::EmergencyStop, Order::EmergencyStop),
        (Action::Pause, Order::Pause),
        (Action::Resume, Order::Resume),
        (Action::Cancel, Order::Cancel),
        (
            start("parts/a \"b\".gcode"),
            Order::Start {
                file: "parts/a \"b\".gcode".to_owned(),
            },
        ),
        (Action::RestartKlipper, Order::RestartKlipper),
        (Action::RestartFirmware, Order::RestartFirmware),
    ];

    for (action, order) in orders {
        assert_eq!(action.order(&printer).unwrap(), order);
    }
}

#[test]
fn an_offset_moves_the_nozzle_only_once_z_is_homed() {
    let unhomed = with(json!({"toolhead": {"homed_axes": "xy"}}));

    assert_eq!(
        gcode(&Action::SetZOffset(0.1), &unhomed),
        "SET_GCODE_OFFSET Z=0.1"
    );
}

#[test]
fn numbers_that_are_none_never_become_gcode() {
    let printer = printer();

    for value in NO_NUMBERS {
        let actions = [
            heat("extruder", value),
            blow("fan", value),
            pin("output_pin beeper", value),
            pin("output_pin Relay", value),
            light("neopixel head", None, [value, 0.0, 0.0, 0.0]),
            light("neopixel head", Some(0), [0.0, 0.0, 0.0, value]),
            jog(Axis::X, value),
            extrude(value),
            retract(value),
            Action::SetSpeed(value),
            Action::SetFlow(value),
            Action::SetZOffset(value),
            Action::AdjustZOffset(value),
            Action::Jog {
                axis: Axis::X,
                millimetres: 1.0,
                speed: value,
            },
        ];

        for action in actions {
            assert!(!offered(&action, &printer).is_offered(), "{action:?}");
        }
    }
}

#[test]
fn names_cannot_smuggle_a_second_command() {
    let printer = with(json!({
        "heater_generic a\"b": {"temperature": 20.0},
        "output_pin a\"b": {"value": 0.0},
        "led a;b": {"color_data": [[0.0, 0.0, 0.0, 0.0]]},
        "print_stats": {"state": "printing"},
        "exclude_object": {"objects": [{"name": "A\nM112"}]}
    }));

    for action in [
        heat("heater_generic a\"b", 20.0),
        pin("output_pin a\"b", 1.0),
        light("led a;b", None, [1.0; 4]),
        exclude("A\nM112"),
        run("M600", &[("X", "1\nM112")]),
        run("Load_Filament", &[("NAME", "a\" B=\"c")]),
        run("Load_Filament", &[("A B", "1")]),
    ] {
        assert!(
            matches!(reason(&action, &printer), Reason::UnfitText(_)),
            "{action:?}"
        );
    }

    assert!(matches!(
        start("a\nM112.gcode").order(&printer),
        Err(Reason::UnfitText(_))
    ));
}

#[test]
fn values_outside_what_the_printer_takes_are_refused_in_words() {
    let printer = printer();
    let refused = [
        (heat("extruder", 301.0), "At most 300 °C"),
        (heat("extruder", 2.0), "At least 5 °C, or off"),
        (heat("extruder", -1.0), "At least 5 °C, or off"),
        (heat("heater_bed", 60.0), "The printer has no heater_bed"),
        (
            heat("temperature_sensor pi", 60.0),
            "Klipper controls this by itself",
        ),
        (jog(Axis::X, 200.0), "X goes from 0.00 to 235.0 mm"),
        (extrude(60.0), "At most 50.0 mm at once"),
        (extrude(0.0), "Must be more than zero"),
        (retract(-5.0), "Must be more than zero"),
        (blow("fan", 1.1), "Between 0 and 100 %"),
        (
            blow("heater_fan hotend", 1.0),
            "Klipper controls this by itself",
        ),
        (pin("output_pin beeper", 256.0), "Between 0 and 255"),
        (pin("pwm_cycle_time laser", -0.1), "Between 0 and 1"),
        (pin("output_pin Relay", 0.5), "Only on or off"),
        (
            pin("output_pin stepper_vref", 1.0),
            "Klipper controls this by itself",
        ),
        (
            pin("output_pin MISSING", 1.0),
            "The printer has no output_pin MISSING",
        ),
        (
            light("led MISSING", None, [0.0; 4]),
            "The printer has no led MISSING",
        ),
        (
            light("neopixel head", None, [0.0, 1.5, 0.0, 0.0]),
            "Between 0 and 100 %",
        ),
        (
            light("neopixel head", Some(2), [1.0, 0.0, 0.0, 0.0]),
            "This light has 2 LEDs",
        ),
        (
            light("led case", Some(1), [0.0, 0.0, 0.0, 1.0]),
            "This light has only one LED",
        ),
        (
            light("neopixel head", Some(0), [0.0, 0.0, 0.0, 1.0]),
            "This light has no white",
        ),
        (
            light("dotstar bed", None, [0.0, 0.0, 0.0, 1.0]),
            "This light has no white",
        ),
        (
            light("led case", None, [1.0, 0.0, 0.0, 1.0]),
            "This light has no red",
        ),
        (Action::SetSpeed(0.0), "Must be more than zero"),
        (run("MISSING", &[]), "The printer has no MISSING"),
        (start(" "), "\" \" cannot be put into G-code"),
        (start(""), "Nothing was given"),
    ];

    for (action, words) in refused {
        assert_eq!(reason(&action, &printer).to_string(), words, "{action:?}");
    }

    assert_eq!(offered(&heat("extruder", 0.0), &printer), Offer::Ready);
}

#[test]
fn moving_waits_for_homing_and_extruding_for_heat() {
    let cold = with(json!({
        "toolhead": {"homed_axes": "y"},
        "extruder": {"can_extrude": false}
    }));

    assert_eq!(
        reason(&jog(Axis::X, 1.0), &cold).to_string(),
        "Home X first"
    );
    assert_eq!(offered(&jog(Axis::Y, 1.0), &cold), Offer::Ready);
    assert_eq!(
        reason(&extrude(1.0), &cold).to_string(),
        "The extruder is colder than 170 °C"
    );
}

#[test]
fn a_print_decides_what_may_be_pressed() {
    let always = [
        Action::EmergencyStop,
        heat("extruder", 200.0),
        blow("fan", 0.5),
        pin("output_pin beeper", 100.0),
        light("neopixel head", None, [1.0, 0.5, 0.0, 0.0]),
        Action::SetSpeed(1.0),
        Action::SetFlow(1.0),
        Action::AdjustZOffset(0.05),
        run("M600", &[]),
    ];
    let idle = printer();
    let printing = printing();
    let paused = paused();

    for action in &always {
        for printer in [&idle, &printing, &paused] {
            assert_eq!(offered(action, printer), Offer::Ready, "{action:?}");
        }
    }

    for action in [
        Action::Home(Homing::All),
        Action::Home(Homing::One(Axis::X)),
        jog(Axis::X, 1.0),
        extrude(5.0),
        retract(5.0),
        start("a.gcode"),
        Action::RestartKlipper,
        Action::RestartFirmware,
    ] {
        assert!(offered(&action, &idle).is_offered(), "{action:?}");
        assert_eq!(reason(&action, &printing), Reason::Printing, "{action:?}");
    }

    for action in [
        Action::Home(Homing::One(Axis::X)),
        jog(Axis::X, 1.0),
        extrude(5.0),
        Action::Resume,
    ] {
        assert_eq!(offered(&action, &paused), Offer::Ready, "{action:?}");
    }

    for action in [
        start("a.gcode"),
        Action::KeepZOffset,
        Action::SaveConfig,
        Action::RestartKlipper,
        Action::RestartFirmware,
    ] {
        assert_eq!(reason(&action, &paused), Reason::Printing, "{action:?}");
    }

    for homing in [Homing::All, Homing::One(Axis::Z)] {
        assert_eq!(
            reason(&Action::Home(homing), &paused),
            Reason::PrintInTheWay
        );
    }

    assert_eq!(reason(&jog(Axis::Z, -0.1), &paused), Reason::PrintInTheWay);
    assert_eq!(offered(&jog(Axis::Z, 0.1), &paused), Offer::Ready);
    assert_eq!(offered(&Action::Pause, &printing), Offer::Ready);
    assert_eq!(reason(&Action::Pause, &paused), Reason::AlreadyPaused);
    assert_eq!(reason(&Action::Pause, &idle), Reason::NothingPrinting);
    assert_eq!(reason(&Action::Resume, &printing), Reason::NotPaused);
    assert_eq!(reason(&Action::Resume, &idle), Reason::NothingPrinting);
    assert_eq!(reason(&Action::Cancel, &idle), Reason::NothingPrinting);
    assert_eq!(reason(&exclude("PART_(1)"), &idle), Reason::NothingPrinting);
    assert_eq!(
        reason(&exclude("PART_2"), &printing),
        Reason::AlreadyExcluded
    );
    assert_eq!(
        reason(&exclude("PART_3"), &printing),
        Reason::NotFound("PART_3".to_owned())
    );
}

#[test]
fn an_offset_is_kept_where_the_printer_finds_the_bed_and_never_during_a_print() {
    let keep = Action::KeepZOffset;
    let idle = tuned(printer());
    let cleared = json!({"gcode_move": {"homing_origin": [0.0, 0.0, 0.000_4, 0.0]}});
    let kept = SaveConfig {
        z_offset: Some(ZReference::Endstop),
    };

    assert_eq!(keep.order(&idle), Ok(Order::SaveConfig(kept)));
    assert_eq!(
        offered(&keep, &idle).question().unwrap().title,
        "Keep the Z offset of -0.050 mm?"
    );

    for busy in [printing(), paused()] {
        let busy = tuned(busy);

        assert_eq!(reason(&keep, &busy), Reason::Printing);
        assert_eq!(reason(&Action::SaveConfig, &busy), Reason::Printing);
    }

    let mut at_zero = idle;

    at_zero.merge(tree(cleared));

    assert_eq!(reason(&keep, &at_zero), Reason::NoOffsetToKeep);
    assert_eq!(reason(&keep, &printer()), Reason::NowhereToKeepTheOffset);
}

#[test]
fn what_cannot_be_undone_is_asked_about_by_name() {
    let asked = [
        (Action::Cancel, printing(), "Cancel benchy.gcode?"),
        (exclude("PART_(1)"), printing(), "Leave out PART_(1)?"),
        (Action::RestartKlipper, printer(), "Restart Klipper?"),
        (Action::SaveConfig, printer(), "Save the configuration?"),
        (
            Action::RestartFirmware,
            printer(),
            "Restart Klipper and its boards?",
        ),
    ];

    for (action, printer, title) in asked {
        let offer = offered(&action, &printer);

        assert_eq!(offer.question().unwrap().title, title);
    }

    for action in [Action::EmergencyStop, Action::Pause] {
        assert_eq!(offered(&action, &printing()), Offer::Ready);
    }
}

#[test]
fn a_printer_without_the_section_says_which_one() {
    let mut bare = Printer::default();

    bare.replace(tree(json!({"toolhead": {"homed_axes": ""}})));
    bare.set_klippy(klippy(KlippyState::Ready));

    let lacking = [
        (Action::Pause, "pause_resume"),
        (Action::Resume, "pause_resume"),
        (Action::Cancel, "pause_resume"),
        (start("a.gcode"), "virtual_sdcard"),
        (exclude("A"), "exclude_object"),
    ];

    for (action, section) in lacking {
        assert_eq!(
            reason(&action, &bare).to_string(),
            format!("Klipper's configuration has no [{section}]")
        );
    }

    assert_eq!(reason(&extrude(1.0), &bare), Reason::NoExtruder);
}

#[test]
fn while_klipper_is_not_ready_only_stopping_and_restarting_are_offered() {
    let states = [
        (KlippyState::Startup, Reason::KlipperStarting, false),
        (KlippyState::Shutdown, Reason::KlipperShutDown, true),
        (KlippyState::Error, Reason::KlipperInError, true),
        (KlippyState::Disconnected, Reason::KlipperNotRunning, false),
    ];

    for (state, expected, may_restart) in states {
        let mut printer = printing();

        printer.set_klippy(klippy(state));

        for action in every_action() {
            let offer = offered(&action, &printer);

            match action {
                Action::EmergencyStop => assert_eq!(offer, Offer::Ready),

                Action::RestartKlipper | Action::RestartFirmware if may_restart => {
                    assert!(offer.question().is_some());
                }

                _ => assert_eq!(offer, Offer::Refused(expected.clone()), "{action:?}"),
            }
        }
    }
}

#[test]
fn before_the_printer_is_read_only_the_stop_is_offered() {
    let phases = [
        (Phase::Offline, Reason::NotConnected),
        (Phase::Opening, Reason::StillReading),
        (Phase::Refused, Reason::RefusedByServer),
        (Phase::Waiting, Reason::StillReading),
    ];

    for (phase, expected) in phases {
        for action in every_action() {
            let offer = action.offer(phase, &printer());
            let is_a_stop_that_can_go = action == Action::EmergencyStop && phase != Phase::Offline;

            if is_a_stop_that_can_go {
                assert_eq!(offer, Offer::Ready);
            } else {
                assert_eq!(offer, Offer::Refused(expected.clone()), "{action:?}");
            }
        }
    }
}

#[test]
fn every_action_has_a_label() {
    for action in every_action() {
        assert_ne!(action.label(), "");
    }
}

#[test]
fn an_effect_names_what_changes_and_shows_the_very_script_that_is_sent() {
    let printer = with(json!({"print_stats": {"state": "printing", "filename": "a/benchy.gcode"}}));
    let effect = |action: &Action| action.effect(Phase::Live, &printer);

    let heating = effect(&Action::SetTemperature {
        object: "extruder".to_owned(),
        celsius: 215.0,
    })
    .unwrap();
    let pausing = effect(&Action::Pause).unwrap();

    assert_eq!(heating.title, "Set Extruder to 215 °C?");
    assert_eq!(heating.words, "It is set to 210 °C now.");
    assert_eq!(
        heating.script.as_deref(),
        Some("SET_HEATER_TEMPERATURE HEATER=extruder TARGET=215")
    );
    assert_eq!(pausing.title, "Pause benchy.gcode?");
    assert_eq!(pausing.script, None);
    assert_eq!(effect(&Action::Resume), Err(Reason::NotPaused));
}

#[test]
fn every_offered_action_has_an_effect_with_a_title() {
    for action in every_action() {
        match offered(&action, &printer()) {
            Offer::Refused(reason) => {
                assert_eq!(action.effect(Phase::Live, &printer()), Err(reason));
            }

            Offer::Ready | Offer::Ask(_) => {
                let effect = action.effect(Phase::Live, &printer()).unwrap();

                assert!(effect.title.ends_with('?'), "{action:?}");
            }
        }
    }
}
