use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Call;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct WledStrip {
    pub strip: String,
    pub status: WledStatus,
    pub chain_count: u32,
    pub preset: i64,
    pub brightness: i64,
    pub intensity: i64,
    pub speed: i64,
    pub error: Option<String>,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WledStatus {
    On,
    Off,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct WledStrips {
    pub strips: BTreeMap<String, WledStrip>,
}

pub type NamedStrips = BTreeMap<String, Value>;

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ListWledStrips {}

impl Call for ListWledStrips {
    const METHOD: &'static str = "machine.wled.strips";

    type Reply = WledStrips;
}

macro_rules! by_name {
    ($($call:ident: $method:literal;)*) => {
        $(
            #[derive(Clone, Debug, Serialize)]
            #[serde(transparent)]
            pub struct $call(pub NamedStrips);

            impl Call for $call {
                const METHOD: &'static str = $method;

                type Reply = NamedStrips;
            }
        )*
    };
}

by_name! {
    GetWledStatus: "machine.wled.status";
    SwitchWledOn: "machine.wled.on";
    SwitchWledOff: "machine.wled.off";
    ToggleWled: "machine.wled.toggle";
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GetWledStrip {
    pub strip: String,
}

impl Call for GetWledStrip {
    const METHOD: &'static str = "machine.wled.get_strip";

    type Reply = NamedStrips;
}

const fn unchanged() -> i64 {
    -1
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ControlWledStrip {
    pub strip: String,
    pub action: String,
    #[serde(default = "unchanged")]
    pub preset: i64,
    #[serde(default = "unchanged")]
    pub brightness: i64,
    #[serde(default = "unchanged")]
    pub intensity: i64,
    #[serde(default = "unchanged")]
    pub speed: i64,
}

impl Call for ControlWledStrip {
    const METHOD: &'static str = "machine.wled.post_strip";

    type Reply = NamedStrips;
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_strips_moonraker_documents_are_read_and_written_as_they_stand() {
        let documented = json!({"strips": {
            "lights": {
                "strip": "lights",
                "status": "on",
                "chain_count": 79,
                "preset": -1,
                "brightness": 255,
                "intensity": -1,
                "speed": -1,
                "error": null
            },
            "desk": {
                "strip": "desk",
                "status": "on",
                "chain_count": 60,
                "preset": 8,
                "brightness": -1,
                "intensity": -1,
                "speed": -1,
                "error": null
            }
        }});

        let read: WledStrips = serde_json::from_value(documented.clone()).unwrap();

        assert_eq!(serde_json::to_value(read).unwrap(), documented);
    }
}
