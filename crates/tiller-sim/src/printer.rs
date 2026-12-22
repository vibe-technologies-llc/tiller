use serde_json::json;
use tiller_protocol::StatusTree;

const AMBIENT: f64 = 22.0;

#[derive(Clone, Debug)]
pub struct SimulatedPrinter {
    status: StatusTree,
}

impl SimulatedPrinter {
    pub fn status(&self) -> &StatusTree {
        &self.status
    }
}

impl Default for SimulatedPrinter {
    fn default() -> Self {
        let mut status = StatusTree::default();

        status.insert(
            "toolhead",
            json!({
                "homed_axes": "",
                "position": [0.0, 0.0, 0.0, 0.0],
                "axis_minimum": [0.0, 0.0, -2.0, 0.0],
                "axis_maximum": [235.0, 235.0, 250.0, 0.0],
                "extruder": "extruder",
                "max_velocity": 300.0,
                "max_accel": 5000.0
            }),
        );

        for heater in ["extruder", "heater_bed"] {
            status.insert(
                heater,
                json!({"temperature": AMBIENT, "target": 0.0, "power": 0.0}),
            );
        }

        status.insert(
            "print_stats",
            json!({
                "filename": "",
                "total_duration": 0.0,
                "print_duration": 0.0,
                "filament_used": 0.0,
                "state": "standby",
                "message": "",
                "info": {"total_layer": null, "current_layer": null}
            }),
        );

        Self { status }
    }
}

#[cfg(test)]
mod tests {
    use tiller_protocol::objects::{EXTRUDER, Heater, PRINT_STATS, PrintStats, TOOLHEAD, Toolhead};

    use super::*;

    #[test]
    fn a_fresh_printer_reads_through_the_protocol_types() {
        let printer = SimulatedPrinter::default();
        let status = printer.status();

        assert!(!status.read::<Heater>(EXTRUDER).unwrap().is_heating());
        assert!(!status.read::<Toolhead>(TOOLHEAD).unwrap().is_homed());
        assert!(
            !status
                .read::<PrintStats>(PRINT_STATS)
                .unwrap()
                .state
                .is_active()
        );
    }
}
