use std::sync::Arc;

use tiller_client::{Action, ReceiverDeed};
use tiller_protocol::calls::notices::AddReceiver;

use super::carried::CarriedDeed;

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum PrinterReceiverDeed {
    SetUp,
    Switch { id: String, is_on: bool },
    Test { id: String },
    Remove { id: String, name: String },
    AsShown { deed: Arc<CarriedDeed> },
}

impl PrinterReceiverDeed {
    pub(super) fn action(&self) -> Action {
        Action::Receiver(match self {
            Self::SetUp => ReceiverDeed::Add(Box::<AddReceiver>::default()),
            Self::Switch { id, is_on } => ReceiverDeed::Switch {
                id: id.clone(),
                is_on: *is_on,
            },
            Self::Test { id } => ReceiverDeed::Test { id: id.clone() },
            Self::Remove { id, name } => ReceiverDeed::Remove {
                id: id.clone(),
                name: name.clone(),
            },
            Self::AsShown { deed } => return deed.action(),
        })
    }
}

impl From<ReceiverDeed> for PrinterReceiverDeed {
    fn from(deed: ReceiverDeed) -> Self {
        match deed {
            ReceiverDeed::Add(add) if *add == AddReceiver::default() => Self::SetUp,
            ReceiverDeed::Switch { id, is_on } => Self::Switch { id, is_on },
            ReceiverDeed::Test { id } => Self::Test { id },
            ReceiverDeed::Remove { id, name } => Self::Remove { id, name },

            ReceiverDeed::Add(_) | ReceiverDeed::Change(_) => Self::AsShown {
                deed: CarriedDeed::holding(Action::Receiver(deed)),
            },
        }
    }
}
