use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::{
    position::{EXTRUDER_AXIS, Position},
    refusal::Refusal,
};

const SECONDS_PER_MINUTE: f64 = 60.0;

#[derive(Clone, Debug)]
pub struct Coordinates {
    pub is_absolute: bool,
    pub is_extrusion_absolute: bool,
    pub base: Position,
    pub last: Position,
    pub origin: Position,
    pub speed: f64,
    speed_factor: f64,
    extrude_factor: f64,
}

impl Default for Coordinates {
    fn default() -> Self {
        Self {
            is_absolute: true,
            is_extrusion_absolute: true,
            base: [0.0; 4],
            last: [0.0; 4],
            origin: [0.0; 4],
            speed: 25.0,
            speed_factor: 1.0 / SECONDS_PER_MINUTE,
            extrude_factor: 1.0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct GcodeMove {
    pub now: Coordinates,
    saved: BTreeMap<String, Coordinates>,
}

impl GcodeMove {
    pub fn target(&self, words: [Option<f64>; 4]) -> Position {
        std::array::from_fn(|axis| {
            let last = self.now.last[axis];
            let Some(word) = words[axis] else {
                return last;
            };
            let is_extruder = axis == EXTRUDER_AXIS;
            let is_absolute =
                self.now.is_absolute && (!is_extruder || self.now.is_extrusion_absolute);

            let length = if is_extruder {
                word * self.now.extrude_factor
            } else {
                word
            };

            if is_absolute {
                self.now.base[axis] + length
            } else {
                last + length
            }
        })
    }

    pub fn set_feedrate(&mut self, per_minute: f64) {
        self.now.speed = per_minute * self.now.speed_factor;
    }

    pub fn set_position(&mut self, words: [Option<f64>; 4]) {
        if words == [None; 4] {
            self.now.base = self.now.last;
            return;
        }

        for (axis, word) in words.into_iter().enumerate() {
            if let Some(word) = word {
                let length = if axis == EXTRUDER_AXIS {
                    word * self.now.extrude_factor
                } else {
                    word
                };

                self.now.base[axis] = self.now.last[axis] - length;
            }
        }
    }

    pub fn override_speed(&mut self, factor: f64) {
        let speed_factor = factor / SECONDS_PER_MINUTE;

        self.now.speed *= speed_factor / self.now.speed_factor;
        self.now.speed_factor = speed_factor;
    }

    pub fn override_extrusion(&mut self, factor: f64) {
        let extruded = self.gcode_position()[EXTRUDER_AXIS];

        self.now.base[EXTRUDER_AXIS] = self.now.last[EXTRUDER_AXIS] - extruded * factor;
        self.now.extrude_factor = factor;
    }

    pub fn extruded_by_gcode(&self, length: f64) -> f64 {
        length / self.now.extrude_factor
    }

    pub fn shift_origin(&mut self, axis: usize, offset: f64) -> f64 {
        let shift = offset - self.now.origin[axis];

        self.now.base[axis] += shift;
        self.now.origin[axis] = offset;
        shift
    }

    pub fn note_homed(&mut self, axis: usize) {
        self.now.base[axis] = self.now.origin[axis];
    }

    pub fn save(&mut self, name: &str) {
        self.saved.insert(name.to_owned(), self.now.clone());
    }

    pub fn restore(&mut self, name: &str) -> Result<Position, Refusal> {
        let saved = self
            .saved
            .get(name)
            .cloned()
            .ok_or_else(|| Refusal::UnknownState {
                name: name.to_owned(),
            })?;
        let last = self.now.last;
        let mut back = saved.last;

        self.now = Coordinates { last, ..saved };
        self.now.base[EXTRUDER_AXIS] += last[EXTRUDER_AXIS] - back[EXTRUDER_AXIS];
        back[EXTRUDER_AXIS] = last[EXTRUDER_AXIS];

        Ok(back)
    }

    pub fn status(&self) -> Value {
        json!({
            "speed_factor": self.now.speed_factor * SECONDS_PER_MINUTE,
            "speed": self.now.speed / self.now.speed_factor,
            "extrude_factor": self.now.extrude_factor,
            "absolute_coordinates": self.now.is_absolute,
            "absolute_extrude": self.now.is_extrusion_absolute,
            "homing_origin": self.now.origin,
            "position": self.now.last,
            "gcode_position": self.gcode_position(),
            "axis_map": {"X": 0, "Y": 1, "Z": 2, "E": 3}
        })
    }

    pub fn gcode_position(&self) -> Position {
        let mut position: Position =
            std::array::from_fn(|axis| self.now.last[axis] - self.now.base[axis]);

        position[EXTRUDER_AXIS] /= self.now.extrude_factor;
        position
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flow_override_leaves_the_reported_position_alone() {
        let mut moves = GcodeMove::default();

        moves.now.last = moves.target([None, None, None, Some(10.0)]);
        moves.override_extrusion(1.5);

        assert_eq!(moves.status()["gcode_position"][3], 10.0);
        assert_eq!(moves.target([None, None, None, Some(12.0)])[3], 13.0);
    }

    #[test]
    fn a_z_offset_moves_the_origin_under_the_gcode() {
        let mut moves = GcodeMove::default();

        moves.shift_origin(2, 0.2);

        assert_eq!(moves.target([None, None, Some(1.0), None])[2], 1.2);
        assert_eq!(moves.status()["homing_origin"][2], 0.2);
    }
}
