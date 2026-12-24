use super::{BedShape, HeightScale, Nudge, Probed, Turn, heights::deviation, real};
use crate::Stroke;

const MOST_PATCHES_ACROSS: usize = 24;
const MOST_LINES_ACROSS: usize = 32;
const MOST_CELLS_WITH_LINES: usize = 16;
const FINEST_SPLIT: usize = 6;
const MARGIN: f64 = 30.0;
const GAP_ABOVE_THE_FLOOR: f64 = 0.06;
const OVERLAP: f64 = 0.7;
const REACH_OF_THE_POINTER: f64 = 28.0;
const FROM_THE_POINT_TO_ITS_NAME: f64 = 20.0;
const HALF_A_NAME: f64 = 52.0;
const NAMES_KEEP_APART: f64 = 20.0;
const BEYOND_THE_EDGE: f64 = 16.0;
const SIDES_OF_A_CIRCLE: u32 = 48;

type Corner = [f64; 2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceView {
    pub turn: Turn,
    pub exaggeration: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnSurface {
    pub floor: Stroke,
    pub posts: Vec<Stroke>,
    pub pieces: Vec<Piece>,
    pub sides: Vec<SideName>,
    pub extremes: Vec<Extreme>,
    points: Vec<(Probed, Corner)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Patch { corners: Vec<Corner>, shade: usize },
    Line { from: Corner, to: Corner },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SideName {
    pub at: Corner,
    pub name: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Extreme {
    pub at: Corner,
    pub name_at: Corner,
    pub name: String,
    pub is_low: bool,
}

impl Default for SurfaceView {
    fn default() -> Self {
        Self {
            turn: Turn::FIRST,
            exaggeration: Self::USUAL,
        }
    }
}

impl SurfaceView {
    pub const EXAGGERATED: &str = "Heights drawn larger";
    pub const EXAGGERATIONS: [&str; 3] = ["50×", "100×", "200×"];
    const TIMES: [f64; 3] = [50.0, 100.0, 200.0];
    const USUAL: usize = 1;

    #[must_use]
    pub fn nudged(self, nudge: Nudge) -> Self {
        Self {
            turn: self.turn.nudged(nudge),
            ..self
        }
    }

    #[must_use]
    pub fn dragged(self, by: [f64; 2]) -> Self {
        Self {
            turn: self.turn.dragged(by),
            ..self
        }
    }

    #[must_use]
    pub fn turned_back(self) -> Self {
        Self {
            turn: Turn::FIRST,
            ..self
        }
    }

    #[must_use]
    pub fn exaggerated(self, exaggeration: usize) -> Self {
        Self {
            exaggeration: exaggeration.min(Self::TIMES.len() - 1),
            ..self
        }
    }

    fn times(self) -> f64 {
        Self::TIMES[self.exaggeration.min(Self::TIMES.len() - 1)]
    }
}

impl BedShape {
    pub fn surface(&self, view: SurfaceView, width: f64, height: f64) -> DrawnSurface {
        let has_room = width > 2.0 * MARGIN && height > 2.0 * MARGIN;

        if !has_room || self.is_empty() {
            return DrawnSurface::default();
        }

        let scale = HeightScale::of(self);
        let stage = Stage::set(self, view, scale, [width, height]);

        let mut pieces: Vec<(f64, Piece)> = Lattice::over(self)
            .patches()
            .flat_map(|patch| patch.pieces(&stage, scale))
            .collect();

        pieces.sort_by(|one, other| other.0.total_cmp(&one.0));

        DrawnSurface {
            floor: stage.floor(),
            posts: stage.posts(self),
            pieces: pieces.into_iter().map(|(_, piece)| piece).collect(),
            sides: stage.sides(),
            extremes: stage.extremes(self),
            points: self
                .points()
                .map(|(point, height)| (point, stage.place(self.place(point), height)))
                .collect(),
        }
    }
}

impl DrawnSurface {
    pub fn point_under(&self, pointer: Corner) -> Option<Probed> {
        let away = |place: Corner| (place[0] - pointer[0]).hypot(place[1] - pointer[1]);

        self.points
            .iter()
            .map(|(point, place)| (*point, away(*place)))
            .filter(|(_, away)| *away <= REACH_OF_THE_POINTER)
            .min_by(|one, other| one.1.total_cmp(&other.1))
            .map(|(point, _)| point)
    }

    pub fn place_of(&self, point: Probed) -> Option<Corner> {
        self.points
            .iter()
            .find(|(known, _)| *known == point)
            .map(|(_, place)| *place)
    }
}

struct Stage {
    turn: Turn,
    times: f64,
    middle: Corner,
    half: Corner,
    is_round: bool,
    floor: f64,
    zoom: f64,
    room: [f64; 2],
    centre: Corner,
}

impl Stage {
    fn set(shape: &BedShape, view: SurfaceView, scale: HeightScale, room: [f64; 2]) -> Self {
        let ends = [&shape.across, &shape.along].map(|coordinates| {
            let first = coordinates.first().copied().unwrap_or_default();
            let last = coordinates.last().copied().unwrap_or_default();

            [first, last]
        });
        let middle = ends.map(|[first, last]| f64::midpoint(first, last));
        let half = ends.map(|[first, last]| (last - first) / 2.0);

        let radius = if shape.is_round {
            half[0].max(half[1])
        } else {
            half[0].hypot(half[1])
        }
        .max(1.0);
        let tallest = scale.limit * view.times();
        let gap = radius * GAP_ABOVE_THE_FLOOR;

        let floor = -(tallest + gap);

        let [width, height] = room;
        let tall = view.turn.stretch(radius, tallest + gap / 2.0);

        let zoom = f64::min(
            (width / 2.0 - MARGIN) / radius,
            (height / 2.0 - MARGIN) / tall,
        );
        let [_, below, _] = view.turn.seen([0.0, 0.0, -gap / 2.0]);

        Self {
            turn: view.turn,
            times: view.times(),
            middle,
            half,
            is_round: shape.is_round,
            floor,
            zoom,
            room,
            centre: [width / 2.0, below.mul_add(-zoom, height / 2.0)],
        }
    }

    fn put(&self, spot: [f64; 3]) -> Corner {
        let [right, down, _] = self.turn.seen(spot);

        [
            rounded(right.mul_add(self.zoom, self.centre[0])),
            rounded(down.mul_add(self.zoom, self.centre[1])),
        ]
    }

    fn place(&self, [x, y]: Corner, height: f64) -> Corner {
        self.put([x - self.middle[0], y - self.middle[1], height * self.times])
    }

    fn away(&self, [x, y]: Corner) -> f64 {
        self.turn
            .seen([x - self.middle[0], y - self.middle[1], 0.0])[2]
    }

    fn on_the_floor(&self, [x, y]: Corner) -> Corner {
        self.put([x, y, self.floor])
    }

    fn floor(&self) -> Stroke {
        let [half_width, half_depth] = self.half;

        if self.is_round {
            return (0..=SIDES_OF_A_CIRCLE)
                .map(|side| {
                    let angle =
                        f64::from(side) / f64::from(SIDES_OF_A_CIRCLE) * std::f64::consts::TAU;

                    self.on_the_floor([half_width * angle.cos(), half_depth * angle.sin()])
                })
                .collect();
        }

        [
            [-1.0, -1.0],
            [1.0, -1.0],
            [1.0, 1.0],
            [-1.0, 1.0],
            [-1.0, -1.0],
        ]
        .map(|[x, y]| self.on_the_floor([x * half_width, y * half_depth]))
        .to_vec()
    }

    fn posts(&self, shape: &BedShape) -> Vec<Stroke> {
        let (last_column, last_row) = (shape.columns() - 1, shape.rows() - 1);

        let (column, row) = (last_column / 2, last_row / 2);

        let feet: [Probed; 4] = if self.is_round {
            [
                [column, 0],
                [column, last_row],
                [0, row],
                [last_column, row],
            ]
        } else {
            [
                [0, 0],
                [last_column, 0],
                [last_column, last_row],
                [0, last_row],
            ]
        };

        feet.into_iter()
            .filter_map(|foot| {
                let [x, y] = shape.place(foot);

                let top = self.place([x, y], shape.height(foot)?);
                let bottom = self.on_the_floor([x - self.middle[0], y - self.middle[1]]);

                Some(vec![top, bottom])
            })
            .collect()
    }

    fn sides(&self) -> Vec<SideName> {
        let middle = self.on_the_floor([0.0, 0.0]);

        [
            ("Front", [0.0, -1.0]),
            ("Right", [1.0, 0.0]),
            ("Back", [0.0, 1.0]),
            ("Left", [-1.0, 0.0]),
        ]
        .into_iter()
        .filter_map(|(name, [x, y])| {
            let edge = self.on_the_floor([x * self.half[0], y * self.half[1]]);
            let way = [edge[0] - middle[0], edge[1] - middle[1]];
            let length = way[0].hypot(way[1]);

            (length > BEYOND_THE_EDGE).then(|| SideName {
                at: std::array::from_fn(|axis| {
                    rounded(edge[axis] + way[axis] / length * BEYOND_THE_EDGE)
                }),
                name,
            })
        })
        .collect()
    }

    fn extremes(&self, shape: &BedShape) -> Vec<Extreme> {
        let within = |at: Corner| {
            [
                at[0].clamp(HALF_A_NAME, (self.room[0] - HALF_A_NAME).max(HALF_A_NAME)),
                at[1].clamp(
                    NAMES_KEEP_APART / 2.0,
                    self.room[1] - NAMES_KEEP_APART / 2.0,
                ),
            ]
        };
        let extreme = |found: Option<(Probed, f64)>, is_low: bool| {
            let (point, height) = found?;

            let at = self.place(shape.place(point), height);
            let way: f64 = if is_low { 1.0 } else { -1.0 };

            Some(Extreme {
                at,
                name_at: within([at[0], way.mul_add(FROM_THE_POINT_TO_ITS_NAME, at[1])]),
                name: deviation(height),
                is_low,
            })
        };

        let (Some(low), Some(high)) = (
            extreme(shape.lowest(), true),
            extreme(shape.highest(), false),
        ) else {
            return Vec::new();
        };

        if low.name == high.name {
            return Vec::new();
        }

        vec![apart(low, &high), high]
    }
}

fn apart(low: Extreme, high: &Extreme) -> Extreme {
    let is_beside = (low.name_at[0] - high.name_at[0]).abs() < 2.0 * HALF_A_NAME;
    let is_too_near = (low.name_at[1] - high.name_at[1]).abs() < NAMES_KEEP_APART;

    if is_beside && is_too_near {
        Extreme {
            name_at: [low.name_at[0], high.name_at[1] + NAMES_KEEP_APART],
            ..low
        }
    } else {
        low
    }
}

struct Lattice<'a> {
    shape: &'a BedShape,
    columns: Vec<Line>,
    rows: Vec<Line>,
}

#[derive(Clone, Copy)]
struct Line {
    at: f64,
    is_probed: bool,
}

struct Patch {
    corners: Vec<([f64; 2], f64)>,
    lines: Vec<[usize; 2]>,
}

impl<'a> Lattice<'a> {
    fn over(shape: &'a BedShape) -> Self {
        Self {
            shape,
            columns: lines(shape.columns()),
            rows: lines(shape.rows()),
        }
    }

    fn patches(&self) -> impl Iterator<Item = Patch> {
        self.rows.windows(2).flat_map(move |rows| {
            self.columns
                .windows(2)
                .filter_map(move |columns| self.patch([columns[0], columns[1]], [rows[0], rows[1]]))
        })
    }

    fn patch(&self, [left, right]: [Line; 2], [front, back]: [Line; 2]) -> Option<Patch> {
        let cell = [whole_part(left.at), whole_part(front.at)];
        let around = [(left, front), (right, front), (right, back), (left, back)];

        let found: Vec<(usize, ([f64; 2], f64))> = around
            .iter()
            .enumerate()
            .filter_map(|(index, (column, row))| {
                let height = self.height_from(cell, [column.at, row.at])?;
                let place = [
                    between(&self.shape.across, column.at),
                    between(&self.shape.along, row.at),
                ];

                Some((index, (place, height)))
            })
            .collect();

        if found.len() < 3 {
            return None;
        }

        let is_on_a_line = [
            front.is_probed,
            right.is_probed,
            back.is_probed,
            left.is_probed,
        ];
        let lines = (0..4)
            .filter(|edge| is_on_a_line[*edge])
            .filter_map(|edge| {
                let corner = |index: usize| found.iter().position(|(known, _)| *known == index);

                Some([corner(edge)?, corner((edge + 1) % 4)?])
            })
            .collect();

        Some(Patch {
            corners: found.into_iter().map(|(_, corner)| corner).collect(),
            lines,
        })
    }

    fn height_from(&self, cell: Probed, at: [f64; 2]) -> Option<f64> {
        let counts = [self.shape.columns(), self.shape.rows()];
        let cell = std::array::from_fn(|axis| {
            let is_in_it = at[axis] <= real(cell[axis] + 1) + 1e-9;

            if is_in_it {
                cell[axis]
            } else {
                whole_part(at[axis]).min(counts[axis].saturating_sub(2))
            }
        });

        self.height_in(cell, at)
    }

    fn height_in(&self, [column, row]: Probed, at: [f64; 2]) -> Option<f64> {
        let across = at[0] - real(column);
        let along = at[1] - real(row);
        let corners = [
            self.shape.height([column, row]),
            self.shape.height([column + 1, row]),
            self.shape.height([column + 1, row + 1]),
            self.shape.height([column, row + 1]),
        ];
        let missing: Vec<usize> = (0..4).filter(|index| corners[*index].is_none()).collect();

        let is_inside = |index: usize| {
            let far = [across, 1.0 - across, 1.0 - across, across][index]
                + [along, along, 1.0 - along, 1.0 - along][index];

            far >= 1.0 - 1e-9
        };

        let [a, b, c, d] = match missing[..] {
            [] => [corners[0]?, corners[1]?, corners[2]?, corners[3]?],

            [index] if is_inside(index) => {
                let known = |step: usize| corners[(index + step) % 4];
                let made_up = known(1)? + known(3)? - known(2)?;

                corners.map(|height| height.unwrap_or(made_up))
            }

            _ => return None,
        };

        let front = (b - a).mul_add(across, a);
        let back = (c - d).mul_add(across, d);

        Some((back - front).mul_add(along, front))
    }
}

impl Patch {
    fn pieces(self, stage: &Stage, scale: HeightScale) -> Vec<(f64, Piece)> {
        let count = real(self.corners.len());
        let height = self.corners.iter().map(|(_, height)| height).sum::<f64>() / count;
        let away = self
            .corners
            .iter()
            .map(|(place, _)| stage.away(*place))
            .sum::<f64>()
            / count;
        let corners: Vec<Corner> = self
            .corners
            .iter()
            .map(|(place, height)| stage.place(*place, *height))
            .collect();

        let lines: Vec<_> = self
            .lines
            .iter()
            .map(|[from, to]| {
                (
                    away,
                    Piece::Line {
                        from: corners[*from],
                        to: corners[*to],
                    },
                )
            })
            .collect();
        let patch = Piece::Patch {
            corners: overlapping(&corners),
            shade: scale.shade(height),
        };

        std::iter::once((away, patch)).chain(lines).collect()
    }
}

fn overlapping(corners: &[Corner]) -> Vec<Corner> {
    let count = real(corners.len());
    let middle: Corner =
        std::array::from_fn(|axis| corners.iter().map(|corner| corner[axis]).sum::<f64>() / count);

    corners
        .iter()
        .map(|corner| {
            let way = [corner[0] - middle[0], corner[1] - middle[1]];
            let length = way[0].hypot(way[1]).max(OVERLAP);

            std::array::from_fn(|axis| rounded(corner[axis] + way[axis] / length * OVERLAP))
        })
        .collect()
}

fn lines(count: usize) -> Vec<Line> {
    let cells = count.saturating_sub(1);

    if cells > MOST_LINES_ACROSS {
        return (0..=MOST_LINES_ACROSS)
            .map(|line| Line {
                at: real(line * cells) / real(MOST_LINES_ACROSS),
                is_probed: false,
            })
            .collect();
    }

    let split = (MOST_PATCHES_ACROSS / cells.max(1)).clamp(1, FINEST_SPLIT);

    (0..=cells * split)
        .map(|line| Line {
            at: real(line) / real(split),
            is_probed: cells <= MOST_CELLS_WITH_LINES && line.is_multiple_of(split),
        })
        .collect()
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole_part(at: f64) -> usize {
    (at + 1e-9).floor() as usize
}

fn between(coordinates: &[f64], at: f64) -> f64 {
    let before = whole_part(at).min(coordinates.len().saturating_sub(1));
    let from = coordinates[before];

    let to = coordinates.get(before + 1).copied().unwrap_or(from);

    (to - from).mul_add(at - real(before), from)
}

fn rounded(place: f64) -> f64 {
    (place * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::{
        super::shape::tests::{rectangular, round, with_a_low_front_left},
        *,
    };

    const ROOM: [f64; 2] = [480.0, 320.0];

    fn drawn(shape: &BedShape, view: SurfaceView) -> DrawnSurface {
        shape.surface(view, ROOM[0], ROOM[1])
    }

    fn patches(drawn: &DrawnSurface) -> Vec<(&Vec<Corner>, usize)> {
        drawn
            .pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Patch { corners, shade } => Some((corners, *shade)),
                Piece::Line { .. } => None,
            })
            .collect()
    }

    #[test]
    fn it_stays_in_its_room_however_it_is_turned() {
        let shape = rectangular(&[&[-0.9, 0.3, 0.0], &[0.0, 0.0, 0.1], &[0.0, 0.0, 0.8]]);
        let views = (0..24).flat_map(|step| {
            [0.0, 60.0, 200.0].map(|down| {
                SurfaceView::default()
                    .dragged([f64::from(step) * 37.0, down - 100.0])
                    .exaggerated(2)
            })
        });

        for view in views {
            let drawn = drawn(&shape, view);
            let corners = patches(&drawn)
                .into_iter()
                .flat_map(|(corners, _)| corners.clone())
                .chain(drawn.floor.clone())
                .chain(drawn.sides.iter().map(|side| side.at))
                .chain(drawn.extremes.iter().map(|extreme| extreme.name_at));

            for [x, y] in corners {
                assert!((0.0..=ROOM[0]).contains(&x), "{x} in {view:?}");
                assert!((0.0..=ROOM[1]).contains(&y), "{y} in {view:?}");
            }
        }
    }

    #[test]
    fn what_is_nearer_is_drawn_over_what_is_farther() {
        let shape = rectangular(&[&[0.0; 3], &[0.0; 3], &[0.0; 3]]);
        let view = SurfaceView {
            turn: Turn::FIRST.dragged([-75.0, 0.0]),
            ..SurfaceView::default()
        };

        let drawn = drawn(&shape, view);
        let heights: Vec<f64> = patches(&drawn)
            .iter()
            .map(|(corners, _)| corners.iter().map(|corner| corner[1]).sum::<f64>() / 4.0)
            .collect();

        assert!(heights.windows(2).all(|pair| pair[0] <= pair[1] + 0.11));
    }

    #[test]
    fn a_low_corner_hangs_lower_and_in_the_colour_of_low() {
        let level = drawn(
            &rectangular(&[&[0.0; 4], &[0.0; 4], &[0.0; 4], &[0.0; 4]]),
            SurfaceView::default(),
        );
        let bent = drawn(&with_a_low_front_left(), SurfaceView::default());

        let shades: Vec<usize> = patches(&bent).iter().map(|(_, shade)| *shade).collect();
        let drop = |drawn: &DrawnSurface| drawn.place_of([0, 0]).unwrap()[1];
        let low = &bent.extremes[0];

        assert!(shades.iter().any(|shade| *shade <= 2));
        assert!(patches(&level).iter().all(|(_, shade)| *shade == 8));
        assert!(drop(&bent) > drop(&level) + 10.0);
        assert!(low.is_low);
        assert_eq!(low.name, "0.21 mm low");
        assert_eq!(level.extremes, []);
    }

    #[test]
    fn a_round_bed_reaches_its_outermost_points_and_leaves_its_corners_out() {
        let shape = round();
        let drawn = drawn(&shape, SurfaceView::default());
        let shown = patches(&drawn);

        let whole_cells = 4;
        let cut_cells = 8;
        let split = FINEST_SPLIT * FINEST_SPLIT;
        let in_a_cut_cell = FINEST_SPLIT * (FINEST_SPLIT + 1) / 2;

        assert_eq!(shown.len(), whole_cells * split + cut_cells * in_a_cut_cell);
        assert!(shown.iter().any(|(corners, _)| corners.len() == 3));
        assert_eq!(drawn.posts.len(), 4);
        assert_eq!(drawn.point_under([0.0, 0.0]), None);
    }

    #[test]
    fn a_mesh_of_thousands_of_points_is_drawn_with_a_thousand_patches() {
        let row: Vec<f64> = (0..101).map(|column| f64::from(column) / 1000.0).collect();
        let rows: Vec<&[f64]> = (0..101).map(|_| row.as_slice()).collect();
        let drawn = drawn(&rectangular(&rows), SurfaceView::default());

        assert_eq!(patches(&drawn).len(), MOST_LINES_ACROSS * MOST_LINES_ACROSS);
        assert_eq!(drawn.pieces.len(), patches(&drawn).len());
    }

    #[test]
    fn the_point_under_the_pointer_is_the_nearest_one() {
        let drawn = drawn(&with_a_low_front_left(), SurfaceView::default());
        let [x, y] = drawn.place_of([0, 0]).unwrap();

        assert_eq!(drawn.point_under([x + 4.0, y - 3.0]), Some([0, 0]));
        assert_eq!(drawn.point_under([-200.0, -200.0]), None);
    }

    #[test]
    fn no_room_draws_nothing() {
        let shape = with_a_low_front_left();

        assert_eq!(
            shape.surface(SurfaceView::default(), 0.0, 300.0),
            DrawnSurface::default()
        );
    }
}
