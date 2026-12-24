use tiller_protocol::calls::checks::{
    CheckStanding, FileCheck, FindingCertainty, FindingPlace, FindingSeverity, GcodeFinding,
    GcodeReport, LookedAt,
};

use super::{AskedCheck, what_happens, worst_first};
use crate::{FilePath, Icon, Section, Session, Tone};

#[derive(Clone, Debug, PartialEq)]
pub struct ShownCheck {
    pub words: String,
    pub icon: Icon,
    pub tone: Tone,
    pub groups: Vec<FindingGroup>,
    pub not_listed: Option<String>,
    pub looked_at: Option<Section>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FindingGroup {
    pub title: &'static str,
    pub icon: Icon,
    pub tone: Tone,
    pub findings: Vec<ShownFinding>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownFinding {
    pub title: String,
    pub place: Option<String>,
    pub explanation: String,
}

impl ShownCheck {
    pub const TITLE: &str = "What the check found";
    pub const LOOKED_AT: &str = "What was looked at";

    pub fn of(session: &Session, file: &FilePath) -> Option<Self> {
        session
            .followed_check()
            .filter(|asked| file.is_among_gcodes() && asked.is_about(file.in_its_root()))
            .filter(|asked| session.checks_files() || !asked.is_awaited())
            .map(Self::told)
    }

    pub fn examples() -> [Self; 4] {
        let told = |standing, report, reason: Option<&str>| {
            let mut asked = AskedCheck::about("bracket.gcode");

            asked.took(Ok(FileCheck {
                filename: asked.file().to_owned(),
                standing,
                report,
                reason: reason.map(str::to_owned),
            }));
            Self::told(&asked)
        };

        [
            told(CheckStanding::Running, None, None),
            told(CheckStanding::Failed, None, Some("it takes too long")),
            told(CheckStanding::Checked, Some(an_example(Vec::new())), None),
            told(
                CheckStanding::Checked,
                Some(an_example(findings_of_an_example())),
                None,
            ),
        ]
    }

    pub fn in_words(check: &FileCheck) -> String {
        let mut asked = AskedCheck::about(&check.filename);

        asked.took(Ok(check.clone()));
        Self::told(&asked).words
    }

    pub fn worst_first(report: &GcodeReport) -> Vec<&GcodeFinding> {
        worst_first(report)
    }

    pub fn what_happens(finding: &GcodeFinding) -> &'static str {
        what_happens(finding)
    }

    fn told(asked: &AskedCheck) -> Self {
        let report = asked.report();

        let (icon, tone) = match asked.standing() {
            Some(CheckStanding::Checked) if report.is_some() => (Icon::Seen, Tone::Quiet),
            Some(CheckStanding::Failed) => (Icon::Warning, Tone::Warning),
            _ => (Icon::Waiting, Tone::Quiet),
        };
        let words = report
            .filter(|report| !report.findings.is_empty())
            .map_or_else(|| asked.words(), |report| report.summary.clone());

        Self {
            words,
            icon,
            tone,
            groups: report.map_or_else(Vec::new, groups),
            not_listed: report.and_then(not_listed),
            looked_at: report
                .map(looked_at)
                .filter(|section| !section.facts.is_empty()),
        }
    }
}

impl FindingGroup {
    pub const FEW: usize = 10;

    pub fn in_words(&self) -> String {
        format!("{}: {}", self.title, self.findings.len())
    }

    pub fn shown(&self, is_unfolded: bool) -> &[ShownFinding] {
        let most = if is_unfolded { usize::MAX } else { Self::FEW };

        &self.findings[..self.findings.len().min(most)]
    }

    pub fn fold(&self, is_unfolded: bool) -> Option<String> {
        let count = self.findings.len();

        (count > Self::FEW).then(|| {
            if is_unfolded {
                "Show fewer".to_owned()
            } else {
                format!("Show all {count}")
            }
        })
    }

    pub fn fold_in_words(&self, is_unfolded: bool) -> Option<String> {
        self.fold(is_unfolded)
            .map(|label| format!("{label}: {}", self.title))
    }
}

fn groups(report: &GcodeReport) -> Vec<FindingGroup> {
    worst_first(report)
        .chunk_by(|one, next| kind(one) == kind(next))
        .map(|alike| {
            let (icon, tone) = match alike[0].severity {
                FindingSeverity::EndsThePrint => (Icon::Close, Tone::Danger),
                FindingSeverity::CanHarm => (Icon::Warning, Tone::Warning),
                FindingSeverity::WorthALook => (Icon::Seen, Tone::Quiet),
            };

            FindingGroup {
                title: what_happens(alike[0]),
                icon,
                tone,
                findings: alike.iter().copied().map(shown).collect(),
            }
        })
        .collect()
}

fn kind(finding: &GcodeFinding) -> (FindingSeverity, FindingCertainty) {
    (finding.severity, finding.certainty)
}

fn shown(finding: &GcodeFinding) -> ShownFinding {
    let line = finding.place.map(|place| place.line);

    let place = match (line, finding.count) {
        (Some(line), 0 | 1) => Some(format!("Line {line}")),
        (Some(line), count) => Some(format!("{count} times, first in line {line}")),
        (None, 0 | 1) => None,
        (None, count) => Some(format!("{count} times")),
    };

    ShownFinding {
        title: finding.title.clone(),
        place,
        explanation: without_marks_of_code(&finding.explanation),
    }
}

fn without_marks_of_code(words: &str) -> String {
    words.replace('`', "")
}

fn not_listed(report: &GcodeReport) -> Option<String> {
    match report.left_out {
        0 => None,
        1 => Some("One more was found, which is not listed.".to_owned()),
        many => Some(format!("{many} more were found, which are not listed.")),
    }
}

fn looked_at(report: &GcodeReport) -> Section {
    Section {
        title: ShownCheck::LOOKED_AT,
        facts: report
            .looked_at
            .iter()
            .map(|looked| (looked.title.clone(), looked.words.clone()))
            .collect(),
    }
}

fn an_example(findings: Vec<GcodeFinding>) -> GcodeReport {
    let looked_at = |title: &str, is_checked, words: &str| LookedAt {
        check: String::new(),
        title: title.to_owned(),
        is_checked,
        words: words.to_owned(),
    };
    let found = match findings.len() {
        0 => "Nothing was found.".to_owned(),
        many => format!("{many} things were found."),
    };

    GcodeReport {
        left_out: if findings.is_empty() { 0 } else { 34 },
        findings,
        lines: 48_210,
        bytes: 1_204_800,
        lines_too_long: 0,
        is_complete: true,
        knows_the_printer: true,
        looked_at: vec![
            looked_at("Moving too far", true, "Checked"),
            looked_at("Speed and acceleration", false, "Switched off"),
        ],
        not_followed: Vec::new(),
        summary: format!(
            "{found} 48210 lines were looked at, for 1 of 2 kinds of trouble. Klipper has the \
             last word on what the printer does."
        ),
    }
}

fn findings_of_an_example() -> Vec<GcodeFinding> {
    let finding = |severity, certainty, title: &str, explanation: &str, line, count| GcodeFinding {
        check: None,
        severity,
        certainty,
        title: title.to_owned(),
        explanation: explanation.to_owned(),
        place: Some(FindingPlace {
            line,
            line_starts_at: 0,
            from: 0,
            to: 0,
        }),
        count,
    };
    let fast_moves = (0..12).map(|index| {
        finding(
            FindingSeverity::WorthALook,
            FindingCertainty::Certain,
            "Faster than this printer is set up for",
            "Klipper holds the move to the top speed of its configuration.",
            210 + index,
            1,
        )
    });

    [
        finding(
            FindingSeverity::EndsThePrint,
            FindingCertainty::Certain,
            "X 300 mm is out of reach",
            "The axis ends at 250 mm. Klipper refuses the move, which ends the print. Slice the \
             file for this printer.",
            4_112,
            1,
        ),
        finding(
            FindingSeverity::CanHarm,
            FindingCertainty::Possible,
            "The nozzle runs into the print",
            "The way leads through what is printed already. Let the slicer raise the nozzle.",
            30_871,
            6,
        ),
    ]
    .into_iter()
    .chain(fast_moves)
    .collect()
}
