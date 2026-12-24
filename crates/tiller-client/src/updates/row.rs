use std::time::Duration;

use super::{
    CommitRow, UpdateDeed, UpdateReason,
    deed::{programs, shown_version},
    head::as_a_deed,
    program::{Program, called, is_the_system, known},
};
use crate::{Deed, Session, Tone, format, readable::readable};

const COMMITS_SHOWN: usize = 30;
const PACKAGES_SHOWN: usize = 200;
const LONGEST_WORDS: usize = 600;
const LONGEST_PACKAGE: usize = 80;

#[derive(Clone, Debug, PartialEq)]
pub struct UpdateRow {
    pub name: String,
    pub title: String,
    pub versions: String,
    pub headline: String,
    pub tone: Tone,
    pub words: Vec<String>,
    pub commits: Vec<CommitRow>,
    pub packages: Option<String>,
    pub more: Option<String>,
    pub first: Deed,
    pub others: Vec<Deed>,
}

impl UpdateRow {
    pub fn all(session: &Session, seconds_east: impl Fn(Duration) -> i32) -> Vec<Self> {
        programs(session)
            .into_iter()
            .map(|program| Self::of(program, session, &seconds_east))
            .collect()
    }

    fn of(
        program: Program<'_>,
        session: &Session,
        seconds_east: &impl Fn(Duration) -> i32,
    ) -> Self {
        let name = program.name.to_owned();
        let (headline, tone) = state(program);

        let commits: Vec<_> = program
            .commits()
            .iter()
            .take(COMMITS_SHOWN)
            .map(|commit| CommitRow::of(commit, session, seconds_east))
            .collect();
        let behind = usize::try_from(program.commits_behind()).unwrap_or(usize::MAX);

        let others = if program.repository().is_some() {
            [
                UpdateDeed::Back { name: name.clone() },
                UpdateDeed::Recover {
                    name: name.clone(),
                    is_hard: false,
                },
                UpdateDeed::Recover {
                    name: name.clone(),
                    is_hard: true,
                },
            ]
            .map(as_a_deed)
            .into()
        } else if program.way_back().is_some() {
            vec![as_a_deed(UpdateDeed::Back { name: name.clone() })]
        } else {
            Vec::new()
        };

        let more = match (behind.saturating_sub(commits.len()), commits.is_empty()) {
            (0, _) => None,
            (more, true) => Some(format!(
                "{} not listed.",
                format::counted(more, "new commit")
            )),
            (more, false) => Some(format!("And {}.", format::counted(more, "older one"))),
        };

        Self {
            title: if is_the_system(&name) {
                "Packages of the system".to_owned()
            } else {
                readable(&name, LONGEST_PACKAGE)
            },
            versions: versions(program),
            headline,
            tone,
            words: words(program),
            commits,
            packages: packages(program),
            more,
            first: as_a_deed(UpdateDeed::Forward { name: name.clone() }),
            others,
            name,
        }
    }

    pub fn label_of_its_details(&self) -> String {
        format!("{} of {}", super::UpdatesHead::DETAILS, self.title)
    }

    pub fn has_details(&self) -> bool {
        !(self.words.is_empty()
            && self.commits.is_empty()
            && self.packages.is_none()
            && self.more.is_none()
            && self.others.is_empty())
    }
}

fn versions(program: Program<'_>) -> String {
    if is_the_system(program.name) {
        return String::new();
    }

    match (program.version(), program.newer()) {
        (None, None) => "Its version is not known".to_owned(),
        (Some(version), None) => shown_version(version),
        (None, Some(newer)) => format!("{} can be installed", shown_version(newer)),

        (Some(version), Some(newer)) => format!(
            "{}, newer is {}",
            shown_version(version),
            shown_version(newer)
        ),
    }
}

fn state(program: Program<'_>) -> (String, Tone) {
    let stands_still = program.stands_still_because();
    let own_commits = program.has_diverged();

    let (words, tone) = match stands_still {
        Some(UpdateReason::Damaged) => ("Damaged", Tone::Danger),
        Some(UpdateReason::NotUndoneYet) => ("An update is not undone yet", Tone::Danger),
        _ if program.was_recovered_in_part() => ("Recovered only in part", Tone::Danger),
        Some(UpdateReason::NotLookedAt) => ("Not known yet", Tone::Quiet),
        Some(UpdateReason::Detached) => ("On no branch", Tone::Warning),
        Some(UpdateReason::Changed) => ("Changed here", Tone::Warning),
        _ if own_commits => ("Has commits of its own", Tone::Warning),
        Some(UpdateReason::Unfit) => ("Cannot be updated", Tone::Warning),
        _ => return news(program),
    };

    (words.to_owned(), tone)
}

fn news(program: Program<'_>) -> (String, Tone) {
    let packages = program.packages().len();
    let commits = usize::try_from(program.commits_behind()).unwrap_or(usize::MAX);

    if commits > 0 {
        (format::counted(commits, "new commit"), Tone::Good)
    } else if packages > 0 {
        (format::counted(packages, "newer package"), Tone::Good)
    } else if program.has_news() {
        ("New version".to_owned(), Tone::Good)
    } else if program.release().is_some() && program.newest().is_none() {
        ("Newest not known".to_owned(), Tone::Quiet)
    } else if program.version().is_none() && !is_the_system(program.name) {
        ("Not known yet".to_owned(), Tone::Quiet)
    } else {
        ("Up to date".to_owned(), Tone::Quiet)
    }
}

fn words(program: Program<'_>) -> Vec<String> {
    let last_error = program
        .release()
        .and_then(|release| known(&release.last_error));

    let all = program
        .warnings()
        .iter()
        .chain(program.anomalies())
        .map(String::as_str)
        .chain(last_error);

    let mut told: Vec<String> = Vec::new();

    for words in all.map(|words| readable(words, LONGEST_WORDS)) {
        if !words.is_empty() && !told.contains(&words) {
            told.push(words);
        }
    }

    if program.repository().is_some() && program.stands_still_because().is_some() {
        let way_out = if program.is_damaged() {
            format!("Cloning {} anew puts it in order.", called(program.name))
        } else if program.is_changed() || program.is_detached() || program.has_diverged() {
            format!(
                "Recovering {} puts it in order. The question before it says what is lost.",
                called(program.name)
            )
        } else {
            return told;
        };

        told.push(way_out);
    }

    told
}

fn packages(program: Program<'_>) -> Option<String> {
    let all = program.packages();

    if all.is_empty() {
        return None;
    }

    let named = all
        .iter()
        .take(PACKAGES_SHOWN)
        .map(|name| readable(name, LONGEST_PACKAGE))
        .collect::<Vec<_>>()
        .join(", ");

    Some(match all.len().saturating_sub(PACKAGES_SHOWN) {
        0 => named,
        more => format!("{named} and {more} more"),
    })
}
