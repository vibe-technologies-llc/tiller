use std::ops::Range;

use super::PrintQueue;

impl PrintQueue {
    pub fn count_of_rows(&self) -> usize {
        self.rows().len()
    }

    pub fn row_of(&self, id: &str) -> Option<usize> {
        let place = self.place_of(id)?;

        self.rows().iter().position(|row| row.contains(&place))
    }

    pub fn id_of_row(&self, row: usize) -> Option<&str> {
        let start = self.rows().get(row)?.start;

        self.jobs().get(start).map(|job| job.job_id.as_str())
    }

    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub fn gap_at(&self, rows_down: f64) -> usize {
        let last = self.count_of_rows();
        let first = self.first_free_place().min(last);

        rows_down.round().clamp(first as f64, last as f64) as usize
    }

    pub(super) fn jobs_in_rows(&self) -> Vec<Range<usize>> {
        let jobs = self.jobs();
        let first_free = self.first_free_place();

        let mut rows: Vec<Range<usize>> = Vec::new();

        for (place, job) in jobs.iter().enumerate() {
            match rows.last_mut() {
                Some(row) if place > first_free && jobs[row.start].filename == job.filename => {
                    row.end = place + 1;
                }

                _ => rows.push(place..place + 1),
            }
        }

        rows
    }

    pub(super) fn row_with(&self, id: &str) -> Option<Range<usize>> {
        let place = self.place_of(id)?;

        self.rows().iter().find(|row| row.contains(&place)).cloned()
    }

    pub(super) fn ids(&self, places: Range<usize>) -> Vec<String> {
        self.jobs()[places]
            .iter()
            .map(|job| job.job_id.clone())
            .collect()
    }

    pub(super) fn all_ids(&self) -> Vec<String> {
        self.ids(0..self.jobs().len())
    }

    pub(super) fn first_free_place(&self) -> usize {
        usize::from(self.being_started().is_some())
    }
}
