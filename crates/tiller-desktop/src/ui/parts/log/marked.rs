use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mark {
    pub serial: u64,
    pub at: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marked {
    pub begun: Mark,
    pub reached: Mark,
}

impl Marked {
    pub fn is_empty(self) -> bool {
        self.begun == self.reached
    }

    pub fn within(self, serial: u64, length: usize) -> Option<Range<usize>> {
        let (first, last) = if self.begun <= self.reached {
            (self.begun, self.reached)
        } else {
            (self.reached, self.begun)
        };

        if self.is_empty() || !(first.serial..=last.serial).contains(&serial) {
            return None;
        }

        let from = if serial == first.serial { first.at } else { 0 };
        let to = if serial == last.serial {
            last.at
        } else {
            length
        };

        Some(from.min(length)..to.min(length))
    }

    pub fn is_in_one_line(self) -> bool {
        self.begun.serial == self.reached.serial
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_marked_over_several_lines_in_either_direction() {
        let above = Mark { serial: 2, at: 3 };
        let below = Mark { serial: 4, at: 1 };

        for marked in [
            Marked {
                begun: above,
                reached: below,
            },
            Marked {
                begun: below,
                reached: above,
            },
        ] {
            assert_eq!(marked.within(1, 9), None);
            assert_eq!(marked.within(2, 9), Some(3..9));
            assert_eq!(marked.within(3, 9), Some(0..9));
            assert_eq!(marked.within(4, 9), Some(0..1));
            assert_eq!(marked.within(5, 9), None);
        }

        let nothing = Marked {
            begun: above,
            reached: above,
        };

        assert_eq!(nothing.within(2, 9), None);
    }
}
