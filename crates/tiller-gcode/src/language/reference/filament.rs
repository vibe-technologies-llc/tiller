use super::{
    Family::{Extrusion, Other},
    Instruction, instruction, may, must,
};
use crate::language::units::Unit;

pub static FILAMENT: [Instruction; 18] = [
    instruction("ACTIVATE_EXTRUDER", Extrusion, "Changes to another hotend", "ACTIVATE_EXTRUDER EXTRUDER=extruder1")
        .effect("Prints with {EXTRUDER} from here on").words("change tool|switch extruder|tool change|second extruder|select nozzle")
        .takes(&[must("EXTRUDER", Unit::Text, "Which extruder, by its name in the configuration")]),
    instruction("DISABLE_FILAMENT_WIDTH_LOG", Other, "Stops noting down how thick the filament is", "DISABLE_FILAMENT_WIDTH_LOG")
        .words("filament diameter log").needs("hall_filament_width_sensor"),
    instruction("DISABLE_FILAMENT_WIDTH_SENSOR", Extrusion, "Stops adjusting the flow to the measured thickness of the filament", "DISABLE_FILAMENT_WIDTH_SENSOR")
        .details("The flow goes back to 100%.").words("filament diameter sensor off").needs("hall_filament_width_sensor"),
    instruction("ENABLE_FILAMENT_WIDTH_LOG", Other, "Notes down how thick the filament is", "ENABLE_FILAMENT_WIDTH_LOG")
        .words("filament diameter log").needs("hall_filament_width_sensor"),
    instruction("ENABLE_FILAMENT_WIDTH_SENSOR", Extrusion, "Measures how thick the filament is and adjusts the flow to it", "ENABLE_FILAMENT_WIDTH_SENSOR FLOW_COMPENSATION=1")
        .words("filament diameter sensor on|flow compensation").needs("hall_filament_width_sensor")
        .takes(&[may("FLOW_COMPENSATION", Unit::Switch, "Whether to adjust the flow").kept()]),
    instruction("GET_RETRACTION", Extrusion, "Says how far and how fast `G10` pulls the filament back", "GET_RETRACTION")
        .words("show retraction settings").needs("firmware_retraction"),
    instruction("PALETTE_CLEAR", Other, "Has a Palette 2 empty its filament paths", "PALETTE_CLEAR").words("palette").needs("palette2"),
    instruction("PALETTE_CONNECT", Other, "Connects to a Palette 2", "PALETTE_CONNECT").words("palette").needs("palette2"),
    instruction("PALETTE_CUT", Other, "Has a Palette 2 cut the filament in it", "PALETTE_CUT").words("palette").needs("palette2"),
    instruction("PALETTE_DISCONNECT", Other, "Lets go of a Palette 2", "PALETTE_DISCONNECT").words("palette").needs("palette2"),
    instruction("PALETTE_SMART_LOAD", Extrusion, "Loads the filament from a Palette 2 up to the nozzle", "PALETTE_SMART_LOAD").words("palette").needs("palette2"),
    instruction("QUERY_FILAMENT_SENSOR", Other, "Says whether a sensor sees filament", "QUERY_FILAMENT_SENSOR SENSOR=runout")
        .words("filament runout|is there filament|filament detected").needs("filament_switch_sensor")
        .takes(&[must("SENSOR", Unit::Text, "Which sensor, by its name in the configuration")]),
    instruction("QUERY_FILAMENT_WIDTH", Other, "Says how thick the filament is just now", "QUERY_FILAMENT_WIDTH")
        .words("filament diameter").needs("hall_filament_width_sensor"),
    instruction("QUERY_RAW_FILAMENT_WIDTH", Other, "Says what the thickness sensor reads before any conversion, to calibrate it", "QUERY_RAW_FILAMENT_WIDTH")
        .words("filament diameter calibration").needs("hall_filament_width_sensor"),
    instruction("RESET_FILAMENT_WIDTH_SENSOR", Other, "Forgets what the thickness sensor has measured, for after a filament change", "RESET_FILAMENT_WIDTH_SENSOR")
        .details("The flow goes back to 100%.").words("filament diameter reset").needs("hall_filament_width_sensor"),
    instruction("SET_FILAMENT_SENSOR", Other, "Switches a filament sensor on or off", "SET_FILAMENT_SENSOR SENSOR=runout ENABLE=0")
        .effect("ENABLE=0?Stops the sensor {SENSOR} from watching the filament|Has the sensor {SENSOR} watch the filament")
        .words("filament runout|runout sensor|disable runout sensor").needs("filament_switch_sensor")
        .takes(&[
            must("SENSOR", Unit::Text, "Which sensor, by its name in the configuration"),
            may("ENABLE", Unit::Switch, "Whether it watches").or("1"),
        ]),
    instruction("SET_PRESSURE_ADVANCE", Extrusion, "Sets how much the extruder pushes ahead of a change of speed", "SET_PRESSURE_ADVANCE ADVANCE=0.04")
        .details("It keeps corners sharp and lines even, since molten filament reacts late. The right value depends on the filament, the nozzle and the tube before it.")
        .effect("ADVANCE=0?Switches pressure advance off[ for {EXTRUDER}]|Sets pressure advance to {ADVANCE}[ for {EXTRUDER}][, smoothed over {SMOOTH_TIME}]")
        .words("pressure advance|linear advance|pa|corner bulging|blobs in corners|k factor")
        .takes(&[
            may("ADVANCE", Unit::Number, "How far ahead to push, in seconds. 0 switches it off").kept(),
            may("SMOOTH_TIME", Unit::Seconds, "Over how long the push is spread, at most 0.2").kept(),
            may("EXTRUDER", Unit::Text, "Which extruder, the one in use if none is named").kept(),
        ]),
    instruction("SET_RETRACTION", Extrusion, "Sets how far and how fast `G10` pulls the filament back", "SET_RETRACTION RETRACT_LENGTH=0.8 RETRACT_SPEED=35")
        .words("retraction length|retraction speed|retract settings|stringing|oozing").needs("firmware_retraction")
        .takes(&[
            may("RETRACT_LENGTH", Unit::MillimetresOfFilament, "How far to pull it back").kept(),
            may("RETRACT_SPEED", Unit::MillimetresPerSecond, "How fast to pull it back").kept(),
            may("UNRETRACT_EXTRA_LENGTH", Unit::MillimetresOfFilament, "How much more to push when it comes forward again").kept(),
            may("UNRETRACT_SPEED", Unit::MillimetresPerSecond, "How fast to push it forward again").kept(),
        ]),
];
