use crate::{
    motion::Motion,
    position::{Axis, EXTRUDER_AXIS, Position, difference, travel},
    refusal::Refusal,
};

pub const AXIS_MINIMUM: Position = [0.0, 0.0, -2.0, 0.0];
pub const AXIS_MAXIMUM: Position = [235.0, 235.0, 250.0, 0.0];
pub const ENDSTOPS: [f64; 3] = [0.0, 0.0, 0.0];

pub const MAX_VELOCITY: f64 = 300.0;
pub const MAX_ACCEL: f64 = 5000.0;
pub const MAX_Z_VELOCITY: f64 = 15.0;
pub const MAX_EXTRUDE_ONLY_VELOCITY: f64 = 120.0;
pub const MAX_EXTRUDE_ONLY_DISTANCE: f64 = 50.0;
pub const HOMING_SPEEDS: [f64; 3] = [50.0, 50.0, 10.0];

const HOMING_RETRACT_SECONDS: f64 = 1.0;
const SMALLEST_MOVE: f64 = 0.000_000_001;

pub const PRESSURE_ADVANCE: f64 = 0.04;
pub const SMOOTH_TIME: f64 = 0.04;
pub const LONGEST_SMOOTH_TIME: f64 = 0.2;
pub const MINIMUM_CRUISE_RATIO: f64 = 0.5;
pub const SQUARE_CORNER_VELOCITY: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub max_velocity: f64,
    pub max_accel: f64,
    pub minimum_cruise_ratio: f64,
    pub square_corner_velocity: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_velocity: MAX_VELOCITY,
            max_accel: MAX_ACCEL,
            minimum_cruise_ratio: MINIMUM_CRUISE_RATIO,
            square_corner_velocity: SQUARE_CORNER_VELOCITY,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressureAdvance {
    pub advance: f64,
    pub smooth_time: f64,
}

impl Default for PressureAdvance {
    fn default() -> Self {
        Self {
            advance: PRESSURE_ADVANCE,
            smooth_time: SMOOTH_TIME,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Toolhead {
    commanded: Position,
    endstops: [f64; 3],
    is_homed: [bool; 3],
    is_enabled: [bool; 4],
    longest_extrusion: f64,
    pub limits: Limits,
    pub pressure_advance: PressureAdvance,
    pub motion: Motion,
}

impl Toolhead {
    pub fn new(endstops: [f64; 3], longest_extrusion: f64) -> Self {
        Self {
            commanded: Position::default(),
            endstops,
            is_homed: [false; 3],
            is_enabled: [false; 4],
            longest_extrusion,
            limits: Limits::default(),
            pressure_advance: PressureAdvance::default(),
            motion: Motion::default(),
        }
    }

    pub fn endstop(&self, axis: Axis) -> f64 {
        self.endstops[axis.index()]
    }

    pub fn commanded(&self) -> Position {
        self.commanded
    }

    pub fn homed_axes(&self) -> String {
        Axis::ALL
            .into_iter()
            .filter(|axis| self.is_homed[axis.index()])
            .map(Axis::name)
            .collect()
    }

    pub fn is_homed(&self, axis: Axis) -> bool {
        self.is_homed[axis.index()]
    }

    pub fn is_enabled(&self) -> [bool; 4] {
        self.is_enabled
    }

    pub fn turn_motors_off(&mut self) {
        self.is_homed = [false; 3];
        self.is_enabled = [false; 4];
    }

    pub fn is_at_endstop(&self, axis: Axis) -> bool {
        self.is_homed(axis) && self.motion.position()[axis.index()] <= self.endstop(axis)
    }

    pub fn move_to(
        &mut self,
        target: Position,
        speed: f64,
        can_extrude: bool,
    ) -> Result<(), Refusal> {
        let step = difference(target, self.commanded);
        let distance = travel(self.commanded, target);
        let extruded = step[EXTRUDER_AXIS];
        let is_extrude_only = distance < SMALLEST_MOVE;

        if is_extrude_only && extruded == 0.0 {
            return Ok(());
        }

        if !is_extrude_only {
            self.check_limits(target, step)?;
        }

        if extruded != 0.0 {
            self.check_extrusion(extruded, is_extrude_only || extruded < 0.0, can_extrude)?;
        }

        let seconds = if is_extrude_only {
            extruded.abs() / speed.min(MAX_EXTRUDE_ONLY_VELOCITY)
        } else {
            let along = distance / speed.min(self.limits.max_velocity);

            along.max(step[Axis::Z.index()].abs() / MAX_Z_VELOCITY)
        };

        for (enabled, moved) in self.is_enabled.iter_mut().zip(step) {
            *enabled |= moved != 0.0;
        }

        self.motion.push(self.commanded, target, seconds);
        self.commanded = target;

        Ok(())
    }

    pub fn dwell(&mut self, seconds: f64) {
        self.motion.push(self.commanded, self.commanded, seconds);
    }

    pub fn seek_endstop(&mut self, axis: Axis) {
        let index = axis.index();
        let mut found = self.commanded;

        found[index] = self.endstop(axis);

        let speed = HOMING_SPEEDS[index].min(self.limits.max_velocity);
        let seconds = travel(self.commanded, found) / speed + HOMING_RETRACT_SECONDS;

        self.motion.push(self.commanded, found, seconds);
        self.commanded = found;
        self.is_enabled[index] = true;
    }

    pub fn note_homed(&mut self, axis: Axis) {
        self.is_homed[axis.index()] = true;
    }

    pub fn set_z_position(&mut self, z: f64) {
        let index = Axis::Z.index();

        self.commanded[index] = z;
        self.is_homed[index] = true;
        self.is_enabled[index] = true;
        self.motion.push(self.commanded, self.commanded, 0.0);
    }

    pub fn clear_z_homing_state(&mut self) {
        self.is_homed[Axis::Z.index()] = false;
    }

    fn check_limits(&self, target: Position, step: Position) -> Result<(), Refusal> {
        for index in Axis::ALL.map(Axis::index) {
            if step[index] == 0.0 {
                continue;
            }

            if !self.is_homed[index] {
                return Err(Refusal::NotHomed { target });
            }

            if !(AXIS_MINIMUM[index]..=AXIS_MAXIMUM[index]).contains(&target[index]) {
                return Err(Refusal::OutOfRange { target });
            }
        }

        Ok(())
    }

    fn check_extrusion(
        &self,
        length: f64,
        is_alone: bool,
        can_extrude: bool,
    ) -> Result<(), Refusal> {
        if !can_extrude {
            return Err(Refusal::TooColdToExtrude);
        }

        if is_alone && length.abs() > self.longest_extrusion {
            return Err(Refusal::ExtrudeTooLong {
                length,
                longest: self.longest_extrusion,
            });
        }

        Ok(())
    }
}
