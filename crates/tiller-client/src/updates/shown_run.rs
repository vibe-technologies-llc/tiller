use super::{
    UpdateDeed,
    run::{Ending, Run, capital},
};
use crate::{Phase, Session, Tone};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownRun {
    pub headline: String,
    pub tone: Tone,
    pub words: String,
    pub earlier: Option<String>,
    pub lines: Vec<String>,
    pub is_under_way: bool,
}

impl ShownRun {
    pub const STEPS: &str = "Steps";

    pub fn of(session: &Session) -> Option<Self> {
        let updates = session.updates();
        let run = updates.run();

        if let Some(run) = run.filter(|run| run.is_under_way()) {
            return Some(Self::under_way(run, session.phase()));
        }

        if let Some(deed) = updates.waits_for_its_first_step() {
            return Some(Self::begins(&deed.under_way(), ""));
        }

        if updates.is_busy() && !run.is_some_and(Run::has_really_ended) {
            return Some(Self::begins(
                "the server is at work on updates",
                "It began before this app looked. The steps show here as they come.",
            ));
        }

        run.map(Self::ended)
    }

    fn begins(headline: &str, words: &str) -> Self {
        Self {
            headline: capital(headline),
            tone: Tone::Quiet,
            words: words.to_owned(),
            earlier: None,
            lines: Vec::new(),
            is_under_way: true,
        }
    }

    fn under_way(run: &Run, phase: Phase) -> Self {
        let is_away = matches!(phase, Phase::Offline | Phase::Refused);

        let (headline, tone, words) = match (run.is_out_of_sight(), is_away) {
            (false, _) => (run.end_in_words(), Tone::Quiet, ""),

            (true, true) => (
                capital(&format!("{} went on out of sight", run.work().as_a_thing())),
                Tone::Warning,
                "The connection was lost. How it stands is read once the server answers again.",
            ),

            (true, false) => (
                run.end_in_words(),
                Tone::Quiet,
                "The connection was lost meanwhile, so some of its steps are missing here.",
            ),
        };

        Self {
            headline,
            tone,
            words: words.to_owned(),
            is_under_way: true,
            ..Self::with_the_lines_of(run)
        }
    }

    fn ended(run: &Run) -> Self {
        Self {
            headline: run.end_in_words(),
            tone: run.ending().map_or(Tone::Quiet, Ending::tone),
            words: match run.ending() {
                Some(Ending::Unseen) => {
                    "The connection was lost meanwhile. What the server says of it now is below."
                        .to_owned()
                }

                _ => run.last_words().to_owned(),
            },
            ..Self::with_the_lines_of(run)
        }
    }

    fn with_the_lines_of(run: &Run) -> Self {
        Self {
            headline: String::new(),
            tone: Tone::Quiet,
            words: String::new(),
            earlier: match run.left_out() {
                0 => None,
                1 => Some("1 earlier line is left out here.".to_owned()),
                count => Some(format!("{count} earlier lines are left out here.")),
            },
            lines: run.lines().cloned().collect(),
            is_under_way: false,
        }
    }
}

impl UpdateDeed {
    pub(super) fn under_way(&self) -> String {
        self.work().map_or_else(
            || "the server looks for updates".to_owned(),
            |work| work.under_way(),
        )
    }
}
