use thiserror::Error;

#[derive(Debug, Error)]
pub enum FirmwareError {
    #[error("Klippy Host not connected")]
    Disconnected,
    #[error("Klippy Disconnected")]
    HungUp,
    #[error("{message}")]
    Refused { message: String },
    #[error("{limit} calls are already waiting to be sent to klippy")]
    TooManyCalls { limit: usize },
    #[error("a message from klippy is not json")]
    Unreadable(#[from] serde_json::Error),
    #[error("{count} messages from klippy came faster than they were read and were lost")]
    Missed { count: u64 },
    #[error("Remote method ({name}) already registered")]
    RemoteMethodTaken { name: String },
}
