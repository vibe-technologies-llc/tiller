use thiserror::Error;
use tiller_protocol::IncomingError;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("nothing is sent while the printer is not connected")]
    NotConnected,
    #[error("the call could not be written")]
    Unwritable(#[source] serde_json::Error),
    #[error("a frame from the server could not be read")]
    Unreadable(#[from] IncomingError),
}
