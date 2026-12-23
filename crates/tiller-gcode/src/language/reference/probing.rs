use super::{
    Family::Movement,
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

pub static PROBING: [Instruction; 26] = [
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
