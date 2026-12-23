use std::time::Duration;

use tiller_protocol::calls::notices::NoticeEvent;
use tiller_store::Ending;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WhyPaused {
    FilamentOut { sensor: String },
    DisplaySays(String),
    NotTold,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spent {
    pub time: Duration,
    pub filament: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Happening {
    Ended {
        file: String,
        how: Ending,
        klippers_words: String,
        spent: Spent,
        ago: Option<Duration>,
    },
    Paused {
        file: String,
        why: WhyPaused,
        spent: Spent,
    },
    FirstLayerDone {
        file: String,
        spent: Spent,
    },
    ShareReached {
        file: String,
        above: u8,
        now_at: u8,
        spent: Spent,
    },
    KlipperShutDown {
        klippers_words: String,
    },
    QueueWaits {
        why: String,
    },
    MacroSays {
        receiver: String,
        message: String,
    },
    Tried,
}

impl Happening {
    pub fn file(&self) -> Option<&str> {
        match self {
            Self::Ended { file, .. }
            | Self::Paused { file, .. }
            | Self::FirstLayerDone { file, .. }
            | Self::ShareReached { file, .. } => Some(file),

            Self::KlipperShutDown { .. }
            | Self::QueueWaits { .. }
            | Self::MacroSays { .. }
            | Self::Tried => None,
        }
    }

    pub fn spent(&self) -> Option<Spent> {
        match self {
            Self::Ended { spent, .. }
            | Self::Paused { spent, .. }
            | Self::FirstLayerDone { spent, .. }
            | Self::ShareReached { spent, .. } => Some(*spent),

            Self::KlipperShutDown { .. }
            | Self::QueueWaits { .. }
            | Self::MacroSays { .. }
            | Self::Tried => None,
        }
    }

    pub fn events(&self) -> &'static [NoticeEvent] {
        match self {
            Self::Ended { how, .. } => match how {
                Ending::Completed => &[NoticeEvent::Finished],
                Ending::Cancelled => &[NoticeEvent::Cancelled],
                Ending::KlippyShutdown => &[NoticeEvent::Failed, NoticeEvent::Shutdown],

                Ending::Error | Ending::KlippyDisconnect | Ending::Interrupted => {
                    &[NoticeEvent::Failed]
                }
            },

            Self::Paused { .. } => &[NoticeEvent::Paused],
            Self::FirstLayerDone { .. } => &[NoticeEvent::FirstLayer],
            Self::ShareReached { .. } => &[NoticeEvent::Share],
            Self::KlipperShutDown { .. } => &[NoticeEvent::Shutdown],
            Self::QueueWaits { .. } => &[NoticeEvent::QueueWaits],
            Self::MacroSays { .. } | Self::Tried => &[],
        }
    }

    pub fn is_heard_at_night(&self) -> bool {
        self.events()
            .iter()
            .any(|event| matches!(event, NoticeEvent::Failed | NoticeEvent::Shutdown))
    }
}
