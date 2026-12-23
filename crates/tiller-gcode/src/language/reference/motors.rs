use super::{
    Family::{Extrusion, Movement, Other},
    Instruction, Parameter, instruction, may, must,
};
use crate::language::units::Unit;

const STEPPER: Parameter = must(
    "STEPPER",
    Unit::Text,
    "Which motor, by its name in the configuration, such as `stepper_x`",
);

pub static MOTORS: [Instruction; 14] = [
    instruction("DUMP_TMC", Other, "Shows all settings of a motor driver", "DUMP_TMC STEPPER=stepper_x")
        .words("tmc|driver registers|stepper driver|driver error").needs("tmc2209")
        .takes(&[STEPPER, may("REGISTER", Unit::Text, "Only this register")]),
    instruction("ENDSTOP_PHASE_CALIBRATE", Movement, "Uses the position of the motor's coils to make an endstop more exact", "ENDSTOP_PHASE_CALIBRATE STEPPER=stepper_z")
        .details("Without a motor it shows what past homings have found. `SAVE_CONFIG` keeps the result.").needs("endstop_phase")
        .takes(&[may("STEPPER", Unit::Text, "Which motor's endstop")]),
    instruction("FORCE_MOVE", Movement, "Turns a single motor, whether the printer is homed or not", "FORCE_MOVE STEPPER=stepper_z DISTANCE=5 VELOCITY=5")
        .details("Nothing is checked, so it can run into the end of an axis and break something. The printer has to be homed again afterwards.")
        .effect("Turns {STEPPER} by {DISTANCE} at {VELOCITY}, without checking anything")
        .words("move without homing|move single motor|move unhomed|test motor").needs("force_move")
        .takes(&[
            STEPPER,
            must("DISTANCE", Unit::Millimetres, "How far, backwards if it is negative"),
            must("VELOCITY", Unit::MillimetresPerSecond, "How fast"),
            may("ACCEL", Unit::MillimetresPerSecondSquared, "How quickly to speed up, 0 being at once").or("0"),
        ]),
    instruction("INIT_TMC", Other, "Sends a motor driver its settings again", "INIT_TMC STEPPER=stepper_x")
        .details("It is needed when the driver has lost its power for a while.").words("tmc|stepper driver reset").needs("tmc2209").takes(&[STEPPER]),
    instruction("MANUAL_STEPPER", Movement, "Turns a motor that belongs to no axis, such as one for a feeder", "MANUAL_STEPPER STEPPER=feeder MOVE=10 SPEED=5")
        .effect("Moves {STEPPER} to {MOVE}[ at {SPEED}]").words("extra motor|feeder|selector|mmu").needs("manual_stepper")
        .takes(&[
            must("STEPPER", Unit::Text, "Which motor, by its name in the configuration"),
            may("ENABLE", Unit::Switch, "Whether the motor holds its place"),
            may("SET_POSITION", Unit::Millimetres, "Where it is said to be now"),
            may("MOVE", Unit::Millimetres, "Where to turn it to"),
            may("SPEED", Unit::MillimetresPerSecond, "How fast").configured(),
            may("ACCEL", Unit::MillimetresPerSecondSquared, "How quickly to speed up, 0 being at once").configured(),
            may("SYNC", Unit::Switch, "Whether what follows waits for it").or("1"),
            may("STOP_ON_ENDSTOP", Unit::Text, "Stop when its switch is pressed: `probe`, `home`, or one of those with `inverted_` or `try_` before it"),
            may("GCODE_AXIS", Unit::Text, "A letter by which `G1` moves it from then on. An empty one ends that"),
            may("LIMIT_VELOCITY", Unit::MillimetresPerSecond, "The fastest `G1` may turn it"),
            may("LIMIT_ACCEL", Unit::MillimetresPerSecondSquared, "The quickest `G1` may speed it up"),
            may("INSTANTANEOUS_CORNER_VELOCITY", Unit::MillimetresPerSecond, "How much its speed may change at once between two moves").or("1"),
        ]),
    instruction("SET_DIGIPOT", Other, "Sets an adjustable resistor on the board, often the current of a motor", "SET_DIGIPOT DIGIPOT=current WIPER=0.5")
        .needs("mcp4018")
        .takes(&[
            must("DIGIPOT", Unit::Text, "Which one, by its name in the configuration"),
            must("WIPER", Unit::Number, "The value, from 0 to 1 unless a `scale` is configured"),
        ]),
    instruction("SET_EXTRUDER_ROTATION_DISTANCE", Extrusion, "Sets how much filament one turn of the extruder's motor moves", "SET_EXTRUDER_ROTATION_DISTANCE EXTRUDER=extruder DISTANCE=22.5")
        .details("Without a distance it says what is set. It is lost at the next restart, so a value that works goes into the configuration.")
        .effect("Counts one turn of the motor of {EXTRUDER} as {DISTANCE} of filament").words("rotation distance|e steps|esteps|steps per mm|calibrate extruder")
        .takes(&[
            must("EXTRUDER", Unit::Text, "Which extruder, by its name in the configuration"),
            may("DISTANCE", Unit::MillimetresOfFilament, "The filament moved by one turn, negative to turn the other way"),
        ]),
    instruction("SET_STEPPER_CARRIAGES", Movement, "Changes which carriages a motor moves", "SET_STEPPER_CARRIAGES STEPPER=stepper_x CARRIAGES=x+y")
        .details("A wrong value can damage the printer. If Klipper reports an error, put the old value back before anything moves.")
        .needs("generic_cartesian")
        .takes(&[
            STEPPER,
            must("CARRIAGES", Unit::Text, "The carriages with their signs, such as `x+y`"),
            may("DISABLE_CHECKS", Unit::Switch, "Whether to leave the check to a later one, while several motors are changed").or("0"),
        ]),
    instruction("SET_STEPPER_ENABLE", Movement, "Switches a single motor on or off", "SET_STEPPER_ENABLE STEPPER=stepper_x ENABLE=0")
        .details("Klipper still takes the axis as homed afterwards, so do not push it by hand and go on.")
        .effect("ENABLE=0?Switches the motor {STEPPER} off|Switches the motor {STEPPER} on")
        .words("turn off one motor|disable stepper|enable stepper")
        .takes(&[STEPPER, may("ENABLE", Unit::Switch, "Whether it holds its place").or("1")]),
    instruction("SET_TMC_CURRENT", Other, "Sets how much current a motor gets", "SET_TMC_CURRENT STEPPER=stepper_x CURRENT=0.8")
        .details("More makes it stronger and hotter. Too much damages it.")
        .effect("Gives {STEPPER} {CURRENT}[ and {HOLDCURRENT} while it stands still]")
        .words("motor current|stepper current|run current|skipped steps|motor too hot|tmc").needs("tmc2209")
        .takes(&[
            STEPPER,
            may("CURRENT", Unit::Amperes, "The current while it turns").kept(),
            may("HOLDCURRENT", Unit::Amperes, "The current while it stands still").kept(),
        ]),
    instruction("SET_TMC_FIELD", Other, "Changes one setting deep inside a motor driver", "SET_TMC_FIELD STEPPER=stepper_x FIELD=sgthrs VALUE=80")
        .details("Nothing is checked, and a wrong value can make the printer misbehave. What works belongs in the configuration.")
        .words("tmc|stallguard|sensorless homing sensitivity|sgthrs|driver register").needs("tmc2209")
        .takes(&[
            STEPPER,
            must("FIELD", Unit::Text, "The setting, as the driver's manual calls it"),
            may("VALUE", Unit::Count, "The value to put there"),
            may("VELOCITY", Unit::MillimetresPerSecond, "A speed instead of a value, for settings that stand for one"),
        ]),
    instruction("STEPPER_BUZZ", Movement, "Turns a motor back and forth ten times, to see whether it is the right one", "STEPPER_BUZZ STEPPER=stepper_x")
        .words("test motor|check wiring|identify motor|which motor").takes(&[STEPPER]),
    instruction("SYNC_EXTRUDER_MOTION", Extrusion, "Has one extruder's motor follow another", "SYNC_EXTRUDER_MOTION EXTRUDER=extruder1 MOTION_QUEUE=extruder")
        .effect("Has {EXTRUDER} turn along with {MOTION_QUEUE}").words("sync extruders|two extruders together|belted extruder")
        .takes(&[
            must("EXTRUDER", Unit::Text, "The one that follows"),
            must("MOTION_QUEUE", Unit::Text, "The one it follows. An empty one ends it"),
        ]),
    instruction("TUNING_TOWER", Other, "Changes a value little by little as a print grows, to find the best one", "TUNING_TOWER COMMAND=SET_PRESSURE_ADVANCE PARAMETER=ADVANCE START=0 FACTOR=0.005")
        .details("Print a tower afterwards, look for the height that came out best, and work the value out from it.")
        .effect("Raises {PARAMETER} of {COMMAND} by {FACTOR} with every mm of height[, from {START}]|Changes {PARAMETER} of {COMMAND} by {STEP_DELTA} every {STEP_HEIGHT}[, from {START}]")
        .words("temperature tower|temp tower|test tower|tune pressure advance|calibration tower|find best value")
        .takes(&[
            must("COMMAND", Unit::Text, "The instruction to run again and again"),
            must("PARAMETER", Unit::Text, "Which of its parameters to change"),
            may("START", Unit::Number, "The value at the bed").or("0"),
            may("FACTOR", Unit::Number, "How much to add with every mm of height").or("0"),
            may("BAND", Unit::Millimetres, "Change only every so many mm").or("0"),
            may("STEP_DELTA", Unit::Number, "How much to add with every step").or("0"),
            may("STEP_HEIGHT", Unit::Millimetres, "How high a step is").or("0"),
            may("SKIP", Unit::Millimetres, "Begin only above this height").or("0"),
        ]),
];
