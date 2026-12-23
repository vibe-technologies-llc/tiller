use super::{Family::Foreign, Instruction, instruction};

const fn foreign(
    name: &'static str,
    summary: &'static str,
    instead: &'static str,
    words: &'static str,
) -> Instruction {
    instruction(name, Foreign, summary, name)
        .instead(instead)
        .words(words)
}

pub static FOREIGN: [Instruction; 82] = [
    foreign(
        "G5",
        "Moves along a curve",
        "Have the slicer write straight lines or arcs",
        "bezier|spline",
    ),
    foreign(
        "G12",
        "Wipes the nozzle clean",
        "Write a macro that moves over the brush",
        "clean nozzle|brush",
    ),
    foreign(
        "G20",
        "Says that lengths are in inches",
        "Have the slicer write millimetres",
        "inches|units",
    )
    .refused(),
    foreign(
        "G27",
        "Moves the head aside",
        "Write a macro with `G1`",
        "park head",
    ),
    foreign(
        "G29",
        "Probes the bed at many places",
        "`BED_MESH_CALIBRATE` probes it, `BED_MESH_PROFILE LOAD=default` loads what was probed before",
        "bed leveling|auto bed leveling|mesh",
    ),
    foreign("G30", "Probes a single place", "`PROBE`", "single probe"),
    foreign(
        "G32",
        "Levels the bed or gantry",
        "`Z_TILT_ADJUST` or `QUAD_GANTRY_LEVEL`",
        "level gantry",
    ),
    foreign(
        "G34",
        "Lines the motors of Z up",
        "`Z_TILT_ADJUST` or `QUAD_GANTRY_LEVEL`",
        "z align",
    ),
    foreign(
        "G35",
        "Helps to level the bed by its screws",
        "`SCREWS_TILT_CALCULATE`",
        "tramming",
    ),
    foreign(
        "G60",
        "Remembers where the head is",
        "`SAVE_GCODE_STATE`",
        "save position",
    ),
    foreign(
        "G61",
        "Goes back to a remembered place",
        "`RESTORE_GCODE_STATE` with `MOVE=1`",
        "return to position",
    ),
    foreign(
        "G80",
        "Loads or probes the mesh on a Prusa",
        "`BED_MESH_CALIBRATE`",
        "mesh bed leveling",
    ),
    foreign(
        "M0",
        "Stops and waits for somebody",
        "`PAUSE`",
        "wait for user|stop",
    ),
    foreign(
        "M1",
        "Stops and waits for somebody",
        "`PAUSE`",
        "wait for user|stop",
    ),
    foreign(
        "M17",
        "Switches the motors on",
        "Nothing: they come on with the first move. `SET_STEPPER_ENABLE` does one by itself",
        "enable motors",
    )
    .dispensable(),
    foreign(
        "M28",
        "Begins to write a file to the printer",
        "Upload it here instead",
        "write file",
    )
    .refused(),
    foreign(
        "M29",
        "Ends writing a file to the printer",
        "Upload it here instead",
        "write file",
    )
    .refused(),
    foreign(
        "M30",
        "Deletes a file from the printer",
        "Delete it here instead",
        "delete file",
    )
    .refused(),
    foreign(
        "M42",
        "Switches a pin of the board",
        "`SET_PIN`",
        "pin|relay",
    ),
    foreign(
        "M48",
        "Tests how well the probe repeats",
        "`PROBE_ACCURACY`",
        "probe accuracy",
    ),
    foreign(
        "M75",
        "Starts the clock of the print",
        "Nothing: Klipper keeps the time itself",
        "timer",
    )
    .dispensable(),
    foreign(
        "M76",
        "Stops the clock of the print for a while",
        "Nothing: Klipper keeps the time itself",
        "timer",
    )
    .dispensable(),
    foreign(
        "M77",
        "Stops the clock of the print",
        "Nothing: Klipper keeps the time itself",
        "timer",
    )
    .dispensable(),
    foreign(
        "M80",
        "Switches the power supply on",
        "`SET_PIN` for a pin of the board, or a macro",
        "power on",
    ),
    foreign(
        "M81",
        "Switches the power supply off",
        "`SET_PIN` for a pin of the board, or a macro",
        "power off|shut down",
    ),
    foreign(
        "M92",
        "Sets how many steps a motor makes for each mm",
        "`rotation_distance` in the configuration, `SET_EXTRUDER_ROTATION_DISTANCE` to try a value",
        "steps per mm|e steps|esteps",
    ),
    foreign(
        "M108",
        "Ends waiting for a temperature",
        "Nothing: Klipper cannot stop waiting except by `M112` or a restart",
        "stop waiting",
    ),
    foreign(
        "M113",
        "Sets how often the printer says that it is still busy",
        "Nothing: Klipper needs no such sign",
        "keepalive",
    )
    .dispensable(),
    foreign(
        "M125",
        "Moves the head aside and waits",
        "`PAUSE`",
        "park|pause",
    ),
    foreign(
        "M141",
        "Sets the temperature of the chamber",
        "`SET_HEATER_TEMPERATURE`, or a macro of this name",
        "chamber temperature|heat chamber",
    ),
    foreign(
        "M145",
        "Sets temperatures to preheat a material with",
        "A macro for each material",
        "preheat",
    ),
    foreign(
        "M150",
        "Sets the colour of a light",
        "`SET_LED`",
        "led|light",
    ),
    foreign(
        "M155",
        "Has the printer report its temperatures by itself",
        "Nothing: apps are told of them anyway",
        "auto report temperature",
    )
    .dispensable(),
    foreign(
        "M191",
        "Sets the temperature of the chamber and waits until it is there",
        "`SET_HEATER_TEMPERATURE` and `TEMPERATURE_WAIT`, or a macro of this name",
        "wait for chamber|chamber temperature",
    ),
    foreign(
        "M200",
        "Counts filament by volume",
        "Switch volumetric extrusion off in the slicer",
        "volumetric extrusion",
    ),
    foreign(
        "M201",
        "Sets the highest acceleration of each axis",
        "`SET_VELOCITY_LIMIT ACCEL=...`. Slicers write it at the start of a file, and nothing is lost without it",
        "max acceleration",
    )
    .dispensable(),
    foreign(
        "M203",
        "Sets the highest speed of each axis",
        "`SET_VELOCITY_LIMIT VELOCITY=...`. Slicers write it at the start of a file, and nothing is lost without it",
        "max speed|max feedrate",
    )
    .dispensable(),
    foreign(
        "M205",
        "Sets how fast corners may be taken, called jerk",
        "`SET_VELOCITY_LIMIT SQUARE_CORNER_VELOCITY=...`",
        "jerk|corner speed|junction deviation",
    )
    .dispensable(),
    foreign(
        "M206",
        "Shifts where home is",
        "`SET_GCODE_OFFSET`, or `position_endstop` in the configuration",
        "home offset",
    ),
    foreign(
        "M207",
        "Sets how far and fast `G10` pulls back",
        "`SET_RETRACTION`",
        "retraction length",
    ),
    foreign(
        "M208",
        "Sets how far and fast `G11` pushes forward",
        "`SET_RETRACTION`",
        "retraction recover",
    ),
    foreign(
        "M209",
        "Has the printer pull filament back by itself",
        "Nothing: let the slicer do it",
        "auto retract",
    )
    .dispensable(),
    foreign(
        "M211",
        "Switches the limits of the axes on or off",
        "Nothing: Klipper always keeps to `position_min` and `position_max`",
        "soft endstops",
    )
    .dispensable(),
    foreign(
        "M218",
        "Sets where a second hotend hangs",
        "`SET_GCODE_OFFSET` in the macro that changes tools",
        "hotend offset|tool offset",
    ),
    foreign(
        "M280",
        "Turns a servo",
        "`SET_SERVO`, or `BLTOUCH_DEBUG` for a BLTouch",
        "servo|bltouch",
    ),
    foreign(
        "M290",
        "Shifts the height of the nozzle a little",
        "`SET_GCODE_OFFSET Z_ADJUST=... MOVE=1`",
        "babystep|z offset",
    ),
    foreign(
        "M300",
        "Plays a tone",
        "A macro that uses `SET_PIN` with a beeper",
        "beep|sound|tone|buzzer|play music",
    ),
    foreign(
        "M301",
        "Sets how the nozzle's heater is driven",
        "`PID_CALIBRATE` and `SAVE_CONFIG`",
        "pid",
    ),
    foreign(
        "M302",
        "Allows pushing cold filament",
        "`min_extrude_temp` in the configuration",
        "cold extrusion",
    ),
    foreign(
        "M303",
        "Finds out how a heater has to be driven",
        "`PID_CALIBRATE`",
        "pid tuning|autotune",
    ),
    foreign(
        "M304",
        "Sets how the bed's heater is driven",
        "`PID_CALIBRATE` and `SAVE_CONFIG`",
        "pid bed",
    ),
    foreign(
        "M350",
        "Sets how finely the motors step",
        "`microsteps` in the configuration",
        "microstepping",
    ),
    foreign(
        "M355",
        "Switches the light in the printer",
        "`SET_PIN` or `SET_LED`",
        "case light|lamp",
    ),
    foreign(
        "M410",
        "Stops all moves at once",
        "`M112`, which ends the print as well",
        "quickstop",
    ),
    foreign(
        "M412",
        "Switches the watch over the filament on or off",
        "`SET_FILAMENT_SENSOR`",
        "filament runout",
    ),
    foreign(
        "M413",
        "Switches going on after a power cut on or off",
        "Nothing: Klipper cannot do that",
        "power loss recovery",
    )
    .dispensable(),
    foreign(
        "M420",
        "Switches the mesh of the bed on or off",
        "`BED_MESH_PROFILE LOAD=default` and `BED_MESH_CLEAR`",
        "load mesh|enable bed leveling",
    ),
    foreign(
        "M486",
        "Tells objects apart, so that one can be cancelled",
        "`EXCLUDE_OBJECT_START` and its like: choose Klipper in the slicer",
        "cancel object|label objects",
    ),
    foreign(
        "M500",
        "Keeps settings in the printer's memory",
        "`SAVE_CONFIG` keeps what was calibrated; the rest is in `printer.cfg`",
        "save settings|eeprom",
    ),
    foreign(
        "M501",
        "Reads settings from the printer's memory",
        "`RESTART` reads the configuration again",
        "load settings|eeprom",
    ),
    foreign(
        "M502",
        "Goes back to the factory settings",
        "Change `printer.cfg` instead",
        "factory reset|eeprom",
    ),
    foreign(
        "M503",
        "Shows the settings",
        "They are in `printer.cfg`",
        "show settings|eeprom",
    ),
    foreign("M524", "Cancels the print", "`CANCEL_PRINT`", "abort print"),
    foreign(
        "M569",
        "Sets how the motor drivers work",
        "`stealthchop_threshold` or `dir_pin` in the configuration",
        "stealthchop|motor direction",
    ),
    foreign(
        "M572",
        "Sets pressure advance",
        "`SET_PRESSURE_ADVANCE`",
        "pressure advance",
    ),
    foreign(
        "M593",
        "Sets how shaking is evened out",
        "`SET_INPUT_SHAPER`",
        "input shaper",
    ),
    foreign(
        "M600",
        "Stops for a change of filament",
        "`PAUSE`, or a macro of this name",
        "filament change|change filament|colour change",
    ),
    foreign("M601", "Pauses the print", "`PAUSE`", "pause"),
    foreign("M602", "Goes on with the print", "`RESUME`", "resume"),
    foreign(
        "M605",
        "Sets how two print heads work together",
        "`SET_DUAL_CARRIAGE`",
        "idex|copy mode|mirror mode",
    ),
    foreign(
        "M665",
        "Sets the measures of a delta",
        "`DELTA_CALIBRATE`",
        "delta",
    ),
    foreign(
        "M666",
        "Corrects the endstops of a delta",
        "`DELTA_CALIBRATE`",
        "delta endstop",
    ),
    foreign(
        "M701",
        "Loads filament",
        "A macro that heats and pushes it in",
        "load filament",
    ),
    foreign(
        "M702",
        "Unloads filament",
        "A macro that heats and pulls it out",
        "unload filament",
    ),
    foreign(
        "M851",
        "Sets how far below the probe the nozzle is",
        "`PROBE_CALIBRATE`, or `z_offset` in the configuration",
        "z offset|probe offset",
    ),
    foreign(
        "M862",
        "Checks that the file was sliced for this printer",
        "Nothing: Klipper cannot check it, and nothing is lost without it",
        "printer check|nozzle check",
    )
    .dispensable(),
    foreign(
        "M900",
        "Sets linear advance",
        "`SET_PRESSURE_ADVANCE`, whose values are others",
        "linear advance|k factor|pressure advance",
    ),
    foreign(
        "M906",
        "Sets how much current the motors get",
        "`SET_TMC_CURRENT`",
        "motor current",
    ),
    foreign(
        "M907",
        "Sets how much current the motors get",
        "`SET_TMC_CURRENT`",
        "motor current",
    ),
    foreign(
        "M914",
        "Sets how lightly homing without switches notices the end",
        "`SET_TMC_FIELD`, or `driver_SGTHRS` in the configuration",
        "sensorless homing",
    ),
    foreign(
        "M999",
        "Goes on after a fault",
        "`FIRMWARE_RESTART`",
        "reset after error",
    ),
    foreign(
        "T",
        "Changes to another tool",
        "`ACTIVATE_EXTRUDER`, or a macro for each tool such as `T0`",
        "tool change|change tool|switch nozzle|select extruder",
    ),
];
