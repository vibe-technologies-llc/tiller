use tiller_client::SpoolDeed;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterSpoolDeed {
    Choose { id: i64, name: String },
    TakeAway,
}

impl From<PrinterSpoolDeed> for SpoolDeed {
    fn from(deed: PrinterSpoolDeed) -> Self {
        match deed {
            PrinterSpoolDeed::Choose { id, name } => Self::Choose { id, name },
            PrinterSpoolDeed::TakeAway => Self::TakeAway,
        }
    }
}

impl From<SpoolDeed> for PrinterSpoolDeed {
    fn from(deed: SpoolDeed) -> Self {
        match deed {
            SpoolDeed::Choose { id, name } => Self::Choose { id, name },
            SpoolDeed::TakeAway => Self::TakeAway,
        }
    }
}
