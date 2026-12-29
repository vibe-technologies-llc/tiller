use std::fmt;

use crate::{ShownButton, ShownTone};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterTransferId {
    Upload { number: u64 },
    Download { number: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterTransferTrouble {
    Lost,
    Unreadable,
    Unwritable,
    NoRoom,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct PrinterFormField {
    pub name: String,
    pub value: String,
}

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct PrinterHaul {
    pub id: PrinterTransferId,
    pub address: String,
    pub name: String,
    pub fields: Vec<PrinterFormField>,
    pub needs_a_token: bool,
}

impl fmt::Debug for PrinterHaul {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PrinterHaul")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("fields", &self.fields)
            .field("needs_a_token", &self.needs_a_token)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterPack {
    Ready { haul: PrinterHaul },
    Refused { id: PrinterTransferId },
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownTransferRow {
    pub id: PrinterTransferId,
    pub name: String,
    pub words: String,
    pub fraction: Option<f64>,
    pub tone: ShownTone,
    pub can_be_called_off: bool,
    pub print: Option<ShownButton>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownTransfers {
    pub words: String,
    pub is_busy: bool,
    pub rows: Vec<ShownTransferRow>,
}
