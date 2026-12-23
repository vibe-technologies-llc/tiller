use super::{
    Family::{Movement, Other},
    Instruction, instruction, must,
};
use crate::language::units::Unit;

pub static SYSTEM: [Instruction; 10] = [
    instruction("ECHO", Other, "Writes the line back into the console, to see that Klipper hears you", "ECHO")
        .details("For a text of your own there is `RESPOND`.").words("test connection|say").taken_as_written(),
    instruction("FIRMWARE_RESTART", Other, "Restarts Klipper and the printer's board", "FIRMWARE_RESTART")
        .details("It is what gets a printer going again after an emergency stop or a fault. Heaters go off, and the printer has to be homed again.")
        .words("restart board|reset mcu|recover from shutdown|clear error|reboot|restart firmware"),
    instruction("HELP", Other, "Lists the instructions this printer takes", "HELP").words("list commands|what can i type|all commands"),
    instruction("RESTART", Other, "Has Klipper read its configuration again", "RESTART")
        .details("After an emergency stop `FIRMWARE_RESTART` is needed instead. Heaters go off, and the printer has to be homed again.")
        .words("reload config|restart klipper|reboot|apply configuration"),
    instruction("SAVE_CONFIG", Other, "Writes what was calibrated into the configuration and restarts Klipper", "SAVE_CONFIG")
        .details("Never do it during a print: the restart ends it.").words("save settings|store calibration|keep settings|write printer.cfg|save to eeprom"),
    instruction("SAVE_VARIABLE", Other, "Keeps a value for macros, even over a restart", "SAVE_VARIABLE VARIABLE=last_tool VALUE=1")
        .effect("Keeps {VALUE} as {VARIABLE}, even over a restart").words("remember value|persistent variable|store value").needs("save_variables")
        .takes(&[
            must("VARIABLE", Unit::Text, "Its name, in lowercase"),
            must("VALUE", Unit::Text, "The value, written as in Python: a text in quotes inside quotes"),
        ]),
    instruction("SET_GCODE_VARIABLE", Other, "Changes a variable of a macro", "SET_GCODE_VARIABLE MACRO=PRINT_START VARIABLE=bed VALUE=60")
        .details("It lasts until the next restart.").effect("Sets {VARIABLE} of the macro {MACRO} to {VALUE}").words("macro variable|change variable").needs("gcode_macro")
        .takes(&[
            must("MACRO", Unit::Text, "The macro"),
            must("VARIABLE", Unit::Text, "Its variable, in lowercase"),
            must("VALUE", Unit::Text, "The value, written as in Python: a text in quotes inside quotes"),
        ]),
    instruction("STATUS", Other, "Says whether Klipper is ready", "STATUS").words("klipper state|is it ready|printer state"),
    instruction("TESTZ", Movement, "Moves the nozzle a little up or down while its height is found by hand", "TESTZ Z=-0.1")
        .details("`+` and `-` go half way to the next height tried before, `++` and `--` all the way. It is only there while something is measured by hand.")
        .effect("Moves the nozzle by {Z}").words("paper test|nudge nozzle|lower nozzle a little")
        .takes(&[must("Z", Unit::Text, "How far in mm, negative being down, or `+`, `-`, `++`, `--`")]),
    instruction("UPDATE_DELAYED_GCODE", Other, "Sets when a `[delayed_gcode]` runs", "UPDATE_DELAYED_GCODE ID=cool_down DURATION=300")
        .effect("DURATION=0?Keeps {ID} from running|Runs {ID} in {DURATION}").words("timer|run later|delay macro|schedule").needs("delayed_gcode")
        .takes(&[
            must("ID", Unit::Text, "Which one, by its name in the configuration"),
            must("DURATION", Unit::Seconds, "In how long, 0 calling it off"),
        ]),
];
