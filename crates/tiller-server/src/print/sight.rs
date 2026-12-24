use tiller_firmware::Snapshot;
use tiller_protocol::{
    KlippyState,
    objects::{PRINT_STATS, PrintStats},
};

use super::{file_shown_in, memory::Told};

#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub file: String,
    pub stats: PrintStats,
    pub eventtime: f64,
}

impl Reading {
    pub fn start_by_klippers_clock(&self) -> f64 {
        self.eventtime - self.stats.total_duration
    }

    fn of(snapshot: &Snapshot) -> Option<Self> {
        let stats = snapshot.status.read::<PrintStats>(PRINT_STATS)?;
        let file = file_shown_in(&snapshot.status)
            .and_then(|file| file.into_os_string().into_string().ok())
            .unwrap_or_else(|| stats.filename.clone());

        Some(Self {
            file,
            stats,
            eventtime: snapshot.eventtime,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Sight {
    Printing(Reading),
    NotPrinting {
        klipper: KlippyState,
        last: Option<Reading>,
    },
    LetGo,
    Unclear,
}

impl Sight {
    pub fn shown_by(snapshot: &Snapshot) -> Self {
        Self::of(snapshot, false)
    }

    pub(super) fn of(snapshot: &Snapshot, was_let_go: bool) -> Self {
        match Told::by(snapshot) {
            Told::Print(_) => Reading::of(snapshot).map_or(Self::Unclear, Self::Printing),

            Told::NoPrint => Self::NotPrinting {
                klipper: told_state_of(snapshot),
                last: (snapshot.state == KlippyState::Ready)
                    .then(|| Reading::of(snapshot))
                    .flatten(),
            },

            Told::OutOfReach if was_let_go => Self::LetGo,
            Told::NotYet | Told::OutOfReach => Self::Unclear,
        }
    }
}

fn told_state_of(snapshot: &Snapshot) -> KlippyState {
    match (snapshot.state, &snapshot.info) {
        (KlippyState::Disconnected, Some(info)) => info.state,
        (state, _) => state,
    }
}
