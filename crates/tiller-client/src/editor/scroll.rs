use std::ops::Range;

const LEAST_THUMB: f64 = 0.03;
const ROWS_KEPT_AROUND: f64 = 2.0;
const SOMEWHERE_IN_SIGHT: f64 = 0.3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    top: f64,
    rows: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thumb {
    pub from: f64,
    pub length: f64,
}

#[allow(clippy::cast_precision_loss)]
fn as_rows(lines: usize) -> f64 {
    lines as f64
}

impl Scroll {
    pub fn top(&self) -> f64 {
        self.top
    }

    pub fn rows(&self) -> f64 {
        self.rows
    }

    pub(super) fn at_the_top(self) -> Self {
        Self { top: 0.0, ..self }
    }

    pub(super) fn resize(&mut self, rows: f64, lines: usize) {
        self.rows = if rows.is_finite() { rows.max(1.0) } else { 1.0 };
        self.go(self.top, lines);
    }

    pub(super) fn by(&mut self, rows: f64, lines: usize) {
        self.go(self.top + rows, lines);
    }

    pub(super) fn drag_to(&mut self, from: f64, lines: usize) {
        let way = 1.0 - self.thumb(lines).map_or(1.0, |thumb| thumb.length);

        if way > 0.0 {
            self.go(from / way * self.furthest(lines), lines);
        }
    }

    pub(super) fn bring(&mut self, line: usize, lines: usize) {
        self.bring_keeping(ROWS_KEPT_AROUND, line, lines);
    }

    pub(super) fn bring_what_was_pressed(&mut self, line: usize, lines: usize) {
        self.bring_keeping(0.0, line, lines);
    }

    fn bring_keeping(&mut self, around: f64, line: usize, lines: usize) {
        let line = as_rows(line);
        let kept = around.min((self.rows - 1.0) / 2.0).max(0.0);

        let is_far = line < self.top - self.rows || line > self.top + 2.0 * self.rows;
        let is_above = line - kept < self.top;
        let is_below = line + 1.0 + kept > self.top + self.rows;

        if is_far {
            self.go((line - self.rows * SOMEWHERE_IN_SIGHT).floor(), lines);
        } else if is_above {
            self.go(line - kept, lines);
        } else if is_below {
            self.go(line + 1.0 + kept - self.rows, lines);
        }
    }

    pub fn thumb(&self, lines: usize) -> Option<Thumb> {
        let furthest = self.furthest(lines);

        if furthest <= 0.0 {
            return None;
        }

        let length = (self.rows / (furthest + self.rows)).clamp(LEAST_THUMB, 1.0);

        Some(Thumb {
            from: self.top / furthest * (1.0 - length),
            length,
        })
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn in_sight(&self, lines: usize) -> Range<usize> {
        let first = self.top.floor() as usize;
        let last = (self.top + self.rows).ceil() as usize;

        first.min(lines)..last.min(lines)
    }

    fn furthest(&self, lines: usize) -> f64 {
        (as_rows(lines) - self.rows).max(0.0)
    }

    fn go(&mut self, top: f64, lines: usize) {
        let furthest = self.furthest(lines);

        if top.is_finite() {
            self.top = top.clamp(0.0, furthest);
        }
    }
}
