use serde_json::{Value, json};

#[derive(Default)]
pub struct PretendHost {
    lamp_is_on: bool,
}

impl PretendHost {
    pub fn answer(&mut self, method: &str, params: &Value) -> Option<Value> {
        Some(match method {
            "machine.system_info" => json!({"system_info": {
                "provider": "systemd_dbus",
                "cpu_info": {
                    "cpu_count": 4,
                    "cpu_desc": "Cortex-A72",
                    "model": "A board",
                    "total_memory": 4_000_000
                },
                "available_services": ["klipper", "crowsnest"],
                "service_state": {
                    "klipper": running(),
                    "crowsnest": {"active_state": "failed", "sub_state": "failed"}
                },
                "instance_ids": {"moonraker": "moonraker", "klipper": "klipper"},
                "canbus": {"can0": {
                    "tx_queue_len": 128, "bitrate": 1_000_000, "driver": "mcp251x"
                }}
            }}),

            "machine.proc_stats" => stats(12.0),

            "machine.device_power.devices" => json!({"devices": [
                device("psu", "on", true),
                device("lamp", if self.lamp_is_on { "on" } else { "off" }, false),
                device("plug", "error", false)
            ]}),

            "machine.device_power.post_device" => {
                let is_on = params["action"] == "on";

                self.lamp_is_on = is_on;
                json!({params["device"].as_str().unwrap(): params["action"]})
            }

            "machine.peripherals.usb" => json!({"usb_devices": []}),

            "machine.peripherals.serial" => json!({"serial_devices": [{
                "device_type": "usb",
                "device_path": "/dev/ttyACM0",
                "device_name": "ttyACM0",
                "driver_name": "cdc_acm",
                "path_by_hardware": null,
                "path_by_id": "/dev/serial/by-id/usb-Klipper-if00",
                "usb_location": "1:3"
            }]}),

            "machine.peripherals.video" => json!({"v4l2_devices": [], "libcamera_devices": []}),
            "machine.peripherals.canbus" => json!({"can_uuids": []}),
            "printer.query_endstops.status" => json!({"x": "TRIGGERED", "y": "open"}),
            _ => return None,
        })
    }
}

pub fn running() -> Value {
    json!({"active_state": "active", "sub_state": "running"})
}

pub fn device(name: &str, status: &str, is_locked: bool) -> Value {
    json!({
        "device": name,
        "status": status,
        "locked_while_printing": is_locked,
        "type": "gpio"
    })
}

pub fn stats(processor: f64) -> Value {
    json!({
        "system_cpu_usage": {"cpu": processor},
        "system_memory": {"total": 4_000_000, "used": 1_000_000}
    })
}
