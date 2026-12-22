use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Call, StatusTree};

pub type ObjectSelection = BTreeMap<String, Option<Vec<String>>>;

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct EmergencyStop {}

impl Call for EmergencyStop {
    const METHOD: &'static str = "printer.emergency_stop";

    type Reply = Acknowledged;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Acknowledged {
    #[serde(rename = "ok")]
    Ok,
}

#[derive(Clone, Debug, Serialize)]
pub struct RunGcode {
    pub script: String,
}

impl Call for RunGcode {
    const METHOD: &'static str = "printer.gcode.script";

    type Reply = Acknowledged;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ListObjects {}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ObjectList {
    pub objects: Vec<String>,
}

impl Call for ListObjects {
    const METHOD: &'static str = "printer.objects.list";

    type Reply = ObjectList;
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SubscribeObjects {
    pub objects: ObjectSelection,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ObjectStatus {
    pub eventtime: f64,
    pub status: StatusTree,
}

impl Call for SubscribeObjects {
    const METHOD: &'static str = "printer.objects.subscribe";

    type Reply = ObjectStatus;
}
