use crate::{Action, Axis, format};

pub(crate) const ACROSS_THE_BED: [f64; 4] = [0.1, 1.0, 10.0, 50.0];
pub(crate) const UP_AND_DOWN: [f64; 4] = [0.05, 0.1, 1.0, 10.0];
pub(crate) const OFFSETS: [f64; 4] = [0.005, 0.01, 0.025, 0.05];
pub(crate) const FILAMENT: [f64; 5] = [1.0, 5.0, 10.0, 25.0, 50.0];

const SPEED_ACROSS_THE_BED: f64 = 100.0;
const SPEED_UP_AND_DOWN: f64 = 10.0;
const SPEED_OF_FILAMENT: f64 = 5.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub shown: String,
    pub spoken: String,
    pub action: Action,
}

impl Step {
    pub fn along(axis: Axis) -> Vec<Self> {
        let sizes = match axis {
            Axis::X | Axis::Y => ACROSS_THE_BED,
            Axis::Z => UP_AND_DOWN,
        };

        both_ways(&sizes, |millimetres| Self::by(axis, millimetres))
    }

    pub fn of_the_z_offset() -> Vec<Self> {
        both_ways(&OFFSETS, Self::offset_by)
    }

    pub fn extruding() -> Vec<Self> {
        FILAMENT.into_iter().map(Self::extrude).collect()
    }

    pub fn retracting() -> Vec<Self> {
        FILAMENT.into_iter().map(Self::retract).collect()
    }

    pub fn by(axis: Axis, millimetres: f64) -> Self {
        let speed = match axis {
            Axis::X | Axis::Y => SPEED_ACROSS_THE_BED,
            Axis::Z => SPEED_UP_AND_DOWN,
        };

        Self {
            shown: format!("{millimetres:+}"),
            spoken: format!("Move {axis} by {millimetres:+} mm"),
            action: Action::Jog {
                axis,
                millimetres,
                speed,
            },
        }
    }

    pub fn offset_by(millimetres: f64) -> Self {
        let distance = millimetres.abs();
        let way = if millimetres < 0.0 {
            "closer to"
        } else {
            "farther from"
        };

        Self {
            shown: format!("{millimetres:+}"),
            spoken: format!("Nozzle {distance} mm {way} the bed"),
            action: Action::AdjustZOffset(millimetres),
        }
    }

    pub fn extrude(millimetres: f64) -> Self {
        Self {
            shown: format::length(millimetres),
            spoken: format!("Extrude {millimetres} mm"),
            action: Action::Extrude {
                millimetres,
                speed: SPEED_OF_FILAMENT,
            },
        }
    }

    pub fn retract(millimetres: f64) -> Self {
        Self {
            shown: format::length(millimetres),
            spoken: format!("Retract {millimetres} mm"),
            action: Action::Retract {
                millimetres,
                speed: SPEED_OF_FILAMENT,
            },
        }
    }

    #[must_use]
    pub fn named(self, shown: &str) -> Self {
        Self {
            shown: shown.to_owned(),
            ..self
        }
    }
}

fn both_ways(sizes: &[f64], step: impl Fn(f64) -> Step) -> Vec<Step> {
    let down = sizes.iter().rev().map(|size| -size);
    let up = sizes.iter().copied();

    down.chain(up).map(step).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_go_from_the_longest_way_down_to_the_longest_way_up() {
        let shown = |steps: Vec<Step>| steps.into_iter().map(|step| step.shown).collect::<Vec<_>>();

        assert_eq!(
            shown(Step::along(Axis::Z)),
            ["-10", "-1", "-0.1", "-0.05", "+0.05", "+0.1", "+1", "+10"]
        );
        assert_eq!(shown(Step::extruding())[0], "1.0 mm");
    }
}
