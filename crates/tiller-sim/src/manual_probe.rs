use serde_json::{Value, json};

use crate::{mesh::Grid, position::Position};

pub const DEFAULT_SPEED: f64 = 5.0;
pub const Z_BOB_MINIMUM: f64 = 0.5;
pub const BISECT_MAX: f64 = 0.2;

const UNBOUNDED: f64 = 9_999_999_999_999.9;

#[derive(Clone, Debug)]
pub struct ManualMesh {
    pub grid: Grid,
    pub points: Vec<[f64; 2]>,
    pub results: Vec<f64>,
    pub profile: Option<String>,
    pub horizontal_move_z: f64,
}

#[derive(Clone, Debug)]
pub enum Finalizer {
    ManualProbe,
    BedMesh(ManualMesh),
    CartographerScan { model: String },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TestZ {
    UpHalf,
    UpFull,
    DownHalf,
    DownFull,
    Delta(f64),
}

#[derive(Clone, Debug)]
pub struct ActiveManualProbe {
    speed: f64,
    start_position: Position,
    past_positions: Vec<f64>,
    z_position: f64,
    z_position_lower: Option<f64>,
    z_position_upper: Option<f64>,
    finalizer: Finalizer,
}

impl ActiveManualProbe {
    pub fn start(start_position: Position, speed: f64, finalizer: Finalizer) -> Self {
        let mut active = Self {
            speed,
            start_position,
            past_positions: Vec::new(),
            z_position: start_position[2],
            z_position_lower: None,
            z_position_upper: None,
            finalizer,
        };

        active.update_bounds(start_position[2]);
        active
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    pub fn can_accept(&self, position: Position) -> bool {
        position[0].to_bits() == self.start_position[0].to_bits()
            && position[1].to_bits() == self.start_position[1].to_bits()
            && position[2] < self.start_position[2]
    }

    pub fn next_z(&mut self, current_z: f64, request: TestZ) -> f64 {
        let insert_pos = bisect_left(&self.past_positions, current_z);

        if self
            .past_positions
            .get(insert_pos)
            .is_none_or(|&known| known.to_bits() != current_z.to_bits())
        {
            self.past_positions.insert(insert_pos, current_z);
        }

        match request {
            TestZ::UpHalf | TestZ::UpFull => {
                let mut check_z = self
                    .past_positions
                    .get(insert_pos + 1)
                    .copied()
                    .unwrap_or(UNBOUNDED);

                if request == TestZ::UpHalf {
                    check_z = f64::midpoint(check_z, current_z);
                }

                check_z.min(current_z + BISECT_MAX)
            }

            TestZ::DownHalf | TestZ::DownFull => {
                let mut check_z = insert_pos
                    .checked_sub(1)
                    .and_then(|index| self.past_positions.get(index).copied())
                    .unwrap_or(-UNBOUNDED);

                if request == TestZ::DownHalf {
                    check_z = f64::midpoint(check_z, current_z);
                }

                check_z.max(current_z - BISECT_MAX)
            }

            TestZ::Delta(delta) => current_z + delta,
        }
    }

    pub fn update_bounds(&mut self, current_z: f64) -> String {
        let mut next_pos = bisect_left(&self.past_positions, current_z);

        let prev_pos = next_pos.checked_sub(1);

        if self
            .past_positions
            .get(next_pos)
            .is_some_and(|&known| known.to_bits() == current_z.to_bits())
        {
            next_pos += 1;
        }

        self.z_position = current_z;
        self.z_position_lower = prev_pos.and_then(|index| self.past_positions.get(index).copied());
        self.z_position_upper = self.past_positions.get(next_pos).copied();

        let lower = self
            .z_position_lower
            .map_or_else(|| "??????".to_owned(), |value| format!("{value:.3}"));
        let upper = self
            .z_position_upper
            .map_or_else(|| "??????".to_owned(), |value| format!("{value:.3}"));

        format!("Z position: {lower} --> {current_z:.3} <-- {upper}")
    }

    pub fn into_finalizer(self) -> Finalizer {
        self.finalizer
    }

    pub fn status(&self) -> Value {
        json!({
            "is_active": true,
            "z_position": self.z_position,
            "z_position_lower": self.z_position_lower,
            "z_position_upper": self.z_position_upper
        })
    }
}

pub fn inactive_status() -> Value {
    json!({
        "is_active": false,
        "z_position": null,
        "z_position_lower": null,
        "z_position_upper": null
    })
}

fn bisect_left(values: &[f64], target: f64) -> usize {
    values.partition_point(|&value| value < target)
}
