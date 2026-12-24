use crate::format;

const SHADES: usize = 17;
const LEVEL: usize = SHADES / 2;
const LEAST_LIMIT: f64 = 0.2;
const STEP_OF_THE_LIMIT: f64 = 0.05;
const HAIR: f64 = 1e-6;

use super::{BedShape, real};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeightScale {
    pub limit: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScaleMark {
    pub shade: usize,
    pub label: String,
}

impl HeightScale {
    pub const SHADES: usize = SHADES;

    pub fn of(shape: &BedShape) -> Self {
        let farthest = shape
            .points()
            .map(|(_, height)| height.abs())
            .fold(0.0, f64::max);
        let steps = ((farthest - HAIR) / STEP_OF_THE_LIMIT).ceil();

        Self {
            limit: LEAST_LIMIT.max(steps * STEP_OF_THE_LIMIT),
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn shade(self, height: f64) -> usize {
        let share = (height / self.limit).clamp(-1.0, 1.0);

        (share.mul_add(real(LEVEL), real(LEVEL))).round() as usize
    }

    pub fn marks(self) -> [ScaleMark; 3] {
        let end = |shade, height| ScaleMark {
            shade,
            label: deviation(height),
        };

        [
            end(0, -self.limit),
            end(LEVEL, 0.0),
            end(SHADES - 1, self.limit),
        ]
    }
}

pub fn deviation(height: f64) -> String {
    let size = format::fixed(height.abs(), 2);

    if size == format::fixed(0.0, 2) {
        "level".to_owned()
    } else if height < 0.0 {
        format!("{size} mm low")
    } else {
        format!("{size} mm high")
    }
}

pub(super) fn signed(height: f64, decimals: usize) -> String {
    let shown = format::fixed(height, decimals);
    let is_above = height > 0.0 && shown != format::fixed(0.0, decimals);

    if is_above { format!("+{shown}") } else { shown }
}

#[cfg(test)]
mod tests {
    use super::{super::shape::tests::rectangular, *};

    #[test]
    fn a_bed_that_is_nearly_flat_stays_pale() {
        let scale = HeightScale::of(&rectangular(&[&[-0.03, 0.0], &[0.0, 0.04]]));

        assert!((scale.limit - 0.2).abs() < 1e-9);
        assert_eq!(scale.shade(-0.03), LEVEL - 1);
        assert_eq!(scale.shade(0.0), LEVEL);
        assert_eq!(scale.shade(0.04), LEVEL + 2);
    }

    #[test]
    fn a_bent_bed_widens_the_scale_to_its_farthest_point() {
        let scale = HeightScale::of(&rectangular(&[&[-0.62, 0.0], &[0.0, 0.04]]));

        assert!((scale.limit - 0.65).abs() < 1e-9);
        assert_eq!(scale.shade(-0.65), 0);
        assert_eq!(scale.shade(9.0), SHADES - 1);
        assert_eq!(
            scale.marks().map(|mark| mark.label),
            ["0.65 mm low", "level", "0.65 mm high"]
        );
    }

    #[test]
    fn a_height_is_told_with_its_side_in_words() {
        assert_eq!(deviation(-0.214), "0.21 mm low");
        assert_eq!(deviation(0.06), "0.06 mm high");
        assert_eq!(deviation(-0.004), "level");
        assert_eq!(signed(0.021, 2), "+0.02");
        assert_eq!(signed(-0.21, 2), "-0.21");
        assert_eq!(signed(0.001, 2), "0.00");
    }
}
