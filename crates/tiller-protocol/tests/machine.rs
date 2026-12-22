use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tiller_protocol::{
    Notification,
    calls::machine::{
        CanNodes, ProcStats, SerialDevices, SudoInfo, SystemInfo, UsbDevices, VideoDevices,
    },
};

fn survives<T: DeserializeOwned + Serialize>(documented: &Value) {
    let read: T = serde_json::from_value(documented.clone()).unwrap();

    assert_eq!(serde_json::to_value(read).unwrap(), *documented);
}

#[test]
fn the_documented_devices_survive_the_wire() {
    survives::<UsbDevices>(&json!({"usb_devices": [{
        "device_num": 1,
        "bus_num": 1,
        "vendor_id": "1d6b",
        "product_id": "0002",
        "usb_location": "1:1",
        "manufacturer": "Linux 6.1.0-rpi7-rpi-v8 dwc_otg_hcd",
        "product": "DWC OTG Controller",
        "serial": "3f980000.usb",
        "class": "Hub",
        "subclass": null,
        "protocol": "Single TT",
        "description": "Linux Foundation 2.0 root hub"
    }]}));
    survives::<SerialDevices>(&json!({"serial_devices": [{
        "device_type": "hardware_uart",
        "device_path": "/dev/ttyS0",
        "device_name": "ttyS0",
        "driver_name": "serial8250",
        "path_by_hardware": null,
        "path_by_id": null,
        "usb_location": null
    }]}));
    survives::<VideoDevices>(&json!({
        "v4l2_devices": [{
            "device_name": "video1",
            "device_path": "/dev/video1",
            "camera_name": "UVC Camera (046d:0825)",
            "driver_name": "uvcvideo",
            "hardware_bus": "usb-3f980000.usb-1.1",
            "capabilities": ["VIDEO_CAPTURE", "EXT_PIX_FORMAT", "STREAMING"],
            "version": "6.1.63",
            "path_by_hardware": "/dev/v4l/by-path/platform-3f980000.usb-usb-0:1.1:1.0-video-index0",
            "path_by_id": "/dev/v4l/by-id/usb-046d_0825_66EF0390-video-index0",
            "alt_name": "UVC Camera (046d:0825)",
            "usb_location": "1:3",
            "modes": [{
                "format": "MJPG",
                "description": "Motion-JPEG",
                "flags": ["COMPRESSED"],
                "resolutions": ["640x480", "1280x960"]
            }]
        }],
        "libcamera_devices": [{
            "libcamera_id": "/base/soc/i2c0mux/i2c@1/ov5647@36",
            "model": "ov5647",
            "modes": [{"format": "SGBRG10_CSI2P", "resolutions": ["640x480"]}]
        }]
    }));
    survives::<CanNodes>(&json!({
        "can_uuids": [{"uuid": "11AABBCCDD", "application": "Klipper"}]
    }));
    survives::<SudoInfo>(&json!({
        "sudo_access": null,
        "linux_user": "pi",
        "sudo_requested": false,
        "request_messages": []
    }));
}

#[test]
fn what_an_older_moonraker_leaves_out_does_not_stop_the_reading() {
    let info: SystemInfo = serde_json::from_value(json!({
        "cpu_info": {"cpu_count": 4, "total_memory": 945_364, "memory_units": "kB"},
        "sd_info": {},
        "python": {"version": [3, 9, 2, "final", 0], "version_string": "3.9.2"}
    }))
    .unwrap();
    let stats: ProcStats = serde_json::from_value(json!({
        "moonraker_stats": [
            {"time": 1_626_612_666.850_755, "cpu_usage": 2.66, "memory": 24732, "mem_units": "kB"}
        ],
        "throttled_state": {"bits": 0, "flags": []},
        "cpu_temp": 45.622,
        "network": {"lo": {"rx_bytes": 113_516_429, "tx_bytes": 113_516_429, "bandwidth": 3342.68}},
        "system_cpu_usage": {"cpu": 2.53, "cpu3": 1},
        "system_uptime": 2_876_970.380_896_03,
        "websocket_connections": 4
    }))
    .unwrap();

    assert_eq!(info.cpu_info.cpu_count, Some(4));
    assert_eq!(serde_json::to_value(info.sd_info).unwrap(), json!({}));
    assert_eq!(stats.moonraker_stats[0].memory, Some(24732));
    assert_eq!(stats.system_memory.total, None);
}

#[test]
fn the_documented_notifications_are_read() {
    let throttled = json!([{"bits": 1, "flags": ["Under-Voltage Detected"]}]);
    let service = json!([{"klipper": {"active_state": "inactive", "sub_state": "dead"}}]);

    let hot = Notification::read("notify_cpu_throttled", throttled.clone()).unwrap();
    let stopped = Notification::read("notify_service_state_changed", service.clone()).unwrap();

    assert!(matches!(hot, Notification::CpuThrottled { .. }));
    assert!(matches!(stopped, Notification::ServiceStateChanged { .. }));
    assert_eq!(hot.params(), throttled);
    assert_eq!(stopped.params(), service);
}
