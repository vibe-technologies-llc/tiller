use std::time::Duration;

use tiller_protocol::calls::updates::NewCommit;

use super::program::known;
use crate::{Session, calendar::day_and_time, readable::readable};

const SIGN: usize = 8;
const LONGEST_SUBJECT: usize = 200;
const LONGEST_AUTHOR: usize = 60;
const LONGEST_TAG: usize = 40;
const NO_SUBJECT: &str = "Without a subject";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitRow {
    pub sign: String,
    pub subject: String,
    pub about: String,
    pub tag: Option<String>,
}

impl CommitRow {
    pub(super) fn of(
        commit: &NewCommit,
        session: &Session,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> Self {
        let shown = |text: &str, longest| {
            known(text)
                .map(|text| readable(text, longest))
                .filter(|text| !text.is_empty())
        };

        let when = commit.date.trim().parse().ok().map(|seconds| {
            day_and_time(
                Duration::from_secs(seconds),
                session.now(),
                session.units().clock,
                seconds_east,
            )
        });
        let about: Vec<_> = when
            .into_iter()
            .chain(shown(&commit.author, LONGEST_AUTHOR))
            .collect();

        Self {
            sign: readable(&commit.sha, SIGN),
            subject: shown(&commit.subject, LONGEST_SUBJECT)
                .unwrap_or_else(|| NO_SUBJECT.to_owned()),
            about: about.join(" · "),
            tag: commit
                .tag
                .as_deref()
                .and_then(|tag| shown(tag, LONGEST_TAG)),
        }
    }
}
