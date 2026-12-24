use super::{BedShape, HeightScale, Probed, heights::signed, real, shape::shown};

const LEFT: f64 = 40.0;
const TOP: f64 = 24.0;
const BOTTOM: f64 = 44.0;
const BESIDE_THE_CELLS: f64 = 8.0;
const FROM_THE_CELLS_TO_THE_NUMBERS: f64 = 12.0;
const FROM_THE_CELLS_TO_THE_NAME: f64 = 32.0;
const ROOM_FOR_A_NUMBER: [f64; 2] = [44.0, 20.0];
const ROOM_FOR_A_COORDINATE: [f64; 2] = [40.0, 18.0];
const GAP: f64 = 2.0;
const WIDEST_WITH_A_GAP: f64 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatMap {
    pub width: f64,
    pub tallest: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawnMap {
    pub height: f64,
    pub cells: Vec<MapCell>,
    pub names: Vec<MapName>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapCell {
    pub point: Probed,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub shade: usize,
    pub number: Option<String>,
    pub is_extreme: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapName {
    pub at: [f64; 2],
    pub name: String,
    pub side: MapSide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapSide {
    Beside,
    Under,
}

impl FlatMap {
    pub fn draw(self, shape: &BedShape) -> DrawnMap {
        if shape.is_empty() {
            return DrawnMap::default();
        }

        let counts = [shape.columns(), shape.rows()].map(real);
        let [step_across, step_along] =
            [&shape.across, &shape.along].map(|coordinates| match coordinates[..] {
                [first, second, ..] if second > first => second - first,
                _ => 1.0,
            });

        let bed = [counts[0] * step_across, counts[1] * step_along];

        let zoom = f64::min(
            (self.width - LEFT) / bed[0],
            (self.tallest - TOP - BOTTOM) / bed[1],
        );

        if zoom <= 0.0 {
            return DrawnMap::default();
        }

        let cell = [step_across * zoom, step_along * zoom];
        let left = LEFT + (self.width - LEFT - bed[0] * zoom) / 2.0;
        let bottom = TOP + bed[1] * zoom;
        let gap = if cell[0].min(cell[1]) >= WIDEST_WITH_A_GAP {
            GAP
        } else {
            0.0
        };

        let scale = HeightScale::of(shape);
        let has_numbers = cell[0] >= ROOM_FOR_A_NUMBER[0] && cell[1] >= ROOM_FOR_A_NUMBER[1];
        let extremes = [shape.lowest(), shape.highest()].map(|found| found.map(|found| found.0));
        let is_level = shape
            .lowest()
            .zip(shape.highest())
            .is_none_or(|(low, high)| scale.shade(low.1) == scale.shade(high.1));

        let cells = shape
            .points()
            .map(|(point, height)| {
                let [column, row] = point.map(real);

                MapCell {
                    point,
                    left: rounded(column.mul_add(cell[0], left)),
                    top: rounded((row + 1.0).mul_add(-cell[1], bottom)),
                    width: rounded(cell[0] - gap),
                    height: rounded(cell[1] - gap),
                    shade: scale.shade(height),
                    number: has_numbers.then(|| signed(height, 2)),
                    is_extreme: !is_level && extremes.contains(&Some(point)),
                }
            })
            .collect();

        let across =
            every_so_many(cell[0], ROOM_FOR_A_COORDINATE[0], shape.columns()).map(|column| {
                MapName {
                    at: [
                        rounded((real(column) + 0.5).mul_add(cell[0], left)),
                        rounded(bottom + FROM_THE_CELLS_TO_THE_NUMBERS),
                    ],
                    name: shown(shape.across[column]),
                    side: MapSide::Under,
                }
            });
        let along =
            every_so_many(cell[1], ROOM_FOR_A_COORDINATE[1], shape.rows()).map(|row| MapName {
                at: [
                    rounded(left - BESIDE_THE_CELLS),
                    rounded((real(row) + 0.5).mul_add(-cell[1], bottom)),
                ],
                name: shown(shape.along[row]),
                side: MapSide::Beside,
            });
        let middle = rounded(bed[0].mul_add(zoom / 2.0, left));
        let ends = [
            ("Front", bottom + FROM_THE_CELLS_TO_THE_NAME),
            ("Back", TOP / 2.0),
        ]
        .map(|(name, at)| MapName {
            at: [middle, rounded(at)],
            name: name.to_owned(),
            side: MapSide::Under,
        });

        DrawnMap {
            height: rounded(bottom + BOTTOM),
            cells,
            names: across.chain(along).chain(ends).collect(),
        }
    }
}

impl DrawnMap {
    pub fn point_under(&self, [x, y]: [f64; 2]) -> Option<Probed> {
        let holds = |cell: &&MapCell| {
            (cell.left..cell.left + cell.width + GAP).contains(&x)
                && (cell.top..cell.top + cell.height + GAP).contains(&y)
        };

        self.cells.iter().find(holds).map(|cell| cell.point)
    }

    pub fn cell_of(&self, point: Probed) -> Option<&MapCell> {
        self.cells.iter().find(|cell| cell.point == point)
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn every_so_many(cell: f64, room: f64, count: usize) -> impl Iterator<Item = usize> {
    let step = (room / cell).ceil().max(1.0) as usize;

    (0..count).step_by(step)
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

    const PHONE: FlatMap = FlatMap {
        width: 296.0,
        tallest: 420.0,
    };

    #[test]
    fn the_front_left_is_drawn_at_the_bottom_left_with_its_number() {
        let drawn = PHONE.draw(&with_a_low_front_left());
        let low = drawn.cell_of([0, 0]).unwrap();
        let high = drawn.cell_of([3, 3]).unwrap();

        assert_eq!(low.number.as_deref(), Some("-0.21"));
        assert!(low.is_extreme && high.is_extreme);
        assert_eq!(drawn.cells.iter().filter(|cell| cell.is_extreme).count(), 2);
        assert!(low.left < high.left && low.top > high.top);
        assert!(low.shade < high.shade);
        assert_eq!(
            drawn.point_under([low.left + 3.0, low.top + 3.0]),
            Some([0, 0])
        );
        assert_eq!(drawn.point_under([1.0, 1.0]), None);
    }

    #[test]
    fn it_fits_its_room_on_a_phone_and_keeps_the_proportions_of_the_bed() {
        let drawn = PHONE.draw(&with_a_low_front_left());

        for cell in &drawn.cells {
            assert!(cell.left >= LEFT && cell.left + cell.width <= PHONE.width + 0.1);
            assert!((cell.width - cell.height).abs() < 0.11);
        }

        assert!(drawn.height <= PHONE.tallest + 0.1);
    }

    #[test]
    fn cells_too_small_for_a_number_have_none_and_fewer_coordinates() {
        let row = [0.0; 40];
        let rows: Vec<&[f64]> = (0..40).map(|_| row.as_slice()).collect();
        let drawn = PHONE.draw(&rectangular(&rows));
        let under = |side| drawn.names.iter().filter(|name| name.side == side).count();

        assert!(drawn.cells.iter().all(|cell| cell.number.is_none()));
        assert!(under(MapSide::Under) < 12);
        assert!(under(MapSide::Beside) < 20);
        assert!(drawn.cells.iter().all(|cell| !cell.is_extreme));
    }

    #[test]
    fn a_round_bed_has_no_cells_in_its_corners() {
        let drawn = PHONE.draw(&round());

        assert_eq!(drawn.cells.len(), 13);
        assert_eq!(drawn.cell_of([0, 0]), None);
    }

    #[test]
    fn no_room_draws_nothing() {
        let nowhere = FlatMap {
            width: 0.0,
            tallest: 300.0,
        };

        assert_eq!(nowhere.draw(&round()), DrawnMap::default());
    }
}
