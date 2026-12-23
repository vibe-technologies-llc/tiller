use super::{
    Family::{Fans, Heating},
    Instruction, instruction, may, must,
    shared::TEMPLATE,
};
use crate::language::units::Unit;

pub static HEATING: [Instruction; 7] = [
    instruction("PID_CALIBRATE", Heating, "Finds out how a heater has to be driven to hold its temperature", "PID_CALIBRATE HEATER=extruder TARGET=210")
        .details("It heats to the target and goes a little above and below it several times, which takes some minutes. `SAVE_CONFIG` then keeps the result.")
        .effect("Tunes {HEATER} at {TARGET}").words("pid|tune heater|calibrate heater|temperature swings|unstable temperature|pid tune")
        .takes(&[
            must("HEATER", Unit::Text, "The heater: `extruder`, `heater_bed` or another"),
            must("TARGET", Unit::Celsius, "The temperature to tune it at, best the one you print with"),
            may("WRITE_FILE", Unit::Switch, "Whether to write what was measured to `/tmp/heattest.txt`").or("0"),
        ]),
    instruction("SET_FAN_SPEED", Fans, "Sets the speed of a fan of its own, such as one for the chamber or a filter", "SET_FAN_SPEED FAN=filter SPEED=0.5")
        .details("It goes from 0 to 1. The fan that cools the print is set with `M106`.")
        .effect("SPEED=0?Turns the fan {FAN} off|Sets the fan {FAN} to {SPEED}|Has the template {TEMPLATE} set the fan {FAN}")
        .words("fan|fan speed|chamber fan|exhaust|filter fan|nevermore").needs("fan_generic")
        .takes(&[
            must("FAN", Unit::Text, "Which fan, by its name in the configuration"),
            may("SPEED", Unit::OfOne, "How fast, 0 being off and 1 full speed").kept(),
        ]).and_takes(&TEMPLATE),
    instruction("SET_HEATER_TEMPERATURE", Heating, "Sets the temperature of any heater and goes on at once", "SET_HEATER_TEMPERATURE HEATER=chamber TARGET=45")
        .details("`TEMPERATURE_WAIT` waits for it.")
        .effect("TARGET=0?Turns the heater {HEATER} off|Sets the heater {HEATER} to {TARGET} and goes on without waiting")
        .words("chamber temperature|heat chamber|heater temperature|set temperature|turn off heater")
        .takes(&[
            must("HEATER", Unit::Text, "Which heater, by its name in the configuration"),
            may("TARGET", Unit::Target, "How hot, 0 being off").or("0"),
        ]),
    instruction("SET_TEMPERATURE_FAN_TARGET", Fans, "Sets the temperature a fan is to keep something at", "SET_TEMPERATURE_FAN_TARGET TEMPERATURE_FAN=chamber TARGET=40")
        .effect("Has the fan {TEMPERATURE_FAN} keep {TARGET}[, at {MIN_SPEED} or more][, at {MAX_SPEED} at most]")
        .words("temperature fan|chamber cooling|electronics cooling").needs("temperature_fan")
        .takes(&[
            must("TEMPERATURE_FAN", Unit::Text, "Which fan, by its name in the configuration"),
            may("TARGET", Unit::Target, "The temperature above which it cools").configured(),
            may("MIN_SPEED", Unit::OfOne, "The slowest it turns when it is on").kept(),
            may("MAX_SPEED", Unit::OfOne, "The fastest it turns").kept(),
        ]),
    instruction("SET_Z_THERMAL_ADJUST", Heating, "Sets how the height is corrected as the frame warms up and grows", "SET_Z_THERMAL_ADJUST ENABLE=1")
        .details("Switching it off keeps the correction made so far, so that the nozzle does not drop.")
        .words("frame expansion|thermal expansion|z drift").needs("z_thermal_adjust")
        .takes(&[
            may("ENABLE", Unit::Switch, "Whether to go on correcting").kept(),
            may("TEMP_COEFF", Unit::Number, "How many mm the frame grows with each °C").kept(),
            may("REF_TEMP", Unit::Celsius, "The temperature at which nothing is corrected, until the next homing").kept(),
        ]),
    instruction("TEMPERATURE_WAIT", Heating, "Waits until a sensor shows a temperature", "TEMPERATURE_WAIT SENSOR=\"heater_generic chamber\" MINIMUM=40")
        .details("It works with any sensor, and only waits: the heater is set by something else.")
        .effect("Waits until {SENSOR} is between {MINIMUM} and {MAXIMUM}|Waits until {SENSOR} is at {MINIMUM} or above|Waits until {SENSOR} is at {MAXIMUM} or below")
        .words("wait for temperature|wait for chamber|heat soak|wait until hot|wait until cool|wait to cool down|wait for sensor")
        .takes(&[
            must("SENSOR", Unit::Text, "Which sensor or heater, by its whole name: `extruder`, `heater_bed`, `temperature_sensor chamber`"),
            may("MINIMUM", Unit::Celsius, "Wait until it is at least this hot"),
            may("MAXIMUM", Unit::Celsius, "Wait until it is at most this hot"),
        ]),
    instruction("TURN_OFF_HEATERS", Heating, "Turns every heater off", "TURN_OFF_HEATERS")
        .words("heaters off|all heaters off|cool down|turn off heating|switch off heat"),
];
