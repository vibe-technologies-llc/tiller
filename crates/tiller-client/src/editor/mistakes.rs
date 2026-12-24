use std::{cmp::Reverse, ops::Range};

use tiller_gcode::check::{Certainty, ConfigProblem, Finding, Problem, Report, Severity};

use super::{
    configuration::Checked,
    errand::Wish,
    manuscript::{Moved, Revision, Swap},
    text::Text,
};
use crate::{Tone, format};

const MOST_LINES_CHECKED: usize = 256 * 1024;
const MOST_RANGES: usize = 64;
const NAMED_AT_MOST: usize = 3;

#[derive(Clone, Debug, PartialEq)]
struct Mistake {
    finding: Finding,
    line: Option<Range<usize>>,
}

#[derive(Debug, Default)]
pub struct Mistakes {
    list: Vec<Mistake>,
    left_out: u64,
    unchecked: Vec<Range<usize>>,
    report: Option<Told>,
    pub(super) is_whole_due: bool,
    pub(super) is_asked_for: bool,
    pub(super) whole: Option<Wish>,
    pub(super) lines: Option<Wish>,
}

#[derive(Clone, Debug)]
struct Told {
    of: Revision,
    summary: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownMistake {
    pub index: usize,
    pub line: Option<usize>,
    pub place: String,
    pub title: String,
    pub explanation: String,
    pub severity: &'static str,
    pub certainty: &'static str,
    pub tone: Tone,
    pub times: Option<String>,
    pub fix: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Underline {
    pub range: Range<usize>,
    pub tone: Tone,
}

impl ShownMistake {
    pub const TITLE: &str = "What the check found";
}

fn tone_of(finding: &Finding) -> Tone {
    match (finding.severity(), finding.certainty) {
        (Severity::EndsThePrint | Severity::CanHarm, Certainty::Certain) => Tone::Danger,
        _ => Tone::Warning,
    }
}

impl Mistake {
    fn of(finding: Finding, base: usize, text: &Text) -> Self {
        let line = finding.first.as_ref().map(|place| {
            let start = base + usize::try_from(place.starts_at).unwrap_or(usize::MAX - base);

            start..text.end_of_the_line_with(start)
        });

        Self { finding, line }
    }

    fn at(&self) -> Option<Range<usize>> {
        let place = self.finding.first.as_ref()?;
        let line = self.line.as_ref()?;

        Some(line.start + place.range.start..line.start + place.range.end)
    }

    fn starts_at(&self) -> usize {
        self.at().map_or(usize::MAX, |range| range.start)
    }

    fn matters(&self) -> bool {
        self.finding.severity() >= Severity::CanHarm
            || matches!(
                self.finding.problem,
                Problem::Configuration(
                    ConfigProblem::ChangedAutosave | ConfigProblem::DamagedAutosave
                )
            )
    }
}

impl Mistakes {
    pub(super) const CHECKING: &str = "Checking the whole text…";

    pub(super) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub(super) fn len(&self) -> usize {
        self.list.len()
    }

    pub(super) fn has_lines_to_check(&self) -> bool {
        !self.unchecked.is_empty()
    }

    pub(super) fn is_checked_whole(&self, revision: Revision) -> bool {
        self.report.as_ref().is_some_and(|told| told.of == revision)
    }

    pub(super) fn everything_is_new(&mut self) {
        self.report = None;
        self.is_whole_due = true;
    }

    pub(super) fn call_off(&mut self) {
        for wish in [self.whole.take(), self.lines.take()].into_iter().flatten() {
            wish.call_off();
        }
    }

    pub(super) fn moved(&mut self, moved: &[Moved]) {
        self.call_off();
        self.is_whole_due |= !moved.is_empty();
        self.is_asked_for = false;

        for change in moved {
            let end = change.at + change.gone;

            self.list.retain_mut(|mistake| {
                let Some(line) = &mut mistake.line else {
                    return true;
                };

                if change.at <= line.end && line.start <= end {
                    return false;
                }

                match change.carry(line) {
                    Some(carried) => {
                        *line = carried;
                        true
                    }

                    None => false,
                }
            });

            for range in &mut self.unchecked {
                *range = change.widen(range);
            }

            let here = change.at..change.at + change.came;

            if !self
                .unchecked
                .iter()
                .any(|range| range.start <= here.start && here.end <= range.end)
            {
                self.unchecked.push(here);
            }

            if self.unchecked.len() > MOST_RANGES {
                self.unchecked = joined(&self.unchecked);
            }

            if self.unchecked.len() > MOST_RANGES {
                self.unchecked.truncate(MOST_RANGES);
            }
        }
    }

    pub(super) fn lines_to_check(&self, text: &Text) -> Vec<Range<usize>> {
        let whole_lines: Vec<_> = self
            .unchecked
            .iter()
            .map(|range| {
                text.start_of_the_line_with(range.start)..text.end_with_the_break(range.end)
            })
            .collect();

        let mut left = MOST_LINES_CHECKED;

        joined(&whole_lines)
            .into_iter()
            .take_while(|range| {
                let fits = range.len() <= left;

                left = left.saturating_sub(range.len());
                fits
            })
            .collect()
    }

    pub(super) fn took_lines(
        &mut self,
        looked_at: &[Range<usize>],
        found: Vec<(usize, Finding)>,
        text: &Text,
    ) {
        self.lines = None;
        self.unchecked.clear();

        let is_looked_at = |mistake: &Mistake| {
            mistake
                .line
                .as_ref()
                .is_some_and(|line| looked_at.iter().any(|range| range.contains(&line.start)))
        };

        self.list.retain(|mistake| !is_looked_at(mistake));
        self.list.extend(
            found
                .into_iter()
                .map(|(base, finding)| Mistake::of(finding, base, text)),
        );
        self.list.sort_by_key(Mistake::starts_at);
    }

    pub(super) fn took_a_report(&mut self, report: Report, of: Revision, text: &Text) {
        self.took_whole(report.summary(), report.findings, report.left_out, of, text);
    }

    pub(super) fn took_configuration(&mut self, checked: Checked, of: Revision, text: &Text) {
        let count = checked.findings.len();
        let mut summary = if count == 0 {
            "Nothing was found.".to_owned()
        } else {
            format!("{} to look at.", format::counted(count, "thing"))
        };

        if checked.skipped_lines > 0 {
            summary.push_str(" Some lines were too long or could not be read.");
        }

        if checked.left_out > 0 {
            summary.push_str(" Only the first 200 are shown.");
        }

        summary.push_str(" Klipper has the last word.");

        self.took_whole(summary, checked.findings, checked.left_out, of, text);
    }

    fn took_whole(
        &mut self,
        summary: String,
        findings: Vec<Finding>,
        left_out: u64,
        of: Revision,
        text: &Text,
    ) {
        self.whole = None;
        self.is_whole_due = false;
        self.is_asked_for = false;
        self.unchecked.clear();

        self.report = Some(Told { of, summary });
        self.left_out = left_out;
        self.list = findings
            .into_iter()
            .map(|finding| Mistake::of(finding, 0, text))
            .collect();
        self.list.sort_by_key(Mistake::starts_at);
    }

    pub(super) fn mend(&self, index: usize) -> Option<Swap> {
        let mistake = self.list.get(index)?;
        let edit = &mistake.finding.fix.as_ref()?.edit;
        let start = mistake.line.as_ref()?.start;

        Some(Swap {
            range: start + edit.range.start..start + edit.range.end,
            text: Text::from(edit.text.as_bytes()),
        })
    }

    pub(super) fn place(&self, index: usize) -> Option<Range<usize>> {
        self.list.get(index)?.at()
    }

    pub(super) fn worst(&self) -> Option<usize> {
        self.list
            .iter()
            .enumerate()
            .filter(|(_, mistake)| mistake.line.is_some())
            .min_by_key(|(_, mistake)| {
                Reverse((mistake.finding.severity(), mistake.finding.certainty))
            })
            .map(|(index, _)| index)
    }

    pub(super) fn after(&self, place: usize) -> Option<usize> {
        self.list
            .iter()
            .position(|mistake| mistake.at().is_some_and(|at| at.start > place))
            .or_else(|| self.list.iter().position(|mistake| mistake.line.is_some()))
    }

    pub(super) fn within(&self, range: &Range<usize>) -> impl Iterator<Item = Underline> {
        let first = self
            .list
            .partition_point(|mistake| mistake.starts_at() < range.start);
        let end = range.end;

        self.list[first..]
            .iter()
            .take_while(move |mistake| mistake.starts_at() <= end)
            .filter_map(|mistake| {
                Some(Underline {
                    range: mistake.at()?,
                    tone: tone_of(&mistake.finding),
                })
            })
    }

    pub(super) fn shown(&self, index: usize, text: &Text) -> Option<ShownMistake> {
        let mistake = self.list.get(index)?;
        let finding = &mistake.finding;
        let line = mistake
            .line
            .as_ref()
            .map(|line| text.line_at(line.start) + 1);

        Some(ShownMistake {
            index,
            line,
            place: line.map_or_else(
                || "The whole text".to_owned(),
                |line| format!("Line {line}"),
            ),
            title: finding.problem.title(),
            explanation: finding.problem.explanation(),
            severity: if is_refused_configuration(finding) {
                "Klipper refuses it"
            } else {
                finding.severity().in_words()
            },
            certainty: finding.certainty.in_words(),
            tone: tone_of(finding),
            times: (finding.count > 1).then(|| format!("{} times, here first", finding.count)),
            fix: finding.fix.as_ref().map(|fix| fix.label.to_string()),
        })
    }

    pub(super) fn in_words(&self, revision: Revision) -> String {
        if self.whole.is_some() {
            return Self::CHECKING.to_owned();
        }

        let count = format::counted(self.list.len(), "thing");

        match (&self.report, self.list.is_empty()) {
            (Some(told), _) if told.of == revision => told.summary.clone(),

            (_, false) => {
                format!("{count} to look at. The whole text is checked before it is saved.")
            }

            (Some(_), true) => {
                "Changed since the check. The whole text is checked again before it is saved."
                    .to_owned()
            }

            (None, true) => {
                "Not checked as a whole yet. That is done before it is saved.".to_owned()
            }
        }
    }

    pub(super) fn worth_a_question(&self, text: &Text) -> Option<String> {
        let mut worst: Vec<_> = self.list.iter().filter(|one| one.matters()).collect();

        worst.sort_by_key(|mistake| {
            Reverse((mistake.finding.severity(), mistake.finding.certainty))
        });

        let more = worst.len().saturating_sub(NAMED_AT_MOST);

        let lines = worst.iter().take(NAMED_AT_MOST).map(|mistake| {
            let place = mistake.line.as_ref().map_or_else(String::new, |line| {
                format!(" (line\u{a0}{})", text.line_at(line.start) + 1)
            });

            format!(
                "– {}: {}{place}",
                what_happens(&mistake.finding),
                mistake.finding.problem.title()
            )
        });

        (!worst.is_empty()).then(|| {
            lines
                .chain((more > 0).then(|| format!("and {more} more")))
                .collect::<Vec<_>>()
                .join("\n")
        })
    }
}

fn is_refused_configuration(finding: &Finding) -> bool {
    matches!(finding.problem, Problem::Configuration(_))
        && finding.severity() == Severity::EndsThePrint
}

fn what_happens(finding: &Finding) -> &'static str {
    if is_refused_configuration(finding) {
        return "Klipper refuses it";
    }

    match (finding.severity(), finding.certainty) {
        (Severity::EndsThePrint, Certainty::Certain) => "Ends the print",
        (Severity::EndsThePrint, Certainty::Possible) => "May end the print",
        (Severity::CanHarm, Certainty::Certain) => "Can do harm",
        (Severity::CanHarm, Certainty::Possible) => "May do harm",
        (Severity::WorthALook, Certainty::Certain) => "Worth a look",
        (Severity::WorthALook, Certainty::Possible) => "Perhaps worth a look",
    }
}

fn joined(ranges: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut sorted = ranges.to_vec();

    let mut joined: Vec<Range<usize>> = Vec::with_capacity(sorted.len());

    sorted.sort_by_key(|range| range.start);

    for range in sorted {
        match joined.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => joined.push(range),
        }
    }

    joined
}
