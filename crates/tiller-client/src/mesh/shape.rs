use tiller_protocol::objects::{BED_MESH, BedMesh, BedMeshSettings};

use super::{heights::deviation, real};
use crate::{Session, format};

const COARSEST_STEP_OF_A_PROBE: f64 = 0.01;

pub type Probed = [usize; 2];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BedShape {
    pub name: String,
    pub is_old: bool,
    pub(super) across: Vec<f64>,
    pub(super) along: Vec<f64>,
    pub(super) heights: Vec<Vec<Option<f64>>>,
    pub(super) middle: f64,
    pub(super) bed: [[f64; 2]; 2],
    pub(super) is_round: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Neighbour {
    Left,
    Right,
    Front,
    Back,
    First,
    Last,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointReading {
    pub place: String,
    pub height: String,
    pub raw: String,
}

impl BedShape {
    pub const TITLE: &str = "Shape";

    pub fn of(session: &Session) -> Option<Self> {
        let known = session.known();
        let mesh = known.printer.bed_mesh();
        let settings = known.printer.status().setting(BED_MESH).unwrap_or_default();

        Some(Self {
            is_old: known.old_since.is_some(),
            ..Self::read(mesh, &settings)?
        })
    }

    pub fn read(mesh: &BedMesh, settings: &BedMeshSettings) -> Option<Self> {
        let rows = &mesh.probed_matrix;
        let columns = rows.iter().map(Vec::len).max().filter(|count| *count > 0)?;
        let is_round = settings.mesh_radius.is_some();

        let coordinates = |axis: usize, count: usize| -> Vec<f64> {
            let (from, to) = (mesh.mesh_min[axis], mesh.mesh_max[axis]);
            let steps = real(count.saturating_sub(1).max(1));

            (0..count)
                .map(|index| (to - from).mul_add(real(index) / steps, from))
                .collect()
        };
        let across = coordinates(0, columns);
        let along = coordinates(1, rows.len());
        let circle = Circle::inside(mesh, columns);

        let raw: Vec<Vec<Option<f64>>> = along
            .iter()
            .zip(rows)
            .map(|(y, row)| {
                across
                    .iter()
                    .enumerate()
                    .map(|(column, x)| {
                        row.get(column)
                            .copied()
                            .filter(|height| height.is_finite())
                            .filter(|_| !is_round || circle.holds([*x, *y]))
                    })
                    .collect()
            })
            .collect();

        let middle = median(raw.iter().flatten().flatten().copied().collect())?;
        let heights = raw
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|height| height.map(|height| height - middle))
                    .collect()
            })
            .collect();

        Some(Self {
            name: mesh.profile_name.clone(),
            is_old: false,
            across,
            along,
            heights,
            middle,
            bed: bed_around(mesh, settings),
            is_round,
        })
    }

    pub fn columns(&self) -> usize {
        self.across.len()
    }

    pub fn rows(&self) -> usize {
        self.along.len()
    }

    pub fn height(&self, [column, row]: Probed) -> Option<f64> {
        *self.heights.get(row)?.get(column)?
    }

    pub fn is_empty(&self) -> bool {
        self.points().next().is_none()
    }

    pub fn points(&self) -> impl Iterator<Item = (Probed, f64)> + '_ {
        self.heights.iter().enumerate().flat_map(|(row, heights)| {
            heights
                .iter()
                .enumerate()
                .filter_map(move |(column, height)| Some(([column, row], (*height)?)))
        })
    }

    pub fn lowest(&self) -> Option<(Probed, f64)> {
        self.points().min_by(|one, other| one.1.total_cmp(&other.1))
    }

    pub fn highest(&self) -> Option<(Probed, f64)> {
        self.points().max_by(|one, other| one.1.total_cmp(&other.1))
    }

    pub fn reading(&self, point: Probed) -> Option<PointReading> {
        let height = self.height(point)?;
        let [x, y] = self.place(point);

        Some(PointReading {
            place: format!("x {}, y {}", shown(x), shown(y)),
            height: deviation(height),
            raw: format!("{} for Klipper", format::offset(height + self.middle)),
        })
    }

    pub fn stepped(&self, from: Option<Probed>, stride: Neighbour) -> Option<Probed> {
        let Some([column, row]) = from.filter(|point| self.height(*point).is_some()) else {
            return self.lowest().map(|(point, _)| point);
        };

        let along_the_row = |columns: &mut dyn Iterator<Item = usize>| {
            columns
                .map(|column| [column, row])
                .find(|point| self.height(*point).is_some())
        };
        let along_the_column = |rows: &mut dyn Iterator<Item = usize>| {
            rows.map(|row| [column, row])
                .find(|point| self.height(*point).is_some())
        };

        let next = match stride {
            Neighbour::Left => along_the_row(&mut (0..column).rev()),
            Neighbour::Right => along_the_row(&mut (column + 1..self.columns())),
            Neighbour::First => along_the_row(&mut (0..self.columns())),
            Neighbour::Last => along_the_row(&mut (0..self.columns()).rev()),
            Neighbour::Front => along_the_column(&mut (0..row).rev()),
            Neighbour::Back => along_the_column(&mut (row + 1..self.rows())),
        };

        next.or(from)
    }

    pub(super) fn place(&self, [column, row]: Probed) -> [f64; 2] {
        [self.across[column], self.along[row]]
    }

    pub(super) fn whereabouts(&self, point: Probed) -> &'static str {
        const NAMES: [[&str; 3]; 3] = [
            ["front left corner", "front", "front right corner"],
            ["left side", "middle", "right side"],
            ["back left corner", "back", "back right corner"],
        ];

        let place = self.place(point);
        let [column, row] = std::array::from_fn(|axis| {
            let [from, to] = self.bed[axis];

            match (place[axis] - from) / (to - from) {
                share if share < 1.0 / 3.0 => 0,
                share if share > 2.0 / 3.0 => 2,
                _ => 1,
            }
        });

        NAMES[row][column]
    }
}

impl PointReading {
    pub fn in_words(&self) -> String {
        format!("{}: {}, {}", self.place, self.height, self.raw)
    }
}

struct Circle {
    centre: [f64; 2],
    radius: f64,
}

impl Circle {
    fn inside(mesh: &BedMesh, columns: usize) -> Self {
        let centre =
            std::array::from_fn(|axis| f64::midpoint(mesh.mesh_min[axis], mesh.mesh_max[axis]));
        let lost_to_rounding = COARSEST_STEP_OF_A_PROBE * real(columns);

        Self {
            centre,
            radius: (mesh.mesh_max[0] - mesh.mesh_min[0]) / 2.0 + lost_to_rounding,
        }
    }

    fn holds(&self, [x, y]: [f64; 2]) -> bool {
        (x - self.centre[0]).hypot(y - self.centre[1]) <= self.radius
    }
}

fn bed_around(mesh: &BedMesh, settings: &BedMeshSettings) -> [[f64; 2]; 2] {
    let configured = settings.area();

    std::array::from_fn(|axis| {
        let (from, to) = (mesh.mesh_min[axis], mesh.mesh_max[axis]);

        configured.map_or([from, to], |[minimum, maximum]| {
            [from.min(minimum[axis]), to.max(maximum[axis])]
        })
    })
}

fn median(mut heights: Vec<f64>) -> Option<f64> {
    heights.sort_by(f64::total_cmp);

    let upper = *heights.get(heights.len() / 2)?;
    let lower = *heights.get((heights.len() - 1) / 2)?;

    Some(f64::midpoint(lower, upper))
}

pub(super) fn shown(millimetres: f64) -> String {
    let whole = format::fixed(millimetres, 0);
    let is_whole = (millimetres - millimetres.round()).abs() < 0.05;

    if is_whole {
        whole
    } else {
        format::fixed(millimetres, 1)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use serde_json::json;

    use super::{
        super::{DrawnMap, DrawnSurface, FlatMap, Flatness, SurfaceView},
        *,
    };

    pub fn rectangular(points: &[&[f64]]) -> BedShape {
        let mesh = BedMesh {
            profile_name: "default".to_owned(),
            mesh_min: [15.0, 15.0],
            mesh_max: [215.0, 215.0],
            probed_matrix: points.iter().map(|row| row.to_vec()).collect(),
            ..BedMesh::default()
        };

        BedShape::read(&mesh, &BedMeshSettings::default()).unwrap()
    }

    pub fn with_a_low_front_left() -> BedShape {
        rectangular(&[
            &[-0.21, -0.08, 0.0, 0.01],
            &[-0.07, 0.0, 0.0, 0.02],
            &[0.0, 0.01, 0.0, 0.0],
            &[0.01, 0.0, -0.01, 0.03],
        ])
    }

    pub fn round() -> BedShape {
        let mesh = BedMesh {
            mesh_min: [-80.0, -80.0],
            mesh_max: [80.0, 80.0],
            probed_matrix: vec![vec![0.5; 5]; 5],
            ..BedMesh::default()
        };
        let settings = serde_json::from_value(json!({"mesh_radius": 80.0})).unwrap();

        BedShape::read(&mesh, &settings).unwrap()
    }

    #[test]
    fn heights_are_told_from_the_middle_one_of_the_bed() {
        let shape = rectangular(&[&[0.3, 0.31, 0.3], &[0.3, 0.3, 0.32], &[0.1, 0.3, 0.29]]);

        let (point, height) = shape.lowest().unwrap();
        let reading = shape.reading(point).unwrap();

        assert_eq!(point, [0, 2]);
        assert!((height + 0.2).abs() < 1e-9);
        assert_eq!(reading.place, "x 15, y 215");
        assert_eq!(reading.height, "0.20 mm low");
        assert_eq!(reading.raw, "+0.100 mm for Klipper");
    }

    #[test]
    fn a_round_bed_has_no_points_in_its_corners() {
        let shape = round();

        assert_eq!(shape.height([0, 0]), None);
        assert_eq!(shape.height([1, 0]), None);
        assert_eq!(shape.height([4, 4]), None);
        assert_eq!(shape.height([2, 0]), Some(0.0));
        assert_eq!(shape.height([0, 2]), Some(0.0));
        assert_eq!(shape.height([1, 1]), Some(0.0));
        assert_eq!(shape.points().count(), 13);
    }

    #[test]
    fn steps_leave_out_what_was_not_probed_and_stop_at_the_edge() {
        let shape = round();

        assert_eq!(shape.stepped(Some([2, 1]), Neighbour::Front), Some([2, 0]));
        assert_eq!(shape.stepped(Some([2, 0]), Neighbour::Left), Some([2, 0]));
        assert_eq!(shape.stepped(Some([2, 1]), Neighbour::First), Some([1, 1]));
        assert_eq!(shape.stepped(Some([2, 1]), Neighbour::Last), Some([3, 1]));
        assert_eq!(
            shape.stepped(Some([0, 0]), Neighbour::Back),
            shape.stepped(None, Neighbour::Left)
        );
    }

    #[test]
    fn the_first_step_goes_to_the_lowest_point() {
        let shape = with_a_low_front_left();

        assert_eq!(shape.stepped(None, Neighbour::Right), Some([0, 0]));
        assert_eq!(shape.stepped(Some([0, 0]), Neighbour::Right), Some([1, 0]));
        assert_eq!(shape.stepped(Some([1, 0]), Neighbour::Back), Some([1, 1]));
    }

    #[test]
    fn a_mesh_around_one_part_is_placed_on_the_whole_bed() {
        let mesh = BedMesh {
            mesh_min: [150.0, 20.0],
            mesh_max: [210.0, 70.0],
            probed_matrix: vec![vec![0.0, 0.0, 0.0], vec![0.0, 0.0, -0.1], vec![0.0; 3]],
            ..BedMesh::default()
        };
        let settings = serde_json::from_value(json!({
            "mesh_min": [10.0, 10.0],
            "mesh_max": [220.0, 220.0],
            "probe_count": [5, 5]
        }))
        .unwrap();

        let shape = BedShape::read(&mesh, &settings).unwrap();

        assert_eq!(shape.whereabouts([2, 1]), "front right corner");
        assert_eq!(shape.whereabouts([0, 0]), "front");
    }

    #[test]
    fn rows_of_different_lengths_and_no_rows_are_read_as_far_as_they_go() {
        let torn = rectangular(&[&[0.1, 0.1], &[0.1]]);
        let nothing = BedMesh {
            probed_matrix: vec![vec![]],
            ..BedMesh::default()
        };

        assert_eq!(torn.height([1, 1]), None);
        assert_eq!(torn.points().count(), 3);
        assert_eq!(BedShape::read(&nothing, &BedMeshSettings::default()), None);
    }

    #[test]
    fn a_shape_without_points_draws_nothing() {
        let nothing = BedShape::default();

        let map = FlatMap {
            width: 300.0,
            tallest: 300.0,
        };

        assert_eq!(
            nothing.surface(SurfaceView::default(), 300.0, 300.0),
            DrawnSurface::default()
        );
        assert_eq!(map.draw(&nothing), DrawnMap::default());
        assert_eq!(Flatness::of(&nothing), None);
        assert_eq!(nothing.stepped(None, Neighbour::Left), None);
    }
}
