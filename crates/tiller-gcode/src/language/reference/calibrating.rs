use super::{
    Family::{Heating, Movement, Other},
    Instruction, Parameter, instruction, may, must,
};
use crate::language::units::Unit;

const LOAD_CELL: Parameter = may(
    "LOAD_CELL",
    Unit::Text,
    "Which load cell, by its name in the configuration",
);
const ACCELEROMETER: Parameter = may(
    "CHIP",
    Unit::Text,
    "Which accelerometer, by its name in the configuration",
)
.or("adxl345");
const SENSOR: Parameter = must(
    "CHIP",
    Unit::Text,
    "Which sensor, by its name in the configuration",
);
const REGISTER: Parameter = must("REG", Unit::Text, "The register, such as 44 or 0x2C");
const REGISTER_VALUE: Parameter = must(
    "VAL",
    Unit::Text,
    "What to write into it, such as 8 or 0x08",
);
const FILE_NAME: Parameter = may(
    "NAME",
    Unit::Text,
    "A name for the file it writes. Without one, the time",
);

const SHAKING: [Parameter; 8] = [
    FILE_NAME,
    may("FREQ_START", Unit::Hertz, "The slowest shaking to try").configured(),
    may("FREQ_END", Unit::Hertz, "The fastest shaking to try").configured(),
    may("ACCEL_PER_HZ", Unit::Number, "How hard to shake").configured(),
    may(
        "HZ_PER_SEC",
        Unit::Number,
        "How quickly to go from slow to fast",
    )
    .configured(),
    may(
        "CHIPS",
        Unit::Text,
        "Which accelerometers to read, with commas between",
    )
    .configured(),
    may(
        "INPUT_SHAPING",
        Unit::Switch,
        "Whether the evening out stays on meanwhile",
    )
    .or("0"),
    may(
        "SWEEPING_*",
        Unit::Number,
        "How the head is swept along while it shakes",
    )
    .configured(),
];

pub static CALIBRATING: [Instruction; 31] = [
    instruction("ABORT", Movement, "Gives up a measurement by hand or a calibration", "ABORT")
        .details("It is only there while one is under way.").words("cancel calibration|give up"),
    instruction("ACCELEROMETER_DEBUG_READ", Other, "Reads one register of an accelerometer, to find faults", "ACCELEROMETER_DEBUG_READ REG=0x2C").words("adxl345").needs("adxl345").takes(&[ACCELEROMETER, REGISTER]),
    instruction("ACCELEROMETER_DEBUG_WRITE", Other, "Writes one register of an accelerometer, to find faults", "ACCELEROMETER_DEBUG_WRITE REG=0x2C VAL=0x0A").words("adxl345").needs("adxl345").takes(&[ACCELEROMETER, REGISTER, REGISTER_VALUE]),
    instruction("ACCELEROMETER_MEASURE", Other, "Starts recording an accelerometer, and stops it when sent again", "ACCELEROMETER_MEASURE")
        .details("What it measured is written to a file in `/tmp`.").words("adxl345|record vibration").needs("adxl345").takes(&[ACCELEROMETER, FILE_NAME]),
    instruction("ACCELEROMETER_QUERY", Other, "Reads an accelerometer once, to see whether it is connected", "ACCELEROMETER_QUERY")
        .details("At rest one of the three numbers is near 9800, the pull of the earth.").words("adxl345|test accelerometer").needs("adxl345")
        .takes(&[ACCELEROMETER, may("RATE", Unit::Number, "How many readings a second")]),
    instruction("ACCEPT", Movement, "Takes the height found by hand and goes on", "ACCEPT")
        .details("It is only there while something is measured or adjusted by hand.").words("accept position|paper test done|confirm"),
    instruction("ADJUSTED", Movement, "Says that a bed screw had to be turned a good deal, so all are gone over again", "ADJUSTED")
        .details("It is only there while `BED_SCREWS_ADJUST` is under way.").words("bed screw turned").needs("bed_screws"),
    instruction("ANGLE_CALIBRATE", Other, "Calibrates a sensor for the angle of a motor", "ANGLE_CALIBRATE CHIP=my_sensor")
        .details("The motor turns without regard to the ends of the axis, up to two turns each way: take it off its belt, or put the head in the middle.").needs("angle").takes(&[SENSOR]),
    instruction("ANGLE_CHIP_CALIBRATE", Other, "Has an angle sensor calibrate itself", "ANGLE_CHIP_CALIBRATE CHIP=my_sensor")
        .details("The motor should not be connected to anything. The sensor needs its power switched off and on afterwards.").needs("angle").takes(&[SENSOR]),
    instruction("ANGLE_DEBUG_READ", Other, "Reads one register of an angle sensor, to find faults", "ANGLE_DEBUG_READ CHIP=my_sensor REG=0x02").needs("angle").takes(&[SENSOR, REGISTER]),
    instruction("ANGLE_DEBUG_WRITE", Other, "Writes one register of an angle sensor, to find faults", "ANGLE_DEBUG_WRITE CHIP=my_sensor REG=0x02 VAL=0x01").needs("angle").takes(&[SENSOR, REGISTER, REGISTER_VALUE]),
    instruction("CALIBRATE", Other, "Tells a load cell how heavy the weight on it is", "CALIBRATE GRAMS=500")
        .details("It is only there while `LOAD_CELL_CALIBRATE` is under way.").words("known weight").needs("load_cell")
        .takes(&[must("GRAMS", Unit::Grams, "How heavy the weight is")]),
    instruction("LDC_CALIBRATE_DRIVE_CURRENT", Movement, "Sets up the coil of an eddy current probe", "LDC_CALIBRATE_DRIVE_CURRENT CHIP=btt_eddy")
        .details("Put the probe in the middle of the bed, about 20 mm above it, first. `SAVE_CONFIG` keeps the result.").words("eddy").needs("probe_eddy_current").takes(&[SENSOR]),
    instruction("LOAD_CELL_CALIBRATE", Other, "Teaches a load cell what its readings weigh", "LOAD_CELL_CALIBRATE")
        .details("Take everything off it and send `TARE`, put a known weight on it and send `CALIBRATE GRAMS=...`, then `ACCEPT`.").needs("load_cell").takes(&[LOAD_CELL]),
    instruction("LOAD_CELL_DIAGNOSTIC", Other, "Watches a load cell for ten seconds and says how well it works", "LOAD_CELL_DIAGNOSTIC").words("test load cell").needs("load_cell").takes(&[LOAD_CELL]),
    instruction("LOAD_CELL_READ", Other, "Says what a load cell feels just now", "LOAD_CELL_READ").words("weight|force").needs("load_cell").takes(&[LOAD_CELL]),
    instruction("LOAD_CELL_TARE", Other, "Takes what is on a load cell now as nothing, as on a kitchen scale", "LOAD_CELL_TARE").words("zero scale").needs("load_cell").takes(&[LOAD_CELL]),
    instruction("LOAD_CELL_TEST_TAP", Other, "Has you tap the nozzle, to see whether a load cell notices", "LOAD_CELL_TEST_TAP TAPS=3").words("test probe").needs("load_cell_probe")
        .takes(&[
            may("TAPS", Unit::Count, "How many taps to wait for").or("3"),
            may("TIMEOUT", Unit::Seconds, "How long to wait for each").or("30"),
        ]),
    instruction("MEASURE_AXES_NOISE", Other, "Measures how much an accelerometer trembles by itself", "MEASURE_AXES_NOISE")
        .details("Below 100 is good. Far more means a loose cable or something shaking nearby.").words("adxl345|accelerometer noise").needs("resonance_tester")
        .takes(&[may("MEAS_TIME", Unit::Seconds, "How long to measure").or("2")]),
    instruction("NEXT", Movement, "Goes on with a measurement that waits for it", "NEXT")
        .details("Klipper sends it itself while it measures one place after another.").words("next place"),
    instruction("QUERY_ADC", Other, "Says what an analog input of the board reads", "QUERY_ADC NAME=extruder PULLUP=4700").words("thermistor reading|analog pin|resistance")
        .takes(&[
            may("NAME", Unit::Text, "Which input. Without one, all are listed"),
            may("PULLUP", Unit::Ohms, "The resistor on the board, to work the sensor's resistance out"),
        ]),
    instruction("QUERY_ENDSTOPS", Movement, "Says which endstops are pressed", "QUERY_ENDSTOPS").words("endstop status|limit switch|check endstops|test endstop"),
    instruction("RESET_SMART_EFFECTOR", Movement, "Sets a Smart Effector back to how it came", "RESET_SMART_EFFECTOR").needs("smart_effector"),
    instruction("SET_SMART_EFFECTOR", Movement, "Sets how lightly a Smart Effector notices the bed", "SET_SMART_EFFECTOR SENSITIVITY=50").needs("smart_effector")
        .takes(&[
            may("SENSITIVITY", Unit::Count, "From 0 to 255: low notices a light touch but also mere shaking").kept(),
            may("ACCEL", Unit::MillimetresPerSecondSquared, "How quickly to move while probing").kept(),
            may("RECOVERY_TIME", Unit::Seconds, "How long to rest between moving and probing").kept(),
        ]),
    instruction("SHAPER_CALIBRATE", Movement, "Shakes the printer, measures it and works out how to even the shaking out", "SHAPER_CALIBRATE")
        .details("It is loud and takes a few minutes for each axis. `SAVE_CONFIG` keeps the result.")
        .words("input shaper|calibrate input shaper|ringing|ghosting|vibration|resonance").needs("resonance_tester")
        .takes(&[
            may("AXIS", Unit::Text, "Only `X` or only `Y`. Without one, both"),
            may("MAX_SMOOTHING", Unit::Number, "How much detail may be lost by it").configured(),
        ]).and_takes(&SHAKING),
    instruction("TARE", Other, "Tells a load cell that nothing is on it", "TARE")
        .details("It is only there while `LOAD_CELL_CALIBRATE` is under way.").words("zero scale").needs("load_cell"),
    instruction("TEMPERATURE_PROBE_CALIBRATE", Heating, "Measures how an eddy current probe drifts as it warms up", "TEMPERATURE_PROBE_CALIBRATE PROBE=btt_eddy TARGET=56").words("probe drift|eddy").needs("temperature_probe")
        .takes(&[
            may("PROBE", Unit::Text, "Which probe, by its name in the configuration"),
            must("TARGET", Unit::Celsius, "The temperature at which it is done"),
            may("STEP", Unit::Celsius, "How much warmer it gets between two samples").or("2"),
            may("MANUAL_METHOD", Unit::Text, "`tap` has it measure by itself").or("manual"),
        ]),
    instruction("TEMPERATURE_PROBE_COMPLETE", Other, "Ends the measuring of a probe's drift early and keeps it", "TEMPERATURE_PROBE_COMPLETE")
        .details("It is only there while `TEMPERATURE_PROBE_CALIBRATE` is under way.").words("probe drift").needs("temperature_probe"),
    instruction("TEMPERATURE_PROBE_ENABLE", Other, "Switches the correction of a probe's drift on or off", "TEMPERATURE_PROBE_ENABLE ENABLE=1").words("probe drift").needs("temperature_probe")
        .takes(&[must("ENABLE", Unit::Switch, "Whether to correct it")]),
    instruction("TEMPERATURE_PROBE_NEXT", Other, "Takes the next sample of a probe's drift now", "TEMPERATURE_PROBE_NEXT")
        .details("It is only there while `TEMPERATURE_PROBE_CALIBRATE` is under way.").words("probe drift").needs("temperature_probe"),
    instruction("TEST_RESONANCES", Movement, "Shakes the printer and writes down how it answers", "TEST_RESONANCES AXIS=X")
        .details("It is loud. `SHAPER_CALIBRATE` does the same and works the settings out as well.").words("vibration|resonance|belt tension|ringing").needs("resonance_tester")
        .takes(&[
            must("AXIS", Unit::Text, "`X`, `Y`, or a direction such as `1,-1`"),
            may("OUTPUT", Unit::Text, "What to write: `resonances`, `raw_data` or both").or("resonances"),
            may("POINT", Unit::Text, "Where to shake, as X,Y,Z").configured(),
        ]).and_takes(&SHAKING),
];
