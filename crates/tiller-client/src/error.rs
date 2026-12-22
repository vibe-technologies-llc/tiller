use thiserror::Error;
use tiller_protocol::IncomingError;

use crate::Reason;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("nothing is sent while the printer is not connected")]
    NotConnected,
    #[error("the action is not offered: {0}")]
    NotOffered(Reason),
    #[error("the call could not be written")]
    Unwritable(#[source] serde_json::Error),
    #[error("a frame from the server could not be read")]
    Unreadable(#[from] IncomingError),
}
