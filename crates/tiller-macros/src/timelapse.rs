use tiller_protocol::calls::timelapse::{TimelapseMode, TimelapseSettings};

pub const NEW_FRAME_METHOD: &str = "timelapse_newframe";
pub const RENDER_METHOD: &str = "timelapse_render";
pub const SAVE_FRAMES_METHOD: &str = "timelapse_saveFrames";
pub const HYPERLAPSE_METHOD: &str = "timelapse_hyperlapse";
pub const SETUP_OBJECT: &str = "gcode_macro _SET_TIMELAPSE_SETUP";

pub const HEAD_IS_HELD: Awaited = Awaited {
    object: "gcode_macro TIMELAPSE_TAKE_FRAME",
    variable: "takingframe",
};
pub const OLDER_RENDER_IS_AWAITED: Awaited = Awaited {
    object: "gcode_macro TIMELAPSE_RENDER",
    variable: "render",
};

const MACRO: &str = "gcode_macro ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Awaited {
    pub object: &'static str,
    pub variable: &'static str,
}

impl Awaited {
    pub fn let_go(self) -> String {
        let name = self.object.trim_start_matches(MACRO);

        format!(
            "SET_GCODE_VARIABLE MACRO={name} VARIABLE={} VALUE=False",
            self.variable
        )
    }
}

pub fn time_lapse_setup(settings: &TimelapseSettings) -> String {
    let by_layer = settings.mode == TimelapseMode::LayerMacro;

    let words = [
        ("ENABLE", truth(settings.enabled)),
        ("VERBOSE", truth(settings.gcode_verbose)),
        ("PARK_ENABLE", truth(settings.parkhead && by_layer)),
        ("CUSTOM_POS_X", number(settings.park_custom_pos_x)),
        ("CUSTOM_POS_Y", number(settings.park_custom_pos_y)),
        ("CUSTOM_POS_DZ", number(settings.park_custom_pos_dz)),
        ("PARK_POS", settings.parkpos.as_str().to_owned()),
        ("TRAVEL_SPEED", settings.park_travel_speed.to_string()),
        ("RETRACT_SPEED", settings.park_retract_speed.to_string()),
        ("EXTRUDE_SPEED", settings.park_extrude_speed.to_string()),
        ("RETRACT_DISTANCE", number(settings.park_retract_distance)),
        ("EXTRUDE_DISTANCE", number(settings.park_extrude_distance)),
        (
            "PARK_TIME",
            number(settings.stream_delay_compensation + settings.park_time),
        ),
        ("FW_RETRACT", truth(settings.fw_retract)),
    ]
    .map(|(name, value)| format!("{name}={value}"));

    format!("_SET_TIMELAPSE_SETUP {}", words.join(" "))
}

fn truth(is_so: bool) -> String {
    if is_so { "True" } else { "False" }.to_owned()
}

fn number(number: f64) -> String {
    let finite = if number.is_finite() { number } else { 0.0 };

    format!("{finite:.3}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_older_macro_waits_for_is_let_go_by_its_own_name() {
        assert_eq!(
            HEAD_IS_HELD.let_go(),
            "SET_GCODE_VARIABLE MACRO=TIMELAPSE_TAKE_FRAME VARIABLE=takingframe VALUE=False"
        );
    }

    #[test]
    fn the_nozzle_is_parked_only_by_layer_and_held_for_the_delay_of_the_stream_too() {
        let by_layer = TimelapseSettings {
            enabled: true,
            parkhead: true,
            stream_delay_compensation: 0.25,
            ..TimelapseSettings::default()
        };
        let by_the_clock = TimelapseSettings {
            mode: TimelapseMode::Hyperlapse,
            ..by_layer.clone()
        };

        assert_eq!(
            time_lapse_setup(&by_layer),
            "_SET_TIMELAPSE_SETUP ENABLE=True VERBOSE=False PARK_ENABLE=True CUSTOM_POS_X=10.000 \
             CUSTOM_POS_Y=10.000 CUSTOM_POS_DZ=0.000 PARK_POS=back_left TRAVEL_SPEED=100 \
             RETRACT_SPEED=15 EXTRUDE_SPEED=15 RETRACT_DISTANCE=1.000 EXTRUDE_DISTANCE=1.000 \
             PARK_TIME=0.750 FW_RETRACT=False"
        );
        assert!(time_lapse_setup(&by_the_clock).contains("PARK_ENABLE=False"));
    }
}
