use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::{heater::rounded, toolhead::AXIS_MAXIMUM};

pub const PROBES_PER_AXIS: usize = 5;
pub const PROBE_COUNT: usize = PROBES_PER_AXIS * PROBES_PER_AXIS;
pub const MESH_MINIMUM: [f64; 2] = [15.0, 15.0];
pub const MESH_MAXIMUM: [f64; 2] = [220.0, 220.0];
pub const POINTS_BETWEEN_PROBES: usize = 2;
pub const DEFAULT_PROFILE: &str = "default";

const MESH_POINTS_PER_AXIS: usize = (PROBES_PER_AXIS - 1) * (POINTS_BETWEEN_PROBES + 1) + 1;

type Matrix = Vec<Vec<f64>>;

#[derive(Clone, Debug)]
pub struct BedMesh {
    active: Option<(String, Matrix)>,
    profiles: BTreeMap<String, Matrix>,
    calibrations: u32,
}

impl BedMesh {
    pub fn clear(&mut self) {
        self.active = None;
    }

    pub fn begin_calibration(&mut self) {
        self.clear();
        self.calibrations += 1;
    }

    pub fn probe_point(index: usize) -> [f64; 2] {
        let row = index / PROBES_PER_AXIS;
        let along = index % PROBES_PER_AXIS;

        let column = if row.is_multiple_of(2) {
            along
        } else {
            PROBES_PER_AXIS - 1 - along
        };

        [coordinate(0, column), coordinate(1, row)]
    }

    pub fn height_at(&self, [x, y]: [f64; 2]) -> f64 {
        bed_height(x, y, self.calibrations)
    }

    pub fn finish_calibration(&mut self, profile: &str) {
        self.active = Some((profile.to_owned(), probe_bed(self.calibrations)));
    }

    pub fn save(&mut self, profile: &str) -> bool {
        let Some((name, points)) = &mut self.active else {
            return false;
        };

        profile.clone_into(name);
        self.profiles.insert(profile.to_owned(), points.clone());
        true
    }

    pub fn load(&mut self, profile: &str) -> bool {
        let Some(points) = self.profiles.get(profile) else {
            return false;
        };

        self.active = Some((profile.to_owned(), points.clone()));
        true
    }

    pub fn remove(&mut self, profile: &str) -> bool {
        self.profiles.remove(profile).is_some()
    }

    pub fn options_to_save(&self, profile: &str) -> Option<Value> {
        let points = self.profiles.get(profile)?;
        let rows: Vec<String> = points
            .iter()
            .map(|row| {
                let heights: Vec<String> =
                    row.iter().map(|height| format!("{height:.6}")).collect();

                format!("\n  {}", heights.join(", "))
            })
            .collect();
        let mut options = Map::from_iter([
            ("version".to_owned(), json!("1")),
            ("points".to_owned(), json!(rows.concat())),
        ]);

        for (option, value) in mesh_parameters() {
            let text = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);

            options.insert(option, Value::String(text));
        }

        Some(Value::Object(options))
    }

    pub fn status(&self) -> Value {
        let profiles: Map<String, Value> = self
            .profiles
            .iter()
            .map(|(name, points)| {
                let profile = json!({"points": points, "mesh_params": mesh_parameters()});

                (name.clone(), profile)
            })
            .collect();

        self.active.as_ref().map_or_else(
            || {
                json!({
                    "profile_name": "",
                    "mesh_min": [0.0, 0.0],
                    "mesh_max": [0.0, 0.0],
                    "probed_matrix": [[]],
                    "mesh_matrix": [[]],
                    "profiles": profiles
                })
            },
            |(name, points)| {
                json!({
                    "profile_name": name,
                    "mesh_min": MESH_MINIMUM,
                    "mesh_max": MESH_MAXIMUM,
                    "probed_matrix": points,
                    "mesh_matrix": interpolate(points),
                    "profiles": profiles
                })
            },
        )
    }
}

impl Default for BedMesh {
    fn default() -> Self {
        let points = probe_bed(0);

        Self {
            active: Some((DEFAULT_PROFILE.to_owned(), points.clone())),
            profiles: BTreeMap::from([(DEFAULT_PROFILE.to_owned(), points)]),
            calibrations: 0,
        }
    }
}

fn probe_bed(calibration: u32) -> Matrix {
    (0..PROBES_PER_AXIS)
        .map(|row| {
            (0..PROBES_PER_AXIS)
                .map(|column| bed_height(coordinate(0, column), coordinate(1, row), calibration))
                .collect()
        })
        .collect()
}

fn bed_height(x: f64, y: f64, calibration: u32) -> f64 {
    let across = x / AXIS_MAXIMUM[0] - 0.5;
    let along = y / AXIS_MAXIMUM[1] - 0.5;

    let bowl = 0.35 * (across * across + along * along);
    let tilt = 0.09 * across - 0.05 * along;
    let ripple = 0.01 * (across * 9.0 + along * 7.0 + f64::from(calibration)).sin();

    rounded(bowl + tilt + ripple - 0.06, 6)
}

fn mesh_parameters() -> Map<String, Value> {
    [
        ("min_x", json!(MESH_MINIMUM[0])),
        ("max_x", json!(MESH_MAXIMUM[0])),
        ("min_y", json!(MESH_MINIMUM[1])),
        ("max_y", json!(MESH_MAXIMUM[1])),
        ("x_count", json!(PROBES_PER_AXIS)),
        ("y_count", json!(PROBES_PER_AXIS)),
        ("mesh_x_pps", json!(POINTS_BETWEEN_PROBES)),
        ("mesh_y_pps", json!(POINTS_BETWEEN_PROBES)),
        ("algo", json!("bicubic")),
        ("tension", json!(0.2)),
    ]
    .map(|(name, value)| (name.to_owned(), value))
    .into_iter()
    .collect()
}

fn interpolate(points: &Matrix) -> Matrix {
    let columns: Matrix = points.iter().map(|row| stretch(row)).collect();

    (0..MESH_POINTS_PER_AXIS)
        .map(|row| {
            let (before, share) = nearest_probe(row);
            let after = (before + 1).min(PROBES_PER_AXIS - 1);

            columns[before]
                .iter()
                .zip(&columns[after])
                .map(|(low, high)| rounded((high - low).mul_add(share, *low), 6))
                .collect()
        })
        .collect()
}

fn stretch(row: &[f64]) -> Vec<f64> {
    (0..MESH_POINTS_PER_AXIS)
        .map(|column| {
            let (before, share) = nearest_probe(column);
            let after = (before + 1).min(PROBES_PER_AXIS - 1);

            (row[after] - row[before]).mul_add(share, row[before])
        })
        .collect()
}

#[allow(clippy::cast_precision_loss)]
fn nearest_probe(point: usize) -> (usize, f64) {
    let step = POINTS_BETWEEN_PROBES + 1;

    (point / step, (point % step) as f64 / step as f64)
}

#[allow(clippy::cast_precision_loss)]
fn coordinate(axis: usize, probe: usize) -> f64 {
    let share = probe as f64 / (PROBES_PER_AXIS - 1) as f64;

    (MESH_MAXIMUM[axis] - MESH_MINIMUM[axis]).mul_add(share, MESH_MINIMUM[axis])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mesh_passes_through_every_probed_point() {
        let mesh = BedMesh::default();

        let status = mesh.status();
        let fine = &status["mesh_matrix"];
        let probed = &status["probed_matrix"];

        assert_eq!(fine.as_array().unwrap().len(), 13);
        assert_eq!(fine[0].as_array().unwrap().len(), 13);
        assert_eq!(fine[12][6], probed[4][2]);
        assert_eq!(fine[3][9], probed[1][3]);
    }
}
