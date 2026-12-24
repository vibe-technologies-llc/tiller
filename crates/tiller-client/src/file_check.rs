mod followed;
mod shown;

use std::cmp::Reverse;

use tiller_protocol::calls::{
    checks::{
        CheckStanding, FileCheck, FindingCertainty, FindingSeverity, GcodeFinding, GcodeReport,
    },
    files::FileChange,
};

pub(crate) use self::followed::FollowedCheck;
pub use self::shown::{FindingGroup, ShownCheck, ShownFinding};

const ROOT: &str = "gcodes";
const NAMED_AT_MOST: usize = 3;
const LIMITS_NOT_KNOWN: &str =
    "The printer's limits are not known, so only what needs none was checked.";

#[derive(Clone, Debug, PartialEq)]
pub struct AskedCheck {
    file: String,
    answer: Answer,
}

#[derive(Clone, Debug, PartialEq)]
enum Answer {
    Awaited,
    Told(Box<FileCheck>),
    Withheld(String),
}

impl AskedCheck {
    pub fn about(file: &str) -> Self {
        Self {
            file: file.to_owned(),
            answer: Answer::Awaited,
        }
    }

    pub fn file(&self) -> &str {
        &self.file
    }

    pub fn is_about(&self, file: &str) -> bool {
        self.file == file
    }

    pub fn is_awaited(&self) -> bool {
        self.answer == Answer::Awaited
    }

    pub fn is_touched_by(&self, change: &FileChange) -> bool {
        let is_ours = |root: &str, path: &str| {
            let is_in_it = || {
                self.file
                    .strip_prefix(path)
                    .is_some_and(|rest| rest.starts_with('/'))
            };

            root == ROOT && (self.file == path || is_in_it())
        };

        is_ours(&change.item.root, &change.item.path)
            || change
                .source_item
                .as_ref()
                .is_some_and(|source| is_ours(&source.root, &source.path))
    }

    pub fn is_asked_for(&mut self) {
        if !self.is_settled() {
            self.answer = Answer::Awaited;
        }
    }

    pub fn starts_over(&mut self) {
        self.answer = Answer::Awaited;
    }

    pub fn took(&mut self, answer: Result<FileCheck, String>) {
        self.answer = match answer {
            Ok(check) => Answer::Told(Box::new(check)),
            Err(words) => Answer::Withheld(words),
        };
    }

    pub fn standing(&self) -> Option<CheckStanding> {
        self.told().map(|check| check.standing)
    }

    pub fn report(&self) -> Option<&GcodeReport> {
        self.told()
            .filter(|check| check.standing == CheckStanding::Checked)?
            .report
            .as_ref()
    }

    pub fn is_still_to_come(&self) -> bool {
        matches!(
            self.standing(),
            Some(
                CheckStanding::Running
                    | CheckStanding::InLine
                    | CheckStanding::AfterThePrint
                    | CheckStanding::WithoutKlipper
            )
        )
    }

    fn told(&self) -> Option<&FileCheck> {
        match &self.answer {
            Answer::Told(check) => Some(check),
            Answer::Awaited | Answer::Withheld(_) => None,
        }
    }

    pub fn words(&self) -> String {
        let check = match &self.answer {
            Answer::Awaited => return "Looking up what the check of the file found…".to_owned(),

            Answer::Withheld(why) => {
                return format!("Whether the file was checked is not known: {why}");
            }

            Answer::Told(check) => check,
        };

        match (check.standing, &check.report, &check.reason) {
            (CheckStanding::Checked, Some(report), _) => what_was_found(report),

            (CheckStanding::Running, ..) => {
                "The file is being checked right now. What is in it is not known yet.".to_owned()
            }

            (CheckStanding::InLine, ..) => {
                "The file has not been checked yet. It is waiting for its turn.".to_owned()
            }

            (CheckStanding::AfterThePrint, ..) => {
                "The file has not been checked. That waits until nothing is being printed."
                    .to_owned()
            }

            (CheckStanding::WithoutKlipper, ..) => {
                "The file has not been checked, since Klipper has not told this printer's limits \
                 yet."
                    .to_owned()
            }

            (CheckStanding::Failed, _, Some(reason)) => {
                format!("The file could not be checked: {reason}")
            }

            (CheckStanding::Failed, _, None) => "The file could not be checked.".to_owned(),

            (CheckStanding::Checked | CheckStanding::Unknown, ..) => {
                "Whether the file was checked is not known.".to_owned()
            }
        }
    }

    fn is_settled(&self) -> bool {
        matches!(
            self.standing(),
            Some(CheckStanding::Checked | CheckStanding::Failed)
        )
    }
}

fn what_was_found(report: &GcodeReport) -> String {
    if report.findings.is_empty() {
        return format!("The file was checked. {}", report.summary);
    }

    let worst_first = worst_first(report);

    let not_named = worst_first.len().saturating_sub(NAMED_AT_MOST) as u64 + report.left_out;
    let named = worst_first.into_iter().take(NAMED_AT_MOST).map(in_a_line);

    ["The check of the file found:".to_owned()]
        .into_iter()
        .chain(named)
        .chain((not_named > 0).then(|| format!("and {not_named} more")))
        .chain((!report.knows_the_printer).then(|| LIMITS_NOT_KNOWN.to_owned()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn worst_first(report: &GcodeReport) -> Vec<&GcodeFinding> {
    let mut findings: Vec<_> = report.findings.iter().collect();

    findings.sort_by_key(|finding| Reverse((finding.severity, finding.certainty)));
    findings
}

fn what_happens(finding: &GcodeFinding) -> &'static str {
    match (finding.severity, finding.certainty) {
        (FindingSeverity::EndsThePrint, FindingCertainty::Certain) => "Ends the print",
        (FindingSeverity::EndsThePrint, FindingCertainty::Possible) => "May end the print",
        (FindingSeverity::CanHarm, FindingCertainty::Certain) => "Can do harm",
        (FindingSeverity::CanHarm, FindingCertainty::Possible) => "May do harm",
        (FindingSeverity::WorthALook, FindingCertainty::Certain) => "Worth a look",
        (FindingSeverity::WorthALook, FindingCertainty::Possible) => "Perhaps worth a look",
    }
}

fn in_a_line(finding: &GcodeFinding) -> String {
    let place = finding
        .place
        .map_or_else(String::new, |place| format!(" (line\u{a0}{})", place.line));

    format!("– {}: {}{place}", what_happens(finding), finding.title)
}
