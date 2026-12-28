use tiller_client::{Offer, Question};

use crate::PrinterAction;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownQuestion {
    pub title: String,
    pub consequence: String,
    pub yes: String,
    pub no: String,
    pub is_provisional: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownOffer {
    pub label: String,
    pub refused: Option<String>,
    pub question: Option<ShownQuestion>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownButton {
    pub action: PrinterAction,
    pub label: String,
    pub refused: Option<String>,
    pub is_waiting: bool,
}

impl ShownButton {
    pub(crate) fn hold_back(&mut self, words: &str) {
        self.action = PrinterAction::HeldBack {
            label: self.label.clone(),
            words: words.to_owned(),
        };
        self.refused = Some(words.to_owned());
    }
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Pressed {
    Sent,
    Asks { question: ShownQuestion },
    Refused { reason: String },
}

impl ShownOffer {
    pub(crate) fn of(label: String, offer: &Offer) -> Self {
        Self {
            label,
            refused: offer.reason().map(ToString::to_string),
            question: offer.question().cloned().map(Into::into),
        }
    }
}

impl From<ShownQuestion> for Question {
    fn from(shown: ShownQuestion) -> Self {
        Self {
            title: shown.title,
            consequence: shown.consequence,
            yes: shown.yes,
            no: shown.no,
            is_provisional: shown.is_provisional,
        }
    }
}

impl From<Question> for ShownQuestion {
    fn from(question: Question) -> Self {
        Self {
            title: question.title,
            consequence: question.consequence,
            yes: question.yes,
            no: question.no,
            is_provisional: question.is_provisional,
        }
    }
}
