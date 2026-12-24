use std::fmt::{self, Display, Formatter};

use tiller_store::{Fate, ImportedHistory, WhatCame};

use super::beside::Written;

const INDENT: &str = "  ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub place: String,
    pub why: String,
}

impl LeftOut {
    pub fn new(place: impl Into<String>, why: impl Into<String>) -> Self {
        Self {
            place: place.into(),
            why: why.into(),
        }
    }
}

impl Display for LeftOut {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.place, self.why)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub new: usize,
    pub already_there: usize,
    pub updated: Vec<String>,
    pub replaced: Vec<String>,
    pub kept: Vec<String>,
    pub deleted_here: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub moonraker: Option<String>,
    pub history: Option<ImportedHistory>,
    pub settings: Settings,
    pub written: Option<Written>,
    pub carried: Vec<String>,
    pub left_out: Vec<LeftOut>,
    pub to_do: Vec<String>,
}

impl Report {
    pub(super) fn take_in(&mut self, names: Vec<String>, came: WhatCame, has_history: bool) {
        self.history = has_history.then_some(came.history);

        for (name, fate) in names.into_iter().zip(came.items) {
            match fate {
                Fate::New => self.settings.new += 1,
                Fate::AlreadyThere => self.settings.already_there += 1,
                Fate::Updated => self.settings.updated.push(name),
                Fate::ReplacedOurs => self.settings.replaced.push(name),
                Fate::KeptOurs => self.settings.kept.push(name),
                Fate::DeletedHere => self.settings.deleted_here.push(name),

                Fate::Refused(error) => {
                    self.left_out.push(LeftOut::new(name, error.to_string()));
                }
            }
        }
    }
}

impl Display for Report {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if let Some(moonraker) = &self.moonraker {
            writeln!(formatter, "From {moonraker}")?;
        }

        if let Some(history) = &self.history {
            write_history(formatter, history)?;
        }

        write_settings(formatter, &self.settings)?;

        if let Some(Written { path, was_there }) = &self.written {
            let done = if *was_there {
                "was there already, just as it would be written now"
            } else {
                "was written"
            };

            writeln!(formatter, "{} {done}", path.display())?;
            write_list(formatter, "It holds", &self.carried)?;
        }

        write_list(formatter, "Not carried over", &self.left_out)?;
        write_list(formatter, "Left for you to do", &self.to_do)
    }
}

fn write_history(formatter: &mut Formatter<'_>, history: &ImportedHistory) -> fmt::Result {
    let ImportedHistory {
        new,
        already_there,
        recorded_by_both,
        not_here_any_more,
        not_over_yet,
    } = *history;

    writeln!(
        formatter,
        "{INDENT}prints: {new} new, {already_there} here already"
    )?;

    for (count, words) in [
        (recorded_by_both, "recorded by both, kept as they are here"),
        (
            not_here_any_more,
            "deleted here, and left so (--replace brings them back)",
        ),
        (not_over_yet, "not over yet: import again once they are"),
    ] {
        if count > 0 {
            writeln!(formatter, "{INDENT}prints: {count} {words}")?;
        }
    }

    Ok(())
}

fn write_settings(formatter: &mut Formatter<'_>, settings: &Settings) -> fmt::Result {
    let Settings {
        new,
        already_there,
        updated,
        replaced,
        kept,
        deleted_here,
    } = settings;

    if new + already_there > 0 {
        writeln!(
            formatter,
            "{INDENT}settings: {new} new, {already_there} here already"
        )?;
    }

    write_list(
        formatter,
        "Changed in Moonraker since, and now here",
        updated,
    )?;
    write_list(formatter, "Yours were replaced by Moonraker's", replaced)?;
    write_list(
        formatter,
        "Different here, and kept as they are here (--replace takes Moonraker's)",
        kept,
    )?;
    write_list(
        formatter,
        "Deleted here, and left so (--replace brings them back)",
        deleted_here,
    )
}

fn write_list(formatter: &mut Formatter<'_>, title: &str, lines: &[impl Display]) -> fmt::Result {
    if lines.is_empty() {
        return Ok(());
    }

    writeln!(formatter, "{title}:")?;

    lines
        .iter()
        .try_for_each(|line| writeln!(formatter, "{INDENT}{line}"))
}
