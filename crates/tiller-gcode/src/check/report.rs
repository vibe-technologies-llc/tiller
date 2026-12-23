use super::{
    checks::{Check, NeedsLimits},
    dry_run::Kind,
    finding::{Finding, Severity},
    notes::Notes,
    own_tests::OwnTest,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Looked {
    Fully,
    WithoutLimits,
    SwitchedOff,
    NeedsThePrinter,
    OnlyInAFile,
    OnlyInAMacro,
}

impl Looked {
    pub fn in_words(self) -> &'static str {
        match self {
            Self::Fully => "Checked",
            Self::WithoutLimits => "Checked in part, since the printer's limits are not known",
            Self::SwitchedOff => "Switched off",
            Self::NeedsThePrinter => "Not checked, since the printer's limits are not known",
            Self::OnlyInAFile => "Not checked, since it only matters in a file",
            Self::OnlyInAMacro => "Not checked, since it only matters in a macro",
        }
    }

    pub fn is_checked(self) -> bool {
        matches!(self, Self::Fully | Self::WithoutLimits)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TriedOut {
    IsAFile,
    WithDefaults,
    NotHere,
    Refused { said: String },
    Failed { reason: String },
}

impl TriedOut {
    pub fn in_words(&self) -> Option<String> {
        let why = match self {
            Self::IsAFile => return None,

            Self::WithDefaults => return Some(
                "The macro was tried out once, without parameters and on a pretend printer. With others it may do something else.".to_owned(),
            ),

            Self::NotHere => "The macro was not tried out".to_owned(),
            Self::Refused { said } => format!("The macro does nothing without parameters, and says “{said}”"),
            Self::Failed { reason } => format!("The macro could not be tried out ({reason})"),
        };

        Some(format!(
            "{why}, so only what stands in it plainly was checked."
        ))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub findings: Vec<Finding>,
    pub left_out: u64,
    pub lines: u64,
    pub bytes: u64,
    pub lines_too_long: u64,
    pub is_complete: bool,
    pub tried_out: TriedOut,
    pub knows_the_printer: bool,
    pub checks: Vec<(Check, Looked)>,
    pub own_tests: Vec<OwnTest>,
    pub not_followed: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Read {
    pub lines: u64,
    pub bytes: u64,
    pub lines_too_long: u64,
    pub is_complete: bool,
}

impl Report {
    pub(super) fn of(
        notes: Notes,
        read: Read,
        kind: Kind,
        tried_out: TriedOut,
        knows_the_printer: bool,
        not_followed: Vec<String>,
    ) -> Self {
        let checks = Check::ALL
            .into_iter()
            .map(|check| {
                let looked = looked_at(check, kind, notes.is_on(check), knows_the_printer);

                (check, looked)
            })
            .collect();

        let (findings, left_out) = notes.findings.in_order();

        Self {
            findings,
            left_out,
            lines: read.lines,
            bytes: read.bytes,
            lines_too_long: read.lines_too_long,
            is_complete: read.is_complete,
            tried_out,
            knows_the_printer,
            checks,
            own_tests: notes.tests.own,
            not_followed,
        }
    }

    pub fn worst(&self) -> Option<Severity> {
        self.findings.iter().map(Finding::severity).max()
    }

    pub fn summary(&self) -> String {
        let found = match self.findings.len() {
            0 => "Nothing was found.".to_owned(),
            1 => "One thing was found.".to_owned(),
            many => format!("{many} things were found."),
        };

        let checked = self
            .checks
            .iter()
            .filter(|(_, looked)| looked.is_checked())
            .count();

        let mut said = vec![
            found,
            format!(
                "{} looked at, for {} of {} kinds of trouble.",
                in_lines(self.lines),
                checked,
                self.checks.len()
            ),
        ];

        if !self.is_complete {
            said.push("The check was stopped, so the rest was not looked at.".to_owned());
        }

        if self.lines_too_long > 0 {
            said.push(format!(
                "{} too long to be read.",
                in_lines(self.lines_too_long)
            ));
        }

        if !self.knows_the_printer {
            said.push(
                "The printer's limits are not known, so only what needs none was checked."
                    .to_owned(),
            );
        }

        said.extend(self.tried_out.in_words());

        if !self.not_followed.is_empty() {
            said.push(format!(
                "What these do was not looked at: {}.",
                self.not_followed.join(", ")
            ));
        }

        said.push("Klipper has the last word on what the printer does.".to_owned());

        said.join(" ")
    }
}

fn in_lines(lines: u64) -> String {
    if lines == 1 {
        "1 line was".to_owned()
    } else {
        format!("{lines} lines were")
    }
}

fn looked_at(check: Check, kind: Kind, is_on: bool, knows_the_printer: bool) -> Looked {
    if !is_on {
        return Looked::SwitchedOff;
    }

    match (check, kind) {
        (Check::Templates, Kind::File) => return Looked::OnlyInAMacro,

        (Check::Objects | Check::HeatLeftOn | Check::EndOfPrint, Kind::Macro) => {
            return Looked::OnlyInAFile;
        }

        _ => {}
    }

    match check.needs_limits() {
        _ if knows_the_printer => Looked::Fully,
        NeedsLimits::No => Looked::Fully,
        NeedsLimits::ForSome => Looked::WithoutLimits,
        NeedsLimits::Yes => Looked::NeedsThePrinter,
    }
}
