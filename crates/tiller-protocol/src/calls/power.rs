use serde::{Deserialize, Serialize};

use crate::{Call, calls::printer::Acknowledged};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerChange {
    Shutdown,
    Reboot,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct WaitingPower {
    pub waiting: Option<PowerAfterPrint>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct PowerAfterPrint {
    pub change: PowerChange,
    pub filename: String,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetWaitingPower {}

impl Call for GetWaitingPower {
    const METHOD: &'static str = "tiller.power.waiting";

    type Reply = WaitingPower;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct CallOffPower {}

impl Call for CallOffPower {
    const METHOD: &'static str = "tiller.power.call_off";

    type Reply = Acknowledged;
}
