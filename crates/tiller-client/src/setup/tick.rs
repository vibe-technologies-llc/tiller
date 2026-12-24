use tiller_protocol::calls::macros::{OfferedStep, SetupStep};

use super::as_a_sentence;
use crate::Session;

const ASKED_AGAIN: &str = "You are asked once more before this is done.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupTick {
    pub step: SetupStep,
    pub words: String,
    pub note: Option<String>,
    pub is_on: bool,
    pub refused: Option<String>,
}

impl SetupTick {
    pub const TITLE: &str = "What can be put right";
    pub const NOTHING: &str = "There is nothing to put right from here.";

    pub fn all(session: &Session) -> Vec<Self> {
        let setup = session.setup();

        setup.shown().map_or_default(|shown| {
            shown
                .steps
                .iter()
                .map(|offered| Self::of(offered, setup.is_ticked(&offered.step)))
                .collect()
        })
    }

    fn of(offered: &OfferedStep, is_ticked: bool) -> Self {
        let refused = offered
            .refused
            .as_deref()
            .map(|reason| as_a_sentence(&format!("Not possible: {reason}")));

        Self {
            step: offered.step.clone(),
            words: offered.words.clone(),
            note: offered.needs_a_yes.then(|| ASKED_AGAIN.to_owned()),
            is_on: is_ticked && refused.is_none(),
            refused,
        }
    }
}
