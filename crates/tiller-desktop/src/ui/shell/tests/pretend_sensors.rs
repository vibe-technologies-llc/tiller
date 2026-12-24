use serde_json::{Value, json};

pub struct PretendSensors;

impl PretendSensors {
    pub const PART: &str = "sensor";

    pub fn answer(method: &str) -> Option<Value> {
        Some(match method {
            "server.sensors.list" => json!({"sensors": {"box": {
                "id": "box", "friendly_name": "Box", "type": "file",
                "values": {"humidity": 45.5, "temperature": 31.5},
                "parameter_info": [
                    {"name": "humidity", "units": "%"},
                    {"name": "temperature", "units": "°C"}
                ]
            }}}),

            "server.sensors.measurements" => json!({"box": {
                "humidity": [40.0, 45.5],
                "temperature": [30.0, 31.5]
            }}),

            _ => return None,
        })
    }
}
