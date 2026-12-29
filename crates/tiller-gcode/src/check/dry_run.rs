mod counting;
mod heat;
mod heating;
mod motion;
mod moving;
mod printed;

use std::{collections::BTreeMap, mem};

use self::{
    counting::Counting,
    heat::Heat,
    motion::{Homed, Motion},
    printed::Printed,
};
use super::{
    finding::{Certainty, Place},
    given::{Amount, Given},
    limits::Limits,
    notes::Notes,
    own_tests::{self, OwnTest},
    printer::Printer,
    problem::{Axis, Problem},
    reach::{self, Reach},
    reading::Effect,
};
use crate::language::{Instruction, Reference, syntax::Form};

const ENOUGH_CURRENT: f64 = 1.001;
const MOST_MOTORS_REMEMBERED: usize = 16;

const NAMES_OF_A_HOTENDS_FAN: [&str; 5] =
    ["HOTEND", "HOT_END", "HEATSINK", "HEAT_SINK", "HEATBREAK"];

const LOWERS_THE_HEAD: [&str; 27] = [
    "AXIS_TWIST_COMPENSATION_CALIBRATE",
    "BED_MESH_CALIBRATE",
    "BED_SCREWS_ADJUST",
    "BED_TILT_CALIBRATE",
    "CARTOGRAPHER_AXIS_TWIST_COMPENSATION",
    "CARTOGRAPHER_CALIBRATE",
    "CARTOGRAPHER_ESTIMATE_BACKLASH",
    "CARTOGRAPHER_SCAN_ACCURACY",
    "CARTOGRAPHER_SCAN_CALIBRATE",
    "CARTOGRAPHER_SCAN_PROBE",
    "CARTOGRAPHER_TEMPERATURE_CALIBRATE",
    "CARTOGRAPHER_THRESHOLD_SCAN",
    "CARTOGRAPHER_TOUCH",
    "CARTOGRAPHER_TOUCH_ACCURACY",
    "CARTOGRAPHER_TOUCH_CALIBRATE",
    "CARTOGRAPHER_TOUCH_HOME",
    "CARTOGRAPHER_TOUCH_PROBE",
    "DELTA_CALIBRATE",
    "PROBE",
    "PROBE_ACCURACY",
    "PROBE_CALIBRATE",
    "PROBE_EDDY_CURRENT_CALIBRATE",
    "PROBE_EDDY_CURRENT_TAP_CALIBRATE",
    "QUAD_GANTRY_LEVEL",
    "SCREWS_TILT_CALCULATE",
    "Z_ENDSTOP_CALIBRATE",
    "Z_TILT_ADJUST",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Macro,
}

#[derive(Debug)]
struct Open {
    name: String,
    place: Place,
}

#[derive(Debug)]
pub struct DryRun<'a> {
    printer: &'a Printer,
    macros: BTreeMap<String, Reach>,
    kind: Kind,
    at_most: Certainty,
    motion: Motion,
    heat: Heat,
    printed: Printed,
    counting: Counting,
    has_printed: bool,
    stood_still: f64,
    fastest: Option<f64>,
    idle_timeout: Option<f64>,
    object: Option<Open>,
    motors_off: Vec<Open>,
    calibrated: Option<Open>,
    missing: Vec<OwnTest>,
}

impl<'a> DryRun<'a> {
    pub fn new(kind: Kind, reference: &Reference, printer: &'a Printer, own: &[OwnTest]) -> Self {
        let limits = printer.limits();
        let is_a_file = kind == Kind::File;

        let motion = if is_a_file {
            Motion::at_the_start_of_a_file()
        } else {
            Motion::unknown()
        };

        Self {
            printer,
            macros: reach::of_every_macro(printer, reference),
            kind,
            at_most: Certainty::Certain,
            motion,
            heat: Heat::new(is_a_file),
            printed: Printed::default(),
            counting: Counting::default(),
            has_printed: false,
            stood_still: 0.0,
            fastest: limits.and_then(|limits| limits.speed),
            idle_timeout: limits.and_then(|limits| limits.idle_timeout),
            object: None,
            motors_off: Vec::new(),
            calibrated: None,
            missing: own
                .iter()
                .filter(|test| is_a_file && matches!(test, OwnTest::Always(_)))
                .cloned()
                .collect(),
        }
    }

    #[must_use]
    pub fn never_more_than_possible(self) -> Self {
        Self {
            at_most: Certainty::Possible,
            ..self
        }
    }

    fn limits(&self) -> Option<&'a Limits> {
        self.printer.limits()
    }

    fn where_it_is(&self) -> Certainty {
        if self.motion.is_sure {
            self.at_most
        } else {
            Certainty::Possible
        }
    }

    pub fn statement(&mut self, effect: Effect, given: &Given<'_>, notes: &mut Notes) {
        if matches!(
            given.form(),
            Form::Lettered | Form::Spelled | Form::WithText
        ) {
            self.compare_with_the_owners(given, notes);
        }

        match effect {
            Effect::Nothing => {}
            Effect::AnythingAtAll => self.forget(Reach::EVERYTHING),
            Effect::Known(known) => self.instruction(known, given, notes),
            Effect::Macro => self.forget(self.reach_of(&given.name)),

            Effect::KnownButReplaced(known) => {
                let at_most = mem::replace(&mut self.at_most, Certainty::Possible);

                self.instruction(known, given, notes);
                self.forget(self.reach_of(&given.name));
                self.at_most = at_most;
            }
        }
    }

    fn reach_of(&self, name: &str) -> Reach {
        self.macros.get(name).copied().unwrap_or(Reach::EVERYTHING)
    }

    pub fn forget_everything(&mut self) {
        self.forget(Reach::EVERYTHING);
        self.motion = Motion::unknown();
    }

    fn forget(&mut self, reach: Reach) {
        if reach.motion {
            self.motion.forget();
            self.printed.forget();
            self.counting.begin_anew();
            self.motors_off.clear();
        }

        if reach.heat {
            self.heat.forget();
        }

        if reach != Reach::NOTHING {
            self.stood_still = 0.0;
        }
    }

    fn compare_with_the_owners(&mut self, given: &Given<'_>, notes: &mut Notes) {
        let is_this_one = |test: &OwnTest| matches!(test, OwnTest::Never(name) | OwnTest::Always(name) if own_tests::is_named(name, &given.name));

        self.missing.retain(|test| !is_this_one(test));

        let broken: Vec<OwnTest> = notes
            .tests
            .own
            .iter()
            .filter(|test| matches!(test, OwnTest::Never(_)) && is_this_one(test))
            .cloned()
            .collect();

        for test in broken {
            notes.add(
                Problem::OwnTestFailed { test, found: None },
                Certainty::Certain,
                given.range(),
            );
        }
    }

    fn instruction(&mut self, known: &'static Instruction, given: &Given<'_>, notes: &mut Notes) {
        match known.name {
            "G0" | "G1" => self.go_straight(given, notes),
            "G2" => self.go_around(given, true, notes),
            "G3" => self.go_around(given, false, notes),
            "G4" => self.wait(given, notes),
            "G10" | "G11" => self.push_filament(0.0, given, notes),
            "G17" => self.motion.is_level = true,
            "G18" | "G19" => self.motion.is_level = false,
            "G28" => self.home(given, notes),
            "G90" => self.motion.set_places(true),
            "G91" => self.motion.set_places(false),

            "G92" => {
                self.motion.rebase(given);
                self.counting.begin_anew();
            }

            "M82" => self.set_totals(true),
            "M83" => self.set_totals(false),
            "M18" | "M84" => self.motion.switch_motors_off(),

            "M104" | "M109" | "M140" | "M190" | "SET_HEATER_TEMPERATURE" => {
                self.heat(known.name, given, notes);
            }

            "TEMPERATURE_WAIT" => self.wait_for_heat(given),
            "TURN_OFF_HEATERS" => self.heat.turn_all_off(&notes.here(given.range())),
            "ACTIVATE_EXTRUDER" => self.activate(given),
            "M220" => self.motion.set_speed_factor(given.number("S")),
            "M221" => self.motion.set_flow(given.number("S")),
            "M204" => self.set_acceleration(given, &["S", "P", "T"], notes),
            "SET_VELOCITY_LIMIT" => self.set_limits(given, notes),
            "SET_GCODE_OFFSET" => self.motion.shift(given),
            "SAVE_GCODE_STATE" => self.motion.save(given),

            "RESTORE_GCODE_STATE" => {
                self.motion.restore(given);
                self.counting.begin_anew();
            }

            "EXCLUDE_OBJECT_START" => self.begin_an_object(given, notes),
            "EXCLUDE_OBJECT_END" => self.end_an_object(given, notes),
            "SET_FAN_SPEED" => self.set_a_fan(given, "FAN", "SPEED", notes),
            "SET_PIN" => self.set_a_fan(given, "PIN", "VALUE", notes),
            "SET_IDLE_TIMEOUT" => self.idle_timeout = given.number("TIMEOUT").known(),
            "SET_TMC_CURRENT" => self.set_a_current(given, notes),
            "SET_STEPPER_ENABLE" => self.enable_a_motor(given, notes),
            "PID_CALIBRATE" => self.calibrate(given, notes),

            "FORCE_MOVE" | "SET_KINEMATIC_POSITION" => {
                notes.add(
                    Problem::MovesUnchecked {
                        name: known.name.to_owned(),
                    },
                    self.at_most,
                    given.range(),
                );
                self.motion.lose_the_place();
                self.motion.homed = [Homed::Unknown; 3];
            }

            "FIRMWARE_RESTART" | "M112" | "M23" | "M24" | "M26" | "RESTART" | "SAVE_CONFIG"
            | "SDCARD_PRINT_FILE" | "SDCARD_RESET_FILE"
                if self.kind == Kind::File =>
            {
                notes.add(
                    Problem::EndsThePrint {
                        name: known.name.to_owned(),
                    },
                    self.at_most,
                    given.range(),
                );
            }

            name if LOWERS_THE_HEAD.contains(&name) => {
                self.lower_the_head(known.name, given, notes);

                if name == "CARTOGRAPHER_TEMPERATURE_CALIBRATE" {
                    self.heat.forget();
                }
            }

            name => self.anything_else(Reach::of_klippers(name, known.family)),
        }
    }

    fn anything_else(&mut self, reach: Reach) {
        match reach {
            Reach::NOTHING => {}
            Reach::EVERYTHING => self.forget(reach),

            Reach { heat, motion } => {
                if heat {
                    self.heat.forget();
                }

                if motion {
                    self.motion.lose_the_place();
                }
            }
        }
    }

    fn set_totals(&mut self, are_totals: bool) {
        self.motion.set_totals(are_totals);
        self.counting.begin_anew();
    }

    fn begin_an_object(&mut self, given: &Given<'_>, notes: &mut Notes) {
        self.leave_the_object_open(notes);

        self.object = given.text("NAME").map(|name| Open {
            name: name.to_uppercase(),
            place: notes.here(given.range()),
        });
    }

    fn end_an_object(&mut self, given: &Given<'_>, notes: &mut Notes) {
        let ended = given.text("NAME").map(|name| name.to_uppercase());

        let problem = match (self.object.take(), ended) {
            (None, ended) if self.kind == Kind::File => Problem::ObjectNotBegun { object: ended },
            (Some(open), Some(ended)) if open.name != ended => Problem::AnotherObjectEnded {
                open: open.name,
                ended,
            },
            _ => return,
        };

        notes.add(problem, self.at_most, given.range());
    }

    fn leave_the_object_open(&mut self, notes: &mut Notes) {
        if let Some(open) = self.object.take() {
            notes.add_at(
                Problem::ObjectNotEnded { object: open.name },
                self.at_most,
                Some(open.place),
                None,
            );
        }
    }

    fn set_a_fan(&mut self, given: &Given<'_>, named: &str, speed: &str, notes: &mut Notes) {
        let Some(fan) = given.text(named) else {
            return;
        };

        let upper = fan.to_uppercase();

        let cools_the_hotend = NAMES_OF_A_HOTENDS_FAN
            .iter()
            .any(|name| upper.contains(name))
            && !upper.contains("LIGHT")
            && !upper.contains("LED");

        let is_off = given.number(speed).or(0.0) == Amount::Is(0.0);

        if cools_the_hotend && is_off && self.heat.is_the_nozzle_hot(heat::HOT_ENOUGH_TO_CLOG) {
            notes.add(
                Problem::HotendFanOff {
                    fan: fan.into_owned(),
                },
                Certainty::Possible,
                given.range(),
            );
        }
    }

    fn set_a_current(&self, given: &Given<'_>, notes: &mut Notes) {
        let Some(limits) = self.limits() else { return };

        let stepper = given.text("STEPPER");

        let configured = stepper
            .as_deref()
            .and_then(|stepper| limits.currents.get(stepper).copied());

        if let Some(((stepper, configured), asked)) = stepper
            .zip(configured)
            .zip(given.number("CURRENT").known())
            .filter(|((_, configured), asked)| *asked > configured * ENOUGH_CURRENT)
        {
            notes.add(
                Problem::TooMuchCurrent {
                    stepper: stepper.into_owned(),
                    asked,
                    configured,
                },
                self.at_most,
                given.range(),
            );
        }
    }

    fn enable_a_motor(&mut self, given: &Given<'_>, notes: &mut Notes) {
        let Some(stepper) = given.text("STEPPER") else {
            return;
        };

        let is_off = given.number("ENABLE").known() == Some(0.0);
        let moves_an_axis = !stepper.to_lowercase().starts_with(heat::NOZZLE);

        self.motors_off.retain(|off| off.name != *stepper);

        if is_off
            && moves_an_axis
            && self.has_printed
            && self.motors_off.len() < MOST_MOTORS_REMEMBERED
        {
            self.motors_off.push(Open {
                name: stepper.into_owned(),
                place: notes.here(given.range()),
            });
        }
    }

    fn calibrate(&mut self, given: &Given<'_>, notes: &mut Notes) {
        self.heat.forget();

        let calibrated = Open {
            name: given.name.clone().into_owned(),
            place: notes.here(given.range()),
        };

        if self.has_printed {
            self.calibrated_in_a_print(calibrated, notes);
        } else {
            self.calibrated = Some(calibrated);
        }
    }

    fn calibrated_in_a_print(&self, calibrated: Open, notes: &mut Notes) {
        notes.add_at(
            Problem::CalibratesWhilePrinting {
                name: calibrated.name,
            },
            self.at_most,
            Some(calibrated.place),
            None,
        );
    }

    fn print_goes_on(&mut self, notes: &mut Notes) {
        for off in mem::take(&mut self.motors_off) {
            notes.add_at(
                Problem::MotorOffWhilePrinting { stepper: off.name },
                self.at_most,
                Some(off.place),
                None,
            );
        }

        if let Some(calibrated) = self.calibrated.take() {
            self.calibrated_in_a_print(calibrated, notes);
        }

        self.has_printed = true;
    }

    fn needs_homing(&self, axis: Axis, given: &Given<'_>, notes: &mut Notes) {
        let certainty = match self.motion.homed[axis as usize] {
            Homed::Yes | Homed::Unknown => return,
            Homed::NotInTheFile => Certainty::Possible,
            Homed::No => self.at_most,
        };

        notes.add(Problem::MovesUnhomed { axis }, certainty, given.range());
    }

    pub fn finish(&mut self, notes: &mut Notes) {
        if self.kind == Kind::Macro {
            return;
        }

        self.leave_the_object_open(notes);

        for (heater, asked, place) in self.heat.left_on() {
            notes.add_at(
                Problem::LeftOn {
                    heater: heater.to_owned(),
                    asked,
                    idle_timeout: self.idle_timeout,
                },
                self.at_most,
                Some(place.clone()),
                None,
            );
        }

        for test in mem::take(&mut self.missing) {
            notes.add_at(
                Problem::OwnTestFailed { test, found: None },
                Certainty::Certain,
                None,
                None,
            );
        }
    }
}
