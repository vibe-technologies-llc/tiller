use std::ops::Range;

const SPARE: usize = 6;
const EDGE: f64 = 56.0;
const FASTEST_PULL: f64 = 14.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InSight {
    pub row: f64,
    pub above: f64,
    pub height: f64,
}

impl InSight {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn rows(self, count: usize) -> Range<usize> {
        if self.row <= 0.0 || !self.above.is_finite() || !self.height.is_finite() {
            return 0..0;
        }

        let first = (self.above / self.row).floor().max(0.0) as usize;
        let last = ((self.above + self.height) / self.row).ceil().max(0.0) as usize;

        first.saturating_sub(SPARE).min(count)..last.saturating_add(SPARE).min(count)
    }

    pub fn above_to_show(self, index: usize) -> Option<f64> {
        let top = self.top_of(index);
        let bottom = top + self.row;

        if top < self.above {
            Some(top)
        } else if bottom > self.above + self.height {
            Some(bottom - self.height)
        } else {
            None
        }
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn top_of(self, index: usize) -> f64 {
        index as f64 * self.row
    }
}

pub fn pull_at_an_edge(at: f64, top: f64, bottom: f64) -> f64 {
    let into_the_edge = if at < top + EDGE {
        at - (top + EDGE)
    } else if at > bottom - EDGE {
        at - (bottom - EDGE)
    } else {
        0.0
    };

    (into_the_edge / EDGE).clamp(-1.0, 1.0) * FASTEST_PULL
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looking_at(above: f64) -> InSight {
        InSight {
            row: 50.0,
            above,
            height: 500.0,
        }
    }

    #[test]
    fn only_what_is_seen_and_a_few_around_it_are_drawn() {
        assert_eq!(looking_at(0.0).rows(5000), 0..16);
        assert_eq!(looking_at(100_000.0).rows(5000), 1994..2016);
        assert_eq!(looking_at(249_500.0).rows(5000), 4984..5000);
        assert_eq!(looking_at(-300.0).rows(5000), 0..10);
        assert_eq!(looking_at(-2000.0).rows(5000), 0..6);
        assert_eq!(looking_at(100_000.0).rows(3), 3..3);
        assert_eq!(looking_at(f64::NAN).rows(3), 0..0);
        assert_eq!(InSight::default().rows(3), 0..0);
    }

    #[test]
    fn a_row_is_brought_into_sight_by_the_shortest_way() {
        assert_eq!(looking_at(100.0).above_to_show(2), None);
        assert_eq!(looking_at(100.0).above_to_show(1), Some(50.0));
        assert_eq!(looking_at(100.0).above_to_show(12), Some(150.0));
    }

    #[test]
    fn the_page_is_pulled_along_near_its_edges_and_faster_towards_them() {
        let pull = |at| pull_at_an_edge(at, 0.0, 600.0);

        assert!(pull(300.0).abs() < f64::EPSILON);
        assert!(pull(20.0) < 0.0 && pull(5.0) < pull(20.0));
        assert!(pull(580.0) > 0.0);
        assert!((pull(5000.0) - FASTEST_PULL).abs() < f64::EPSILON);
    }
}
