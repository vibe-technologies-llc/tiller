use tiller_protocol::objects::JobState;

use super::SpoolReason;
use crate::{Action, Effect, Offer, Question, Reason, Session, action::server_listens};

const WHAT_IS_TAKEN: &str =
    "What is used from then on is taken off the other spool, not off the one before.";
const NOTHING_IS_COUNTED: &str = "What is used from then on is not counted.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpoolDeed {
    Choose { id: i64, name: String },
    TakeAway,
}

impl SpoolDeed {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Choose { .. } => "Choose spool",
            Self::TakeAway => "No spool",
        }
    }

    pub(crate) fn spool(&self) -> Option<i64> {
        match self {
            Self::Choose { id, .. } => Some(*id),
            Self::TakeAway => None,
        }
    }

    pub(crate) fn offer(&self, session: &Session) -> Offer {
        match (self.refused(session), self.question(session)) {
            (Some(reason), _) => Offer::Refused(reason),
            (None, Some(question)) => Offer::Ask(question),
            (None, None) => Offer::Ready,
        }
    }

    pub(crate) fn effect(&self, session: &Session) -> Result<Effect, Reason> {
        if let Some(reason) = self.refused(session) {
            return Err(reason);
        }

        let (title, words) = match self.question(session) {
            Some(question) => (question.title, question.consequence),
            None => (format!("{}?", self.label()), String::new()),
        };

        Ok(Effect {
            title,
            words,
            script: None,
        })
    }

    fn refused(&self, session: &Session) -> Option<Reason> {
        if let Err(reason) = server_listens(session.phase()) {
            return Some(reason);
        }

        let spools = session.spools();

        let reason = if !spools.is_served() {
            SpoolReason::NoSpoolman
        } else if !spools.is_known() {
            SpoolReason::NotReadYet
        } else if let Some(reason) = SpoolReason::of_the_connection(spools.connected()) {
            reason
        } else if spools.active() != self.spool() {
            return None;
        } else if self.spool().is_some() {
            SpoolReason::ChosenAlready
        } else {
            SpoolReason::NoneChosenAlready
        };

        Some(reason.into())
    }

    fn question(&self, session: &Session) -> Option<Question> {
        let printer = session.printer();

        if printer.job().state != JobState::Printing || printer.is_paused() {
            return None;
        }

        let (title, consequence, yes) = match self {
            Self::Choose { name, .. } => (
                format!("Change to {name} during this print?"),
                WHAT_IS_TAKEN,
                "Change spool",
            ),

            Self::TakeAway => (
                "Choose no spool during this print?".to_owned(),
                NOTHING_IS_COUNTED,
                "No spool",
            ),
        };

        Some(Question {
            title,
            consequence: consequence.to_owned(),
            yes: yes.to_owned(),
            no: "Leave it".to_owned(),
            is_provisional: false,
        })
    }
}

impl From<SpoolDeed> for Action {
    fn from(deed: SpoolDeed) -> Self {
        Self::Spool(deed)
    }
}

impl From<SpoolReason> for Reason {
    fn from(reason: SpoolReason) -> Self {
        Self::Spool(reason)
    }
}
