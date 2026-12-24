use std::fmt;

use crate::Reason;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueueReason {
    Empty,
    Changed,
    PausedAlready,
    BeingStarted(String),
    OnlyToTheFront,
    OnlyAtTheEnd,
    NeverByItself,
}

impl fmt::Display for QueueReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let words = match self {
            Self::Empty => "Nothing is lined up",
            Self::Changed => "The queue was changed meanwhile",
            Self::PausedAlready => "The queue is paused already",
            Self::OnlyToTheFront => "This server moves a print only to the front",
            Self::OnlyAtTheEnd => "This server adds a print only at the end",

            Self::NeverByItself => {
                "This queue does not go on by itself. Start it once the print is over"
            }

            Self::BeingStarted(name) => return write!(formatter, "{name} is being started"),
        };

        formatter.write_str(words)
    }
}

impl From<QueueReason> for Reason {
    fn from(reason: QueueReason) -> Self {
        Self::Queue(reason)
    }
}
