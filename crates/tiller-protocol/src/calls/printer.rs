use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Call, KlippyState, StatusTree};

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
pub struct GetGcodeHelp {}

impl Call for GetGcodeHelp {
    const METHOD: &'static str = "printer.gcode.help";

    type Reply = BTreeMap<String, String>;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct QueryEndstops {}

impl Call for QueryEndstops {
    const METHOD: &'static str = "printer.query_endstops.status";

    type Reply = BTreeMap<String, String>;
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
pub struct QueryObjects {
    pub objects: ObjectSelection,
}

impl Call for QueryObjects {
    const METHOD: &'static str = "printer.objects.query";

    type Reply = ObjectStatus;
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

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct GetPrinterInfo {}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct PrinterInfo {
    pub state: KlippyState,
    #[serde(default)]
    pub state_message: String,
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub klipper_path: String,
    #[serde(default)]
    pub python_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_id: Option<i64>,
    #[serde(default)]
    pub log_file: String,
    #[serde(default)]
    pub config_file: String,
    #[serde(default)]
    pub software_version: String,
    #[serde(default)]
    pub cpu_info: String,
}

impl Call for GetPrinterInfo {
    const METHOD: &'static str = "printer.info";

    type Reply = PrinterInfo;
}

#[derive(Clone, Debug, Serialize)]
pub struct StartPrint {
    pub filename: String,
}

impl Call for StartPrint {
    const METHOD: &'static str = "printer.print.start";

    type Reply = Acknowledged;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct PausePrint {}

impl Call for PausePrint {
    const METHOD: &'static str = "printer.print.pause";

    type Reply = Acknowledged;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ResumePrint {}

impl Call for ResumePrint {
    const METHOD: &'static str = "printer.print.resume";

    type Reply = Acknowledged;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct CancelPrint {}

impl Call for CancelPrint {
    const METHOD: &'static str = "printer.print.cancel";

    type Reply = Acknowledged;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct RestartKlipper {}

impl Call for RestartKlipper {
    const METHOD: &'static str = "printer.restart";

    type Reply = Acknowledged;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct RestartFirmware {}

impl Call for RestartFirmware {
    const METHOD: &'static str = "printer.firmware_restart";

    type Reply = Acknowledged;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct SaveConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z_offset: Option<ZReference>,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ZReference {
    Probe,
    Endstop,
}

impl SaveConfig {
    pub fn script(&self) -> &'static str {
        match self.z_offset {
            None => "SAVE_CONFIG",
            Some(ZReference::Probe) => "Z_OFFSET_APPLY_PROBE\nSAVE_CONFIG",
            Some(ZReference::Endstop) => "Z_OFFSET_APPLY_ENDSTOP\nSAVE_CONFIG",
        }
    }
}

impl Call for SaveConfig {
    const METHOD: &'static str = "tiller.printer.save_config";

    type Reply = Acknowledged;
}
