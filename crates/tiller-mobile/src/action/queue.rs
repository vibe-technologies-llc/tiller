use tiller_client::QueueWork;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterQueueWork {
    Order {
        name: String,
        seen: Vec<String>,
        wanted: Vec<String>,
        moved: Vec<String>,
    },
    Another {
        file: String,
        behind: String,
    },
    Fewer {
        id: String,
    },
    Remove {
        name: String,
        ids: Vec<String>,
    },
    Clear {
        ids: Vec<String>,
    },
    Pause,
    Start,
}

impl From<PrinterQueueWork> for QueueWork {
    fn from(work: PrinterQueueWork) -> Self {
        match work {
            PrinterQueueWork::Order {
                name,
                seen,
                wanted,
                moved,
            } => Self::Order {
                name,
                seen,
                wanted,
                moved,
            },

            PrinterQueueWork::Another { file, behind } => Self::Another { file, behind },
            PrinterQueueWork::Fewer { id } => Self::Fewer { id },
            PrinterQueueWork::Remove { name, ids } => Self::Remove { name, ids },
            PrinterQueueWork::Clear { ids } => Self::Clear { ids },
            PrinterQueueWork::Pause => Self::Pause,
            PrinterQueueWork::Start => Self::Start,
        }
    }
}

impl From<QueueWork> for PrinterQueueWork {
    fn from(work: QueueWork) -> Self {
        match work {
            QueueWork::Order {
                name,
                seen,
                wanted,
                moved,
            } => Self::Order {
                name,
                seen,
                wanted,
                moved,
            },

            QueueWork::Another { file, behind } => Self::Another { file, behind },
            QueueWork::Fewer { id } => Self::Fewer { id },
            QueueWork::Remove { name, ids } => Self::Remove { name, ids },
            QueueWork::Clear { ids } => Self::Clear { ids },
            QueueWork::Pause => Self::Pause,
            QueueWork::Start => Self::Start,
        }
    }
}
