use std::collections::VecDeque;

use tiller_files::RelativePath;

#[derive(Debug)]
pub struct Line {
    longest: usize,
    most_wanted_last: VecDeque<RelativePath>,
    called: Option<RelativePath>,
}

impl Line {
    pub fn new(longest: usize) -> Self {
        Self {
            longest,
            most_wanted_last: VecDeque::new(),
            called: None,
        }
    }

    pub fn want(&mut self, file: RelativePath) {
        self.most_wanted_last.retain(|waiting| *waiting != file);
        self.most_wanted_last.push_back(file);

        while self.most_wanted_last.len() > self.longest {
            self.most_wanted_last.pop_front();
        }
    }

    pub fn want_last(&mut self, newest_first: impl IntoIterator<Item = RelativePath>) {
        for file in newest_first {
            if self.most_wanted_last.len() >= self.longest {
                return;
            }

            if !self.most_wanted_last.contains(&file) {
                self.most_wanted_last.push_front(file);
            }
        }
    }

    pub fn is_waited_in(&self) -> bool {
        !self.most_wanted_last.is_empty()
    }

    pub fn call_the_next(&mut self) -> Option<RelativePath> {
        self.called = self.most_wanted_last.pop_back();

        self.called.clone()
    }

    pub fn is_called(&self, file: &RelativePath) -> bool {
        self.called.as_ref() == Some(file)
    }

    pub fn is_done(&mut self) {
        self.called = None;
    }
}

#[cfg(test)]
mod tests {
    use std::iter::from_fn;

    use super::*;

    fn file(name: &str) -> RelativePath {
        RelativePath::parse(name).unwrap()
    }

    fn called_in_turn(line: &mut Line) -> Vec<String> {
        from_fn(|| line.call_the_next())
            .map(|file| file.to_string())
            .collect()
    }

    #[test]
    fn what_was_asked_for_last_goes_first_and_what_nobody_asked_for_last() {
        let mut line = Line::new(10);

        line.want(file("a"));
        line.want(file("b"));
        line.want_last(["new", "b", "old"].map(file));
        line.want(file("a"));

        assert_eq!(called_in_turn(&mut line), ["a", "b", "new", "old"]);
    }

    #[test]
    fn a_full_line_forgets_what_has_waited_longest() {
        let mut line = Line::new(2);

        for name in ["a", "b", "c"] {
            line.want(file(name));
        }

        line.want_last([file("d")]);

        assert_eq!(called_in_turn(&mut line), ["c", "b"]);
    }
}
