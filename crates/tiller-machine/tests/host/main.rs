mod pretend;
mod repositories;
mod trees;

use std::{fs, os::unix::fs::PermissionsExt as _, time::Duration};

use serde_json::{Value, json};
use tiller_machine::{
    AfterTheRun, HostWarning, Machine, MachineError, Moment, NoServiceManager, PowerAction,
    ServiceAction, ServiceKind, ServiceRun,
};

use self::{
    pretend::{PretendKernel, PretendManager, Run},
    trees::{Built, container, pi_4, x86_laptop},
};

const ON_THE_PI: [&str; 5] = [
    "KlipperScreen",
    "crowsnest",
    "klipper-voron",
    "ssh",
    "tillerd@pi",
];

fn at(seconds: f64) -> Moment {
    Moment {
        unix: 1_700_000_000.0 + seconds,
        since_start: Duration::from_secs_f64(seconds),
    }
}

fn machine(tree: &Built, manager: &PretendManager) -> Machine {
    Machine::new(
        tree.root(),
        PretendKernel::default(),
        manager.clone(),
        vec!["KlipperScreen".to_owned()],
        at(0.0),
    )
}

fn manager_of_the_pi() -> PretendManager {
    PretendManager {
        units: ON_THE_PI.to_vec(),
        ..PretendManager::default()
    }
}

fn json_of(value: impl serde::Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

#[tokio::test]
async fn a_raspberry_pi_is_described_whole() {
    let tree = pi_4();
    let pi = machine(&tree, &manager_of_the_pi());

    pi.klipper_runs_as(812).await.unwrap();

    let running = json!({"active_state": "active", "sub_state": "running"});
    let info = json_of(pi.system_info().await.unwrap());

    assert_eq!(
        info,
        json!({
            "provider": "systemd_dbus",
            "cpu_info": {
                "cpu_count": 4,
                "bits": format!("{}bit", usize::BITS),
                "processor": "aarch64",
                "cpu_desc": "",
                "serial_number": "10000000a3b1c2d4",
                "hardware_desc": "BCM2835",
                "model": "Raspberry Pi 4 Model B Rev 1.1",
                "total_memory": 3_884_360,
                "memory_units": "kB",
            },
            "sd_info": {
                "manufacturer_id": "03",
                "manufacturer": "Sandisk",
                "oem_id": "5344",
                "product_name": "SU32G",
                "product_revision": "8.0",
                "serial_number": "3ba0c1d2",
                "manufacturer_date": "4/2018",
                "capacity": "29.7 GiB",
                "total_bytes": 31_914_983_424_u64,
            },
            "distribution": {
                "name": "Debian GNU/Linux 11 (bullseye)",
                "id": "debian",
                "version": "11",
                "version_parts": {"major": "11", "minor": "", "build_number": ""},
                "like": "",
                "codename": "bullseye",
                "release_info": {
                    "pretty_name": "Debian GNU/Linux 11 (bullseye)",
                    "name": "Debian GNU/Linux",
                    "version_id": "11",
                    "version": "11 (bullseye)",
                    "version_codename": "bullseye",
                    "id": "debian",
                    "codename": "bullseye",
                },
                "kernel_version": "6.1.21-v8+",
            },
            "virtualization": {"virt_type": "none", "virt_identifier": "none"},
            "network": {
                "wlan0": {
                    "mac_address": "dc:a6:32:00:00:01",
                    "ip_addresses": [
                        {"family": "ipv4", "address": "192.168.1.127", "is_link_local": false},
                        {"family": "ipv6", "address": "fe80::1", "is_link_local": true},
                    ],
                },
            },
            "canbus": {"can0": {"tx_queue_len": 128, "bitrate": 500_000, "driver": "gs_usb"}},
            "available_services": ["KlipperScreen", "crowsnest", "klipper-voron", "tillerd@pi"],
            "service_state": {
                "KlipperScreen": running,
                "crowsnest": running,
                "klipper-voron": running,
                "tillerd@pi": running,
            },
            "instance_ids": {"moonraker": "tillerd@pi", "klipper": "klipper-voron"},
        })
    );
}

#[tokio::test]
async fn a_laptop_has_no_card_and_a_name_for_its_processor() {
    let tree = x86_laptop();
    let laptop = machine(&tree, &PretendManager::default());

    let info = json_of(laptop.system_info().await.unwrap());
    let load = laptop.sample(at(1.0)).await.unwrap();

    assert_eq!(info["cpu_info"]["cpu_count"], 2);
    assert_eq!(
        info["cpu_info"]["cpu_desc"],
        "Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz"
    );
    assert_eq!(info["cpu_info"]["model"], "");
    assert_eq!(info["sd_info"], json!({}));
    assert_eq!(info["distribution"]["codename"], "jammy jellyfish");
    assert_eq!(
        info["distribution"]["version_parts"],
        json!({"major": "22", "minor": "04", "build_number": ""})
    );
    assert_eq!(info["instance_ids"]["moonraker"], "tillerd");
    assert_eq!(load.temperature, Some(61.0));
    assert_eq!(laptop.throttled().await.unwrap(), None);

    laptop.look_for_trouble().await.unwrap();

    assert_eq!(laptop.warnings(), []);
}

#[tokio::test]
async fn a_container_lacks_nearly_everything_and_nothing_fails() {
    let tree = container();
    let bare = Machine::new(
        tree.root(),
        PretendKernel::default(),
        NoServiceManager,
        Vec::new(),
        at(0.0),
    );

    let info = json_of(bare.system_info().await.unwrap());
    let stats = json_of(bare.proc_stats(at(1.0), 0).await.unwrap());

    assert_eq!(info["provider"], "none");
    assert_eq!(
        info["virtualization"],
        json!({"virt_type": "container", "virt_identifier": "docker"})
    );
    assert_eq!(info["distribution"]["name"], "Alpine Linux");
    assert_eq!(info["cpu_info"]["total_memory"], Value::Null);
    assert_eq!(info["available_services"], json!([]));
    assert_eq!(info["service_state"], json!({}));
    assert_eq!(info["network"], json!({}));
    assert_eq!(info["canbus"], json!({}));

    assert_eq!(stats["cpu_temp"], Value::Null);
    assert_eq!(stats["throttled_state"], Value::Null);
    assert_eq!(stats["system_memory"], json!({}));
    assert_eq!(stats["system_cpu_usage"], json!({}));
    assert_eq!(stats["moonraker_stats"][0]["memory"], Value::Null);

    assert_eq!(bare.usb_devices().await.unwrap(), []);
    assert_eq!(bare.serial_devices().await.unwrap(), []);
    assert_eq!(bare.video_devices().await.unwrap(), []);
    assert_eq!(
        bare.turn_on_the_can_bus().await.nodes(None).await.unwrap(),
        []
    );

    bare.look_for_trouble().await.unwrap();

    assert_eq!(
        bare.warnings(),
        [
            HostWarning::NoServiceManager,
            HostWarning::InsideContainer("docker".to_owned())
        ]
    );
    assert!(matches!(
        bare.service("klipper").await,
        Err(MachineError::NoServiceManager)
    ));
    assert_eq!(
        bare.refuse_inside_a_container(PowerAction::ShutDown)
            .await
            .unwrap_err()
            .to_string(),
        "Cannot shutdown from within a docker container"
    );
}

#[tokio::test]
async fn the_load_is_what_happened_between_two_samples() {
    let tree = pi_4();
    let kernel = PretendKernel::default();

    let pi = Machine::new(
        tree.root(),
        kernel.clone(),
        manager_of_the_pi(),
        Vec::new(),
        at(0.0),
    );

    *kernel.spent.lock() = Duration::from_millis(50);
    tree.file(
        "proc/stat",
        "cpu  130 0 110 860 0 0 0 0 0 0\ncpu0 50 0 50 400 0 0 0 0 0 0\n",
    )
    .file(
        "proc/net/dev",
        "  wlan0: 1600 12 1 2 0 0 0 0 900 7 3 4 0 0 0 0\n",
    );

    let load = pi.sample(at(2.0)).await.unwrap();
    let stats = json_of(pi.proc_stats(at(2.5), 3).await.unwrap());

    assert_eq!(load.processors["cpu"].to_bits(), 40.0_f64.to_bits());
    assert_eq!(
        stats,
        json!({
            "moonraker_stats": [{
                "time": 1_700_000_002.0,
                "cpu_usage": 2.5,
                "memory": 18380,
                "mem_units": "kB",
            }],
            "throttled_state": {
                "bits": 0x50005,
                "flags": [
                    "Under-Voltage Detected",
                    "Currently Throttled",
                    "Previously Under-Volted",
                    "Previously Throttled",
                ],
            },
            "cpu_temp": 45.277,
            "network": {
                "wlan0": {
                    "rx_bytes": 1600,
                    "tx_bytes": 900,
                    "rx_packets": 12,
                    "tx_packets": 7,
                    "rx_errs": 1,
                    "tx_errs": 3,
                    "rx_drop": 2,
                    "tx_drop": 4,
                    "bandwidth": 500.0,
                },
            },
            "system_cpu_usage": {"cpu": 40.0, "cpu0": 0.0},
            "system_memory": {"total": 3_884_360, "available": 3_353_104, "used": 531_256},
            "system_uptime": 2_876_970.38,
            "websocket_connections": 3,
        })
    );
}

#[tokio::test]
async fn the_history_holds_thirty_samples_and_starts_over_after_a_gap() {
    let tree = pi_4();
    let pi = machine(&tree, &manager_of_the_pi());

    for second in 1..=40 {
        pi.sample(at(f64::from(second))).await.unwrap();
    }

    let full = pi.proc_stats(at(40.5), 1).await.unwrap().moonraker_stats;
    let after_a_gap = pi.proc_stats(at(400.0), 1).await.unwrap().moonraker_stats;

    assert_eq!(full.len(), 30);
    assert_eq!(full[0].time.to_bits(), at(11.0).unix.to_bits());
    assert_eq!(after_a_gap.len(), 1);
}

#[tokio::test]
async fn an_older_firmware_is_asked_through_its_program() {
    let tree = Built::empty();

    tree.file("dev/vcio", "")
        .file("usr/bin/vcgencmd", "#!/bin/sh\necho \"throttled=0x8\"\n");
    fs::set_permissions(
        tree.root().join("usr/bin/vcgencmd"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();

    let pi = machine(&tree, &manager_of_the_pi());
    let throttled = pi.throttled().await.unwrap().unwrap();

    assert_eq!(throttled.bits, 8);
    assert_eq!(throttled.flags, ["Temperature Limit Active"]);
}

#[tokio::test]
async fn a_raspberry_pi_that_hides_its_throttling_is_warned_about() {
    let tree = Built::empty();

    tree.file("proc/device-tree/model", "Raspberry Pi 5 Model B\0");

    let pi = machine(&tree, &manager_of_the_pi());

    pi.look_for_trouble().await.unwrap();

    assert_eq!(pi.warnings(), [HostWarning::ThrottlingNotTold]);
}

#[tokio::test]
async fn what_is_plugged_in_is_listed() {
    let tree = pi_4();
    let pi = machine(&tree, &manager_of_the_pi());

    assert_eq!(
        json_of(pi.usb_devices().await.unwrap()),
        json!([{
            "device_num": 4,
            "bus_num": 1,
            "vendor_id": "1d50",
            "product_id": "614e",
            "usb_location": "1:4",
            "manufacturer": "Klipper",
            "product": "stm32f446xx",
            "serial": "1C0011001451323138373333",
            "class": "Communications",
            "subclass": null,
            "protocol": null,
            "description": "OpenMoko, Inc. Klipper 3d-Printer Firmware",
        }])
    );
    assert_eq!(
        json_of(pi.serial_devices().await.unwrap()),
        json!([
            {
                "device_type": "usb",
                "device_path": "/dev/ttyACM0",
                "device_name": "ttyACM0",
                "driver_name": "cdc_acm",
                "path_by_hardware": "/dev/serial/by-path/platform-usb-0:1:1.0",
                "path_by_id": "/dev/serial/by-id/usb-Klipper_stm32f446xx-if00",
                "usb_location": "1:4",
            },
            {
                "device_type": "hardware_uart",
                "device_path": "/dev/ttyAMA0",
                "device_name": "ttyAMA0",
                "driver_name": "uart-pl011",
                "path_by_hardware": null,
                "path_by_id": null,
                "usb_location": null,
            },
        ])
    );
    assert_eq!(
        json_of(pi.video_devices().await.unwrap()),
        json!([{
            "device_name": "video0",
            "device_path": "/dev/video0",
            "camera_name": "HD Webcam",
            "driver_name": "uvcvideo",
            "alt_name": "HD Webcam: HD",
            "hardware_bus": "usb-1.1",
            "capabilities": ["VIDEO_CAPTURE", "EXT_PIX_FORMAT", "STREAMING"],
            "version": "6.1.21",
            "path_by_hardware": null,
            "path_by_id": null,
            "usb_location": "1:4",
            "modes": [{
                "format": "MJPG",
                "description": "Motion-JPEG",
                "flags": ["COMPRESSED"],
                "resolutions": ["1920x1080"],
            }],
        }])
    );
}

#[tokio::test]
async fn a_camera_is_found_under_every_name_it_has() {
    let tree = pi_4();

    tree.link("dev/v4l/by-id/usb-HD_Webcam-video-index0", "../../video0");

    let pi = machine(&tree, &manager_of_the_pi());
    let cameras = pi.capture_devices().await.unwrap();
    let [camera] = &*cameras else {
        panic!("one camera was expected, not {cameras:?}");
    };

    assert_eq!(camera.name, "HD Webcam");
    assert_eq!(
        camera.stablest_name(),
        "/dev/v4l/by-id/usb-HD_Webcam-video-index0"
    );
    assert!(camera.is_called("/dev/video0") && camera.is_called(camera.stablest_name()));
    assert!(!camera.is_called("/dev/video1"));
}

#[tokio::test]
async fn a_cameras_modes_are_set_before_the_numbers_they_unlock() {
    let tree = pi_4();
    let kernel = PretendKernel::default();
    let set = kernel.controls_set.clone();

    let pi = Machine::new(
        tree.root(),
        kernel,
        manager_of_the_pi(),
        Vec::new(),
        at(0.0),
    );

    let camera = pi.capture_devices().await.unwrap().remove(0);
    let values = [("exposure_time", 900), ("exposure_mode", 1), ("unknown", 1)]
        .map(|(key, value)| (key.to_owned(), value))
        .into();

    pi.set_camera_controls(&camera, values, vec!["focus".to_owned()])
        .await
        .unwrap();

    assert_eq!(
        *set.lock(),
        [("exposure_mode", 1), ("exposure_time", 100), ("focus", 50)]
            .map(|(key, value)| (key.to_owned(), value))
    );
}

#[tokio::test]
async fn only_a_can_interface_of_this_computer_is_asked() {
    let tree = pi_4();
    let pi = machine(&tree, &manager_of_the_pi());

    assert_eq!(
        pi.turn_on_the_can_bus()
            .await
            .nodes(None)
            .await
            .unwrap()
            .len(),
        1
    );

    for unknown in ["wlan0", "can1", "../net/can0", ""] {
        assert!(matches!(
            pi.turn_on_the_can_bus().await.nodes(Some(unknown.to_owned())).await,
            Err(MachineError::UnknownCanInterface(name)) if name == unknown
        ));
    }
}

#[tokio::test]
async fn a_service_outside_the_list_is_refused_though_it_is_there() {
    let tree = pi_4();
    let manager = manager_of_the_pi();

    let pi = machine(&tree, &manager);

    for outside in [
        "ssh",
        "ssh.service",
        "tillerd@root",
        "klipper*",
        "",
        "-H evil klipper",
    ] {
        let refused = pi.service(outside).await.unwrap_err();

        assert_eq!(
            refused.to_string(),
            format!("Service '{outside}' not allowed")
        );
    }

    assert!(matches!(
        pi.service("klipper").await,
        Err(MachineError::NotInstalled(name)) if name == "klipper"
    ));
    assert_eq!(*manager.done.lock(), Vec::<String>::new());
}

#[tokio::test]
async fn we_restart_ourselves_and_never_stop_ourselves() {
    let tree = pi_4();
    let manager = manager_of_the_pi();

    let pi = machine(&tree, &manager);

    let ours = pi.service("moonraker").await.unwrap();

    assert_eq!(ours.kind, ServiceKind::Ours);

    pi.act(ServiceAction::Restart, &ours).await.unwrap();

    assert_eq!(
        pi.act(ServiceAction::Stop, &ours)
            .await
            .unwrap_err()
            .to_string(),
        "Service action 'stop' not available for moonraker"
    );
    assert_eq!(*manager.done.lock(), ["restart tillerd@pi"]);
}

#[tokio::test]
async fn the_unit_klipper_runs_in_counts_as_klipper() {
    let tree = pi_4();
    let pi = machine(&tree, &manager_of_the_pi());

    tree.file(
        "proc/900/cgroup",
        "0::/system.slice/KlipperScreen.service\n",
    )
    .file("proc/901/cgroup", "0::/system.slice/ssh.service\n");

    let named = pi.service("KlipperScreen").await.unwrap();

    pi.klipper_runs_as(901).await.unwrap();

    assert!(!pi.runs_klipper(&named));

    pi.klipper_runs_as(900).await.unwrap();

    assert!(pi.runs_klipper(&named));
}

#[tokio::test]
async fn a_container_that_only_systemd_knows_of_keeps_its_power() {
    let tree = pi_4();
    let on_metal = manager_of_the_pi();
    let inside = PretendManager {
        inside: "lxc",
        ..manager_of_the_pi()
    };

    let outside = machine(&tree, &on_metal)
        .refuse_inside_a_container(PowerAction::Reboot)
        .await;
    let refused = machine(&tree, &inside)
        .refuse_inside_a_container(PowerAction::Reboot)
        .await;

    assert!(outside.is_ok());
    assert_eq!(
        refused.unwrap_err().to_string(),
        "Cannot reboot from within a lxc container"
    );
}

#[tokio::test]
async fn the_user_is_named_and_sudo_is_never_available() {
    let tree = pi_4();
    let pi = machine(&tree, &manager_of_the_pi());

    assert_eq!(
        json_of(pi.sudo_info(false).await.unwrap()),
        json!({
            "sudo_access": null,
            "linux_user": "pi",
            "sudo_requested": false,
            "request_messages": [],
        })
    );
    assert_eq!(pi.sudo_info(true).await.unwrap().sudo_access, Some(false));
}

#[tokio::test]
async fn a_service_we_stopped_is_told_from_one_that_ran_since() {
    const BOOT_ID: &str = "proc/sys/kernel/random/boot_id";

    let tree = pi_4();
    let manager = manager_of_the_pi();

    let pi = machine(&tree, &manager);

    tree.file(BOOT_ID, "first boot\n");

    let klipper = pi.service("klipper-voron").await.unwrap();
    let before = pi.run_of(&klipper).await.unwrap();

    for (active_state, id, followed) in [
        ("active", "first run", AfterTheRun::RunsNow),
        ("activating", "second run", AfterTheRun::RunsNow),
        (
            "deactivating",
            "first run",
            AfterTheRun::NothingSince(klipper.clone()),
        ),
        (
            "inactive",
            "first run",
            AfterTheRun::NothingSince(klipper.clone()),
        ),
        (
            "failed",
            "first run",
            AfterTheRun::NothingSince(klipper.clone()),
        ),
        ("inactive", "", AfterTheRun::NothingSince(klipper.clone())),
        ("inactive", "second run", AfterTheRun::RanAgain),
    ] {
        *manager.run.lock() = Run { active_state, id };

        assert_eq!(pi.what_followed(&before).await.unwrap(), followed);
    }

    *manager.run.lock() = Run {
        active_state: "inactive",
        ..Run::default()
    };
    tree.file(BOOT_ID, "second boot\n");

    assert_eq!(
        pi.what_followed(&before).await.unwrap(),
        AfterTheRun::AnotherBoot
    );

    let elsewhere = ServiceRun {
        unit: "klipper-gone".to_owned(),
        boot: "second boot".to_owned(),
        ..before
    };

    assert_eq!(
        pi.what_followed(&elsewhere).await.unwrap(),
        AfterTheRun::Uninstalled
    );
}

#[tokio::test]
async fn a_pin_starts_switched_off_and_an_inverted_one_is_on_while_it_is_low() {
    let tree = pi_4();
    let kernel = PretendKernel::default();
    let line = kernel.line.clone();

    let pi = Machine::new(
        tree.root(),
        kernel,
        manager_of_the_pi(),
        Vec::new(),
        at(0.0),
    );

    for is_inverted in [false, true] {
        let pin = pi
            .output_line("gpiochip0".to_owned(), 26, is_inverted)
            .await
            .unwrap();

        assert!(!pin.is_on().await.unwrap());
        assert_eq!(line.is_high_now(), is_inverted);

        pin.switch(true).await.unwrap();

        assert!(pin.is_on().await.unwrap());
        assert_eq!(line.is_high_now(), !is_inverted);
    }
}

#[tokio::test]
async fn a_pin_that_cannot_be_had_is_named() {
    let tree = pi_4();
    let pi = machine(&tree, &manager_of_the_pi());

    let refused = pi.output_line("gpiochip1".to_owned(), 4, false).await.err();
    let Some(MachineError::Gpio { pin, .. }) = refused else {
        panic!("a pin of a chip that is not there");
    };

    assert_eq!(pin, "gpiochip1/gpio4");
}
