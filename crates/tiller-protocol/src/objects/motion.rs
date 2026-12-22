use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Toolhead {
    pub homed_axes: String,
    #[serde(deserialize_with = "first_four")]
    pub position: [f64; 4],
    #[serde(deserialize_with = "first_four")]
    pub axis_minimum: [f64; 4],
    #[serde(deserialize_with = "first_four")]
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
    #[serde(deserialize_with = "first_four")]
    pub gcode_position: [f64; 4],
    #[serde(deserialize_with = "first_four")]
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct MotionReport {
    #[serde(deserialize_with = "first_four")]
    pub live_position: [f64; 4],
    pub live_velocity: f64,
    pub live_extruder_velocity: f64,
}

fn first_four<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[f64; 4], D::Error> {
    let coordinate = Vec::<Option<f64>>::deserialize(deserializer)?;
    let mut axes = coordinate.into_iter().map(Option::unwrap_or_default);

    Ok([(); 4].map(|()| axes.next().unwrap_or_default()))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_printer_with_more_or_fewer_axes_than_four_still_reads() {
        let five: Toolhead = serde_json::from_value(json!({
            "homed_axes": "xyz",
            "position": [1.0, 2.0, 3.0, 4.0, 5.0],
            "axis_maximum": [235.0, 235.0, 250.0]
        }))
        .unwrap();

        assert_eq!(five.position, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(five.axis_maximum, [235.0, 235.0, 250.0, 0.0]);
    }
}
