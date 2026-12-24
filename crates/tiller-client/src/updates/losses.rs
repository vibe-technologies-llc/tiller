use tiller_protocol::calls::updates::{RecoveryPlan, ThrownAway};

use crate::{readable::readable, reply::Reply};

const NAMED: usize = 12;
const LONGEST_NAME: usize = 160;
const LONGEST_REASON: usize = 400;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Stage {
    Due,
    Asked,
    Told(RecoveryPlan),
    Untold(String),
    NotServed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedLosses {
    name: String,
    stage: Stage,
}

impl AskedLosses {
    pub fn of(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            stage: Stage::Due,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn is_due(&self) -> bool {
        self.stage == Stage::Due
    }

    pub fn is_awaited(&self) -> bool {
        matches!(self.stage, Stage::Due | Stage::Asked)
    }

    pub fn are_asked_for(&mut self) {
        self.stage = Stage::Asked;
    }

    pub fn start_over(&mut self) {
        self.stage = Stage::Due;
    }

    pub fn took(&mut self, reply: Reply<RecoveryPlan>) {
        self.stage = match reply {
            Reply::Told(plan) => Stage::Told(plan),
            Reply::NotServed => Stage::NotServed,
            Reply::Failed(words) => Stage::Untold(words),
        };
    }

    pub fn in_words(&self, is_hard: bool) -> String {
        match &self.stage {
            Stage::Due | Stage::Asked => {
                "What it would throw away is being read. A yes counts only after that.".to_owned()
            }

            Stage::NotServed => cannot_be_told(is_hard),

            Stage::Untold(why) => format!(
                "What it would throw away cannot be told: {}\n\n{}",
                readable(why, LONGEST_REASON),
                at_worst(is_hard)
            ),

            Stage::Told(plan) => told(plan, is_hard),
        }
    }
}

pub fn cannot_be_told(is_hard: bool) -> String {
    format!(
        "This server cannot tell what is lost by it. {}",
        at_worst(is_hard)
    )
}

fn at_worst(is_hard: bool) -> &'static str {
    if is_hard {
        "Everything that was changed or added in its folder may be gone for good."
    } else {
        "Every file that was changed and every commit of your own may be gone for good."
    }
}

fn told(plan: &RecoveryPlan, is_hard: bool) -> String {
    let ThrownAway { files, commits } = &plan.thrown_away;

    let files = (!files.is_empty()).then(|| format!("Changes in {}", listed(files, "file")));
    let commits = (!commits.is_empty()).then(|| listed(commits, "commit"));

    let losses: Vec<_> = files.into_iter().chain(commits).collect();

    match (losses.is_empty(), is_hard) {
        (true, _) => {
            "Nothing is lost by it: no file was changed and no commit is only here.".into()
        }

        (false, false) => format!("This is thrown away for good:\n{}", losses.join("\n")),

        (false, true) => format!(
            "This is not in the new copy, only in the old folder:\n{}",
            losses.join("\n")
        ),
    }
}

fn listed(all: &[String], kind: &str) -> String {
    let named = all
        .iter()
        .take(NAMED)
        .map(|name| readable(name, LONGEST_NAME))
        .collect::<Vec<_>>()
        .join(", ");

    let plural = if all.len() == 1 { "" } else { "s" };
    let more = match all.len().saturating_sub(NAMED) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };

    format!("{} {kind}{plural}: {named}{more}", all.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(files: usize, commits: usize) -> RecoveryPlan {
        let named = |start: &str, count: usize| {
            (1..=count)
                .map(|number| format!("{start}{number}"))
                .collect()
        };

        RecoveryPlan {
            name: "klipper".to_owned(),
            branch: "master".to_owned(),
            version: "v0.13.0".to_owned(),
            thrown_away: ThrownAway {
                files: named("file", files),
                commits: named("commit", commits),
            },
        }
    }

    #[test]
    fn what_goes_is_counted_whole_and_named_as_far_as_it_fits() {
        let few = told(&plan(1, 2), false);
        let many = told(&plan(30, 0), false);

        assert_eq!(
            few,
            "This is thrown away for good:\nChanges in 1 file: file1\n2 commits: commit1, commit2"
        );
        assert!(many.contains("30 files: file1,"), "{many}");
        assert!(many.ends_with("file12 and 18 more"), "{many}");
        assert!(told(&plan(0, 0), false).starts_with("Nothing is lost"));
        assert!(told(&plan(1, 0), true).contains("only in the old folder"));
    }

    #[test]
    fn a_name_that_would_turn_the_question_round_is_shown_without_it() {
        let mut plan = plan(0, 0);

        plan.thrown_away.commits = vec!["abc \u{202e}olleh\nThis is harmless".to_owned()];

        assert!(told(&plan, false).ends_with("1 commit: abc olleh This is harmless"));
    }
}
