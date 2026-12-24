use std::collections::BTreeMap;

use crate::{
    MachineDeed,
    files::FileReading,
    machine::ComputerReading,
    queue::{QueueErrand, QueueReading},
    setup::SetupReading,
    ticket::Settle,
};

pub enum Pending {
    Caller(Box<dyn Settle>),
    Own(Step),
    Deletion {
        id: String,
        caller: Box<dyn Settle>,
    },
    ConfigSave {
        caller: Box<dyn Settle>,
    },
    PriceWrite {
        takes_away: bool,
        caller: Box<dyn Settle>,
    },
    FileTask {
        batch: i64,
        about: String,
    },
    QueueTask {
        ticket: i64,
        errand: QueueErrand,
        caller: Box<dyn Settle>,
    },
    SetUp {
        caller: Box<dyn Settle>,
    },
    PutAside {
        caller: Box<dyn Settle>,
    },
    Machine {
        deed: MachineDeed,
        caller: Box<dyn Settle>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Identify { shows_a_key: bool },
    LogIn,
    Renew,
    LogOut,
    ServerInfo,
    PrinterInfo,
    ReasonKlipperIsNotReady,
    ListObjects,
    Subscribe,
    ServerConfig,
    SystemInfo,
    GcodeHelp,
    TemperatureStore,
    GcodeStore,
    Metadata { file: String },
    PutBack,
    Prints,
    PrintTotals,
    OnePrint,
    Prices,
    WaitingPower,
    Files(FileReading),
    FileCheck { file: String },
    Queue(QueueReading),
    Setup(SetupReading),
    Computer(ComputerReading),
}

impl Step {
    fn is_about_klipper(&self) -> bool {
        !matches!(
            self,
            Self::Prints
                | Self::PrintTotals
                | Self::OnePrint
                | Self::Prices
                | Self::Files(_)
                | Self::Queue(_)
                | Self::Setup(_)
                | Self::Computer(_)
        )
    }
}

#[derive(Default)]
pub struct PendingCalls {
    last_id: i64,
    waiting: BTreeMap<i64, Pending>,
}

impl PendingCalls {
    pub fn next_id(&mut self) -> i64 {
        self.last_id += 1;
        self.last_id
    }

    pub fn insert(&mut self, id: i64, pending: Pending) {
        self.waiting.insert(id, pending);
    }

    pub fn take(&mut self, id: i64) -> Option<Pending> {
        self.waiting.remove(&id)
    }

    pub fn forget_own(&mut self) {
        self.waiting
            .retain(|_, pending| !matches!(pending, Pending::Own(step) if step.is_about_klipper()));
    }

    pub fn take_all(&mut self) -> BTreeMap<i64, Pending> {
        std::mem::take(&mut self.waiting)
    }
}
