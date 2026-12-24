use std::{
    collections::{HashSet, VecDeque},
    time::Duration,
};

use tiller_gcode::{
    check::{Certainty, ConfigProblem, Finding, MacroReader, Place, Problem, Report},
    language::{ConfigLine, ConfigState, LineState, ValueKind, without_comment},
};

use super::{EditorKnowledge, Text, listings::Listings, rows::KnownState};
use crate::{FilePath, Session};

const REMEMBER_EVERY: usize = 16 * 1024;
const MOST_TRIED: usize = 16;
const LONGEST_TRIED: usize = 16 * 1024;
const MOST_FINDINGS: usize = 200;
const MOST_SECTIONS: usize = 16_384;
const LONGEST_LINE: usize = 64 * 1024;
const STEP: usize = 4096;
const HEADER: [&str; 3] = [
    "#*# <---------------------- SAVE_CONFIG ---------------------->",
    "#*# DO NOT EDIT THIS BLOCK OR BELOW. The contents are auto-generated.",
    "#*#",
];

#[derive(Debug)]
pub(super) struct Embedded {
    pub name: String,
    pub gcode: String,
    first: u64,
}

#[derive(Debug, Default)]
pub(super) struct Checked {
    pub findings: Vec<Finding>,
    pub states: Vec<KnownState>,
    pub left_out: u64,
    pub skipped_lines: usize,
    pub macros: VecDeque<Embedded>,
    pub awaiting_report: bool,
    pub until: Option<Duration>,
    includes: Vec<(Place, String)>,
}

impl Checked {
    pub fn took_macro(&mut self, report: Report, text: &Text) {
        self.awaiting_report = false;

        let Some(body) = self.macros.pop_front() else {
            return;
        };

        for mut finding in report.findings {
            if finding.certainty != Certainty::Possible
                || self
                    .findings
                    .iter()
                    .any(|known| known.problem.is_same_as(&finding.problem))
            {
                continue;
            }

            if let Some(place) = &mut finding.first {
                place.line += body.first - 1;
                place.starts_at =
                    text.start_of_line(usize::try_from(place.line - 1).unwrap_or_default()) as u64;
            }

            finding.fix = None;
            self.add(finding);
        }
    }

    fn add(&mut self, finding: Finding) {
        if self.findings.len() < MOST_FINDINGS {
            self.findings.push(finding);
        } else {
            self.left_out += finding.count;
        }
    }

    fn problem(&mut self, place: &Place, problem: ConfigProblem) {
        self.add(Finding {
            problem: Problem::Configuration(problem),
            first: Some(place.clone()),
            certainty: Certainty::Certain,
            count: 1,
            fix: None,
        });
    }

    pub fn check_includes(&mut self, session: &Session, file: &FilePath, listed: &Listings) {
        for (place, spec) in std::mem::take(&mut self.includes) {
            let Some(mut folder) = file.parent() else {
                continue;
            };

            for part in spec.split('/') {
                if part == "." {
                    continue;
                }

                let Some(path) = folder.join(part) else { break };
                let missing = if session.files().is_up_to_date(&folder) {
                    session.files().item(&path).is_none()
                } else {
                    listed.is_missing(&folder, part)
                };

                if missing {
                    self.problem(&place, ConfigProblem::MissingInclude);
                    break;
                }

                folder = path;
            }
        }
    }
}

#[derive(Debug)]
pub(super) struct Checking<'a> {
    pub at: usize,
    number: u64,
    state: ConfigState,
    colour: LineState,
    inside: bool,
    sections: HashSet<String>,
    reader: MacroReader<'a>,
    name: Option<String>,
    body: Option<Embedded>,
    original: Option<&'a Text>,
    old: usize,
    saved: Option<Place>,
    damaged: bool,
    checked: Checked,
}

impl<'a> Checking<'a> {
    pub fn new(knowledge: &'a EditorKnowledge, original: Option<&'a Text>) -> Self {
        Self {
            at: 0,
            number: 0,
            state: ConfigState::default(),
            colour: LineState::configuration(),
            inside: false,
            sections: HashSet::new(),
            reader: MacroReader::new(
                &knowledge.reference,
                &knowledge.printer,
                knowledge.tests.clone(),
            ),
            name: None,
            body: None,
            original,
            old: 0,
            saved: None,
            damaged: false,
            checked: Checked::default(),
        }
    }

    pub fn go_on(&mut self, text: &Text) -> bool {
        if let Some(original) = self.original
            && self.at == 0
        {
            let end = self.old + STEP;

            while self.old < original.len() && !starts_block(original, self.old) {
                self.old = original.end_with_the_break(self.old);

                if self.old >= end {
                    return true;
                }
            }

            if self.old == original.len() {
                self.original = None;
            }
        }

        let until = self.at + STEP;

        while self.at < text.len() && self.at < until {
            let start = self.at;
            let end = text.end_of_the_line_with(start);

            self.at = text.end_with_the_break(end);
            self.number += 1;

            if end - start > LONGEST_LINE {
                self.body = None;
                self.checked.skipped_lines += 1;
                continue;
            }

            let bytes = text.read(start..end);
            let Ok(line) = str::from_utf8(&bytes) else {
                self.body = None;
                self.checked.skipped_lines += 1;
                continue;
            };

            let place = Place {
                line: self.number,
                starts_at: start as u64,
                range: line.len() - line.trim_start().len()..line.len(),
            };

            if text.len() >= REMEMBER_EVERY {
                self.colour = self.colour.after(&bytes);

                if start / REMEMBER_EVERY != self.at / REMEMBER_EVERY {
                    self.checked.states.push(KnownState {
                        line: self.at,
                        state: self.colour,
                    });
                }
            }

            self.autosave(line, &place, self.at - start);
            self.line(line, &place);
        }

        self.at < text.len()
    }

    fn autosave(&mut self, line: &str, place: &Place, length: usize) {
        if self.saved.is_none() && line.starts_with("#*# ") {
            self.saved = Some(place.clone());
        }

        let Some(first) = &self.saved else { return };
        let index = usize::try_from(place.line - first.line).unwrap_or(usize::MAX);
        let damaged = match HEADER.get(index) {
            Some(expected) => line != *expected || place.line == 1 || length == line.len(),

            None => {
                !line.trim().is_empty()
                    && (line == HEADER[0] || !(line == "#*#" || line.starts_with("#*# ")))
            }
        };

        if damaged && !self.damaged {
            self.checked.problem(place, ConfigProblem::DamagedAutosave);
            self.damaged = true;
        }

        if let Some(original) = self.original {
            let end = original.end_of_the_line_with(self.old);

            if self.old == original.len() || *original.read(self.old..end) != *line.as_bytes() {
                self.checked.problem(place, ConfigProblem::ChangedAutosave);
                self.original = None;
            } else {
                self.old = original.end_with_the_break(end);
            }
        }
    }

    fn end_macro(&mut self) {
        self.reader.end_macro();

        if let Some(body) = self.body.take()
            && !body.gcode.trim().is_empty()
        {
            self.checked.macros.push_back(body);
        }
    }

    fn append(&mut self, line: &str) {
        if let Some(body) = &mut self.body {
            if body.gcode.len() + line.len() >= LONGEST_TRIED {
                self.body = None;
            } else {
                body.gcode.push_str(line);
                body.gcode.push('\n');
            }
        }
    }

    fn line(&mut self, line: &str, place: &Place) {
        let part = self.state.read(line);

        if matches!(
            part,
            ConfigLine::Blank | ConfigLine::Comment | ConfigLine::Saved
        ) {
            self.append("");
            return;
        }

        if !matches!(part, ConfigLine::Continued(_)) {
            self.end_macro();
        }

        match part {
            ConfigLine::Section(name) => {
                self.inside = true;
                self.name = name
                    .strip_prefix("gcode_macro ")
                    .map(str::trim)
                    .filter(|name| !name.is_empty() && name.len() <= 256)
                    .map(str::to_owned);
                if self.sections.contains(name) {
                    self.checked.problem(place, ConfigProblem::RepeatedSection);
                } else if self.sections.len() < MOST_SECTIONS && name.len() <= 256 {
                    self.sections.insert(name.to_owned());
                }
            }

            ConfigLine::Include(spec) => {
                self.inside = false;
                self.name = None;

                if self.checked.includes.len() < MOST_FINDINGS
                    && !spec.is_empty()
                    && !spec.starts_with('/')
                    && !spec.contains(['*', '?', '['])
                    && spec.len() <= 4096
                {
                    self.checked.includes.push((place.clone(), spec.to_owned()));
                }
            }

            ConfigLine::Unreadable => self.checked.problem(place, ConfigProblem::MissingSeparator),

            ConfigLine::Option { .. } if !self.inside => {
                self.checked.problem(place, ConfigProblem::OutsideSection);
                self.state = ConfigState::default();
            }

            ConfigLine::Option { name, value } if self.state.kind() == ValueKind::Gcode => {
                let start = without_comment(line).trim_end().len() - value.len();

                if name.eq_ignore_ascii_case("gcode")
                    && self.checked.macros.len() < MOST_TRIED
                    && let Some(name) = &self.name
                {
                    self.body = Some(Embedded {
                        name: name.clone(),
                        first: place.line + u64::from(value.is_empty()),
                        gcode: String::new(),
                    });
                }

                if !value.is_empty() {
                    let mut padded = " ".repeat(start);

                    padded.push_str(value);
                    self.reader
                        .line(place.line, place.starts_at, padded.as_bytes());
                    self.append(&padded);
                }
            }

            ConfigLine::Continued(_) if self.state.kind() == ValueKind::Gcode => {
                let line = without_comment(line);

                self.reader
                    .line(place.line, place.starts_at, line.as_bytes());
                self.append(line);
            }

            ConfigLine::Continued(value)
                if matches!(self.state.kind(), ValueKind::Plain | ValueKind::Pin)
                    && looks_like_an_option(value) =>
            {
                self.checked.problem(place, ConfigProblem::ContinuedOption);
            }

            _ => {}
        }
    }

    pub fn finish(mut self, text: &Text) -> Checked {
        if let Some(first) = &self.saved
            && !self.damaged
            && self.number - first.line < 2
        {
            self.checked.problem(first, ConfigProblem::DamagedAutosave);
        }

        if self.original.is_some_and(|text| self.old < text.len()) {
            let start = text.start_of_the_line_with(text.len());
            let end = Place {
                line: text.lines() as u64,
                starts_at: start as u64,
                range: 0..text.len() - start,
            };

            self.checked.problem(&end, ConfigProblem::ChangedAutosave);
        }

        self.end_macro();

        let (found, left_out) = self.reader.finish();

        for finding in found {
            self.checked.add(finding);
        }

        self.checked.left_out += left_out;
        self.checked
    }
}

fn starts_block(text: &Text, at: usize) -> bool {
    text.byte(at) == Some(b'#') && &*text.read(at..at + 4) == b"#*# "
}

fn looks_like_an_option(value: &str) -> bool {
    value.split_once([':', '=']).is_some_and(|(key, rest)| {
        let key = key.trim_end();

        key.starts_with(|sign: char| sign.is_ascii_alphabetic())
            && key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            && (rest.is_empty() || rest.starts_with(char::is_whitespace))
    })
}
