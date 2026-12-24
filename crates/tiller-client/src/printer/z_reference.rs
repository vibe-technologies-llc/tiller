use serde::Deserialize;
use tiller_protocol::{StatusTree, calls::printer::ZReference};

const DELTA: &str = "delta";
const FOUND_WITH_THE_PROBE: &str = "z_virtual_endstop";

#[derive(Deserialize)]
struct Machine {
    kinematics: String,
}

#[derive(Deserialize)]
struct Stepper {
    #[serde(default)]
    endstop_pin: String,
    position_endstop: Option<f64>,
}

pub fn z_reference(status: &StatusTree) -> Option<ZReference> {
    let machine: Option<Machine> = status.setting("printer");
    let is_delta = machine.is_some_and(|machine| machine.kinematics == DELTA);
    let section = if is_delta { "stepper_a" } else { "stepper_z" };
    let stepper: Stepper = status.setting(section)?;

    if stepper.endstop_pin.contains(FOUND_WITH_THE_PROBE) {
        return Some(ZReference::Probe);
    }

    stepper.position_endstop.map(|_| ZReference::Endstop)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn with(settings: &Value) -> Option<ZReference> {
        let status = serde_json::from_value(json!({"configfile": {"settings": settings}}));

        z_reference(&status.unwrap())
    }

    #[test]
    fn the_offset_belongs_to_whatever_tells_the_printer_where_the_bed_is() {
        for (settings, reference) in [
            (
                json!({"stepper_z": {"endstop_pin": "^PA1", "position_endstop": 0.5}}),
                Some(ZReference::Endstop),
            ),
            (
                json!({"stepper_z": {"endstop_pin": "probe:z_virtual_endstop"}, "bltouch": {}}),
                Some(ZReference::Probe),
            ),
            (
                json!({
                    "stepper_z": {"endstop_pin": "^PA1", "position_endstop": 0.5},
                    "probe": {"z_offset": 1.0}
                }),
                Some(ZReference::Endstop),
            ),
            (
                json!({
                    "printer": {"kinematics": "delta"},
                    "stepper_a": {"endstop_pin": "^PA1", "position_endstop": 300.0},
                    "probe": {"z_offset": 1.0}
                }),
                Some(ZReference::Endstop),
            ),
            (json!({"stepper_z": {"endstop_pin": "^PA1"}}), None),
            (json!({"printer": {"kinematics": "none"}}), None),
        ] {
            assert_eq!(with(&settings), reference, "{settings}");
        }
    }
}
