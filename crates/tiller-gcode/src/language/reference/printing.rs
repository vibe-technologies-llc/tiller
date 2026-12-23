use super::{
    Family::{Movement, Other},
    Instruction, Parameter, instruction, may, must,
    shared::TEMPLATE,
};
use crate::language::units::Unit;

const OBJECT: Parameter = must("NAME", Unit::Text, "The object, as the slicer named it");

pub static PRINTING: [Instruction; 23] = [
    instruction("CANCEL_PRINT", Other, "Ends the print for good", "CANCEL_PRINT")
        .details("What happens to the head and the heaters depends on the printer's own macro of this name. Plain Klipper leaves them as they are.")
        .words("cancel print|stop print|abort print|end print").needs("pause_resume"),
    instruction("CLEAR_PAUSE", Other, "Forgets that a print is paused, without going on with it", "CLEAR_PAUSE").words("reset pause").needs("pause_resume"),
    instruction("EXCLUDE_OBJECT", Other, "Leaves one object out of the rest of the print", "EXCLUDE_OBJECT NAME=cube_1")
        .details("It saves the others when one has come loose. Without anything it lists what is left out already.")
        .effect("RESET?Prints what was left out again[: {NAME}]|CURRENT?Leaves the object being printed out of the rest of the print|Leaves {NAME} out of the rest of the print")
        .words("cancel object|skip object|cancel one part|exclude part").needs("exclude_object")
        .takes(&[
            may("NAME", Unit::Text, "The object, as the slicer named it"),
            may("CURRENT", Unit::Given, "Takes the object being printed just now"),
            may("RESET", Unit::Given, "Prints what was left out again. Layers missed by then are missing"),
        ]),
    instruction("EXCLUDE_OBJECT_DEFINE", Other, "Tells the printer of an object in the file, and where it is", "EXCLUDE_OBJECT_DEFINE NAME=cube_1 CENTER=100,100 POLYGON=[[90,90],[110,90],[110,110],[90,110]]")
        .details("Slicers write one for each object at the start of the file, so that a single one can be cancelled later and the bed is probed only where something is printed.")
        .effect("Tells the printer of the object {NAME}[, around {CENTER}]").words("object outline|define object|label objects").needs("exclude_object")
        .takes(&[
            may("NAME", Unit::Text, "The object's name"),
            may("CENTER", Unit::Text, "The middle of it, as X,Y"),
            may("POLYGON", Unit::Text, "Its outline, as a list of X and Y"),
            may("RESET", Unit::Given, "Forgets all objects"),
            may("JSON", Unit::Given, "Lists the objects for a program to read"),
        ]),
    instruction("EXCLUDE_OBJECT_END", Other, "Says that the lines of an object end here for this layer", "EXCLUDE_OBJECT_END NAME=cube_1")
        .effect("The lines of {NAME} end here for this layer").words("end of object").needs("exclude_object")
        .takes(&[may("NAME", Unit::Text, "The object, only to check that it is the right one")]),
    instruction("EXCLUDE_OBJECT_START", Other, "Says that the lines of an object begin here", "EXCLUDE_OBJECT_START NAME=cube_1")
        .effect("What follows belongs to {NAME}, up to its end").words("start of object").needs("exclude_object").takes(&[OBJECT]),
    instruction("PAUSE", Other, "Pauses the print and remembers where it was", "PAUSE")
        .details("`RESUME` goes on. Many printers have a macro of this name that also moves the head aside.")
        .words("pause print|wait for me|filament change|stop for a while|change filament").needs("pause_resume"),
    instruction("QUERY_BUTTON", Other, "Says whether a button is pressed", "QUERY_BUTTON BUTTON=door").words("switch state|door").needs("gcode_button")
        .takes(&[must("BUTTON", Unit::Text, "Which button, by its name in the configuration")]),
    instruction("RESPOND", Other, "Writes a message into the console", "RESPOND MSG=\"Bed is ready\"")
        .effect("TYPE=error?Reports an error: {MSG}|Writes into the console: {MSG}").words("message|console|say|echo|notify|print text|log|show message").needs("respond")
        .takes(&[
            may("MSG", Unit::Text, "The text, in quotes if it has spaces"),
            may("TYPE", Unit::Text, "`echo`, `command` for a sign to other programs, or `error`").configured(),
            may("PREFIX", Unit::Text, "What to write before the text, in place of what the type gives"),
        ]),
    instruction("RESUME", Other, "Goes on with a paused print", "RESUME")
        .details("The head first goes back to where it was.").words("continue print|resume print|unpause").needs("pause_resume")
        .takes(&[may("VELOCITY", Unit::MillimetresPerSecond, "How fast the head goes back").configured()]),
    instruction("SDCARD_LOOP_BEGIN", Other, "Begins a part of the file that is printed several times", "SDCARD_LOOP_BEGIN COUNT=5")
        .effect("COUNT=0?Repeats what follows for ever|Repeats what follows {COUNT} times").words("repeat|loop|print again").needs("sdcard_loop")
        .takes(&[must("COUNT", Unit::Count, "How often, 0 being for ever")]),
    instruction("SDCARD_LOOP_DESIST", Other, "Ends the repeating after this time round", "SDCARD_LOOP_DESIST").words("stop loop|stop repeating").needs("sdcard_loop"),
    instruction("SDCARD_LOOP_END", Other, "Ends the part of the file that is repeated", "SDCARD_LOOP_END").words("repeat|loop").needs("sdcard_loop"),
    instruction("SDCARD_PRINT_FILE", Other, "Prints a file", "SDCARD_PRINT_FILE FILENAME=benchy.gcode")
        .effect("Prints {FILENAME}").words("start print|print file|begin print").needs("virtual_sdcard")
        .takes(&[must("FILENAME", Unit::Text, "The file, with its folder")]),
    instruction("SDCARD_RESET_FILE", Other, "Lets go of the file that was printed", "SDCARD_RESET_FILE")
        .details("It cannot be used inside a file that is being printed.").words("unload file|clear file|close file").needs("virtual_sdcard"),
    instruction("SET_DISPLAY_GROUP", Other, "Chooses what the printer's display shows", "SET_DISPLAY_GROUP GROUP=printing").words("lcd screen|display page").needs("display")
        .takes(&[
            must("GROUP", Unit::Text, "Which page, by its name in the configuration"),
            may("DISPLAY", Unit::Text, "Which display").or("display"),
        ]),
    instruction("SET_DISPLAY_TEXT", Other, "Shows a message on the printer's display", "SET_DISPLAY_TEXT MSG=\"Heating the bed\"")
        .details("Without a text the display is cleared.").effect("Shows on the display: {MSG}").words("lcd message|show message|status message").needs("display_status")
        .takes(&[may("MSG", Unit::Text, "The text, in quotes if it has spaces")]),
    instruction("SET_IDLE_TIMEOUT", Other, "Sets after how long without work the printer switches heaters and motors off", "SET_IDLE_TIMEOUT TIMEOUT=1800")
        .effect("Has the printer rest after {TIMEOUT} without work").words("idle|time out|auto off|turn off after|stay on longer")
        .takes(&[may("TIMEOUT", Unit::Seconds, "How long to wait").configured()]),
    instruction("SET_LED", Other, "Sets the colour of a light", "SET_LED LED=chamber RED=1 GREEN=0.8 BLUE=0.6")
        .effect("+Sets the light {LED} to[ {RED} red][, {GREEN} green][, {BLUE} blue][, {WHITE} white]").words("light|lamp|led colour|led color|neopixel|chamber light|lights on|lights off").needs("led")
        .takes(&[
            must("LED", Unit::Text, "Which light, by its name in the configuration"),
            may("RED", Unit::OfOne, "How much red, from 0 to 1").or("0"),
            may("GREEN", Unit::OfOne, "How much green, from 0 to 1").or("0"),
            may("BLUE", Unit::OfOne, "How much blue, from 0 to 1").or("0"),
            may("WHITE", Unit::OfOne, "How much white, from 0 to 1, where the light has it").or("0"),
            may("INDEX", Unit::Count, "Only this one of a chain, counted from 1"),
            may("TRANSMIT", Unit::Switch, "Whether to show it at once, or with the next change").or("1"),
            may("SYNC", Unit::Switch, "Whether to wait for the moves before it. 0 also keeps an idle printer asleep").or("1"),
        ]),
    instruction("SET_LED_TEMPLATE", Other, "Has a template set the colour of a light again and again", "SET_LED_TEMPLATE LED=chamber TEMPLATE=glow")
        .words("light animation|led effect").needs("led")
        .takes(&[
            must("LED", Unit::Text, "Which light, by its name in the configuration"),
            may("INDEX", Unit::Count, "Only this one of a chain, counted from 1"),
        ]).and_takes(&TEMPLATE),
    instruction("SET_PIN", Other, "Switches something connected to the board, such as a lamp or a relay", "SET_PIN PIN=light VALUE=1")
        .effect("Sets {PIN} to {VALUE}|Has the template {TEMPLATE} set {PIN}").words("output pin|relay|light on|light off|lamp|beeper|pwm|switch").needs("output_pin")
        .takes(&[
            must("PIN", Unit::Text, "Which one, by its name in the configuration"),
            may("VALUE", Unit::Number, "0 for off, 1 for on, or anything between for one that can be dimmed"),
            may("CYCLE_TIME", Unit::Seconds, "How long one flicker of a dimmed one lasts, for `[pwm_cycle_time]`").configured(),
        ]).and_takes(&TEMPLATE),
    instruction("SET_PRINT_STATS_INFO", Other, "Tells the printer which layer it is on, for apps to show", "SET_PRINT_STATS_INFO CURRENT_LAYER=5 TOTAL_LAYER=120")
        .effect("Says that this is layer {CURRENT_LAYER}[ of {TOTAL_LAYER}]|Says that the print has {TOTAL_LAYER} layers").words("layer number|current layer|total layers")
        .takes(&[
            may("TOTAL_LAYER", Unit::Count, "How many layers the print has").kept(),
            may("CURRENT_LAYER", Unit::Count, "The layer that begins now").kept(),
        ]),
    instruction("SET_SERVO", Movement, "Turns a servo to an angle", "SET_SERVO SERVO=arm ANGLE=90")
        .effect("Turns the servo {SERVO} to {ANGLE}|WIDTH=0?Lets the servo {SERVO} go").words("servo|arm|angle").needs("servo")
        .takes(&[
            must("SERVO", Unit::Text, "Which servo, by its name in the configuration"),
            may("ANGLE", Unit::Degrees, "The angle"),
            may("WIDTH", Unit::Seconds, "The length of the signal instead of an angle, 0 letting it go"),
        ]),
];
