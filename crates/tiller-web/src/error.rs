use thiserror::Error;
use tiller_client::format;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum LinkError {
    #[error("the browser does not allow this connection")]
    NotAllowed,
    #[error("the server could not be reached")]
    Unreachable,
    #[error("the server did not answer in time")]
    TimedOut,
    #[error("the server closed the connection")]
    ServerLeft,
    #[error("the connection broke")]
    Broken,
    #[error("the server fell silent")]
    Silent,
    #[error("the server stopped taking what is sent to it")]
    NotReading,
}

impl LinkError {
    pub fn sentence(self) -> String {
        format::sentence(&self.to_string())
    }
}
