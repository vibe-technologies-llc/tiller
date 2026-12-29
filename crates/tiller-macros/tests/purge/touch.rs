use std::collections::BTreeMap;

use proptest::prelude::*;
use serde_json::{Value, json};
use tiller_macros::PURGE;

use crate::{
    bed_mesh::MeshSection,
    printer::{Call, Printer, Rect, Tool},
    render::{is_a_macro, render_macro, render_mesh},
    soundness::thorough,
};

const AMBIENT: f64 = 25.0;
const WAIT_BOUND: f64 = 300.0;
const WOBBLE: f64 = 1.0;

#[derive(Clone, Debug, PartialEq)]
enum Event {
    Level,
    SetTarget {
        heater: String,
        target: f64,
    },
    Touch {
        command: String,
        temperature: f64,
        target: f64,
    },
    WaitTemperature {
        sensor: String,
        minimum: f64,
    },
    Mesh(String),
}

struct TouchModel {
    printer: Printer,
    variables: BTreeMap<String, BTreeMap<String, Value>>,
    cooling_rate: f64,
    configured_limit: f64,
    seconds: f64,
    events: Vec<Event>,
    messages: Vec<String>,
    refusal: Option<String>,
}

impl TouchModel {
    fn new(printer: Printer, cooling_rate: f64, configured_limit: f64) -> Self {
        Self {
            printer,
            variables: BTreeMap::new(),
            cooling_rate,
            configured_limit,
            seconds: 0.0,
            events: Vec::new(),
            messages: Vec::new(),
            refusal: None,
        }
    }

    fn set_variable(&mut self, macro_name: &str, variable: &str, value: Value) {
        self.variables
            .entry(macro_name.to_owned())
            .or_default()
            .insert(variable.to_owned(), value);
    }

    fn run_lines(&mut self, lines: &[&str]) {
        for line in lines {
            if self.refusal.is_some() {
                break;
            }

            self.run_line(line);
        }
    }

    fn run_line(&mut self, line: &str) {
        let mut parts = line.split_whitespace();

        let Some(command) = parts.next() else {
            return;
        };
        let params: BTreeMap<String, String> = parts
            .filter_map(|word| {
                let (key, value) = word.split_once('=')?;
                Some((key.to_owned(), value.to_owned()))
            })
            .collect();

        match command {
            "QUAD_GANTRY_LEVEL" | "Z_TILT_ADJUST" => self.events.push(Event::Level),

            "SET_HEATER_TEMPERATURE" => {
                let heater = params["HEATER"].clone();
                let target: f64 = params["TARGET"].parse().unwrap();

                if let Some(tool) = self
                    .printer
                    .tools
                    .iter_mut()
                    .find(|tool| tool.name == heater)
                {
                    tool.target = target;
                }

                self.events.push(Event::SetTarget { heater, target });
            }

            "SET_GCODE_VARIABLE" => {
                let macro_name = params["MACRO"].clone();
                let variable = params["VARIABLE"].clone();
                let raw = params["VALUE"].trim_matches('"');
                let value = parse_klipper_literal(raw);

                self.set_variable(&macro_name, &variable, value);
            }

            "G4" => {
                let ms: f64 = line
                    .split_whitespace()
                    .nth(1)
                    .unwrap()
                    .strip_prefix('P')
                    .unwrap()
                    .parse()
                    .unwrap();
                let elapsed = ms / 1000.0;

                self.seconds += elapsed;

                for tool in &mut self.printer.tools {
                    let floor = tool.target.max(AMBIENT);

                    if tool.temperature > floor {
                        tool.temperature =
                            (tool.temperature - self.cooling_rate * elapsed).max(floor);
                    }
                }
            }

            "M400" => {}

            "TEMPERATURE_WAIT" => {
                let sensor = params["SENSOR"].clone();
                let minimum: f64 = params["MINIMUM"].parse().unwrap();

                if let Some(tool) = self
                    .printer
                    .tools
                    .iter_mut()
                    .find(|tool| tool.name == sensor)
                {
                    tool.temperature = tool.temperature.max(minimum);
                }

                self.events.push(Event::WaitTemperature { sensor, minimum });
            }

            "CARTOGRAPHER_TOUCH_HOME" => self.run_touch_command(command, true),
            "CARTOGRAPHER_TOUCH" => self.run_touch_command(command, false),
            "BED_MESH_CALIBRATE" => self.events.push(Event::Mesh(line.to_owned())),
            name if is_a_macro(name) => self.run_macro(name, params),
            other => panic!("unexpected command: {other} ({line})"),
        }
    }

    fn run_touch_command(&mut self, command: &str, check_temp: bool) {
        let tool = self.printer.tool();
        let hottest = tool.temperature.max(tool.target);

        if !self.printer.homed_axes.contains('x') || !self.printer.homed_axes.contains('y') {
            self.refusal = Some("Must home x and y before touch homing".to_owned());
            return;
        }

        if check_temp && hottest > self.configured_limit + 2.0 {
            self.refusal = Some(format!(
                "Nozzle temperature must be below {:.0}C, was {:.1}C",
                self.configured_limit, hottest
            ));
            return;
        }

        self.events.push(Event::Touch {
            command: command.to_owned(),
            temperature: tool.temperature,
            target: tool.target,
        });
        self.printer.homed_axes = "xyz";
    }

    fn run_macro(&mut self, name: &str, params: BTreeMap<String, String>) {
        let keeper = crate::render::keeper_of_the_variables(name);
        let call = Call {
            params,
            variables: self.variables.get(keeper).cloned().unwrap_or_default(),
        };
        let rendered = render_macro(name, &self.printer, &call);

        self.messages.extend(rendered.messages);

        if let Some(refusal) = rendered.refusal {
            self.refusal = Some(refusal);
            return;
        }

        for emitted in rendered.gcode {
            if self.refusal.is_some() {
                break;
            }

            self.run_line(&emitted);
        }
    }

    fn touches(&self) -> Vec<(String, f64, f64)> {
        self.events
            .iter()
            .filter_map(|event| match event {
                Event::Touch {
                    command,
                    temperature,
                    target,
                } => Some((command.clone(), *temperature, *target)),
                _ => None,
            })
            .collect()
    }

    fn meshes(&self) -> Vec<&str> {
        self.events
            .iter()
            .filter_map(|event| match event {
                Event::Mesh(line) => Some(line.as_str()),
                _ => None,
            })
            .collect()
    }

    fn waited_for_heat(&self) -> bool {
        self.events
            .iter()
            .any(|event| matches!(event, Event::WaitTemperature { .. }))
    }

    fn set_targets(&self) -> Vec<(&str, f64)> {
        self.events
            .iter()
            .filter_map(|event| match event {
                Event::SetTarget { heater, target } => Some((heater.as_str(), *target)),
                _ => None,
            })
            .collect()
    }

    fn says(&self, words: &str) -> bool {
        self.messages.iter().any(|message| message.contains(words))
    }
}

fn parse_klipper_literal(raw: &str) -> Value {
    match raw {
        "True" => json!(true),
        "False" => json!(false),
        other => serde_json::from_str(&other.replace('\'', "\"")).unwrap(),
    }
}

fn cartographer_printer(limit: f64, model: &str) -> Printer {
    let mut printer =
        Printer::cartesian(235.0, 235.0).with_parts(&[Rect::new([80.0, 80.0], [140.0, 140.0])]);

    printer.mesh = Some(MeshSection::rectangular([15.0; 2], [220.0; 2], [9, 7]));
    printer
        .extra_settings
        .insert("cartographer".to_owned(), json!({}));
    printer.extra_settings.insert(
        "cartographer touch".to_owned(),
        json!({"unsafe_max_touch_temperature": limit}),
    );
    printer.extras.insert(
        "cartographer".to_owned(),
        json!({"touch": {"current_model": model}}),
    );
    printer
}

fn scanner_printer(limit: f64, mode: &str) -> Printer {
    let mut printer =
        Printer::cartesian(235.0, 235.0).with_parts(&[Rect::new([80.0, 80.0], [140.0, 140.0])]);

    printer.mesh = Some(MeshSection::rectangular([15.0; 2], [220.0; 2], [9, 7]));
    printer.extra_settings.insert(
        "scanner".to_owned(),
        json!({"mode": mode, "scanner_touch_max_temp": limit}),
    );
    printer
        .extras
        .insert("scanner".to_owned(), json!({"model": "default"}));
    printer
}

#[test]
fn touch_runs_after_levelling_before_mesh_and_restores_target_for_every_initial_state() {
    let cases = [
        ("off", 25.0, 0.0, false),
        ("cool", 100.0, 100.0, false),
        ("at 150", 150.0, 150.0, false),
        ("at 250 reached", 250.0, 250.0, true),
        ("at 250 still heating hot", 190.0, 250.0, false),
        ("at 250 still heating cool", 120.0, 250.0, false),
    ];

    for (label, initial_temp, initial_target, expects_wait) in cases {
        let mut printer = cartographer_printer(150.0, "default");

        printer.tools[0].temperature = initial_temp;
        printer.tools[0].target = initial_target;

        let mut model = TouchModel::new(printer, 2.0, 150.0);

        model.set_variable("TILLER_PURGE", "touch_before_mesh", json!(true));
        model.run_lines(&["QUAD_GANTRY_LEVEL", "TILLER_MESH"]);

        let level_at = model
            .events
            .iter()
            .position(|event| matches!(event, Event::Level))
            .unwrap();
        let touch_at = model
            .events
            .iter()
            .position(|event| matches!(event, Event::Touch { .. }))
            .unwrap();
        let mesh_at = model
            .events
            .iter()
            .position(|event| matches!(event, Event::Mesh(_)))
            .unwrap();

        assert_eq!(model.refusal, None, "{label}");
        assert!(
            level_at < touch_at && touch_at < mesh_at,
            "{label}: {:?}",
            model.events
        );
        assert_eq!(model.printer.tools[0].target, initial_target, "{label}");
        assert_eq!(model.waited_for_heat(), expects_wait, "{label}");

        let touches = model.touches();
        let [(command, touch_temp, touch_target)] = touches.as_slice() else {
            panic!("{label}: expected one touch, got {touches:?}");
        };

        assert_eq!(command, "CARTOGRAPHER_TOUCH_HOME", "{label}");
        assert!(*touch_temp <= 150.0, "{label}: {touch_temp}");
        assert!(*touch_target <= 150.0, "{label}: {touch_target}");

        for (_, set) in model.set_targets() {
            assert!(set <= initial_target, "{label}: raised target to {set}");
            assert!(
                initial_target != 0.0,
                "{label}: cold nozzle had heater set to {set}"
            );
        }
    }
}

#[test]
fn a_nozzle_that_does_not_cool_in_time_ends_in_words_within_the_bound_and_still_meshes() {
    let mut printer = cartographer_printer(150.0, "default");

    printer.tools[0].temperature = 250.0;
    printer.tools[0].target = 250.0;

    let mut model = TouchModel::new(printer, 0.1, 150.0);

    model.set_variable("TILLER_PURGE", "touch_before_mesh", json!(true));
    model.run_lines(&["TILLER_MESH"]);

    assert_eq!(model.refusal, None);
    assert_eq!(model.touches(), []);
    assert_eq!(model.meshes().len(), 1);
    assert!(model.seconds > 0.0 && model.seconds <= WAIT_BOUND);
    assert_eq!(model.printer.tools[0].target, 250.0);
    assert!(model.waited_for_heat());
    assert!(model.says("TILLER_TOUCH: skipped, extruder did not cool"));
}

#[test]
fn a_nozzle_held_at_the_limit_is_touched_at_once_though_it_wobbles_around_it() {
    for temperature in [149.4, 150.0, 150.3, 150.9] {
        let mut printer = cartographer_printer(150.0, "default");

        printer.tools[0].temperature = temperature;
        printer.tools[0].target = 150.0;

        let mut model = TouchModel::new(printer, 2.0, 150.0);

        model.run_lines(&["TILLER_MESH TOUCH=1"]);

        assert_eq!(model.touches().len(), 1, "{temperature}");
        assert_eq!(model.set_targets(), [], "{temperature}");
        assert!(model.seconds.abs() < f64::EPSILON, "{temperature}");
    }
}

#[test]
fn paused_print_and_unhomed_axes_are_refused() {
    let printer = cartographer_printer(150.0, "default");
    let [by_macro, by_card] = printer.paused_in_every_way();

    let macro_paused = render_macro("TILLER_TOUCH", &by_macro, &Call::default());
    let card_paused = render_macro("TILLER_TOUCH", &by_card, &Call::default());

    assert!(
        macro_paused
            .refusal
            .as_deref()
            .unwrap_or_default()
            .contains("CLEAR_PAUSE")
    );
    assert!(
        card_paused
            .refusal
            .as_deref()
            .unwrap_or_default()
            .contains("TILLER_TOUCH: a print is paused")
    );
    assert!(!card_paused.refusal.unwrap().contains("CLEAR_PAUSE"));

    for homed in ["", "x", "y", "z"] {
        let mut unhomed = cartographer_printer(150.0, "default");

        unhomed.homed_axes = homed;

        let rendered = render_macro("TILLER_TOUCH", &unhomed, &Call::default());

        assert!(
            rendered
                .refusal
                .as_deref()
                .unwrap_or_default()
                .contains("home X and Y first"),
            "{homed:?}: {rendered:?}"
        );
    }

    let mut xy_only = cartographer_printer(150.0, "default");

    xy_only.homed_axes = "xy";
    xy_only.tools[0].temperature = 100.0;
    xy_only.tools[0].target = 100.0;

    let mut model = TouchModel::new(xy_only, 2.0, 150.0);

    model.run_lines(&["TILLER_TOUCH"]);

    assert_eq!(model.refusal, None);
    assert_eq!(model.touches().len(), 1);
}

#[test]
fn no_probe_and_uncalibrated_probe_skip_in_words_and_keep_meshing() {
    let mut no_probe =
        Printer::cartesian(235.0, 235.0).with_parts(&[Rect::new([80.0, 80.0], [140.0, 140.0])]);

    no_probe.mesh = Some(MeshSection::rectangular([15.0; 2], [220.0; 2], [9, 7]));
    no_probe.tools[0].temperature = 250.0;
    no_probe.tools[0].target = 250.0;

    let uncalibrated_carto = cartographer_printer(150.0, "none");
    let uncalibrated_scanner = scanner_printer(150.0, "scan");

    for (printer, expected_words) in [
        (no_probe, "TILLER_TOUCH: skipped, no Cartographer probe"),
        (
            uncalibrated_carto,
            "TILLER_TOUCH: skipped, the probe is not calibrated for touch",
        ),
        (
            uncalibrated_scanner,
            "TILLER_TOUCH: skipped, the probe is not calibrated for touch",
        ),
    ] {
        let original_target = printer.tools[0].target;
        let mut model = TouchModel::new(printer, 2.0, 150.0);

        model.set_variable("TILLER_PURGE", "touch_before_mesh", json!(true));
        model.run_lines(&["TILLER_MESH"]);

        assert_eq!(model.refusal, None);
        assert_eq!(model.touches(), []);
        assert_eq!(model.meshes().len(), 1);
        assert_eq!(model.printer.tools[0].target, original_target);
        assert_eq!(model.set_targets(), []);
        assert!(model.says(expected_words), "{:?}", model.messages);
    }
}

#[test]
fn two_extruders_only_checks_active_and_skips_when_another_is_hot() {
    let mut printer = cartographer_printer(150.0, "default");
    let mut second = Tool::with_nozzle("extruder1", 0.4);

    printer.tools[0].temperature = 220.0;
    printer.tools[0].target = 220.0;
    second.temperature = 100.0;
    second.target = 100.0;
    printer.tools.push(second);
    printer.active_tool = "extruder1";

    let mut skipped = TouchModel::new(printer.clone(), 2.0, 150.0);

    skipped.set_variable("TILLER_PURGE", "touch_before_mesh", json!(true));
    skipped.run_lines(&["TILLER_MESH"]);

    assert_eq!(skipped.refusal, None);
    assert_eq!(skipped.touches(), []);
    assert_eq!(skipped.meshes().len(), 1);
    assert_eq!(skipped.set_targets(), []);
    assert!(skipped.says("TILLER_TOUCH: skipped, extruder is hotter than 150 C"));

    printer.tools[0].temperature = 100.0;
    printer.tools[0].target = 100.0;
    printer.tools[1].temperature = 220.0;
    printer.tools[1].target = 220.0;

    let mut cooled = TouchModel::new(printer, 2.0, 150.0);

    cooled.set_variable("TILLER_PURGE", "touch_before_mesh", json!(true));
    cooled.run_lines(&["TILLER_MESH"]);

    assert_eq!(cooled.refusal, None);
    assert_eq!(cooled.touches().len(), 1);
    assert_eq!(cooled.meshes().len(), 1);
    assert_eq!(cooled.printer.tools[0].target, 100.0);
    assert_eq!(cooled.printer.tools[1].target, 220.0);
    assert!(
        cooled
            .set_targets()
            .iter()
            .all(|(heater, _)| *heater == "extruder1")
    );
}

#[test]
fn both_generations_of_the_plugin_work_and_cap_limit_at_150() {
    for (mut printer, expected_command, raw_limit) in [
        (
            cartographer_printer(180.0, "default"),
            "CARTOGRAPHER_TOUCH_HOME",
            180.0_f64,
        ),
        (
            cartographer_printer(130.0, "default"),
            "CARTOGRAPHER_TOUCH_HOME",
            130.0_f64,
        ),
        (
            scanner_printer(180.0, "touch"),
            "CARTOGRAPHER_TOUCH",
            180.0_f64,
        ),
        (
            scanner_printer(130.0, "touch"),
            "CARTOGRAPHER_TOUCH",
            130.0_f64,
        ),
    ] {
        printer.tools[0].temperature = 240.0;
        printer.tools[0].target = 240.0;

        let effective_limit = raw_limit.min(150.0);
        let mut model = TouchModel::new(printer, 2.0, raw_limit);

        model.set_variable("TILLER_PURGE", "touch_before_mesh", json!(true));
        model.run_lines(&["TILLER_MESH"]);

        let touches = model.touches();
        let [(command, touch_temp, touch_target)] = touches.as_slice() else {
            panic!("expected one touch: {:?}", model.events);
        };

        assert_eq!(model.refusal, None);
        assert_eq!(command, expected_command);
        assert!(
            *touch_temp <= effective_limit,
            "{touch_temp} > {effective_limit}"
        );
        assert!(
            *touch_target <= effective_limit,
            "{touch_target} > {effective_limit}"
        );
        assert_eq!(model.printer.tools[0].target, 240.0);
    }
}

#[test]
fn off_changes_nothing_to_the_byte_and_parameter_overrides_variable() {
    let printer = cartographer_printer(150.0, "default");
    let default_mesh = render_mesh(&printer, &Call::default());
    let forced_off = render_mesh(
        &printer,
        &Call::with(&[("TOUCH", "0")]).set("touch_before_mesh", true),
    );
    let forced_on = render_mesh(&printer, &Call::with(&[("TOUCH", "1")]));
    let bad_param = render_mesh(&printer, &Call::with(&[("TOUCH", "2")]));

    assert_eq!(default_mesh, forced_off);
    assert_eq!(default_mesh.gcode.len(), 1);
    assert!(default_mesh.gcode[0].starts_with("BED_MESH_CALIBRATE"));
    assert_eq!(forced_on.gcode[0], "TILLER_TOUCH");
    assert_eq!(forced_on.gcode[1], default_mesh.gcode[0]);
    assert_eq!(
        bad_param.refusal.as_deref(),
        Some("TILLER_MESH: TOUCH must be 0 or 1")
    );
}

#[test]
fn waiting_uses_no_delayed_gcode_timer_so_nothing_fires_after_cancel_or_stop() {
    assert!(!PURGE.contents.contains("[delayed_gcode"));
    assert!(!PURGE.contents.contains("UPDATE_DELAYED_GCODE"));
}

proptest! {
    #![proptest_config(thorough())]

    #[test]
    fn never_touches_above_the_limit_and_its_wobble_over_random_temperatures_limits_and_cooling_speeds(
        initial_temp in 20.0_f64..300.0,
        initial_target in prop_oneof![Just(0.0_f64), 40.0_f64..300.0],
        configured_limit in 80.0_f64..220.0,
        cooling_rate in 0.0_f64..5.0,
        use_scanner in any::<bool>(),
    ) {
        let mut printer = if use_scanner {
            scanner_printer(configured_limit, "touch")
        } else {
            cartographer_printer(configured_limit, "default")
        };

        printer.tools[0].temperature = initial_temp;
        printer.tools[0].target = initial_target;

        let effective_limit = configured_limit.min(150.0);
        let mut model = TouchModel::new(printer, cooling_rate, configured_limit);

        model.set_variable("TILLER_PURGE", "touch_before_mesh", json!(true));
        model.run_lines(&["TILLER_MESH"]);

        prop_assert_eq!(model.refusal.as_deref(), None);
        prop_assert_eq!(model.meshes().len(), 1);
        prop_assert!(model.seconds <= WAIT_BOUND + 1e-6);
        prop_assert!((model.printer.tools[0].target - initial_target).abs() < 0.05);

        for (_, set) in model.set_targets() {
            prop_assert!(set <= initial_target + 0.05);
            if initial_target == 0.0 {
                prop_assert!(false, "cold nozzle had heater set to {set}");
            }
        }

        for (_, touch_temp, touch_target) in model.touches() {
            prop_assert!(touch_temp <= effective_limit + WOBBLE + 1e-6);
            prop_assert!(touch_target <= effective_limit + 1e-6);
        }
    }
}
