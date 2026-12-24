const CELL: f64 = 4.0;
const CELLS: usize = 256;
const FARTHEST: f64 = 512.0;
const STEPS_IN_A_CELL: f64 = 2.0;
const AROUND: usize = 2;

#[derive(Debug, Default)]
pub struct Printed {
    heights: Vec<f32>,
    highest: f64,
}

impl Printed {
    pub fn highest(&self) -> f64 {
        self.highest
    }

    pub fn forget(&mut self) {
        self.heights.clear();
        self.highest = 0.0;
    }

    pub fn mark(&mut self, from: [f64; 2], to: [f64; 2], height: f64) {
        if self.heights.is_empty() {
            self.heights = vec![0.0; CELLS * CELLS];
        }

        self.highest = self.highest.max(height);

        #[allow(clippy::cast_possible_truncation)]
        let height = height as f32;

        for cell in cells_between(from, to) {
            self.heights[cell] = self.heights[cell].max(height);
        }
    }

    pub fn highest_between(&self, from: [f64; 2], to: [f64; 2]) -> f64 {
        if self.heights.is_empty() {
            return 0.0;
        }

        cells_between(from, to)
            .map(|cell| self.heights[cell])
            .fold(0.0, f32::max)
            .into()
    }

    pub fn highest_around(&self, [x, y]: [f64; 2]) -> f64 {
        let Some((column, row)) = column(x)
            .zip(column(y))
            .filter(|_| !self.heights.is_empty())
        else {
            return 0.0;
        };

        let around = |cell: usize| cell.saturating_sub(AROUND)..=(cell + AROUND).min(CELLS - 1);

        around(row)
            .flat_map(|row| around(column).map(move |column| row * CELLS + column))
            .map(|cell| self.heights[cell])
            .fold(0.0, f32::max)
            .into()
    }
}

fn cells_between(from: [f64; 2], to: [f64; 2]) -> impl Iterator<Item = usize> {
    let across = to[0] - from[0];
    let along = to[1] - from[1];

    let longest = across.abs().max(along.abs()).min(2.0 * FARTHEST);

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = (longest / CELL * STEPS_IN_A_CELL).ceil() as u32;

    (0..=steps).filter_map(move |step| {
        let part = f64::from(step) / f64::from(steps.max(1));

        cell_at([from[0] + across * part, from[1] + along * part])
    })
}

fn cell_at([x, y]: [f64; 2]) -> Option<usize> {
    Some(column(y)? * CELLS + column(x)?)
}

fn column(at: f64) -> Option<usize> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    (-FARTHEST..FARTHEST)
        .contains(&at)
        .then_some(((at + FARTHEST) / CELL) as usize)
}
