use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Call, calls::printer::Acknowledged};

pub type PowerStates = BTreeMap<String, PowerState>;

pub type NamedDevices = BTreeMap<String, Value>;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerState {
    On,
    Off,
    Init,
    Error,
    DeviceNotFound,
    #[serde(other)]
    Unrecognised,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerDeviceKind {
    Gpio,
    KlipperDevice,
    Tasmota,
    Shelly,
    #[serde(rename = "homeassistant")]
    HomeAssistant,
    Http,
    Mqtt,
    #[serde(other)]
    Unrecognised,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct PowerDevice {
    pub device: String,
    pub status: PowerState,
    pub locked_while_printing: bool,
    #[serde(rename = "type")]
    pub kind: PowerDeviceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_shutdown: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct PowerDevices {
    pub devices: Vec<PowerDevice>,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ListPowerDevices {}

impl Call for ListPowerDevices {
    const METHOD: &'static str = "machine.device_power.devices";

    type Reply = PowerDevices;
}

#[derive(Clone, Debug, Serialize)]
pub struct GetPowerDevice {
    pub device: String,
}

impl Call for GetPowerDevice {
    const METHOD: &'static str = "machine.device_power.get_device";

    type Reply = PowerStates;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SwitchAction {
    On,
    Off,
    Toggle,
}

#[derive(Clone, Debug, Serialize)]
pub struct SwitchPowerDevice {
    pub device: String,
    pub action: SwitchAction,
}

impl Call for SwitchPowerDevice {
    const METHOD: &'static str = "machine.device_power.post_device";

    type Reply = PowerStates;
}

#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct GetPowerStates(pub NamedDevices);

impl Call for GetPowerStates {
    const METHOD: &'static str = "machine.device_power.status";

    type Reply = PowerStates;
}

#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct SwitchDevicesOn(pub NamedDevices);

impl Call for SwitchDevicesOn {
    const METHOD: &'static str = "machine.device_power.on";

    type Reply = PowerStates;
}

#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
pub struct SwitchDevicesOff(pub NamedDevices);

impl Call for SwitchDevicesOff {
    const METHOD: &'static str = "machine.device_power.off";

    type Reply = PowerStates;
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerChange {
    Shutdown,
    Reboot,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct WaitingPower {
    pub waiting: Option<PowerAfterPrint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<DeviceAfterPrint>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct DeviceAfterPrint {
    pub device: String,
    pub filename: String,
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_devices_moonraker_documents_are_read_and_written_as_they_stand() {
        let documented = json!({"devices": [
            {
                "device": "green_led",
                "status": "off",
                "locked_while_printing": true,
                "type": "gpio"
            },
            {
                "device": "flare",
                "status": "init",
                "locked_while_printing": false,
                "type": "klipper_device",
                "is_shutdown": false
            }
        ]});

        let read: PowerDevices = serde_json::from_value(documented.clone()).unwrap();

        assert_eq!(serde_json::to_value(&read).unwrap(), documented);
    }

    #[test]
    fn a_kind_we_do_not_build_is_still_a_device() {
        let read: PowerDevice = serde_json::from_value(json!({
            "device": "printer",
            "status": "off",
            "locked_while_printing": false,
            "type": "tplink_smartplug"
        }))
        .unwrap();

        assert_eq!(read.kind, PowerDeviceKind::Unrecognised);
    }

    #[test]
    fn devices_are_named_by_the_keys_of_the_params() {
        let named = NamedDevices::from([
            ("dev_one".to_owned(), Value::Null),
            ("dev_two".to_owned(), Value::Null),
        ]);

        assert_eq!(
            serde_json::to_value(SwitchDevicesOn(named)).unwrap(),
            json!({"dev_one": null, "dev_two": null})
        );
    }

    #[test]
    fn what_waits_is_told_as_before_while_no_device_waits() {
        let nothing = serde_json::to_value(WaitingPower::default()).unwrap();
        let from_before: WaitingPower = serde_json::from_value(json!({"waiting": null})).unwrap();

        assert_eq!(nothing, json!({"waiting": null}));
        assert_eq!(from_before, WaitingPower::default());
    }
}
