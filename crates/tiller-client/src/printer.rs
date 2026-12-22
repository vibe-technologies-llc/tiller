use tiller_protocol::{
    KlippyState, StatusTree,
    objects::{self, Heater, PrintStats, Toolhead},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Printer {
    klippy: KlippyState,
    status: StatusTree,
}

impl Printer {
    pub fn klippy(&self) -> KlippyState {
        self.klippy
    }

    pub fn status(&self) -> &StatusTree {
        &self.status
    }

    pub fn job(&self) -> PrintStats {
        self.status.read(objects::PRINT_STATS).unwrap_or_default()
    }

    pub fn toolhead(&self) -> Toolhead {
        self.status.read(objects::TOOLHEAD).unwrap_or_default()
    }

    pub fn heater(&self, name: &str) -> Option<Heater> {
        self.status.read(name)
    }

    pub(crate) fn set_klippy(&mut self, state: KlippyState) {
        self.klippy = state;

        if state == KlippyState::Disconnected {
            self.status.clear();
        }
    }

    pub(crate) fn merge(&mut self, delta: StatusTree) {
        self.status.merge(delta);
    }
}
