use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Toolhead {
    pub homed_axes: String,
    pub position: [f64; 4],
    pub axis_minimum: [f64; 4],
    pub axis_maximum: [f64; 4],
    pub extruder: String,
    pub max_velocity: f64,
    pub max_accel: f64,
}

impl Toolhead {
    pub fn is_homed(&self) -> bool {
        ['x', 'y', 'z']
            .into_iter()
            .all(|axis| self.homed_axes.contains(axis))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct GcodeMove {
    pub speed_factor: f64,
    pub extrude_factor: f64,
    pub speed: f64,
    pub absolute_coordinates: bool,
    pub gcode_position: [f64; 4],
    pub homing_origin: [f64; 4],
}

impl Default for GcodeMove {
    fn default() -> Self {
        Self {
            speed_factor: 1.0,
            extrude_factor: 1.0,
            speed: 0.0,
            absolute_coordinates: true,
            gcode_position: [0.0; 4],
            homing_origin: [0.0; 4],
        }
    }
}
