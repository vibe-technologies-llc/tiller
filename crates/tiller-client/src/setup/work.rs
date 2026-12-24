use tiller_protocol::calls::macros::{SetUpMacros, SetupStep};

use super::{SetupReason, in_a_row, store::chosen_in};
use crate::{
    Action, Effect, Offer, Question, Reason, Session, action::server_listens, format::counted,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SetupWork {
    token: String,
    steps: Vec<SetupStep>,
    changed: Vec<String>,
    edited: Vec<String>,
}

impl SetupWork {
    pub const LABEL: &str = "Change the configuration";

    pub fn as_shown(session: &Session) -> Action {
        let work = session.setup().shown().map_or_default(|shown| {
            let edited = shown
                .steps
                .iter()
                .filter(|offered| offered.is_chosen && offered.needs_a_yes)
                .map(|offered| offered.step.name.clone())
                .collect();

            Self {
                token: shown.token.clone(),
                steps: chosen_in(shown),
                changed: shown
                    .changes
                    .iter()
                    .map(|change| change.path.clone())
                    .collect(),
                edited,
            }
        });

        Action::SetUp(work)
    }

    pub fn is_awaited_by(&self, session: &Session) -> bool {
        self.refusal(session) == Some(SetupReason::BeingWorkedOut.into())
    }

    pub(crate) fn call(self) -> SetUpMacros {
        SetUpMacros {
            token: self.token,
            steps: self.steps,
        }
    }

    pub(crate) fn offer(&self, session: &Session) -> Offer {
        match (self.refusal(session), self.question()) {
            (Some(reason), _) => Offer::Refused(reason),
            (None, Some(question)) => Offer::Ask(question),
            (None, None) => Offer::Ready,
        }
    }

    pub(crate) fn effect(&self, session: &Session) -> Result<Effect, Reason> {
        if let Some(reason) = self.refusal(session) {
            return Err(reason);
        }

        Ok(Effect {
            title: "Change Klipper's configuration?".to_owned(),
            words: format!(
                "{} changed: {}.",
                counted(self.changed.len(), "file"),
                in_a_row(&self.changed)
            ),
            script: None,
        })
    }

    fn refusal(&self, session: &Session) -> Option<Reason> {
        let setup = session.setup();

        if let Err(reason) = server_listens(session.phase()) {
            return Some(reason);
        }

        if setup.is_absent() {
            return Some(SetupReason::NotServed.into());
        }

        let Some(shown) = setup.shown() else {
            return Some(Reason::StillReading);
        };

        if setup.is_being_worked_out() {
            return Some(SetupReason::BeingWorkedOut.into());
        }

        if shown.token != self.token || chosen_in(shown) != self.steps {
            return Some(SetupReason::Changed.into());
        }

        shown
            .changes
            .is_empty()
            .then(|| SetupReason::NothingToChange.into())
    }

    fn question(&self) -> Option<Question> {
        if self.edited.is_empty() {
            return None;
        }

        let names = in_a_row(&self.edited);

        Some(Question {
            title: format!("Replace {names}?"),
            consequence: "Somebody edited it. What was changed in it no longer works from then \
                          on. The file as it is now stays beside the new one, as a copy."
                .to_owned(),
            yes: "Replace".to_owned(),
            no: "Back".to_owned(),
            is_provisional: false,
        })
    }
}
