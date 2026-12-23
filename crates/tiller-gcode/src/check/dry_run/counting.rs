use crate::check::limits::{COMMON_FILAMENT, area_of_filament};

const NO_LINE_IS_THIS_THICK: f64 = 5.0;
const THICK_LINES_IN_A_ROW: u32 = 8;
const LINES_ENOUGH_TO_JUDGE: f64 = 2500.0;
const LEAST_FILAMENT_IN_A_LINE: f64 = 0.002;

#[derive(Debug, Default)]
pub struct Counting {
    last: f64,
    growing_and_thick: u32,
    drawn: f64,
    lowest: Option<f64>,
    highest: f64,
}

impl Counting {
    pub fn begin_anew(&mut self) {
        *self = Self::default();
    }

    pub fn reads_totals_as_steps(&mut self, pushed: f64, length: f64) -> bool {
        if pushed <= 0.0 || length <= 0.0 {
            return false;
        }

        let area = pushed * area_of_filament(COMMON_FILAMENT) / length;

        self.growing_and_thick = if pushed > self.last && area > NO_LINE_IS_THIS_THICK {
            self.growing_and_thick + 1
        } else {
            0
        };
        self.last = pushed;

        if self.growing_and_thick < THICK_LINES_IN_A_ROW {
            return false;
        }

        self.growing_and_thick = 0;
        true
    }

    pub fn reads_steps_as_totals(&mut self, total: f64, length: f64) -> bool {
        let lowest = self.lowest.map_or(total, |lowest| lowest.min(total));

        self.lowest = Some(lowest);
        self.highest = if self.drawn > 0.0 {
            self.highest.max(total)
        } else {
            total
        };
        self.drawn += length;

        let pushed = self.highest - lowest;

        if self.drawn < LINES_ENOUGH_TO_JUDGE || pushed > self.drawn * LEAST_FILAMENT_IN_A_LINE {
            return false;
        }

        self.begin_anew();
        true
    }
}
