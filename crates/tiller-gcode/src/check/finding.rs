use std::{borrow::Cow, ops::Range};

use super::problem::Problem;
use crate::language::Edit;

const MOST_FINDINGS: usize = 200;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    WorthALook,
    CanHarm,
    EndsThePrint,
}

impl Severity {
    pub fn in_words(self) -> &'static str {
        match self {
            Self::WorthALook => "Worth a look",
            Self::CanHarm => "Can do harm",
            Self::EndsThePrint => "Klipper refuses it, or the print ends here",
        }
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Certainty {
    Possible,
    Certain,
}

impl Certainty {
    pub fn in_words(self) -> &'static str {
        match self {
            Self::Possible => {
                "It may be so: not everything that counts here can be seen in the text"
            }

            Self::Certain => "It is so",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub line: u64,
    pub starts_at: u64,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub label: Cow<'static, str>,
    pub edit: Edit,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub problem: Problem,
    pub certainty: Certainty,
    pub first: Option<Place>,
    pub count: u64,
    pub fix: Option<Fix>,
}

impl Finding {
    pub fn severity(&self) -> Severity {
        self.problem.severity()
    }

    pub(super) fn is_same_as(&self, problem: &Problem, certainty: Certainty) -> bool {
        self.certainty == certainty && self.problem.is_same_as(problem)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Findings {
    pub list: Vec<Finding>,
    pub left_out: u64,
}

impl Findings {
    pub fn add(&mut self, found: Finding) {
        let known = self
            .list
            .iter()
            .position(|known| known.is_same_as(&found.problem, found.certainty));

        match known {
            Some(place) => {
                let known = &mut self.list[place];

                known.count = known.count.saturating_add(found.count);
                known.problem.keep_the_worse(found.problem);
            }

            None if self.list.len() < MOST_FINDINGS => self.list.push(found),
            None => self.left_out = self.left_out.saturating_add(found.count),
        }
    }

    pub fn has(&self, found: &Finding) -> bool {
        self.list
            .iter()
            .any(|known| known.problem.is_same_as(&found.problem))
    }

    pub fn in_order(mut self) -> (Vec<Finding>, u64) {
        self.list.sort_by_key(|finding| {
            finding
                .first
                .as_ref()
                .map_or((u64::MAX, 0), |place| (place.line, place.range.start))
        });

        (self.list, self.left_out)
    }
}
