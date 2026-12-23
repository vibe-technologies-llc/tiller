use super::{
    Family::{Movement, Other},
    Instruction, Parameter, instruction, may, must,
};
use crate::language::units::Unit;

const STATE_NAME: Parameter = may(
    "NAME",
    Unit::Text,
    "A name for it, so that several can be kept",
)
.or("default");

const fn profile(name: &'static str, meaning: &'static str) -> Parameter {
    may(name, Unit::Text, meaning)
}

pub static MOVING: [Instruction; 14] = [
    instruction("CALC_MEASURED_SKEW", Movement, "Works out from three lengths how crooked the axes stand", "CALC_MEASURED_SKEW AC=140.4 BD=142.8 AD=99.8")
        .words("skew|not square|crooked").needs("skew_correction")
        .takes(&[
            must("AC", Unit::Millimetres, "One diagonal of the test print"),
            must("BD", Unit::Millimetres, "The other diagonal"),
            must("AD", Unit::Millimetres, "One side"),
        ]),
    instruction("GET_CURRENT_SKEW", Movement, "Says how crooked the axes are taken to be", "GET_CURRENT_SKEW").words("skew").needs("skew_correction"),
    instruction("GET_POSITION", Movement, "Says where the head and each motor are, in detail", "GET_POSITION").words("where is the head|current position|position"),
    instruction("RESTORE_DUAL_CARRIAGE_STATE", Movement, "Goes back to how two print heads were set when it was saved", "RESTORE_DUAL_CARRIAGE_STATE NAME=parked MOVE=0")
        .words("idex|two heads").needs("dual_carriage")
        .takes(&[
            STATE_NAME,
            may("MOVE", Unit::Switch, "Whether to move the heads back as well").or("1"),
            may("MOVE_SPEED", Unit::MillimetresPerSecond, "How fast to move them back").configured(),
        ]),
    instruction("RESTORE_GCODE_STATE", Movement, "Goes back to the modes, offsets and speeds that were saved", "RESTORE_GCODE_STATE NAME=before_pause MOVE=1 MOVE_SPEED=100")
        .details("It belongs to `SAVE_GCODE_STATE`: a macro saves first, does what it likes, and leaves everything as it found it.")
        .effect("MOVE=1?Goes back to the saved state {NAME} and moves the head back to where it was[, at {MOVE_SPEED}]|Goes back to the saved state {NAME}, leaving the head where it is")
        .words("restore state|undo relative mode|go back to saved position|return to position")
        .takes(&[
            STATE_NAME,
            may("MOVE", Unit::Switch, "Whether to move the head back to where it was as well").or("0"),
            may("MOVE_SPEED", Unit::MillimetresPerSecond, "How fast to move it back").kept(),
        ]),
    instruction("SAVE_DUAL_CARRIAGE_STATE", Movement, "Remembers how two print heads are set", "SAVE_DUAL_CARRIAGE_STATE NAME=parked")
        .words("idex|two heads").needs("dual_carriage").takes(&[STATE_NAME]),
    instruction("SAVE_GCODE_STATE", Movement, "Remembers the modes, offsets, speeds and position", "SAVE_GCODE_STATE NAME=before_pause")
        .details("`RESTORE_GCODE_STATE` goes back to them.").effect("Remembers modes, offsets, speeds and position as {NAME}")
        .words("save state|remember position|save position").takes(&[STATE_NAME]),
    instruction("SET_DUAL_CARRIAGE", Movement, "Says which of two print heads moves, and how the other follows", "SET_DUAL_CARRIAGE CARRIAGE=1 MODE=PRIMARY")
        .words("idex|two heads|copy mode|mirror mode|duplicate|second head").needs("dual_carriage")
        .takes(&[
            must("CARRIAGE", Unit::Text, "Which head: 0 or 1, or its name"),
            may("MODE", Unit::Text, "`PRIMARY` to use it, `COPY` or `MIRROR` to have it follow, `INACTIVE` to leave it out").or("PRIMARY"),
        ]),
    instruction("SET_GCODE_OFFSET", Movement, "Shifts everything that follows, above all the height of the nozzle", "SET_GCODE_OFFSET Z_ADJUST=-0.02 MOVE=1")
        .details("This is how the first layer is squeezed more or less while it prints. It lasts until the next restart; `Z_OFFSET_APPLY_PROBE` or `Z_OFFSET_APPLY_ENDSTOP` keeps it.")
        .effect("Moves the nozzle's height by {Z_ADJUST} from where it is set|Sets the height offset to {Z}[, X to {X}][, Y to {Y}]|+Sets the offset[ of X to {X}][ of Y to {Y}]")
        .words("z offset|baby step|babystepping|live adjust z|first layer height|nozzle too high|nozzle too low|nozzle closer|squish")
        .takes(&[
            may("Z", Unit::Millimetres, "The offset in height, counted from none").kept(),
            may("Z_ADJUST", Unit::Millimetres, "How much to add to the offset in height. Negative brings the nozzle closer").kept(),
            may("X", Unit::Millimetres, "The offset along X, counted from none").kept(),
            may("X_ADJUST", Unit::Millimetres, "How much to add to the offset along X").kept(),
            may("Y", Unit::Millimetres, "The offset along Y, counted from none").kept(),
            may("Y_ADJUST", Unit::Millimetres, "How much to add to the offset along Y").kept(),
            may("E", Unit::MillimetresOfFilament, "The offset of the filament counter").kept(),
            may("E_ADJUST", Unit::MillimetresOfFilament, "How much to add to the offset of the filament counter").kept(),
            may("MOVE", Unit::Switch, "Whether to move the head at once, instead of with the next move").or("0"),
            may("MOVE_SPEED", Unit::MillimetresPerSecond, "How fast to move it").kept(),
        ]),
    instruction("SET_INPUT_SHAPER", Movement, "Sets how the shaking of the frame is evened out", "SET_INPUT_SHAPER SHAPER_FREQ_X=52 SHAPER_TYPE_X=mzv")
        .details("It takes away the ripples behind corners, called ringing or ghosting. `SHAPER_CALIBRATE` finds the values.")
        .words("input shaper|ringing|ghosting|vibration|resonance").needs("input_shaper")
        .takes(&[
            may("SHAPER_FREQ_X", Unit::Hertz, "How fast the frame shakes along X").kept(),
            may("SHAPER_FREQ_Y", Unit::Hertz, "How fast the frame shakes along Y").kept(),
            may("SHAPER_FREQ_Z", Unit::Hertz, "How fast the frame shakes along Z").kept(),
            may("SHAPER_TYPE", Unit::Text, "The method for all axes, such as `mzv` or `ei`").kept(),
            may("SHAPER_TYPE_X", Unit::Text, "The method for X").kept(),
            may("SHAPER_TYPE_Y", Unit::Text, "The method for Y").kept(),
            may("SHAPER_TYPE_Z", Unit::Text, "The method for Z").kept(),
            may("DAMPING_RATIO_X", Unit::Number, "How quickly the shaking dies down along X").kept(),
            may("DAMPING_RATIO_Y", Unit::Number, "How quickly the shaking dies down along Y").kept(),
            may("DAMPING_RATIO_Z", Unit::Number, "How quickly the shaking dies down along Z").kept(),
        ]),
    instruction("SET_KINEMATIC_POSITION", Movement, "Has the printer believe that the head is somewhere, without moving it", "SET_KINEMATIC_POSITION Z=10")
        .details("Made for finding faults. If the position is wrong, the next move can run into the bed or the end of an axis. Without `SET_HOMED` all axes count as homed afterwards.")
        .effect("+Has the printer believe it is at[ X {X}][ Y {Y}][ Z {Z}]")
        .words("fake homing|pretend homed|set position without homing|move without homing").needs("force_move")
        .takes(&[
            may("X", Unit::Millimetres, "Where it is along X").kept(),
            may("Y", Unit::Millimetres, "Where it is along Y").kept(),
            may("Z", Unit::Millimetres, "Where it is along Z").kept(),
            may("SET_HOMED", Unit::Text, "The axes to take as homed, such as `XY`").or("XYZ"),
            may("CLEAR_HOMED", Unit::Text, "The axes to take as not homed"),
            may("CLEAR", Unit::Text, "An older name of `CLEAR_HOMED`"),
        ]),
    instruction("SET_SKEW", Movement, "Corrects axes that do not stand square to each other", "SET_SKEW XY=140.4,142.8,99.8")
        .details("The three lengths are the two diagonals and a side of a test print.").words("skew|not square|crooked").needs("skew_correction")
        .takes(&[
            may("XY", Unit::Text, "The lengths measured on a print lying flat").kept(),
            may("XZ", Unit::Text, "The lengths measured on a print standing along X").kept(),
            may("YZ", Unit::Text, "The lengths measured on a print standing along Y").kept(),
            may("CLEAR", Unit::Switch, "Whether to correct nothing any more").or("0"),
        ]),
    instruction("SET_VELOCITY_LIMIT", Movement, "Sets how fast and how quickly the head may move at most", "SET_VELOCITY_LIMIT ACCEL=5000 SQUARE_CORNER_VELOCITY=5")
        .details("It lasts until the next restart. Without any value it says what is set.")
        .effect("+Holds the head to[ {VELOCITY},][ {ACCEL} of acceleration,][ {SQUARE_CORNER_VELOCITY} in corners,][ a cruise ratio of {MINIMUM_CRUISE_RATIO}]")
        .words("max speed|speed limit|maximum velocity|max acceleration|acceleration|jerk|corner speed|square corner velocity")
        .takes(&[
            may("VELOCITY", Unit::MillimetresPerSecond, "The highest speed").kept(),
            may("ACCEL", Unit::MillimetresPerSecondSquared, "The highest acceleration").kept(),
            may("SQUARE_CORNER_VELOCITY", Unit::MillimetresPerSecond, "How fast it may go around a right angle").kept(),
            may("MINIMUM_CRUISE_RATIO", Unit::Number, "How much of a short move is done at an even speed, from 0 to 1").kept(),
        ]),
    instruction("SKEW_PROFILE", Other, "Keeps, loads or removes a correction for crooked axes", "SKEW_PROFILE LOAD=my_printer")
        .details("After saving or removing, `SAVE_CONFIG` makes it last.").words("skew").needs("skew_correction")
        .takes(&[
            profile("LOAD", "The one to use"),
            profile("SAVE", "The name to keep the current one as"),
            profile("REMOVE", "The one to remove"),
        ]),
];
