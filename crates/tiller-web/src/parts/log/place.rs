use tiller_client::Reader;

const NEARLY_THERE: f64 = 24.0;

pub trait Rows {
    fn count(&self) -> u32;
    fn serial(&self, index: u32) -> Option<u64>;
    fn top(&self, index: u32) -> f64;
    fn bottom(&self, index: u32) -> f64;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub top: f64,
    pub height: f64,
    pub whole: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub reader: Reader,
    first_seen: Option<Seen>,
    whole_when_settled: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    serial: u64,
    above_the_edge: f64,
}

impl Place {
    pub fn scrolled(&mut self, window: Window, rows: &impl Rows, newest: Option<u64>) {
        let end = window.whole.min(self.whole_when_settled);
        let is_at_the_end = window.top + window.height + NEARLY_THERE >= end;

        self.reader.scrolled(is_at_the_end, newest);
        self.first_seen =
            first_after(rows, |index| rows.bottom(index) > window.top).and_then(|index| {
                Some(Seen {
                    serial: rows.serial(index)?,
                    above_the_edge: window.top - rows.top(index),
                })
            });
    }

    pub fn go_to_the_end(&mut self) {
        self.reader.scrolled(true, None);
    }

    pub fn settle(&mut self, window: Window, rows: &impl Rows, oldest: Option<u64>) -> f64 {
        self.reader.shown(oldest);
        self.whole_when_settled = window.whole;

        if self.reader.follows() {
            return (window.whole - window.height).max(0.0);
        }

        self.first_seen
            .and_then(|seen| {
                let is_there = |index| rows.serial(index).is_some_and(|here| here >= seen.serial);
                let index = first_after(rows, is_there)?;
                let above_the_edge = if rows.serial(index) == Some(seen.serial) {
                    seen.above_the_edge
                } else {
                    0.0
                };

                Some(rows.top(index) + above_the_edge)
            })
            .unwrap_or(window.top)
    }
}

fn first_after(rows: &impl Rows, is_past: impl Fn(u32) -> bool) -> Option<u32> {
    let (mut from, mut to) = (0, rows.count());

    while from < to {
        let middle = u32::midpoint(from, to);

        if is_past(middle) {
            to = middle;
        } else {
            from = middle + 1;
        }
    }

    (from < rows.count()).then_some(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEIGHT: f64 = 100.0;

    struct Paper(Vec<(u64, f64)>);

    impl Paper {
        fn of(serials: impl IntoIterator<Item = u64>) -> Self {
            Self(serials.into_iter().map(|serial| (serial, 20.0)).collect())
        }

        fn window(&self, top: f64) -> Window {
            Window {
                top,
                height: HEIGHT,
                whole: self.0.iter().map(|(_, height)| height).sum(),
            }
        }

        fn oldest(&self) -> Option<u64> {
            self.0.first().map(|(serial, _)| *serial)
        }

        fn newest(&self) -> Option<u64> {
            self.0.last().map(|(serial, _)| *serial)
        }
    }

    impl Rows for Paper {
        fn count(&self) -> u32 {
            u32::try_from(self.0.len()).unwrap()
        }

        fn serial(&self, index: u32) -> Option<u64> {
            self.0.get(index as usize).map(|(serial, _)| *serial)
        }

        fn top(&self, index: u32) -> f64 {
            self.0[..index as usize]
                .iter()
                .map(|(_, height)| height)
                .sum()
        }

        fn bottom(&self, index: u32) -> f64 {
            self.top(index + 1)
        }
    }

    fn settled(place: &mut Place, paper: &Paper, top: f64) -> f64 {
        place.settle(paper.window(top), paper, paper.oldest())
    }

    fn reading(paper: &Paper, top: f64) -> Place {
        let mut place = Place::default();

        settled(&mut place, paper, 0.0);
        place.scrolled(paper.window(top), paper, paper.newest());

        place
    }

    #[test]
    fn a_line_arriving_while_somebody_reads_further_up_does_not_move_the_list() {
        let mut place = reading(&Paper::of(0..50), 310.0);

        assert!(!place.reader.follows());
        assert!((settled(&mut place, &Paper::of(0..51), 310.0) - 310.0).abs() < 0.1);
        assert_eq!(place.reader.unseen(0..51), 1);
    }

    #[test]
    fn what_falls_off_the_top_of_a_full_list_leaves_the_read_line_where_it_was() {
        let mut place = reading(&Paper::of(0..50), 310.0);

        assert!((settled(&mut place, &Paper::of(3..53), 310.0) - 250.0).abs() < 0.1);
        assert!((settled(&mut place, &Paper::of(30..80), 250.0)).abs() < 0.1);
    }

    #[test]
    fn a_wrapped_line_and_a_filter_leave_the_read_line_where_it_was() {
        let mut place = reading(&Paper::of(0..50), 310.0);
        let narrower = Paper((0..50).map(|serial| (serial, 40.0)).collect());

        assert!((settled(&mut place, &narrower, 310.0) - 610.0).abs() < 0.1);

        let every_other = Paper::of((0..50).step_by(2));

        assert!((settled(&mut place, &every_other, 310.0) - 160.0).abs() < 0.1);
    }

    #[test]
    fn a_list_read_at_its_end_follows_what_arrives() {
        let mut place = reading(&Paper::of(0..50), 900.0);

        assert!(place.reader.follows());
        assert!((settled(&mut place, &Paper::of(0..60), 900.0) - 1100.0).abs() < 0.1);
    }

    #[test]
    fn a_line_that_was_not_scrolled_to_yet_is_not_taken_for_somebody_reading() {
        let mut place = reading(&Paper::of(0..50), 900.0);
        let grown = Paper::of(0..60);

        place.scrolled(grown.window(900.0), &grown, grown.newest());

        assert!(place.reader.follows());
    }
}
