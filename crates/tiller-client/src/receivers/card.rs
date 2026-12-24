use tiller_protocol::calls::notices::AddReceiver;

use super::{ReceiverDeed, row::refusal};
use crate::{Action, ReceiverRow, Session};

#[derive(Clone, Debug, PartialEq)]
pub struct ShownReceivers {
    pub rows: Vec<ReceiverRow>,
    pub nothing: Option<&'static str>,
    pub problem: Option<String>,
    pub set_up: Action,
    pub refused: Option<String>,
}

impl ShownReceivers {
    pub const TITLE: &str = "Notices";
    pub const ABOUT: &str =
        "Your phone is told when a print ends, fails or pauses, with no app of ours open.";
    pub const NOTHING: &str = "Nobody is told yet. ntfy is a free app that needs no account.";
    pub const SET_UP: &str = "Set up notices on a phone";
    pub const ANOTHER: &str = "Another service";
    pub const TRY_AGAIN: &str = "Try again";

    pub fn of(session: &Session) -> Option<Self> {
        let receivers = session.receivers();

        if !receivers.is_served() || (!receivers.is_known() && receivers.problem().is_none()) {
            return None;
        }

        let set_up = Action::from(ReceiverDeed::Add(Box::<AddReceiver>::default()));
        let rows = ReceiverRow::all(session);
        let nothing = (receivers.is_known() && rows.is_empty()).then_some(Self::NOTHING);

        Some(Self {
            refused: refusal(session, &set_up),
            problem: receivers
                .problem()
                .map(|problem| format!("The receivers could not be read: {problem}")),
            rows,
            nothing,
            set_up,
        })
    }
}
