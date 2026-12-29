use super::{
    Family::{Movement, Other},
    Instruction, Parameter, instruction, may, must,
    shared::{
        HORIZONTAL_MOVE_Z, MEASURING_BY_HAND, MEASURING_ONE_PLACE, PROBING as HOW_TO_PROBE,
        RETRIES, RETRY_TOLERANCE,
    },
};
use crate::language::units::Unit;

const CHIP: Parameter = must(
    "CHIP",
    Unit::Text,
    "Which sensor, by its name in the configuration",
);

const CARTOGRAPHER_MODEL: Parameter = may("MODEL", Unit::Text, "The model's name").or("default");

const CARTOGRAPHER_MODEL_PARAMS: [Parameter; 2] = [
    may("LOAD", Unit::Text, "The model to use"),
    may("REMOVE", Unit::Text, "The model to remove"),
];

const LEGACY_TOUCH_COMMON: [Parameter; 13] = [
    may(
        "SPEED",
        Unit::MillimetresPerSecond,
        "How fast to come down on the bed",
    )
    .configured(),
    may(
        "MOVEMENT_SPEED",
        Unit::MillimetresPerSecond,
        "How fast to travel to the touch point",
    )
    .configured(),
    may(
        "ACCEL",
        Unit::MillimetresPerSecondSquared,
        "Acceleration during touch moves",
    )
    .configured(),
    may(
        "RETRACT",
        Unit::Millimetres,
        "How far to lift between touches",
    )
    .configured(),
    may(
        "RETRACT_SPEED",
        Unit::MillimetresPerSecond,
        "How fast to lift between touches",
    )
    .configured(),
    may("SAMPLES", Unit::Count, "How many touch samples to take").configured(),
    may(
        "TOLERANCE",
        Unit::Millimetres,
        "How much touch samples may differ",
    )
    .configured(),
    may(
        "TARGET",
        Unit::Millimetres,
        "Acceptable spread of touch samples",
    )
    .or("0.015"),
    may("RETRIES", Unit::Count, "How many retries before giving up").configured(),
    may(
        "TOUCH_LOCATION_X",
        Unit::Millimetres,
        "X position where the nozzle touches",
    )
    .configured(),
    may(
        "TOUCH_LOCATION_Y",
        Unit::Millimetres,
        "Y position where the nozzle touches",
    )
    .configured(),
    may(
        "FUZZY_TOUCH",
        Unit::Millimetres,
        "Random offset around the touch point",
    )
    .configured(),
    may(
        "DEBUG",
        Unit::Switch,
        "Whether to print extra diagnostic lines",
    )
    .or("0"),
];

pub static PROBING: [Instruction; 48] = [
    instruction("AXIS_TWIST_COMPENSATION_CALIBRATE", Movement, "Measures how a twisted axis misleads the probe, so that it can be corrected", "AXIS_TWIST_COMPENSATION_CALIBRATE AXIS=X")
        .words("twisted gantry|x twist").needs("axis_twist_compensation")
        .takes(&[
            may("AXIS", Unit::Text, "`X` or `Y`").or("X"),
            may("SAMPLE_COUNT", Unit::Count, "At how many places to measure").or("3"),
        ]).and_takes(&HOW_TO_PROBE),
    instruction("BED_MESH_CALIBRATE", Movement, "Probes the bed at many places, and follows its bumps from then on", "BED_MESH_CALIBRATE ADAPTIVE=1")
        .details("The printer has to be homed. With `ADAPTIVE=1` only the area about to be printed is probed, which is quicker. `SAVE_CONFIG` keeps the mesh.")
        .effect("ADAPTIVE=1?Probes the bed where something is about to be printed, and follows its bumps from then on|MESH_MIN?Probes a part of the bed and follows its bumps from then on|Probes the whole bed and follows its bumps from then on[, kept as {PROFILE}]")
        .words("bed mesh|mesh bed leveling|auto bed leveling|level bed|probe bed|bed level|uneven bed|warped bed|abl|calibrate bed").needs("bed_mesh")
        .takes(&[
            may("PROFILE", Unit::Text, "The name to keep it as").or("default"),
            may("ADAPTIVE", Unit::Switch, "Whether to probe only where something is printed").or("0"),
            may("ADAPTIVE_MARGIN", Unit::Millimetres, "How much more around the objects to probe").configured(),
            HORIZONTAL_MOVE_Z,
            may("MESH_MIN", Unit::Text, "The front left corner to probe, as X,Y").configured(),
            may("MESH_MAX", Unit::Text, "The back right corner to probe, as X,Y").configured(),
            may("PROBE_COUNT", Unit::Text, "At how many places to probe along X and Y, such as 5,5").configured(),
            may("MESH_RADIUS", Unit::Millimetres, "How far from the middle to probe, on a round bed").configured(),
            may("MESH_ORIGIN", Unit::Text, "The middle to probe around, on a round bed").configured(),
            may("ROUND_PROBE_COUNT", Unit::Count, "At how many places across to probe, on a round bed").configured(),
            may("MESH_PPS", Unit::Text, "How many points to work out between two probed ones").configured(),
            may("ALGORITHM", Unit::Text, "How to work them out: `lagrange` or `bicubic`").configured(),
            may("SCAN_SPEED", Unit::MillimetresPerSecond, "How fast an eddy current probe scans").configured(),
            may("SPEED", Unit::MillimetresPerSecond, "How fast a Cartographer probe scans across the bed").configured(),
            may("HEIGHT", Unit::Millimetres, "How high above the bed a Cartographer probe scans").configured(),
            may("RUNS", Unit::Count, "How many passes a Cartographer probe makes across the bed").configured(),
            may("DIRECTION", Unit::Text, "Main scan axis for a Cartographer probe: `x` or `y`").configured(),
            may("PATH", Unit::Text, "Scan path pattern for a Cartographer probe").configured(),
            may("SAVE", Unit::Switch, "Whether to save the scanned profile for `SAVE_CONFIG`").or("1"),
            may("MAX_CORNER_RADIUS", Unit::Text, "Corner smoothing radius in mm for a Cartographer scan, or `AUTO`").configured(),
            may("CLUSTER_SIZE", Unit::Millimetres, "Sample grouping radius for a legacy Cartographer scanner").configured(),
            may("FILENAME", Unit::Text, "File to write raw cluster samples into, on a legacy Cartographer scanner"),
        ]).and_takes(&HOW_TO_PROBE),
    instruction("BED_MESH_CLEAR", Movement, "Forgets the mesh and takes the bed as flat", "BED_MESH_CLEAR").words("remove mesh|clear bed mesh|no mesh|disable mesh").needs("bed_mesh"),
    instruction("BED_MESH_MAP", Movement, "Writes the mesh for a program to read", "BED_MESH_MAP").words("export mesh").needs("bed_mesh"),
    instruction("BED_MESH_OFFSET", Movement, "Shifts the mesh, for a second hotend that hangs elsewhere", "BED_MESH_OFFSET X=25 Y=0").needs("bed_mesh")
        .takes(&[
            may("X", Unit::Millimetres, "How far along X").kept(),
            may("Y", Unit::Millimetres, "How far along Y").kept(),
            may("ZFADE", Unit::Millimetres, "What to add to the height when the mesh is faded out").kept(),
        ]),
    instruction("BED_MESH_OUTPUT", Movement, "Writes the measured heights of the bed into the console", "BED_MESH_OUTPUT PGP=1").words("show mesh|print mesh").needs("bed_mesh")
        .takes(&[may("PGP", Unit::Switch, "Whether to list the places as well").or("0")]),
    instruction("BED_MESH_PROFILE", Movement, "Loads, keeps or removes a mesh by its name", "BED_MESH_PROFILE LOAD=default")
        .details("After saving or removing, `SAVE_CONFIG` makes it last.")
        .effect("Uses the mesh kept as {LOAD}|Keeps the mesh as {SAVE}|Removes the mesh kept as {REMOVE}").words("load mesh|use saved mesh|save mesh|mesh profile").needs("bed_mesh")
        .takes(&[
            may("LOAD", Unit::Text, "The one to use"),
            may("SAVE", Unit::Text, "The name to keep the current one as"),
            may("REMOVE", Unit::Text, "The one to remove"),
        ]),
    instruction("BED_SCREWS_ADJUST", Movement, "Leads you from one bed screw to the next, to level the bed by hand", "BED_SCREWS_ADJUST")
        .details("At each screw turn it until a sheet of paper just slides, then send `ACCEPT`, or `ADJUSTED` if you had to turn it a good deal.")
        .words("bed screws|manual leveling|level bed by hand|tram bed|paper test").needs("bed_screws"),
    instruction("BED_TILT_CALIBRATE", Movement, "Measures how the bed tilts, and allows for it", "BED_TILT_CALIBRATE").words("tilted bed|level bed").needs("bed_tilt")
        .takes(&[HORIZONTAL_MOVE_Z]).and_takes(&HOW_TO_PROBE),
    instruction("BLTOUCH_DEBUG", Movement, "Sends a BLTouch a command of its own, to try it out", "BLTOUCH_DEBUG COMMAND=pin_down").words("bltouch|probe pin").needs("bltouch")
        .takes(&[must("COMMAND", Unit::Text, "`pin_down`, `pin_up`, `touch_mode`, `self_test` or `reset`")]),
    instruction("BLTOUCH_STORE", Movement, "Sets for good how a BLTouch 3.1 signals", "BLTOUCH_STORE MODE=5V")
        .details("The wrong one can damage the board.").words("bltouch").needs("bltouch").takes(&[must("MODE", Unit::Text, "`5V` or `OD`")]),
    instruction("CARTOGRAPHER_AXIS_TWIST_COMPENSATION", Movement, "Measures axis twist with a Cartographer probe by scanning and touching", "CARTOGRAPHER_AXIS_TWIST_COMPENSATION AXIS=X")
        .words("cartographer|twisted gantry|x twist").needs("cartographer")
        .takes(&[
            may("AXIS", Unit::Text, "`x` or `y`").or("x"),
            may("SAMPLE_COUNT", Unit::Count, "At how many places to measure").or("5"),
            may("START", Unit::Millimetres, "Where along the axis to begin"),
            may("END", Unit::Millimetres, "Where along the axis to stop"),
            may("LINE", Unit::Millimetres, "Coordinate on the other axis"),
            may("USE_TOUCH_BOUNDARIES", Unit::Switch, "Whether to limit the range to touch boundaries").or("0"),
        ]),
    instruction("CARTOGRAPHER_CALIBRATE", Movement, "Calibrates a legacy Cartographer scanner; deprecated under `[cartographer]` in favour of `CARTOGRAPHER_SCAN_CALIBRATE`", "CARTOGRAPHER_CALIBRATE MODEL_NAME=default")
        .details("Under `[scanner]` this runs the probe calibration. Under `[cartographer]` it is a deprecated alias that tells you to use `CARTOGRAPHER_SCAN_CALIBRATE`.")
        .words("cartographer|scanner|calibrate probe").needs("cartographer").or_needs("scanner")
        .takes(&[
            may("METHOD", Unit::Text, "`manual` with paper, or `touch`").or("manual"),
            may("MODEL_NAME", Unit::Text, "The model name to keep it as").or("default"),
            may("NOZZLE_Z", Unit::Millimetres, "Reference height of the nozzle").configured(),
            may("FLOOR", Unit::Millimetres, "Lowest height to sample").configured(),
            may("CEIL", Unit::Millimetres, "Highest height to sample").configured(),
            may("SPEED", Unit::MillimetresPerSecond, "Z speed while sampling").configured(),
            may("MOVE_SPEED", Unit::MillimetresPerSecond, "Travel speed during calibration").configured(),
            may("TOUCH_LOCATION_X", Unit::Millimetres, "X position for touch calibration").configured(),
            may("TOUCH_LOCATION_Y", Unit::Millimetres, "Y position for touch calibration").configured(),
            may("ALLOW_FAULTY_COORDINATE", Unit::Switch, "Whether to allow calibrating inside a faulty region").or("0"),
            may("SKIP_MANUAL_PROBE", Unit::Switch, "Whether to skip the manual paper step"),
        ]),
    instruction("CARTOGRAPHER_ESTIMATE_BACKLASH", Movement, "Moves Z back and forth to measure Z axis backlash with a Cartographer probe", "CARTOGRAPHER_ESTIMATE_BACKLASH ITERATIONS=10")
        .words("cartographer|scanner|backlash").needs("cartographer").or_needs("scanner")
        .takes(&[
            may("CALIBRATE", Unit::Switch, "Whether to save the measured backlash into the configuration").or("0"),
            may("ITERATIONS", Unit::Count, "How many measurement cycles to run").or("10"),
            may("DELTA", Unit::Millimetres, "Distance to move Z in each cycle").or("0.2"),
            may("OVERRUN", Unit::Millimetres, "Extra Z travel on a legacy scanner").or("1.0"),
            may("PROBE_SPEED", Unit::MillimetresPerSecond, "Z speed on a legacy scanner").configured(),
            may("Z", Unit::Millimetres, "Target Z height on a legacy scanner").configured(),
            may("SAMPLES", Unit::Count, "Readings per step on a legacy scanner").or("20"),
        ]),
    instruction("CARTOGRAPHER_MODEL_LIST", Other, "Lists the saved models of a legacy Cartographer scanner", "CARTOGRAPHER_MODEL_LIST")
        .words("cartographer|scanner|models").needs("scanner"),
    instruction("CARTOGRAPHER_MODEL_REMOVE", Other, "Removes a saved model from a legacy Cartographer scanner", "CARTOGRAPHER_MODEL_REMOVE NAME=old")
        .words("cartographer|scanner|models").needs("scanner")
        .takes(&[must("NAME", Unit::Text, "The model name to remove")]),
    instruction("CARTOGRAPHER_MODEL_SAVE", Other, "Saves the active model of a legacy Cartographer scanner under a name", "CARTOGRAPHER_MODEL_SAVE NAME=default")
        .words("cartographer|scanner|models").needs("scanner")
        .takes(&[may("NAME", Unit::Text, "The model name to save as").configured()]),
    instruction("CARTOGRAPHER_MODEL_SELECT", Other, "Loads a saved model on a legacy Cartographer scanner", "CARTOGRAPHER_MODEL_SELECT NAME=default")
        .words("cartographer|scanner|models").needs("scanner")
        .takes(&[must("NAME", Unit::Text, "The model name to load")]),
    instruction("CARTOGRAPHER_QUERY", Other, "Prints the current status and readings of a Cartographer probe", "CARTOGRAPHER_QUERY FIELD=all")
        .words("cartographer|scanner|probe status").needs("cartographer").or_needs("scanner")
        .takes(&[may("FIELD", Unit::Text, "Which part to show: `touch`, `scan`, `mcu` or `all`").or("all")]),
    instruction("CARTOGRAPHER_SCAN_ACCURACY", Movement, "Measures one place many times in scan mode to check repeatability", "CARTOGRAPHER_SCAN_ACCURACY SAMPLES=100")
        .words("cartographer|scan accuracy|repeatability").needs("cartographer")
        .takes(&[
            may("READINGS", Unit::Count, "Raw readings per sample").or("20"),
            may("SAMPLES", Unit::Count, "How many samples to collect").or("100"),
        ]),
    instruction("CARTOGRAPHER_SCAN_CALIBRATE", Movement, "Calibrates a Cartographer scan model", "CARTOGRAPHER_SCAN_CALIBRATE METHOD=touch")
        .details("`METHOD=touch` finds Z=0 by touching the bed; `METHOD=manual` uses a sheet of paper. `SAVE_CONFIG` keeps the model.")
        .words("cartographer|calibrate scan|scan model").needs("cartographer")
        .takes(&[
            CARTOGRAPHER_MODEL,
            may("METHOD", Unit::Text, "`manual` with paper, or `touch`").or("manual"),
        ]),
    instruction("CARTOGRAPHER_SCAN_MODEL", Other, "Loads or removes a Cartographer scan model", "CARTOGRAPHER_SCAN_MODEL LOAD=default")
        .words("cartographer|scan model").needs("cartographer")
        .takes(&CARTOGRAPHER_MODEL_PARAMS),
    instruction("CARTOGRAPHER_SCAN_PROBE", Movement, "Measures the bed height at the current place in Cartographer scan mode", "CARTOGRAPHER_SCAN_PROBE")
        .words("cartographer|scan probe").needs("cartographer"),
    instruction("CARTOGRAPHER_STREAM", Other, "Starts, stops or checks a data stream of Cartographer readings to a file", "CARTOGRAPHER_STREAM ACTION=status")
        .words("cartographer|scanner|stream").needs("cartographer").or_needs("scanner")
        .takes(&[
            may("ACTION", Unit::Text, "`start`, `stop`, `cancel` or `status`").or("status"),
            may("FILE", Unit::Text, "Output file path for the stream"),
            may("FILENAME", Unit::Text, "Output file name under `/tmp` on a legacy scanner"),
        ]),
    instruction("CARTOGRAPHER_TEMPERATURE_CALIBRATE", Movement, "Measures how coil temperature shifts Cartographer readings and builds a compensation curve", "CARTOGRAPHER_TEMPERATURE_CALIBRATE BED_TEMP=90")
        .details("Heats the bed and moves Z across heights while the coil warms. `SAVE_CONFIG` keeps the result.")
        .words("cartographer|temperature compensation|coil calibration").needs("cartographer")
        .takes(&[
            may("MIN_TEMP", Unit::Celsius, "Starting coil temperature").or("40"),
            may("MAX_TEMP", Unit::Celsius, "Ending coil temperature").or("60"),
            may("BED_TEMP", Unit::Celsius, "Bed temperature target during calibration").or("90"),
            may("Z_SPEED", Unit::MillimetresPerSecond, "Z movement speed").or("5"),
            may("INTERLEAVE", Unit::Switch, "Whether to alternate heights while warming").or("0"),
            may("DWELL", Unit::Seconds, "Seconds to wait at each height when interleaving").or("3.0"),
        ]),
    instruction("CARTOGRAPHER_THRESHOLD_SCAN", Movement, "Finds a touch threshold on a legacy Cartographer scanner; deprecated under `[cartographer]` in favour of `CARTOGRAPHER_TOUCH_CALIBRATE`", "CARTOGRAPHER_THRESHOLD_SCAN STEP=250")
        .details("Under `[scanner]` this scans touch thresholds. Under `[cartographer]` it is a deprecated alias that tells you to use `CARTOGRAPHER_TOUCH_CALIBRATE`.")
        .words("cartographer|scanner|touch threshold").needs("cartographer").or_needs("scanner")
        .takes(&[
            may("STEP", Unit::Count, "Threshold increment between tests").or("250"),
            may("MIN", Unit::Count, "Lowest threshold to test"),
            may("MAX", Unit::Count, "Highest threshold to test"),
            may("OVERRIDE", Unit::Switch, "Whether to bypass safety bounds").or("0"),
            may("QUALIFY_SAMPLES", Unit::Count, "Consistent samples needed to qualify a threshold").or("5"),
            may("VERIFY_SAMPLES", Unit::Count, "Verification passes for a candidate threshold").or("3"),
        ]).and_takes(&LEGACY_TOUCH_COMMON),
    instruction("CARTOGRAPHER_TOUCH", Movement, "Homes Z by touching the bed on a legacy Cartographer scanner; deprecated under `[cartographer]` in favour of `CARTOGRAPHER_TOUCH_HOME`", "CARTOGRAPHER_TOUCH")
        .details("Under `[scanner]` this touches the bed to home Z. Under `[cartographer]` it is a deprecated alias that tells you to use `CARTOGRAPHER_TOUCH_HOME`.")
        .words("cartographer|scanner|touch home").needs("cartographer").or_needs("scanner")
        .takes(&[
            may("THRESHOLD", Unit::Count, "Touch detection threshold").configured(),
            may("CALIBRATE", Unit::Switch, "Whether to calibrate the touch offset").configured(),
            may("METHOD", Unit::Text, "`manual` to find the offset with paper"),
        ]).and_takes(&LEGACY_TOUCH_COMMON),
    instruction("CARTOGRAPHER_TOUCH_ACCURACY", Movement, "Touches the bed several times at the current place to check touch repeatability", "CARTOGRAPHER_TOUCH_ACCURACY SAMPLES=5")
        .words("cartographer|touch accuracy|repeatability").needs("cartographer")
        .takes(&[
            may("LIFT_SPEED", Unit::MillimetresPerSecond, "How fast to lift between touches").configured(),
            may("SAMPLE_RETRACT_DIST", Unit::Millimetres, "How far to lift between touches").or("1.0"),
            may("SAMPLES", Unit::Count, "How many touches to measure").or("5"),
        ]),
    instruction("CARTOGRAPHER_TOUCH_CALIBRATE", Movement, "Finds the touch threshold and saves a Cartographer touch model", "CARTOGRAPHER_TOUCH_CALIBRATE SPEED=2")
        .details("Touches the bed repeatedly with a cool nozzle. `SAVE_CONFIG` keeps the model.")
        .words("cartographer|calibrate touch|touch model").needs("cartographer")
        .takes(&[
            CARTOGRAPHER_MODEL,
            may("SPEED", Unit::MillimetresPerSecond, "Z speed when touching the bed").or("2.0"),
            may("START", Unit::Count, "Starting touch threshold").or("500"),
            may("MAX", Unit::Count, "Maximum touch threshold").or("5000"),
            may("SAMPLES", Unit::Count, "Samples needed per touch").configured(),
            may("SAMPLE_RANGE", Unit::Millimetres, "Maximum spread between touch samples").configured(),
            may("VERIFICATION_SAMPLES", Unit::Count, "Touches used to verify the threshold").or("10"),
            may("MAX_VERIFY_RANGE", Unit::Millimetres, "Maximum spread allowed during verification").configured(),
        ]),
    instruction("CARTOGRAPHER_TOUCH_HOME", Movement, "Homes Z by touching the nozzle onto the bed with a Cartographer probe", "CARTOGRAPHER_TOUCH_HOME")
        .details("Requires X and Y homed and a nozzle at or below the configured maximum touch temperature (150 °C by default).")
        .words("cartographer|touch home|home z").needs("cartographer")
        .takes(&[may("EXPERIMENTAL_RANDOM_RADIUS", Unit::Millimetres, "Random offset radius around the home position").configured()]),
    instruction("CARTOGRAPHER_TOUCH_MODEL", Other, "Loads or removes a Cartographer touch model", "CARTOGRAPHER_TOUCH_MODEL LOAD=default")
        .words("cartographer|touch model").needs("cartographer")
        .takes(&CARTOGRAPHER_MODEL_PARAMS),
    instruction("CARTOGRAPHER_TOUCH_PROBE", Movement, "Measures the bed height at the current place by touching the nozzle onto it", "CARTOGRAPHER_TOUCH_PROBE")
        .words("cartographer|touch probe").needs("cartographer")
        .takes(&[may("MAX_SAMPLES", Unit::Count, "Maximum touches before giving up").configured()]),
    instruction("DELTA_ANALYZE", Movement, "Works a delta's measures out from a test print", "DELTA_ANALYZE CENTER_DISTS=60,60,60,60,60,60").words("delta calibration").needs("delta_calibrate")
        .takes(&[
            may("MANUAL_HEIGHT", Unit::Millimetres, "A height measured by hand"),
            may("CENTER_DISTS", Unit::Text, "Distances from the middle to the pillars"),
            may("CENTER_PILLAR_WIDTHS", Unit::Text, "Widths of the pillar in the middle"),
            may("OUTER_DISTS", Unit::Text, "Distances between the outer pillars"),
            may("OUTER_PILLAR_WIDTHS", Unit::Text, "Widths of the outer pillars"),
            may("SCALE", Unit::Text, "What the print should measure compared to what it does"),
            may("CALIBRATE", Unit::Text, "`extended` works everything out"),
        ]),
    instruction("DELTA_CALIBRATE", Movement, "Probes the bed of a delta and works its measures out", "DELTA_CALIBRATE").words("delta|level bed").needs("delta_calibrate")
        .takes(&[HORIZONTAL_MOVE_Z]).and_takes(&HOW_TO_PROBE),
    instruction("MANUAL_PROBE", Movement, "Has you find the bed with the nozzle and a sheet of paper", "MANUAL_PROBE")
        .details("`TESTZ` moves the nozzle, `ACCEPT` takes the height, `ABORT` gives up.").words("paper test|manual probing").and_takes(&MEASURING_BY_HAND),
    instruction("PROBE", Movement, "Lowers the head until the probe feels the bed", "PROBE").words("measure bed height|touch bed").needs("probe").and_takes(&HOW_TO_PROBE),
    instruction("PROBE_ACCURACY", Movement, "Measures one place many times, to see how much the probe can be trusted", "PROBE_ACCURACY SAMPLES=20").words("probe repeatability|test probe").needs("probe")
        .takes(&[may("SAMPLES", Unit::Count, "How often to measure").or("10")]).and_takes(&MEASURING_ONE_PLACE),
    instruction("PROBE_CALIBRATE", Movement, "Finds how far below the probe the nozzle is", "PROBE_CALIBRATE")
        .details("You find the bed with a sheet of paper: `TESTZ` moves the nozzle, `ACCEPT` takes the height. `SAVE_CONFIG` keeps it.")
        .words("z offset|probe offset|calibrate z offset|calibrate probe|first layer height").needs("probe")
        .takes(&MEASURING_BY_HAND).and_takes(&HOW_TO_PROBE),
    instruction("PROBE_EDDY_CURRENT_CALIBRATE", Movement, "Teaches an eddy current probe which reading means which height", "PROBE_EDDY_CURRENT_CALIBRATE CHIP=btt_eddy").words("eddy|beacon|cartographer").needs("probe_eddy_current")
        .takes(&[CHIP]).and_takes(&HOW_TO_PROBE),
    instruction("PROBE_EDDY_CURRENT_TAP_CALIBRATE", Movement, "Finds how an eddy current probe can tell that the nozzle touches the bed", "PROBE_EDDY_CURRENT_TAP_CALIBRATE TAP=guess").words("eddy|tap threshold").needs("probe_eddy_current")
        .takes(&[may("TAP", Unit::Text, "`guess` first, then `refine`, then `verify`")]).and_takes(&HOW_TO_PROBE),
    instruction("PROBE_SWITCH", Other, "Switches a legacy Cartographer scanner between scan and touch mode", "PROBE_SWITCH MODE=scan")
        .words("cartographer|scanner|switch mode").needs("scanner")
        .takes(&[
            may("MODE", Unit::Text, "`scan` or `touch`"),
            may("THRESHOLD", Unit::Count, "Touch detection threshold").configured(),
        ]),
    instruction("QUAD_GANTRY_LEVEL", Movement, "Levels a gantry that hangs on four motors", "QUAD_GANTRY_LEVEL")
        .details("It probes the four corners and turns each motor until all are alike. The printer has to be homed, and Z is best homed again afterwards.")
        .words("qgl|level gantry|gantry leveling|voron leveling").needs("quad_gantry_level")
        .takes(&[RETRIES, RETRY_TOLERANCE, HORIZONTAL_MOVE_Z]).and_takes(&HOW_TO_PROBE),
    instruction("QUERY_PROBE", Movement, "Says whether the probe is touching something", "QUERY_PROBE").words("probe status|test probe").needs("probe"),
    instruction("SCREWS_TILT_CALCULATE", Movement, "Probes above each bed screw and says how far to turn it", "SCREWS_TILT_CALCULATE")
        .details("Home the printer first. The answer reads like a clock: 00:15 is a quarter of a turn.")
        .words("bed screws|level bed by hand|how far to turn screws|tram bed|level bed").needs("screws_tilt_adjust")
        .takes(&[
            may("DIRECTION", Unit::Text, "Have all screws turned one way: `CW` or `CCW`"),
            may("MAX_DEVIATION", Unit::Millimetres, "Fail if a screw is further off than this"),
            HORIZONTAL_MOVE_Z,
        ]).and_takes(&HOW_TO_PROBE),
    instruction("Z_ENDSTOP_CALIBRATE", Movement, "Finds where the switch for the height really is", "Z_ENDSTOP_CALIBRATE")
        .details("You find the bed with a sheet of paper: `TESTZ` moves the nozzle, `ACCEPT` takes the height. `SAVE_CONFIG` keeps it.")
        .words("z offset|calibrate z endstop|first layer height").and_takes(&MEASURING_BY_HAND),
    instruction("Z_OFFSET_APPLY_ENDSTOP", Movement, "Makes the current height offset the endstop's own", "Z_OFFSET_APPLY_ENDSTOP")
        .details("`SAVE_CONFIG` then keeps it.").words("save z offset|keep baby steps|make z offset permanent"),
    instruction("Z_OFFSET_APPLY_PROBE", Movement, "Makes the current height offset the probe's own", "Z_OFFSET_APPLY_PROBE")
        .details("`SAVE_CONFIG` then keeps it.").words("save z offset|keep baby steps|make z offset permanent").needs("probe")
        .takes(&[may("METHOD", Unit::Text, "`tap` changes the offset for measuring by touch, with an eddy current probe")]),
    instruction("Z_TILT_ADJUST", Movement, "Levels a bed or gantry that hangs on several motors", "Z_TILT_ADJUST")
        .details("It probes near each motor and turns them until all places are alike. Z is best homed again afterwards.")
        .words("z tilt|level bed|gantry leveling|auto level").needs("z_tilt")
        .takes(&[RETRIES, RETRY_TOLERANCE, HORIZONTAL_MOVE_Z]).and_takes(&HOW_TO_PROBE),
];
