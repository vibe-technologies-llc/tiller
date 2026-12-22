use serde_json::{Map, Value, json};

use super::{
    Departure, Klippy,
    jobs::{DONE, Job, Outcome, Step, Wait, lines},
};
use crate::{
    command::Command,
    heater::HeaterName,
    macros::{NAMES, object_name},
    position::Axis,
    refusal::Refusal,
};

const RESTART_DWELL_SECONDS: f64 = 0.5;

const MACRO_HELP: &str = "G-Code macro";

const EARLY_COMMANDS: [&str; 4] = ["FIRMWARE_RESTART", "M105", "M112", "RESTART"];

const COMMANDS_WITHOUT_HELP: [&str; 26] = [
    "G0", "G1", "G21", "G28", "G4", "G90", "G91", "G92", "M104", "M105", "M106", "M107", "M109",
    "M112", "M117", "M140", "M18", "M190", "M204", "M220", "M221", "M400", "M73", "M82", "M83",
    "M84",
];

const COMMANDS_WITH_HELP: [(&str, &str); 24] = [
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
    ("PAUSE", "Pauses the current print"),
    ("RESTART", "Reload config file and restart host software"),
    (
        "RESTORE_GCODE_STATE",
        "Restore a previously saved G-Code state",
    ),
    ("RESUME", "Resumes the print from a pause"),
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
    (
        "SET_GCODE_OFFSET",
        "Set a virtual offset to g-code positions",
    ),
    (
        "SET_GCODE_VARIABLE",
        "Set the value of a G-Code macro variable",
    ),
    ("SET_HEATER_TEMPERATURE", "Sets a heater temperature"),
    ("SET_PIN", "Set the value of an output pin"),
    (
        "SET_PRINT_STATS_INFO",
        "Pass slicer info like layer act and total to klipper",
    ),
    ("TURN_OFF_HEATERS", "Turn off all heaters"),
];

pub fn command_help(has_loaded: bool) -> Map<String, Value> {
    COMMANDS_WITH_HELP
        .into_iter()
        .chain(NAMES.map(|name| (name, MACRO_HELP)))
        .filter(|(name, _)| has_loaded || EARLY_COMMANDS.contains(name))
        .map(|(name, help)| (name.to_owned(), json!(help)))
        .collect()
}

pub(super) fn command_status(is_ready: bool) -> Value {
    let help = command_help(true);
    let commands: Map<String, Value> = COMMANDS_WITHOUT_HELP
        .into_iter()
        .chain(COMMANDS_WITH_HELP.map(|(name, _)| name))
        .chain(NAMES)
        .filter(|name| is_ready || EARLY_COMMANDS.contains(name))
        .map(|name| {
            let entry = help
                .get(name)
                .map_or_else(|| json!({}), |help| json!({"help": help}));

            (name.to_owned(), entry)
        })
        .collect();

    json!({"commands": commands})
}

impl Klippy {
    pub(super) fn execute(&mut self, line: &str, job: &mut Job) -> Outcome {
        let mut command = Command::parse(line);

        let name = match command.name().split_once(' ') {
            Some(("M117", _)) => "M117".to_owned(),
            _ => command.name().to_owned(),
        };

        if !self.is_ready() && !EARLY_COMMANDS.contains(&name.as_str()) {
            return Err(Refusal::NotReady {
                state_message: self.state_message().to_owned(),
            });
        }

        if command.is_extended() && !name.is_empty() {
            command.read_options()?;
        }

        if let Some(script) = self.macros.expand(&name, &command) {
            job.run_next(lines(&script));
            return DONE;
        }

        self.run_command(&name, &command, job)
    }

    fn run_command(&mut self, name: &str, command: &Command, job: &mut Job) -> Outcome {
        match name {
            "" | "G21" | "M204" => DONE,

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
            "M18" | "M84" => done(|| self.toolhead.turn_motors_off()),
            "SET_GCODE_OFFSET" => self.set_offset(command),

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
            "SET_GCODE_VARIABLE" => self.set_variable(command),
            "BED_MESH_CALIBRATE" => self.calibrate_mesh(command, job),
            "BED_MESH_PROFILE" => self.manage_mesh_profile(command),
            "BED_MESH_CLEAR" => done(|| self.mesh.clear()),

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

    fn leave(&mut self, departure: Departure, job: &mut Job) -> Outcome {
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

pub(super) fn macro_objects() -> impl Iterator<Item = String> {
    NAMES.into_iter().map(object_name)
}

fn done(act: impl FnOnce()) -> Outcome {
    act();
    DONE
}
