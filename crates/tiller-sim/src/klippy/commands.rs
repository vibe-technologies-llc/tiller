use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::{
    Departure, Event, Klippy,
    jobs::{DONE, Job, Outcome, Step, Wait, lines},
};
use crate::{
    command::Command, heater::HeaterName, macros::RemoteCall, plant::SimProbe, position::Axis,
    refusal::Refusal,
};

const RESTART_DWELL_SECONDS: f64 = 0.5;

const EARLY_COMMANDS: [&str; 6] = [
    "FIRMWARE_RESTART",
    "HELP",
    "M105",
    "M112",
    "M115",
    "RESTART",
];

const CONFIGURED_COMMANDS_THAT_OUTLAST_A_SHUTDOWN: [&str; 3] = ["M114", "M118", "RESPOND"];

const COMMANDS_WITHOUT_HELP: [&str; 29] = [
    "G0", "G1", "G21", "G28", "G4", "G90", "G91", "G92", "M104", "M105", "M106", "M107", "M109",
    "M112", "M114", "M115", "M117", "M118", "M140", "M18", "M190", "M204", "M220", "M221", "M400",
    "M73", "M82", "M83", "M84",
];

const COMMANDS_WITH_HELP: [(&str, &str); 33] = [
    ("BED_MESH_CALIBRATE", "Perform Mesh Bed Leveling"),
    (
        "BED_MESH_CLEAR",
        "Clear the Mesh so no z-adjustment is made",
    ),
    ("BED_MESH_PROFILE", "Bed Mesh Persistent Storage management"),
    ("CANCEL_PRINT", "Cancel the current print"),
    (
        "CLEAR_PAUSE",
        "Clears the current paused state without resuming the print",
    ),
    ("EXCLUDE_OBJECT", "Cancel moves inside a specified objects"),
    ("EXCLUDE_OBJECT_DEFINE", "Provides a summary of an object"),
    ("EXCLUDE_OBJECT_END", "Marks the end the current object"),
    (
        "EXCLUDE_OBJECT_START",
        "Marks the beginning the current object as labeled",
    ),
    (
        "FIRMWARE_RESTART",
        "Restart firmware, host, and reload config",
    ),
    (
        "HELP",
        "Report the list of available extended G-Code commands",
    ),
    ("MANUAL_PROBE", "Start manual probe helper script"),
    ("PAUSE", "Pauses the current print"),
    ("RESPOND", "Echo the message prepended with a prefix"),
    ("RESTART", "Reload config file and restart host software"),
    (
        "RESTORE_GCODE_STATE",
        "Restore a previously saved G-Code state",
    ),
    ("RESUME", "Resumes the print from a pause"),
    ("SAVE_CONFIG", "Overwrite config file and restart"),
    ("SAVE_GCODE_STATE", "Save G-Code coordinate state"),
    (
        "SDCARD_PRINT_FILE",
        "Loads a SD file and starts the print.  May include files in subdirectories.",
    ),
    (
        "SDCARD_RESET_FILE",
        "Clears a loaded SD File. Stops the print if necessary",
    ),
    ("SET_FAN_SPEED", "Sets the speed of a fan"),
    ("SET_FILAMENT_SENSOR", "Sets the filament sensor on/off"),
    (
        "SET_GCODE_OFFSET",
        "Set a virtual offset to g-code positions",
    ),
    (
        "SET_GCODE_VARIABLE",
        "Set the value of a G-Code macro variable",
    ),
    ("SET_HEATER_TEMPERATURE", "Sets a heater temperature"),
    ("SET_LED", "Set the color of an LED"),
    ("SET_PIN", "Set the value of an output pin"),
    ("SET_PRESSURE_ADVANCE", "Set pressure advance parameters"),
    (
        "SET_PRINT_STATS_INFO",
        "Pass slicer info like layer act and total to klipper",
    ),
    ("SET_VELOCITY_LIMIT", "Set printer velocity limits"),
    ("TURN_OFF_HEATERS", "Turn off all heaters"),
    ("Z_OFFSET_APPLY_ENDSTOP", "Adjust the z endstop_position"),
];

fn is_available(name: &str, is_ready: bool, has_loaded: bool) -> bool {
    is_ready
        || EARLY_COMMANDS.contains(&name)
        || has_loaded && CONFIGURED_COMMANDS_THAT_OUTLAST_A_SHUTDOWN.contains(&name)
}

impl Klippy {
    pub fn command_help(&self) -> Map<String, Value> {
        self.commands_with_help()
            .filter(|(name, _)| self.has_loaded() || EARLY_COMMANDS.contains(name))
            .map(|(name, help)| (name.to_owned(), json!(help)))
            .collect()
    }

    pub(super) fn command_status(&self) -> Value {
        let commands: Map<String, Value> = COMMANDS_WITHOUT_HELP
            .into_iter()
            .map(|name| (name, json!({})))
            .chain(
                self.commands_with_help()
                    .map(|(name, help)| (name, json!({"help": help}))),
            )
            .filter(|(name, _)| is_available(name, self.is_ready(), self.has_loaded()))
            .map(|(name, entry)| (name.to_owned(), entry))
            .collect();

        json!({"commands": commands})
    }

    pub(super) fn available_help(&self) -> BTreeMap<&str, &str> {
        self.commands_with_help()
            .filter(|(name, _)| is_available(name, self.is_ready(), self.has_loaded()))
            .collect()
    }

    fn commands_with_help(&self) -> impl Iterator<Item = (&str, &str)> {
        let manual_probe = self.manual_probe.is_some().then_some([
            ("ABORT", "Abort manual Z probing tool"),
            ("ACCEPT", "Accept the current Z position"),
            ("TESTZ", "Move to new Z height"),
        ]);
        let cartographer = (self.probe == SimProbe::Cartographer).then_some([
            ("CARTOGRAPHER_SCAN_CALIBRATE", "Run the scan calibration"),
            ("CARTOGRAPHER_SCAN_MODEL", "Manage saved scan models"),
            ("CARTOGRAPHER_TOUCH_CALIBRATE", "Run the touch calibration"),
            ("CARTOGRAPHER_TOUCH_HOME", "Touch the bed to home Z axis"),
            ("CARTOGRAPHER_TOUCH_MODEL", "Manage saved touch models"),
        ]);

        COMMANDS_WITH_HELP
            .into_iter()
            .chain(manual_probe.into_iter().flatten())
            .chain(cartographer.into_iter().flatten())
            .chain(self.macros.help())
    }

    pub(super) fn execute(&mut self, line: &str, job: &mut Job) -> Outcome {
        let mut command = Command::parse(line);

        let name = match command.name().split_once(' ') {
            Some((name @ ("M117" | "M118"), _)) => name.to_owned(),
            _ => command.name().to_owned(),
        };

        if !is_available(&name, self.is_ready(), self.has_loaded()) {
            return Err(Refusal::NotReady {
                state_message: self.state_message().to_owned(),
            });
        }

        if command.is_extended() && !name.is_empty() {
            command.read_options()?;
        }

        if let Some(call) = RemoteCall::made_by(&name, &command) {
            self.events.push(Event::RemoteCall(call));
        }

        if let Some(script) = self.macros.expand(&name, &command) {
            job.run_next(lines(&script));
            return DONE;
        }

        self.run_command(&name, &command, job)
    }

    fn run_command(&mut self, name: &str, command: &Command, job: &mut Job) -> Outcome {
        match name {
            "" | "G21" => DONE,

            "RESTART" => self.leave(Departure::Restart, job),
            "FIRMWARE_RESTART" => self.leave(Departure::FirmwareRestart, job),

            "M112" => {
                self.shut_down("Shutdown due to M112 command");
                DONE
            }

            "G0" | "G1" => self.move_by_words(command),
            "G28" => Self::home(command, job),
            "G4" => self.dwell(command),
            "G90" => done(|| self.moves.now.is_absolute = true),
            "G91" => done(|| self.moves.now.is_absolute = false),
            "M82" => done(|| self.moves.now.is_extrusion_absolute = true),
            "M83" => done(|| self.moves.now.is_extrusion_absolute = false),
            "G92" => self.set_position(command),
            "M220" => self.override_speed(command),
            "M221" => self.override_extrusion(command),
            "M400" => Ok(Some(Wait::Motion)),
            "M204" => self.set_acceleration(command),
            "SET_VELOCITY_LIMIT" => self.set_velocity_limit(command),
            "SET_PRESSURE_ADVANCE" => self.set_pressure_advance(command),
            "M114" => done(|| self.report_position()),
            "M115" => done(|| self.report_version()),
            "HELP" => done(|| self.report_help()),
            "M118" => done(|| self.echo(command)),
            "RESPOND" => self.answer_back(command),
            "SET_LED" => self.set_led(command),
            "SAVE_CONFIG" => self.save_config(job),
            "M18" | "M84" => done(|| self.toolhead.turn_motors_off()),
            "SET_GCODE_OFFSET" => self.set_offset(command),
            "Z_OFFSET_APPLY_ENDSTOP" => done(|| self.apply_offset_to_the_endstop()),

            "SAVE_GCODE_STATE" => {
                done(|| self.moves.save(command.text("NAME").unwrap_or("default")))
            }

            "RESTORE_GCODE_STATE" => self.restore_state(command),

            "M104" => self.heat_extruder(command, false),
            "M109" => self.heat_extruder(command, true),
            "M140" => self.heat(HeaterName::Bed, command.number("S")?, false),
            "M190" => self.heat(HeaterName::Bed, command.number("S")?, true),
            "M105" => done(|| self.report_temperatures()),
            "SET_HEATER_TEMPERATURE" => self.set_heater(command),
            "TURN_OFF_HEATERS" => done(|| self.turn_heaters_off()),
            "M106" => self.set_part_fan(command),
            "M107" => done(|| self.outputs.fan = 0.0),
            "SET_FAN_SPEED" => self.set_exhaust_fan(command),
            "SET_PIN" => self.set_pin(command),
            "SET_FILAMENT_SENSOR" => self.set_filament_sensor(command),
            "SET_GCODE_VARIABLE" => self.set_variable(command),
            "BED_MESH_CALIBRATE" => self.calibrate_mesh(command, job),
            "BED_MESH_PROFILE" => self.manage_mesh_profile(command),
            "BED_MESH_CLEAR" => done(|| self.mesh.change().clear()),

            "CARTOGRAPHER_SCAN_CALIBRATE" if self.probe == SimProbe::Cartographer => {
                self.cartographer_scan_calibrate(command, job)
            }

            "CARTOGRAPHER_TOUCH_CALIBRATE" if self.probe == SimProbe::Cartographer => {
                self.cartographer_touch_calibrate(command, job)
            }

            "CARTOGRAPHER_SCAN_MODEL" if self.probe == SimProbe::Cartographer => {
                self.cartographer_scan_model(command)
            }

            "CARTOGRAPHER_TOUCH_MODEL" if self.probe == SimProbe::Cartographer => {
                self.cartographer_touch_model(command)
            }

            "CARTOGRAPHER_TOUCH_HOME" if self.probe == SimProbe::Cartographer => {
                self.cartographer_touch_home(job)
            }

            "MANUAL_PROBE" => self.start_manual_probe(command),
            "TESTZ" if self.manual_probe.is_some() => self.testz(command),
            "ACCEPT" | "NEXT" if self.manual_probe.is_some() => self.accept_manual_probe(job),
            "ABORT" if self.manual_probe.is_some() => self.abort_manual_probe(job),

            "M73" => self.set_progress(command),
            "M117" => done(|| self.display.show(command.raw_parameters_after("M117"))),
            "SDCARD_PRINT_FILE" => self.print_file(command),
            "SDCARD_RESET_FILE" => self.reset_file(),
            "PAUSE" => done(|| self.pause()),
            "RESUME" => self.resume(command),
            "CLEAR_PAUSE" => done(|| self.clear_pause()),
            "CANCEL_PRINT" => done(|| self.cancel()),
            "SET_PRINT_STATS_INFO" => self.set_layers(command),
            "EXCLUDE_OBJECT_DEFINE" => self.define_object(command),
            "EXCLUDE_OBJECT_START" => self.start_object(command),
            "EXCLUDE_OBJECT_END" => done(|| self.end_object(command)),
            "EXCLUDE_OBJECT" => self.exclude_object(command),

            _ => done(|| self.respond_info(&format!("Unknown command:\"{name}\""))),
        }
    }

    pub(super) fn report_temperatures(&mut self) {
        if !self.has_loaded() {
            return;
        }

        self.respond(format!(
            "B:{:.1} /{:.1} T0:{:.1} /{:.1}",
            self.bed.reading(),
            self.bed.target(),
            self.extruder.reading(),
            self.extruder.target()
        ));
    }

    pub(super) fn leave(&mut self, departure: Departure, job: &mut Job) -> Outcome {
        job.run_next([Step::Leave(departure)]);

        if !self.is_ready() {
            return DONE;
        }

        self.turn_heaters_off();
        self.outputs.fan = 0.0;
        self.outputs.exhaust = 0.0;
        self.toolhead.dwell(RESTART_DWELL_SECONDS);

        Ok(Some(Wait::Motion))
    }

    fn home(command: &Command, job: &mut Job) -> Outcome {
        let named: Vec<Axis> = Axis::ALL
            .into_iter()
            .filter(|axis| command.text(axis.letter()).is_some())
            .collect();
        let axes = if named.is_empty() {
            Axis::ALL.to_vec()
        } else {
            named
        };
        let steps: Vec<Step> = axes
            .into_iter()
            .flat_map(|axis| [Step::SeekEndstop(axis), Step::FoundEndstop(axis)])
            .collect();

        job.run_next(steps);

        DONE
    }
}

fn done(act: impl FnOnce()) -> Outcome {
    act();
    DONE
}
