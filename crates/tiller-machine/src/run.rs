use tiller_protocol::calls::machine::ServiceState;

use crate::Service;

const STATES_OF_A_STOPPED_UNIT: [&str; 2] = ["inactive", "failed"];
const STATE_OF_A_STOPPING_UNIT: &str = "deactivating";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceRun {
    pub unit: String,
    pub run: String,
    pub boot: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterTheRun {
    NothingSince(Service),
    RunsNow,
    RanAgain,
    AnotherBoot,
    Uninstalled,
}

pub fn is_stopped(state: &ServiceState) -> bool {
    STATES_OF_A_STOPPED_UNIT.contains(&&*state.active_state)
}

pub fn is_stopped_or_stopping(state: &ServiceState) -> bool {
    is_stopped(state) || state.active_state == STATE_OF_A_STOPPING_UNIT
}
