use tiller_client::{MachineDeed, UpdateDeed};

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterMachineDeed {
    Reboot,
    ShutDown,
    RestartServer,
    StartService { name: String },
    StopService { name: String },
    RestartService { name: String },
    SwitchDevice { name: String, is_on: bool },
    RollKlippersLogOver,
    AskEndstops,
    LookForBoards { interface: String },
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterUpdateDeed {
    Look,
    Forward { name: String },
    Everything,
    Back { name: String },
    Recover { name: String, is_hard: bool },
}

impl From<PrinterMachineDeed> for MachineDeed {
    fn from(deed: PrinterMachineDeed) -> Self {
        match deed {
            PrinterMachineDeed::Reboot => Self::Reboot,
            PrinterMachineDeed::ShutDown => Self::ShutDown,
            PrinterMachineDeed::RestartServer => Self::RestartServer,
            PrinterMachineDeed::StartService { name } => Self::StartService { name },
            PrinterMachineDeed::StopService { name } => Self::StopService { name },
            PrinterMachineDeed::RestartService { name } => Self::RestartService { name },
            PrinterMachineDeed::SwitchDevice { name, is_on } => Self::SwitchDevice { name, is_on },
            PrinterMachineDeed::RollKlippersLogOver => Self::RollKlippersLogOver,
            PrinterMachineDeed::AskEndstops => Self::AskEndstops,
            PrinterMachineDeed::LookForBoards { interface } => Self::LookForBoards { interface },
        }
    }
}

impl From<MachineDeed> for PrinterMachineDeed {
    fn from(deed: MachineDeed) -> Self {
        match deed {
            MachineDeed::Reboot => Self::Reboot,
            MachineDeed::ShutDown => Self::ShutDown,
            MachineDeed::RestartServer => Self::RestartServer,
            MachineDeed::StartService { name } => Self::StartService { name },
            MachineDeed::StopService { name } => Self::StopService { name },
            MachineDeed::RestartService { name } => Self::RestartService { name },
            MachineDeed::SwitchDevice { name, is_on } => Self::SwitchDevice { name, is_on },
            MachineDeed::RollKlippersLogOver => Self::RollKlippersLogOver,
            MachineDeed::AskEndstops => Self::AskEndstops,
            MachineDeed::LookForBoards { interface } => Self::LookForBoards { interface },
        }
    }
}

impl From<PrinterUpdateDeed> for UpdateDeed {
    fn from(deed: PrinterUpdateDeed) -> Self {
        match deed {
            PrinterUpdateDeed::Look => Self::Look,
            PrinterUpdateDeed::Forward { name } => Self::Forward { name },
            PrinterUpdateDeed::Everything => Self::Everything,
            PrinterUpdateDeed::Back { name } => Self::Back { name },
            PrinterUpdateDeed::Recover { name, is_hard } => Self::Recover { name, is_hard },
        }
    }
}

impl From<UpdateDeed> for PrinterUpdateDeed {
    fn from(deed: UpdateDeed) -> Self {
        match deed {
            UpdateDeed::Look => Self::Look,
            UpdateDeed::Forward { name } => Self::Forward { name },
            UpdateDeed::Everything => Self::Everything,
            UpdateDeed::Back { name } => Self::Back { name },
            UpdateDeed::Recover { name, is_hard } => Self::Recover { name, is_hard },
        }
    }
}
