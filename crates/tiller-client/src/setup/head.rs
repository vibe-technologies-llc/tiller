use tiller_protocol::calls::macros::{MacroSetup, MacrosState, SectionState};

use super::{as_a_sentence, in_a_row, lacking, outdated, store::Outcome};
use crate::{Session, Tone};

const NOTHING_CHANGED: &str = "Nothing was changed";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupHead {
    pub tone: Tone,
    pub headline: &'static str,
    pub words: String,
    pub offers_a_restart: bool,
    pub tells_an_outcome: bool,
}

impl SetupHead {
    pub const TITLE: &str = "Set up Klipper";
    pub const OPEN: &str = "Open";
    pub const STATE: &str = "How it stands";
    pub const ABOUT: &str = "The macros and sections tiller works with, in Klipper's own \
                             configuration.";

    pub const NOT_ON_A_PHONE: &str = "Not in this app, since you should read what goes into Klipper's \
                                      configuration. Open the printer's website in a browser, on \
                                      this phone too, or the desktop app. It is under Machine there.";

    pub fn is_offered(session: &Session) -> bool {
        let setup = session.setup();

        !setup.is_absent() && (setup.shown().is_some() || session.has_component("tiller"))
    }

    pub fn of(session: &Session) -> Option<Self> {
        let setup = session.setup();
        let shown = setup.shown().filter(|shown| shown.trouble.is_none())?;

        Some(match setup.outcome() {
            Some(outcome) if outcome.is_done => Self::after_a_change(outcome),

            Some(outcome) => Self {
                tone: Tone::Warning,
                headline: NOTHING_CHANGED,
                words: format!("{} Below is how it stands now.", why_not(&outcome.words)),
                offers_a_restart: shown.needs_a_restart,
                tells_an_outcome: true,
            },

            None => Self::standing(shown),
        })
    }

    fn after_a_change(outcome: &Outcome) -> Self {
        let kept = match outcome.copies.len() {
            0 => String::new(),
            1 => format!(" What was there before is in {}.", outcome.copies[0]),
            _ => format!(
                " What was there before is in {}.",
                in_a_row(&outcome.copies)
            ),
        };

        Self {
            tone: Tone::Good,
            headline: "Klipper's configuration is changed",
            words: format!("{}{kept}", outcome.words),
            offers_a_restart: true,
            tells_an_outcome: true,
        }
    }

    fn standing(shown: &MacroSetup) -> Self {
        let says = |tone, headline, words: &str| Self {
            tone,
            headline,
            words: words.to_owned(),
            offers_a_restart: shown.needs_a_restart,
            tells_an_outcome: false,
        };

        if shown.needs_a_restart {
            return says(
                Tone::Warning,
                "Klipper has to restart",
                "What stands in its configuration is not yet what it runs.",
            );
        }

        if !lacking(shown).is_empty() {
            return says(
                Tone::Warning,
                "Klipper's configuration lacks something",
                "Below is what is missing, and each line that would put it right. Nothing is \
                 changed until you press.",
            );
        }

        if !outdated(shown).is_empty() {
            return says(
                Tone::Warning,
                "There are newer macros",
                "Below is each line that would change. Nothing is changed until you press.",
            );
        }

        if has_something_wrong(shown) {
            return says(
                Tone::Warning,
                "Something has to be put right by hand",
                "Below it says what, and why it is not done from here.",
            );
        }

        if cannot_see_everything(shown) {
            return says(
                Tone::Quiet,
                "Not everything can be seen",
                "What cannot be read is never taken for missing, so nothing is offered for it.",
            );
        }

        if !shown.start_macro.is_ready {
            return says(
                Tone::Quiet,
                "The macros are there, but no print calls them yet",
                "The lines for the start of a print are below. That macro is yours, so you write \
                 them in yourself.",
            );
        }

        says(Tone::Good, "Klipper has all that tiller needs", "")
    }
}

fn has_something_wrong(shown: &MacroSetup) -> bool {
    let is_wrong = |state| matches!(state, MacrosState::Twice | MacrosState::Missing);

    shown.macros.iter().any(|standing| {
        is_wrong(standing.state)
            && !(standing.is_optional && standing.state == MacrosState::Missing)
    }) || shown
        .sections
        .iter()
        .any(|section| section.state == SectionState::Missing)
}

fn cannot_see_everything(shown: &MacroSetup) -> bool {
    shown
        .macros
        .iter()
        .any(|standing| standing.state == MacrosState::OutOfSight)
        || shown
            .sections
            .iter()
            .any(|section| section.state == SectionState::OutOfSight)
}

fn why_not(words: &str) -> String {
    let bare = words
        .strip_prefix(NOTHING_CHANGED)
        .and_then(|rest| rest.strip_prefix(": "))
        .unwrap_or(words);

    as_a_sentence(bare)
}
