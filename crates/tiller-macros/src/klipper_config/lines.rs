const START_OF_WHAT_KLIPPER_SAVED: &str = "#*#";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line<'t> {
    pub text: &'t str,
    pub start: usize,
    pub end: usize,
}

impl Line<'_> {
    pub fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }

    pub fn was_saved_by_klipper(&self) -> bool {
        self.text.starts_with(START_OF_WHAT_KLIPPER_SAVED)
    }
}

pub fn lines_of(text: &str) -> impl Iterator<Item = Line<'_>> {
    let mut start = 0;

    std::iter::from_fn(move || {
        let rest = &text[start..];

        if rest.is_empty() {
            return None;
        }

        let length = rest.find(['\r', '\n']).unwrap_or(rest.len());
        let ending = match rest.as_bytes()[length..] {
            [b'\r', b'\n', ..] => 2,
            [_, ..] => 1,
            [] => 0,
        };

        let line = Line {
            text: &rest[..length],
            start,
            end: start + length + ending,
        };

        start = line.end;

        Some(line)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_ending_ends_a_line_and_nothing_is_lost() {
        let text = "a\r\nb\n\rc";

        let lines = lines_of(text).collect::<Vec<_>>();

        assert_eq!(
            lines.iter().map(|line| line.text).collect::<Vec<_>>(),
            ["a", "b", "", "c"]
        );
        assert_eq!(lines.last().unwrap().end, text.len());
        assert!(lines.is_sorted_by(|one, next| one.end == next.start));
    }
}
