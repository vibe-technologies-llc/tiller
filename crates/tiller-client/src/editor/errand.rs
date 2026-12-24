use std::{
    collections::VecDeque,
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use tiller_gcode::{
    check::{Checker, Finding, Rendering, Report, check_lines, check_macro},
    language::{FormatOptions, Formatter, LineState, apply},
};

use super::{
    configuration::{Checked, Checking},
    find::Hunt,
    knowledge::EditorKnowledge,
    manuscript::{Revision, Swap},
    text::Text,
};

const PIECE_TO_CHECK: usize = 8 * 1024;
const PIECE_TO_FORMAT: usize = 16 * 1024;
const LONGEST_FORMATTED: usize = 1024 * 1024;

#[derive(Debug)]
pub struct Errand {
    pub(super) of: Revision,
    pub(super) wish: Wish,
    pub(super) text: Text,
    pub(super) knowledge: Arc<EditorKnowledge>,
    pub(super) task: Task,
}

#[derive(Clone, Debug)]
pub(super) struct Wish(Arc<AtomicBool>);

#[derive(Clone, Debug)]
pub(super) enum Task {
    CheckTheFile,
    CheckConfiguration(Option<Text>),
    CheckTheMacro(Rendering),
    CheckLines(Vec<Range<usize>>),
    Find(Box<Hunt>),

    Format {
        lines: Range<usize>,
        state: LineState,
        keeps: [usize; 2],
    },
}

#[derive(Debug)]
pub struct ErrandResult {
    pub(super) of: Revision,
    pub(super) wish: Wish,
    pub(super) result: Outcome,
}

#[derive(Debug)]
pub(super) enum Outcome {
    Report(Box<Report>),
    Configuration(Checked),

    Lines {
        looked_at: Vec<Range<usize>>,
        found: Vec<(usize, Finding)>,
    },

    Found(Box<Hunt>),

    Formatted {
        swaps: Vec<Swap>,
        keeps: [usize; 2],
    },
}

#[derive(Debug)]
pub struct ErrandRun<'a> {
    errand: &'a Errand,
    doing: Doing<'a>,
}

#[derive(Debug)]
enum Doing<'a> {
    Checking {
        checker: Box<Checker<'a>>,
        at: usize,
    },

    CheckingConfiguration(Box<Checking<'a>>),
    CheckingAMacro {
        rendering: &'a Rendering,
        report: Option<Box<Report>>,
    },

    CheckingLines {
        left: VecDeque<Range<usize>>,
        found: Vec<(usize, Finding)>,
    },

    Finding(Box<Hunt>),
    Formatting(Box<Formatting<'a>>),
}

#[derive(Debug)]
struct Formatting<'a> {
    formatter: Formatter<'a>,
    at: usize,
    end: usize,
    swaps: Vec<Swap>,
    grown: usize,
    shrunk: usize,
    keeps: [usize; 2],
    kept: [usize; 2],
    settled: usize,
}

impl Wish {
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(true)))
    }

    pub fn call_off(&self) {
        self.0.store(false, Ordering::Relaxed);
    }

    pub fn is_same_as(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    fn holds(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl Errand {
    pub fn is_wanted(&self) -> bool {
        self.wish.holds()
    }

    pub fn begin(&self) -> ErrandRun<'_> {
        let knowledge = &*self.knowledge;

        let doing = match &self.task {
            Task::CheckTheFile => Doing::Checking {
                checker: Box::new(Checker::new(
                    &knowledge.reference,
                    &knowledge.printer,
                    knowledge.tests.clone(),
                )),
                at: 0,
            },

            Task::CheckConfiguration(original) => {
                Doing::CheckingConfiguration(Box::new(Checking::new(knowledge, original.as_ref())))
            }

            Task::CheckTheMacro(rendering) => Doing::CheckingAMacro {
                rendering,
                report: None,
            },

            Task::CheckLines(ranges) => Doing::CheckingLines {
                left: ranges.iter().cloned().collect(),
                found: Vec::new(),
            },

            Task::Find(hunt) => Doing::Finding(hunt.clone()),

            Task::Format {
                lines,
                state,
                keeps,
            } => Doing::Formatting(Box::new(Formatting {
                formatter: Formatter::new(&knowledge.reference, FormatOptions::default(), *state),
                at: lines.start,
                end: lines.end,
                swaps: Vec::new(),
                grown: 0,
                shrunk: 0,
                keeps: *keeps,
                kept: *keeps,
                settled: 0,
            })),
        };

        ErrandRun {
            errand: self,
            doing,
        }
    }
}

impl ErrandRun<'_> {
    pub fn go_on(&mut self) -> bool {
        let text = &self.errand.text;
        let knowledge = &*self.errand.knowledge;

        if !self.errand.is_wanted() {
            return false;
        }

        match &mut self.doing {
            Doing::Checking { checker, at } => {
                let end = text.len().min(*at + PIECE_TO_CHECK);

                text.pieces(*at..end).for_each(|piece| checker.read(piece));
                *at = end;
                end < text.len()
            }

            Doing::CheckingConfiguration(check) => check.go_on(text),

            Doing::CheckingAMacro { rendering, report } => {
                *report = Some(Box::new(check_macro(
                    &one_sign_for_a_byte(&text.read(0..text.len())),
                    rendering,
                    &knowledge.reference,
                    &knowledge.printer,
                    knowledge.tests.clone(),
                )));
                false
            }

            Doing::CheckingLines { left, found } => {
                if let Some(range) = left.pop_front() {
                    let end = text.end_with_the_break(range.start + PIECE_TO_CHECK);
                    let now = range.start..range.end.min(end);

                    if now.end < range.end {
                        left.push_front(now.end..range.end);
                    }

                    let findings = check_lines(
                        &text.read(now.clone()),
                        &knowledge.reference,
                        &knowledge.printer,
                        knowledge.tests.clone(),
                    );

                    found.extend(findings.into_iter().map(|finding| (now.start, finding)));
                }

                !left.is_empty()
            }

            Doing::Finding(hunt) => hunt.go_on(text),
            Doing::Formatting(formatting) => formatting.go_on(text),
        }
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn fraction(&self) -> f64 {
        let (done, whole) = match &self.doing {
            Doing::CheckingConfiguration(check) => (check.at, self.errand.text.len()),
            Doing::Checking { at, .. } => (*at, self.errand.text.len()),
            Doing::Finding(hunt) => (hunt.looked_at(), self.errand.text.len()),
            Doing::Formatting(formatting) => (formatting.at, formatting.end),
            Doing::CheckingAMacro { .. } | Doing::CheckingLines { .. } => (0, 0),
        };

        if whole == 0 {
            0.0
        } else {
            (done as f64 / whole as f64).min(1.0)
        }
    }

    pub fn finish(self) -> Option<ErrandResult> {
        if !self.errand.is_wanted() {
            return None;
        }

        let result = match self.doing {
            Doing::Checking { checker, .. } => Outcome::Report(Box::new(checker.finish())),

            Doing::CheckingConfiguration(check) => {
                Outcome::Configuration(check.finish(&self.errand.text))
            }

            Doing::CheckingAMacro { report, .. } => Outcome::Report(report?),

            Doing::CheckingLines { found, .. } => Outcome::Lines {
                looked_at: match &self.errand.task {
                    Task::CheckLines(ranges) => ranges.clone(),
                    _ => Vec::new(),
                },
                found,
            },

            Doing::Finding(hunt) => Outcome::Found(hunt),

            Doing::Formatting(formatting) => {
                let (keeps, swaps) = formatting.kept_places();

                Outcome::Formatted { swaps, keeps }
            }
        };

        Some(ErrandResult {
            of: self.errand.of,
            wish: self.errand.wish.clone(),
            result,
        })
    }
}

impl Formatting<'_> {
    fn go_on(&mut self, text: &Text) -> bool {
        if self.at >= self.end {
            return false;
        }

        let start = self.at;
        let end = text
            .end_with_the_break(start + PIECE_TO_FORMAT)
            .min(self.end);

        self.at = end;

        if end - start > LONGEST_FORMATTED {
            self.carry_the_kept_places(end);
            return end < self.end;
        }

        let written = text.read(start..end);
        let edits = self.formatter.text(&written);

        for edit in &edits {
            let range = start + edit.range.start..start + edit.range.end;

            self.carry_the_kept_places(range.start);

            for (place, kept) in self.keeps.iter().zip(&mut self.kept) {
                if range.contains(place) {
                    let within = (place - range.start).min(edit.text.len());

                    *kept = range.start + self.grown - self.shrunk + within;
                }
            }

            self.grown += edit.text.len();
            self.shrunk += range.len();
            self.settled = range.end;
        }

        self.carry_the_kept_places(end);

        if let ([first, ..], [.., last]) = (edits.as_slice(), edits.as_slice()) {
            let changed = first.range.start..last.range.end;
            let after = written.len() - changed.end;

            let mended = apply(&written, &edits);

            self.swaps.push(Swap {
                text: Text::from(&mended[changed.start..mended.len() - after]),
                range: start + changed.start..start + changed.end,
            });
        }

        end < self.end
    }

    fn carry_the_kept_places(&mut self, until: usize) {
        for (place, kept) in self.keeps.iter().zip(&mut self.kept) {
            if (self.settled..=until).contains(place) {
                *kept = place + self.grown - self.shrunk;
            }
        }

        self.settled = until;
    }

    fn kept_places(mut self) -> ([usize; 2], Vec<Swap>) {
        self.carry_the_kept_places(usize::MAX);
        (self.kept, self.swaps)
    }
}

pub(super) fn one_sign_for_a_byte(bytes: &[u8]) -> String {
    bytes
        .utf8_chunks()
        .flat_map(|chunk| [chunk.valid().to_owned(), "?".repeat(chunk.invalid().len())])
        .collect()
}
