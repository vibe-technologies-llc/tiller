use std::ops::Range;

use super::{
    checks::Check,
    finding::{Certainty, Finding, Findings, Fix, Place},
    own_tests::Tests,
    problem::Problem,
};

#[derive(Debug)]
pub struct Notes {
    pub tests: Tests,
    pub findings: Findings,
    line: u64,
    starts_at: u64,
}

impl Notes {
    pub fn new(tests: Tests) -> Self {
        Self {
            tests,
            findings: Findings::default(),
            line: 0,
            starts_at: 0,
        }
    }

    pub fn begin(&mut self, line: u64, starts_at: u64) {
        self.line = line;
        self.starts_at = starts_at;
    }

    pub fn is_on(&self, check: Check) -> bool {
        self.tests.is_on(check)
    }

    pub fn here(&self, range: Range<usize>) -> Place {
        Place {
            line: self.line,
            starts_at: self.starts_at,
            range,
        }
    }

    pub fn add(&mut self, problem: Problem, certainty: Certainty, range: Range<usize>) {
        self.add_with(problem, certainty, range, None);
    }

    pub fn add_with(
        &mut self,
        problem: Problem,
        certainty: Certainty,
        range: Range<usize>,
        fix: Option<Fix>,
    ) {
        let first = Some(self.here(range));

        self.add_at(problem, certainty, first, fix);
    }

    pub fn add_at(
        &mut self,
        problem: Problem,
        certainty: Certainty,
        first: Option<Place>,
        fix: Option<Fix>,
    ) {
        if problem.check().is_some_and(|check| !self.is_on(check)) {
            return;
        }

        self.findings.add(Finding {
            problem,
            certainty,
            first,
            count: 1,
            fix,
        });
    }
}
