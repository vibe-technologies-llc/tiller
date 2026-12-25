use super::{BedShape, HeightScale, Probed, heights::signed, shape::shown};
use crate::format;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MeshTable {
    pub columns: Vec<String>,
    pub rows: Vec<MeshRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeshRow {
    pub name: String,
    pub heights: Vec<String>,
    pub shades: Vec<Option<usize>>,
}

impl MeshTable {
    pub const ABOUT: &str = "Millimetres above and below the middle height of the bed, the back in \
                             the first row, as the bed lies in front of you.";
    pub const CORNER: &str = "y \\ x";

    pub fn of(shape: &BedShape) -> Self {
        let scale = HeightScale::of(shape);
        let columns = shape.across.iter().copied().map(shown).collect();
        let rows = (0..shape.rows())
            .rev()
            .map(|row| MeshRow {
                name: shown(shape.along[row]),
                heights: (0..shape.columns())
                    .map(|column| shown_height(shape, [column, row]))
                    .collect(),
                shades: (0..shape.columns())
                    .map(|column| {
                        shape
                            .height([column, row])
                            .map(|height| scale.shade(height))
                    })
                    .collect(),
            })
            .collect();

        Self { columns, rows }
    }
}

fn shown_height(shape: &BedShape, point: Probed) -> String {
    shape
        .height(point)
        .map_or_else(|| format::UNKNOWN.to_owned(), |height| signed(height, 3))
}

#[cfg(test)]
mod tests {
    use super::{
        super::shape::tests::{round, with_a_low_front_left},
        *,
    };

    #[test]
    fn the_numbers_lie_as_the_bed_does_with_the_front_at_the_bottom() {
        let table = MeshTable::of(&with_a_low_front_left());

        assert_eq!(table.columns, ["15", "81.7", "148.3", "215"]);
        assert_eq!(table.rows[0].name, "215");
        assert_eq!(table.rows[3].name, "15");
        assert_eq!(
            table.rows[3].heights,
            ["-0.210", "-0.080", "0.000", "+0.010"]
        );
    }

    #[test]
    fn what_was_not_probed_is_a_dash() {
        let table = MeshTable::of(&round());

        assert_eq!(table.rows[0].heights[0], format::UNKNOWN);
        assert_eq!(table.rows[0].heights[2], "0.000");
        assert_eq!(table.rows[0].shades[0], None);
        assert_eq!(table.rows[0].shades[2], Some(HeightScale::SHADES / 2));
    }
}
