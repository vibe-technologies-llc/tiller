use tiller_protocol::calls::history::JobStatus;

use crate::Tone;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Outcome {
    UnderWay,
    Finished,
    Cancelled,
    Failed,
    KlipperShutDown,
    KlipperLost,
    CutOff,
    ServerStopped,
    Unknown,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Ending {
    Finished,
    Cancelled,
    Failed,
}

impl Outcome {
    pub const ALL_ENDED: [Self; 8] = [
        Self::Finished,
        Self::Cancelled,
        Self::Failed,
        Self::KlipperShutDown,
        Self::KlipperLost,
        Self::CutOff,
        Self::ServerStopped,
        Self::Unknown,
    ];

    pub fn words(self) -> &'static str {
        match self {
            Self::UnderWay => "Printing now",
            Self::Finished => "Finished",
            Self::Cancelled => "Cancelled",
            Self::Failed => "Failed",
            Self::KlipperShutDown => "Klipper shut down",
            Self::KlipperLost => "Klipper went away",
            Self::CutOff => "Cut off",
            Self::ServerStopped => "Server stopped",
            Self::Unknown => "Unknown end",
        }
    }

    pub fn why(self) -> &'static str {
        match self {
            Self::UnderWay => "Its time and filament are here once it has ended.",
            Self::Finished => "The file was printed to its end.",
            Self::Cancelled => "Somebody cancelled it.",
            Self::Failed => "Klipper stopped it with an error.",
            Self::KlipperShutDown => "Klipper shut down during the print.",
            Self::KlipperLost => "The link to Klipper broke during the print.",
            Self::CutOff => "It ended while nobody was watching, as when the power fails.",
            Self::ServerStopped => "The server was stopped during the print.",
            Self::Unknown => "The server tells an end this app does not know.",
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Self::UnderWay | Self::Finished => Tone::Good,
            Self::Cancelled | Self::Unknown => Tone::Quiet,
            Self::CutOff | Self::ServerStopped => Tone::Warning,
            Self::Failed | Self::KlipperShutDown | Self::KlipperLost => Tone::Danger,
        }
    }

    pub fn ending(self) -> Option<Ending> {
        match self {
            Self::UnderWay => None,
            Self::Finished => Some(Ending::Finished),
            Self::Cancelled => Some(Ending::Cancelled),

            Self::Failed
            | Self::KlipperShutDown
            | Self::KlipperLost
            | Self::CutOff
            | Self::ServerStopped
            | Self::Unknown => Some(Ending::Failed),
        }
    }
}

impl Ending {
    pub fn label(self) -> &'static str {
        match self {
            Self::Finished => "Finished",
            Self::Cancelled => "Cancelled",
            Self::Failed => "Failed or cut off",
        }
    }
}

impl From<JobStatus> for Outcome {
    fn from(status: JobStatus) -> Self {
        match status {
            JobStatus::InProgress => Self::UnderWay,
            JobStatus::Completed => Self::Finished,
            JobStatus::Cancelled => Self::Cancelled,
            JobStatus::Error => Self::Failed,
            JobStatus::KlippyShutdown => Self::KlipperShutDown,
            JobStatus::KlippyDisconnect => Self::KlipperLost,
            JobStatus::Interrupted => Self::CutOff,
            JobStatus::ServerExit => Self::ServerStopped,
            JobStatus::Unrecognised => Self::Unknown,
        }
    }
}
