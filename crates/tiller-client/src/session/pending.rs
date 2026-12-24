use std::{
    collections::BTreeMap,
    sync::{OnceLock, Weak},
};

use tiller_protocol::{Call, Secret, calls::timelapse::RenderTimelapse};

use super::{extent::Extent, keeping::Keeping, turns::Subject};
use crate::{
    MachineDeed, UpdateDeed,
    cameras::CameraReading,
    files::FileReading,
    machine::ComputerReading,
    queue::{QueueErrand, QueueReading},
    receivers::ReceiverDeed,
    sensors::Reading as SensorReading,
    settings::OtherApp,
    setup::SetupReading,
    spools::SpoolsReading,
    ticket::Settle,
    timelapse::{SettingWaits, TimelapseReading},
    updates::UpdatesReading,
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
    Keeping(Keeping),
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
    Timelapse {
        ticket: i64,
        caller: Box<dyn Settle>,
    },
    TimelapseSettings(Vec<SettingWaits>),
    Camera {
        caller: Box<dyn Settle>,
    },
    CameraErrand,
    User {
        caller: Box<dyn Settle>,
        show: Option<Weak<OnceLock<Secret>>>,
    },
    Spool {
        caller: Box<dyn Settle>,
    },
    Lights {
        ticket: i64,
        draft: Option<u64>,
        caller: Box<dyn Settle>,
    },
    LightsPreview,
    Receiver {
        ticket: i64,
        deed: ReceiverDeed,
        caller: Box<dyn Settle>,
        subject: Option<Subject>,
    },
    Update {
        deed: UpdateDeed,
        caller: Box<dyn Settle>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Identify {
        shows_a_key: bool,
    },
    LogIn,
    Renew,
    LogOut,
    #[cfg(not(target_arch = "wasm32"))]
    PrinterProof(tiller_protocol::calls::access::ProveIdentity),
    ServerInfo,
    PrinterInfo,
    ReasonKlipperIsNotReady,
    ListObjects,
    Subscribe(Extent),
    ServerConfig,
    SystemInfo,
    GcodeHelp,
    TemperatureStore,
    GcodeStore,
    Metadata {
        file: String,
    },
    PutBack,
    Prints,
    PrintTotals,
    OnePrint,
    Prices,
    Settings,
    PresetsOf(OtherApp),
    WaitingPower,
    Files(FileReading),
    FileCheck {
        file: String,
    },
    Queue(QueueReading),
    Setup(SetupReading),
    Computer(ComputerReading),
    Timelapse(TimelapseReading),
    Updates(UpdatesReading),
    Cameras(CameraReading),
    Spools(SpoolsReading),
    Lights,
    Sensors(SensorReading),
    Receivers,
    Users,
}

impl Step {
    pub fn is_part_of_everything(&self) -> bool {
        matches!(
            self,
            Self::ReasonKlipperIsNotReady
                | Self::ListObjects
                | Self::Subscribe(_)
                | Self::GcodeHelp
                | Self::TemperatureStore
                | Self::GcodeStore
                | Self::Settings
                | Self::Sensors(_)
        )
    }

    fn is_about_klipper(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if matches!(self, Self::PrinterProof(_)) {
            return false;
        }

        !matches!(
            self,
            Self::Prints
                | Self::PrintTotals
                | Self::OnePrint
                | Self::Prices
                | Self::Settings
                | Self::PresetsOf(_)
                | Self::Files(_)
                | Self::FileCheck { .. }
                | Self::Queue(_)
                | Self::Setup(_)
                | Self::Computer(_)
                | Self::Timelapse(_)
                | Self::Updates(_)
                | Self::Cameras(_)
                | Self::Users
                | Self::Spools(_)
                | Self::Lights
                | Self::Sensors(_)
                | Self::Receivers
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

    pub fn is_awaiting(&self, is_meant: impl Fn(&Step) -> bool) -> bool {
        self.waiting
            .values()
            .any(|pending| matches!(pending, Pending::Own(step) if is_meant(step)))
    }

    pub fn forget_own(&mut self) {
        self.waiting
            .retain(|_, pending| !matches!(pending, Pending::Own(step) if step.is_about_klipper()));
    }

    pub fn take_renders(&mut self) -> Vec<(i64, Box<dyn Settle>)> {
        let is_a_render = |pending: &mut Pending| {
            matches!(
                pending,
                Pending::Timelapse { caller, .. } if caller.method() == RenderTimelapse::METHOD
            )
        };

        self.waiting
            .extract_if(.., |_, pending| is_a_render(pending))
            .filter_map(|(_, pending)| match pending {
                Pending::Timelapse { ticket, caller } => Some((ticket, caller)),
                _ => None,
            })
            .collect()
    }

    pub fn take_all(&mut self) -> BTreeMap<i64, Pending> {
        std::mem::take(&mut self.waiting)
    }
}
