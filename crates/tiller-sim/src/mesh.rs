use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use crate::{heater::rounded, refusal::Refusal, toolhead::AXIS_MAXIMUM};

pub const PROBES_PER_AXIS: u32 = 5;
pub const FEWEST_PROBES: u32 = 3;
pub const MESH_MINIMUM: [f64; 2] = [15.0, 15.0];
pub const MESH_MAXIMUM: [f64; 2] = [220.0, 220.0];
pub const POINTS_BETWEEN_PROBES: u32 = 2;
pub const ADAPTIVE_MARGIN: f64 = 0.0;
pub const DEFAULT_PROFILE: &str = "default";

const MOST_PROBES_BESIDE_THE_FEWEST: u32 = 6;
const FEWEST_BICUBIC_PROBES: u32 = 4;
const CLOSEST_PROBES: f64 = 1.0;
const BICUBIC_TENSION: f64 = 0.2;

type Matrix = Vec<Vec<f64>>;

pub type Profiles = BTreeMap<String, Surface>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dent {
    pub at: [f64; 2],
    pub depth: f64,
}

impl Dent {
    const REACH: f64 = 90.0;

    fn depth_at(self, [x, y]: [f64; 2]) -> f64 {
        let distance = (x - self.at[0]).hypot(y - self.at[1]);

        self.depth * (1.0 - distance / Self::REACH).max(0.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub minimum: [f64; 2],
    pub maximum: [f64; 2],
    pub count: [u32; 2],
}

impl Area {
    pub const CONFIGURED: Self = Self {
        minimum: MESH_MINIMUM,
        maximum: MESH_MAXIMUM,
        count: [PROBES_PER_AXIS; 2],
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    minimum: [f64; 2],
    step: [f64; 2],
    count: [u32; 2],
}

impl Grid {
    pub fn over(area: Area) -> Result<Self, Refusal> {
        let Area {
            minimum,
            maximum,
            count,
        } = area;

        if is_too_uneven(count) {
            return Err(Refusal::UnevenProbeCounts { count });
        }

        let step: [f64; 2] = std::array::from_fn(|axis| {
            let exact = (maximum[axis] - minimum[axis]) / f64::from(count[axis] - 1);

            (exact * 100.0).floor() / 100.0
        });

        if step.iter().any(|step| *step < CLOSEST_PROBES) {
            return Err(Refusal::MeshTooSmall);
        }

        Ok(Self {
            minimum,
            step,
            count,
        })
    }

    pub fn path(self) -> impl DoubleEndedIterator<Item = [f64; 2]> {
        let [across, along] = self.count;

        (0..along).flat_map(move |row| {
            (0..across).map(move |step| {
                let column = if row.is_multiple_of(2) {
                    step
                } else {
                    across - 1 - step
                };

                [self.coordinate(0, column), self.coordinate(1, row)]
            })
        })
    }

    fn coordinate(self, axis: usize, probe: u32) -> f64 {
        self.step[axis].mul_add(f64::from(probe), self.minimum[axis])
    }

    fn maximum(self) -> [f64; 2] {
        std::array::from_fn(|axis| self.coordinate(axis, self.count[axis] - 1))
    }

    fn algorithm(self) -> &'static str {
        if self
            .count
            .iter()
            .any(|count| *count < FEWEST_BICUBIC_PROBES)
        {
            "lagrange"
        } else {
            "bicubic"
        }
    }

    fn parameters(self) -> Map<String, Value> {
        let [max_x, max_y] = self.maximum();

        [
            ("min_x", json!(self.minimum[0])),
            ("max_x", json!(max_x)),
            ("min_y", json!(self.minimum[1])),
            ("max_y", json!(max_y)),
            ("x_count", json!(self.count[0])),
            ("y_count", json!(self.count[1])),
            ("mesh_x_pps", json!(POINTS_BETWEEN_PROBES)),
            ("mesh_y_pps", json!(POINTS_BETWEEN_PROBES)),
            ("algo", json!(self.algorithm())),
            ("tension", json!(BICUBIC_TENSION)),
        ]
        .map(|(name, value)| (name.to_owned(), value))
        .into_iter()
        .collect()
    }
}

fn is_too_uneven([across, along]: [u32; 2]) -> bool {
    across.max(along) > MOST_PROBES_BESIDE_THE_FEWEST && across.min(along) < FEWEST_BICUBIC_PROBES
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adaptation {
    pub area: Area,
    pub ratio: [f64; 2],
}

impl Adaptation {
    pub fn around(outline: &[[f64; 2]], margin: f64, usual_count: [u32; 2]) -> Option<Self> {
        let first = *outline.first()?;
        let (lowest, highest) = outline
            .iter()
            .fold((first, first), |(lowest, highest), point| {
                (
                    std::array::from_fn(|axis| f64::min(lowest[axis], point[axis])),
                    std::array::from_fn(|axis| f64::max(highest[axis], point[axis])),
                )
            });

        let minimum: [f64; 2] =
            std::array::from_fn(|axis| (lowest[axis] - margin).max(MESH_MINIMUM[axis]));
        let maximum: [f64; 2] =
            std::array::from_fn(|axis| (highest[axis] + margin).min(MESH_MAXIMUM[axis]));

        let ratio: [f64; 2] = std::array::from_fn(|axis| {
            (maximum[axis] - minimum[axis]) / (MESH_MAXIMUM[axis] - MESH_MINIMUM[axis])
        });
        let wanted: [u32; 2] = std::array::from_fn(|axis| {
            let usual = usual_count[axis];

            (0..usual)
                .find(|count| f64::from(*count) >= f64::from(usual) * ratio[axis])
                .unwrap_or(usual)
        });
        let fewest = if is_too_uneven(wanted) {
            FEWEST_BICUBIC_PROBES
        } else {
            FEWEST_PROBES
        };

        Some(Self {
            area: Area {
                minimum,
                maximum,
                count: wanted.map(|count| count.max(fewest)),
            },
            ratio,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    grid: Grid,
    points: Matrix,
}

impl Surface {
    fn probed(grid: Grid, height_at: impl Fn([f64; 2]) -> f64) -> Self {
        let points = (0..grid.count[1])
            .map(|row| {
                (0..grid.count[0])
                    .map(|column| height_at([grid.coordinate(0, column), grid.coordinate(1, row)]))
                    .collect()
            })
            .collect();

        Self { grid, points }
    }

    pub fn options(&self) -> Value {
        let mut options = self.grid.parameters();

        options.insert("version".to_owned(), json!(1));
        options.insert("points".to_owned(), json!(self.points));

        Value::Object(options)
    }

    pub fn written_options(&self) -> Value {
        let rows: Vec<String> = self
            .points
            .iter()
            .map(|row| {
                let heights: Vec<String> =
                    row.iter().map(|height| format!("{height:.6}")).collect();

                format!("\n  {}", heights.join(", "))
            })
            .collect();
        let mut options: Map<String, Value> = self
            .grid
            .parameters()
            .into_iter()
            .map(|(option, value)| {
                let text = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned);

                (option, Value::String(text))
            })
            .collect();

        options.insert("version".to_owned(), json!("1"));
        options.insert("points".to_owned(), json!(rows.concat()));

        Value::Object(options)
    }
}

#[derive(Clone, Debug)]
pub struct BedMesh {
    active: Option<(String, Surface)>,
    profiles: Profiles,
    calibrations: u32,
    dent: Option<Dent>,
}

impl BedMesh {
    pub fn new(saved: &Profiles, dent: Option<Dent>) -> Self {
        Self {
            active: saved
                .get(DEFAULT_PROFILE)
                .map(|surface| (DEFAULT_PROFILE.to_owned(), surface.clone())),
            profiles: saved.clone(),
            calibrations: 0,
            dent,
        }
    }

    pub fn dent(&mut self, dent: Dent) {
        self.dent = Some(dent);
    }

    pub fn profiles(&self) -> &Profiles {
        &self.profiles
    }

    pub fn clear(&mut self) {
        self.active = None;
    }

    pub fn begin_calibration(&mut self) {
        self.clear();
        self.calibrations += 1;
    }

    pub fn height_at(&self, at: [f64; 2]) -> f64 {
        let dent = self.dent.map_or(0.0, |dent| dent.depth_at(at));

        rounded(bed_height(at, self.calibrations) - dent, 6)
    }

    pub fn finish_calibration(&mut self, grid: Grid, profile: Option<&str>) {
        let name = profile.map_or_else(
            || format!("adaptive-{:X}", self.calibrations),
            str::to_owned,
        );

        self.active = Some((name, Surface::probed(grid, |at| self.height_at(at))));
    }

    pub fn finish_manual_calibration(
        &mut self,
        grid: Grid,
        heights: &[f64],
        profile: Option<&str>,
    ) {
        let name = profile.map_or_else(
            || format!("adaptive-{:X}", self.calibrations),
            str::to_owned,
        );
        let [across, along] = grid.count.map(|count| count as usize);

        let mut points = vec![vec![0.0; across]; along];
        let mut results = heights.iter().copied();

        for (row, line) in points.iter_mut().enumerate() {
            for step in 0..across {
                let column = if row.is_multiple_of(2) {
                    step
                } else {
                    across - 1 - step
                };

                if let Some(height) = results.next() {
                    line[column] = rounded(height, 6);
                }
            }
        }

        self.active = Some((name, Surface { grid, points }));
    }

    pub fn save(&mut self, profile: &str) -> bool {
        let Some((name, surface)) = &mut self.active else {
            return false;
        };

        profile.clone_into(name);
        self.profiles.insert(profile.to_owned(), surface.clone());
        true
    }

    pub fn load(&mut self, profile: &str) -> bool {
        let Some(surface) = self.profiles.get(profile) else {
            return false;
        };

        self.active = Some((profile.to_owned(), surface.clone()));
        true
    }

    pub fn remove(&mut self, profile: &str) -> bool {
        self.profiles.remove(profile).is_some()
    }

    pub fn status(&self) -> Value {
        let profiles: Map<String, Value> = self
            .profiles
            .iter()
            .map(|(name, surface)| {
                let profile = json!({
                    "points": surface.points,
                    "mesh_params": surface.grid.parameters()
                });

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
            |(name, surface)| {
                json!({
                    "profile_name": name,
                    "mesh_min": surface.grid.minimum,
                    "mesh_max": surface.grid.maximum(),
                    "probed_matrix": surface.points,
                    "mesh_matrix": interpolate(&surface.points),
                    "profiles": profiles
                })
            },
        )
    }
}

pub fn factory_profiles() -> Profiles {
    Grid::over(Area::CONFIGURED)
        .into_iter()
        .map(|grid| {
            (
                DEFAULT_PROFILE.to_owned(),
                Surface::probed(grid, |at| bed_height(at, 0)),
            )
        })
        .collect()
}

fn bed_height([x, y]: [f64; 2], calibration: u32) -> f64 {
    let across = x / AXIS_MAXIMUM[0] - 0.5;
    let along = y / AXIS_MAXIMUM[1] - 0.5;

    let bowl = 0.35 * (across * across + along * along);
    let tilt = 0.09 * across - 0.05 * along;
    let ripple = 0.01 * (across * 9.0 + along * 7.0 + f64::from(calibration)).sin();

    rounded(bowl + tilt + ripple - 0.06, 6)
}

fn interpolate(points: &Matrix) -> Matrix {
    let columns: Matrix = points.iter().map(|row| stretch(row)).collect();

    (0..stretched(columns.len()))
        .map(|row| {
            let (before, share) = nearest_probe(row);
            let after = (before + 1).min(columns.len() - 1);

            columns[before]
                .iter()
                .zip(&columns[after])
                .map(|(low, high)| rounded((high - low).mul_add(share, *low), 6))
                .collect()
        })
        .collect()
}

fn stretch(row: &[f64]) -> Vec<f64> {
    (0..stretched(row.len()))
        .map(|column| {
            let (before, share) = nearest_probe(column);
            let after = (before + 1).min(row.len() - 1);

            (row[after] - row[before]).mul_add(share, row[before])
        })
        .collect()
}

fn stretched(probes: usize) -> usize {
    (probes - 1) * (POINTS_BETWEEN_PROBES as usize + 1) + 1
}

#[allow(clippy::cast_precision_loss)]
fn nearest_probe(point: usize) -> (usize, f64) {
    let step = POINTS_BETWEEN_PROBES as usize + 1;

    (point / step, (point % step) as f64 / step as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mesh_passes_through_every_probed_point() {
        let mesh = BedMesh::new(&factory_profiles(), None);

        let status = mesh.status();
        let fine = &status["mesh_matrix"];
        let probed = &status["probed_matrix"];

        assert_eq!(fine.as_array().unwrap().len(), 13);
        assert_eq!(fine[0].as_array().unwrap().len(), 13);
        assert_eq!(fine[12][6], probed[4][2]);
        assert_eq!(fine[3][9], probed[1][3]);
    }

    #[test]
    fn an_adapted_mesh_covers_the_objects_with_no_more_points_than_configured() {
        let outline = [[100.0, 90.0], [150.0, 190.0]];

        let Adaptation { area, .. } =
            Adaptation::around(&outline, 5.0, [PROBES_PER_AXIS; 2]).unwrap();
        let grid = Grid::over(area).unwrap();

        assert_eq!(area.minimum, [95.0, 85.0]);
        assert_eq!(area.maximum, [155.0, 195.0]);
        assert_eq!(area.count, [3, 3]);
        assert_eq!(grid.path().count(), 9);
        assert_eq!(grid.maximum(), [155.0, 195.0]);
    }

    #[test]
    fn an_adapted_mesh_never_leaves_the_configured_one() {
        let outline = [[0.0, 0.0], [235.0, 235.0]];

        let adaptation = Adaptation::around(&outline, 20.0, [PROBES_PER_AXIS; 2]).unwrap();

        assert_eq!(adaptation.area, Area::CONFIGURED);
    }

    #[test]
    fn a_narrow_adapted_mesh_keeps_enough_points_for_a_long_one() {
        let outline = [[100.0, 20.0], [110.0, 215.0]];

        let adaptation = Adaptation::around(&outline, 0.0, [9, 9]).unwrap();

        assert_eq!(adaptation.area.count, [4, 9]);
        assert!(Grid::over(adaptation.area).is_ok());
    }
}
