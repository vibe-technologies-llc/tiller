use super::{Reading, is_one_file_to_klipper};

const CLOCKS_AGREE_WITHIN: f64 = 1.0;

#[derive(Clone, Copy, Debug)]
pub struct PrintMet<'a> {
    pub file: &'a str,
    pub start_by_klippers_clock: f64,
    pub total_duration: f64,
}

impl PrintMet<'_> {
    pub fn goes_on_in(&self, reading: &Reading) -> bool {
        self.is_no_further_than(reading)
            && (reading.start_by_klippers_clock() - self.start_by_klippers_clock).abs()
                < CLOCKS_AGREE_WITHIN
    }

    pub fn ended_in(&self, last: &Reading) -> bool {
        self.is_no_further_than(last)
            && last.start_by_klippers_clock() > self.start_by_klippers_clock - CLOCKS_AGREE_WITHIN
    }

    fn is_no_further_than(&self, reading: &Reading) -> bool {
        is_one_file_to_klipper(self.file, &reading.file)
            && reading.stats.total_duration >= self.total_duration
    }
}
