use tiller_protocol::calls::notices::{AddReceiver, ChangeReceiver};

use super::{ReceiverReason, store::TestState};
use crate::{Action, Effect, Offer, Question, Reason, Session, action::server_listens};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReceiverDeed {
    Add(Box<AddReceiver>),
    Change(Box<ChangeReceiver>),
    Switch { id: String, is_on: bool },
    Test { id: String },
    Remove { id: String, name: String },
}

impl ReceiverDeed {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Add(_) => "Add",
            Self::Change(_) => "Save",
            Self::Switch { is_on: true, .. } => "Switch on",
            Self::Switch { is_on: false, .. } => "Switch off",
            Self::Test { .. } => "Send a test",
            Self::Remove { .. } => "Remove",
        }
    }

    pub(crate) fn offer(&self, session: &Session) -> Offer {
        match (self.refused(session), self.question()) {
            (Some(reason), _) => Offer::Refused(reason),
            (None, Some(question)) => Offer::Ask(question),
            (None, None) => Offer::Ready,
        }
    }

    pub(crate) fn effect(&self, session: &Session) -> Result<Effect, Reason> {
        if let Some(reason) = self.refused(session) {
            return Err(reason);
        }

        let (title, words) = match self.question() {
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

        let receivers = session.receivers();

        let reason = if !receivers.is_served() {
            Some(ReceiverReason::NotServed)
        } else if !receivers.is_known() {
            Some(ReceiverReason::NotReadYet)
        } else {
            match self {
                Self::Add(_) => None,
                Self::Change(change) => receivers.missing(&change.id),

                Self::Switch { id, .. } | Self::Remove { id, .. } => receivers.missing(id),

                Self::Test { id } => receivers.missing(id).or_else(|| {
                    (receivers.tested(id) == Some(&TestState::UnderWay))
                        .then_some(ReceiverReason::TestUnderWay)
                }),
            }
        };

        reason.map(Into::into)
    }

    fn question(&self) -> Option<Question> {
        let Self::Remove { name, .. } = self else {
            return None;
        };

        Some(Question {
            title: format!("Remove {name}?"),
            consequence: "Nothing is told to it any more. To be told there again it has to be set \
                          up anew."
                .to_owned(),
            yes: "Remove".to_owned(),
            no: "Keep".to_owned(),
            is_provisional: false,
        })
    }
}

impl From<ReceiverDeed> for Action {
    fn from(deed: ReceiverDeed) -> Self {
        Self::Receiver(deed)
    }
}

impl From<ReceiverReason> for Reason {
    fn from(reason: ReceiverReason) -> Self {
        Self::Receiver(reason)
    }
}
