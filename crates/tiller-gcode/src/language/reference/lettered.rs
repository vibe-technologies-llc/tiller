use super::{
    Family::{Extrusion, Fans, Heating, Movement, Other},
    Instruction, Parameter, instruction, may, must,
};
use crate::language::units::Unit;

const X: Parameter = may(
    "X",
    Unit::Millimetres,
    "Where to go from left to right, or how far after `G91`",
)
.kept();
const Y: Parameter = may(
    "Y",
    Unit::Millimetres,
    "Where to go from front to back, or how far after `G91`",
)
.kept();
const Z: Parameter = may(
    "Z",
    Unit::Millimetres,
    "How high above the bed to go, or how much higher after `G91`",
)
.kept();
const E: Parameter = may(
    "E",
    Unit::MillimetresOfFilament,
    "Filament to push on the way: this much more after `M83`, up to this reading of the counter after `M82`. Less than before pulls it back",
);
const F: Parameter = may(
    "F",
    Unit::MillimetresPerMinute,
    "How fast to move, in mm a minute. It stays for the moves that follow",
)
.kept();

const MOVE: [Parameter; 5] = [X, Y, Z, E, F];
const CENTRE: [Parameter; 3] = [
    may(
        "I",
        Unit::Millimetres,
        "How far the centre of the arc is from the start along X",
    )
    .or("0"),
    may(
        "J",
        Unit::Millimetres,
        "How far the centre of the arc is from the start along Y",
    )
    .or("0"),
    may(
        "K",
        Unit::Millimetres,
        "How far the centre of the arc is from the start along Z, for upright arcs",
    )
    .or("0"),
];

const TOOL: Parameter = may("T", Unit::Count, "Which hotend, counted from 0").kept();

pub static LETTERED: [Instruction; 46] = [
    instruction("G0", Movement, "Moves in a straight line, usually without printing", "G0 X10 Y20 F9000")
        .details("Klipper treats `G0` and `G1` alike. Slicers write `G0` or `G1` without `E` where the nozzle only travels.")
        .effect("Moves in a straight line[, X {X}][, Y {Y}][, Z {Z}][, with {E} of filament][, at {F}]")
        .words("travel|go to a position|move head|rapid move")
        .takes(&MOVE),
    instruction("G1", Movement, "Moves in a straight line, printing if `E` pushes filament", "G1 X10 Y20 E0.5 F1800")
        .details("Nearly all of a sliced file is this. `F` is in mm a minute, so F600 is 10 mm a second. With `E` alone the filament is pushed or pulled while the head stands still.")
        .effect("Moves in a straight line[, X {X}][, Y {Y}][, Z {Z}][, with {E} of filament][, at {F}]")
        .words("move|go to a position|print a line|extrude|move head|raise nozzle|lift z")
        .takes(&MOVE),
    instruction("G2", Movement, "Moves in an arc, clockwise", "G2 X20 Y10 I5 J0 E0.8")
        .details("The arc runs from where the head is to X and Y, around a centre given by `I` and `J`. Klipper draws it as many short lines, refuses it after `G91`, and does not know a radius `R`.")
        .effect("Moves in an arc, clockwise[, to X {X}][, Y {Y}][, Z {Z}][, with {E} of filament][, at {F}]")
        .words("arc|curve|circle|clockwise")
        .needs("gcode_arcs").takes(&MOVE).and_takes(&CENTRE),
    instruction("G3", Movement, "Moves in an arc, counter-clockwise", "G3 X20 Y10 I5 J0 E0.8")
        .details("The arc runs from where the head is to X and Y, around a centre given by `I` and `J`. Klipper draws it as many short lines, refuses it after `G91`, and does not know a radius `R`.")
        .effect("Moves in an arc, counter-clockwise[, to X {X}][, Y {Y}][, Z {Z}][, with {E} of filament][, at {F}]")
        .words("arc|curve|circle|counter clockwise|anticlockwise")
        .needs("gcode_arcs").takes(&MOVE).and_takes(&CENTRE),
    instruction("G4", Movement, "Waits for a moment without moving", "G4 P500")
        .effect("P=0?Waits for nothing but the moves before it|Waits for {P}")
        .words("wait|dwell|delay|sleep|pause for a second|wait some time")
        .takes(&[may("P", Unit::Milliseconds, "How long to wait, in thousandths of a second").or("0")]),
    instruction("G10", Extrusion, "Pulls the filament back by the length set for it", "G10")
        .details("The length and speed come from `[firmware_retraction]` or `SET_RETRACTION`, so they can be tuned without slicing again.")
        .words("retract|firmware retraction|pull filament back|stringing|oozing")
        .needs("firmware_retraction"),
    instruction("G11", Extrusion, "Pushes the filament forward again after `G10`", "G11")
        .words("unretract|deretract|recover|prime after retraction|firmware retraction")
        .needs("firmware_retraction"),
    instruction("G17", Movement, "Draws arcs flat, level with the bed", "G17")
        .details("This is how it is from the start.").words("arc plane|xy plane").needs("gcode_arcs"),
    instruction("G18", Movement, "Draws arcs upright, along X and Z", "G18").words("arc plane|xz plane").needs("gcode_arcs"),
    instruction("G19", Movement, "Draws arcs upright, along Y and Z", "G19").words("arc plane|yz plane").needs("gcode_arcs"),
    instruction("G21", Movement, "Says that lengths are in millimetres", "G21")
        .details("Klipper only knows millimetres, so this changes nothing. Slicers write it all the same.")
        .words("millimetres|metric|units"),
    instruction("G28", Movement, "Finds the ends of the axes, so that the printer knows where the head is", "G28")
        .details("Nothing can be moved before that. Without a letter all axes are homed, with letters only those named. The number behind a letter does not matter.")
        .effect("+Homes[ X{X}][ Y{Y}][ Z{Z}]|Homes all axes")
    .words("home|homing|home all axes|find zero|auto home|origin|endstop|g28")
        .takes(&[
            may("X", Unit::Given, "Homes X"),
            may("Y", Unit::Given, "Homes Y"),
            may("Z", Unit::Given, "Homes Z"),
        ]),
    instruction("G90", Movement, "Takes positions as places on the bed from here on", "G90")
        .details("After `G91` it goes back to the usual way: `G1 X10` moves to 10. The filament follows this too, unless `M83` was given.")
        .words("absolute|absolute positioning|absolute coordinates"),
    instruction("G91", Movement, "Takes positions as steps from where the head is, from here on", "G91")
        .details("`G1 X10` then moves 10 mm further. `G90` ends it. A file that forgets to go back prints in the wrong place.")
        .words("relative|relative positioning|incremental|move by"),
    instruction("G92", Movement, "Says where the head is now, without moving it", "G92 E0")
        .details("Slicers use `G92 E0` to start counting filament from 0 again. Without a letter X, Y, Z and E are all taken as 0.")
        .effect("E=0?Starts counting filament from 0 again[, and takes X as {X}][, Y as {Y}][, Z as {Z}]|+Takes the place it is at as[ X {X}][ Y {Y}][ Z {Z}][ E {E}]")
        .words("set position|reset extruder|zero extruder|reset filament counter|set origin")
        .takes(&[
            may("X", Unit::Millimetres, "What X is from now on").kept(),
            may("Y", Unit::Millimetres, "What Y is from now on").kept(),
            may("Z", Unit::Millimetres, "What Z is from now on").kept(),
            may("E", Unit::MillimetresOfFilament, "What the filament counter is from now on").kept(),
        ]),
    instruction("M18", Movement, "Switches the motors off", "M18")
        .details("The head can then be moved by hand, and the printer has to be homed again. Klipper takes no axes: all of them are switched off.")
        .words("turn off motors|disable steppers|release motors|motors off|free the axes"),
    instruction("M20", Other, "Lists the files that can be printed", "M20").words("list files|sd card").needs("virtual_sdcard"),
    instruction("M21", Other, "Gets the file storage ready", "M21")
        .details("There is nothing to get ready in Klipper, so it only answers.").words("sd card init").needs("virtual_sdcard"),
    instruction("M23", Other, "Chooses the file to print next", "M23 benchy.gcode")
        .details("Everything after it is the file's name.").words("select file|open file|sd card").needs("virtual_sdcard").taken_as_written(),
    instruction("M24", Other, "Starts the chosen file, or goes on with it", "M24").words("start print|resume print|sd card").needs("virtual_sdcard"),
    instruction("M25", Other, "Stops reading the file for now", "M25")
        .details("It only stops reading: the head stays where it is, over the part. `PAUSE` also remembers the place, and many printers have it move the head aside.")
        .words("pause print|sd card").needs("virtual_sdcard"),
    instruction("M26", Other, "Goes to a place in the chosen file", "M26 S0")
        .words("seek in file|sd card").needs("virtual_sdcard")
        .takes(&[must("S", Unit::Bytes, "How many bytes from the start of the file")]),
    instruction("M27", Other, "Says how far the file has been read", "M27").words("print progress|sd card status").needs("virtual_sdcard"),
    instruction("M73", Other, "Tells the display how far the print is", "M73 P25")
        .details("Slicers write the time left as `R` too, which Klipper leaves aside.")
        .effect("Shows the print as {P} done")
        .words("progress|percent done|print progress|time left").needs("display_status")
        .takes(&[
            may("P", Unit::Percent, "How much of the print is done").kept(),
            may("R", Unit::Number, "Minutes left. Klipper leaves this aside"),
        ]),
    instruction("M82", Extrusion, "Takes `E` as a reading of the filament counter from here on", "M82")
        .details("Each move then names the total since the last `G92 E0`. After `G91` the filament is still counted in steps.")
        .words("absolute extrusion|absolute extruder|extruder mode"),
    instruction("M83", Extrusion, "Takes `E` as the filament for this one move from here on", "M83")
        .details("Most slicers for Klipper write files this way.")
        .words("relative extrusion|relative extruder|extruder mode"),
    instruction("M84", Movement, "Switches the motors off", "M84")
        .details("The head can then be moved by hand, and the printer has to be homed again. Slicers write it at the end of a print. Klipper takes no axes and no time: all motors are switched off at once.")
        .words("turn off motors|disable steppers|release motors|motors off|free the axes|end of print"),
    instruction("M104", Heating, "Sets the temperature of the nozzle and goes on at once", "M104 S215")
        .details("`M109` does the same and waits.")
        .effect("S=0?Turns the nozzle heater off|Sets the nozzle to {S} and goes on without waiting")
        .words("set nozzle temperature|heat nozzle|preheat nozzle|hotend temperature|turn off nozzle|cool down nozzle")
        .takes(&[may("S", Unit::Target, "How hot, 0 being off").or("0"), TOOL]),
    instruction("M105", Heating, "Says how hot everything is", "M105").words("get temperature|read temperature|report temperature|how hot"),
    instruction("M106", Fans, "Sets the speed of the fan that cools the print", "M106 S127")
        .details("It goes from 0 to 255. For other fans there is `SET_FAN_SPEED`.")
        .effect("S=0?Turns the part fan off|Sets the part fan to {S}")
        .words("fan speed|fan on|turn on fan|part cooling|fan half|fan full|fan percent|cool print|fan 50")
        .needs("fan")
        .takes(&[may("S", Unit::Of255, "How fast, from 0 to 255").or("255")]),
    instruction("M107", Fans, "Turns the fan that cools the print off", "M107").words("fan off|turn off fan|stop fan|no cooling").needs("fan"),
    instruction("M109", Heating, "Sets the temperature of the nozzle and waits until it is there", "M109 S215")
        .details("It also waits when the nozzle has to cool down. `M104` does not wait.")
        .effect("S=0?Turns the nozzle heater off|Sets the nozzle to {S} and waits until it is there")
        .words("wait for nozzle|wait for hotend|wait for extruder temperature|heat nozzle and wait|set nozzle temperature and wait")
        .takes(&[may("S", Unit::Target, "How hot, 0 being off").or("0"), TOOL]),
    instruction("M110", Other, "Sets the number the next numbered line has", "M110 N0")
        .details("It belongs to sending G-code over a cable. Klipper takes it and does nothing.")
        .words("line number").takes(&[may("N", Unit::Count, "The number")]),
    instruction("M112", Other, "Emergency stop: heaters and motors are switched off at once", "M112")
        .details("Klipper shuts down and has to be restarted with `FIRMWARE_RESTART`. In a file it stops the print there for good.")
        .words("emergency stop|halt|kill|panic|stop now|stop printer|shut down"),
    instruction("M114", Movement, "Says where the head is", "M114").words("get position|current position|where is the head|report position"),
    instruction("M115", Other, "Says which firmware this is and in which version", "M115").words("firmware version|firmware info"),
    instruction("M117", Other, "Shows a message on the printer's display", "M117 Heating the bed")
        .details("Everything after it is shown, a `;` and what follows it too. Without a text the display is cleared.")
        .words("show message|display text|lcd message|status message|write on screen").needs("display_status").taken_as_written(),
    instruction("M118", Other, "Writes a message into the console", "M118 First layer done")
        .details("Everything after it is written, a `;` and what follows it too.")
        .words("print message|console message|echo|say|log").needs("respond").taken_as_written(),
    instruction("M119", Other, "Says which endstops are pressed", "M119")
        .details("`QUERY_ENDSTOPS` is Klipper's own name for it.").words("endstop status|limit switch|check endstops"),
    instruction("M140", Heating, "Sets the temperature of the bed and goes on at once", "M140 S60")
        .details("`M190` does the same and waits.")
        .effect("S=0?Turns the bed heater off|Sets the bed to {S} and goes on without waiting")
        .words("set bed temperature|heat bed|preheat bed|turn off bed|cool down bed").needs("heater_bed")
        .takes(&[may("S", Unit::Target, "How hot, 0 being off").or("0")]),
    instruction("M190", Heating, "Sets the temperature of the bed and waits until it is there", "M190 S60")
        .details("It also waits when the bed has to cool down. `M140` does not wait.")
        .effect("S=0?Turns the bed heater off|Sets the bed to {S} and waits until it is there")
        .words("wait for bed|wait for bed temperature|heat bed and wait|set bed temperature and wait").needs("heater_bed")
        .takes(&[may("S", Unit::Target, "How hot, 0 being off").or("0")]),
    instruction("M204", Movement, "Sets how quickly the head speeds up and slows down", "M204 S3000")
        .details("With `P` and `T` but no `S` the smaller of the two counts. With only one of them nothing happens.")
        .effect("Sets the acceleration to {S}|Sets the acceleration to the smaller of {P} and {T}")
        .words("acceleration|accel|speed up and slow down")
        .takes(&[
            may("S", Unit::MillimetresPerSecondSquared, "The acceleration for all moves").kept(),
            may("P", Unit::MillimetresPerSecondSquared, "The acceleration while printing"),
            may("T", Unit::MillimetresPerSecondSquared, "The acceleration while travelling"),
        ]),
    instruction("M220", Movement, "Makes all moves faster or slower than the file says", "M220 S100")
        .effect("S=100?Moves as fast as the file says|Moves at {S} of the speeds in the file")
        .words("speed factor|print speed percent|feedrate override|faster|slower|speed override")
        .takes(&[may("S", Unit::Percent, "The speed, 100 being what the file says").or("100")]),
    instruction("M221", Extrusion, "Pushes more or less filament than the file says", "M221 S95")
        .effect("S=100?Pushes as much filament as the file says|Pushes {S} of the filament the file asks for")
        .words("flow|flow rate|extrusion factor|extrusion multiplier|flow percent|over extrusion|under extrusion")
        .takes(&[may("S", Unit::Percent, "The flow, 100 being what the file says").or("100")]),
    instruction("M400", Movement, "Waits until all moves so far are done", "M400")
        .words("wait for moves|finish moves|wait until movement is finished|sync"),
    instruction("O", Other, "A message for a Palette 2, which splices filament", "O1 D1234")
        .details("`O0` to `O32` go to the device word for word.").words("palette|splice|omega").needs("palette2")
        .takes(&[may("*", Unit::Text, "Something the Palette reads")]).taken_as_written(),
];
