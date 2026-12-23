use serde_json::json;
use tiller_protocol::calls::server::{GcodeStore, TemperatureStore};

#[test]
fn the_documented_temperature_store_reads_and_leaves_out_what_a_sensor_lacks() {
    let documented = json!({
        "extruder": {
            "temperatures": [21.05, 21.12],
            "targets": [0.0, 0.0],
            "powers": [0.0, 0.0]
        },
        "temperature_sensor my_sensor": {"temperatures": [21.05, null]}
    });

    let store: TemperatureStore = serde_json::from_value(documented.clone()).unwrap();

    assert_eq!(serde_json::to_value(store).unwrap(), documented);
}

#[test]
fn the_documented_gcode_store_reads() {
    let documented = json!({
        "gcode_store": [
            {"message": "STATUS", "time": 1_615_834_104.286, "type": "command"},
            {"message": "// Klipper state: Ready", "time": 1_615_834_104.33, "type": "response"}
        ]
    });

    let store: GcodeStore = serde_json::from_value(documented.clone()).unwrap();

    assert_eq!(serde_json::to_value(store).unwrap(), documented);
}
