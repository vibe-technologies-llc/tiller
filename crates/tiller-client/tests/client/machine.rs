use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Action, CallError, CanRow, DeviceGroup, Endstops, Icon, Line, Load, Logs, MachineBlank,
    MachineDeed, MachineNote, Offer, Parting, Phase, Plot, PowerRow, Reason, Section, ServiceRow,
    Session, SessionOptions, Tone, Topic, Trouble,
};
use tiller_protocol::calls::server::ClientKind;

const START: Duration = Duration::from_hours(499_475);
const PLOT: Plot = Plot {
    width: 300.0,
    height: 100.0,
    span: Load::SPAN,
};

struct Bench {
    session: Session,
    now: Duration,
    components: Vec<&'static str>,
    missing: Vec<&'static str>,
    refused: Option<(&'static str, &'static str)>,
    printing: &'static str,
    state: &'static str,
    system: Value,
    power: Value,
    warnings: Vec<&'static str>,
    failed: Vec<&'static str>,
    rollover: Value,
    boards: Value,
    throttled: u32,
    asked: Vec<(String, Value)>,
}

impl Bench {
    fn new() -> Self {
        Self {
            session: Session::new(SessionOptions::new("test", "1.2.3", ClientKind::Other)),
            now: START,
            components: vec!["tiller", "power"],
            missing: Vec::new(),
            refused: None,
            printing: "standby",
            state: "ready",
            system: system(),
            power: json!([
                device("psu", "on", true),
                device("lamp", "off", false),
                device("plug", "error", false)
            ]),
            warnings: Vec::new(),
            failed: Vec::new(),
            rollover: json!({"rolled_over": ["klipper"], "failed": {}}),
            boards: json!([]),
            throttled: 0,
            asked: Vec::new(),
        }
    }

    fn stock_moonraker() -> Self {
        Self {
            components: vec!["history"],
            missing: vec![
                "machine.peripherals.usb",
                "machine.peripherals.serial",
                "machine.peripherals.video",
                "server.files.roots",
            ],
            ..Self::new()
        }
    }

    fn printing() -> Self {
        Self {
            printing: "printing",
            ..Self::new()
        }
    }

    fn open(mut self) -> Self {
        self.connect();
        self.session.read_computer();
        self.converse();
        self.asked.clear();
        self.session.take_changes();
        self
    }

    fn connect(&mut self) {
        self.session.opened(self.now);
        self.converse();
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            self.answer(&frame);
        }
    }

    fn answer(&mut self, frame: &str) {
        let request: Value = serde_json::from_str(frame).unwrap();
        let method = request["method"].as_str().unwrap().to_owned();

        let mut answer = match self.refused {
            Some((refused, words)) if refused == method => {
                json!({"error": {"code": 503, "message": words}})
            }

            _ if self.missing.iter().any(|missing| *missing == method) => {
                json!({"error": {"code": -32601, "message": "Method not found"}})
            }

            _ => json!({"result": self.reply(&method, &request["params"])}),
        };

        answer["jsonrpc"] = json!("2.0");
        answer["id"] = request["id"].clone();
        self.asked.push((method, request["params"].clone()));
        self.session
            .received(self.now, &answer.to_string())
            .unwrap();
    }

    fn reply(&self, method: &str, params: &Value) -> Value {
        match method {
            "server.info" => json!({
                "klippy_connected": true,
                "klippy_state": self.state,
                "moonraker_version": "tiller-0.1.0",
                "components": self.components,
                "warnings": self.warnings,
                "failed_components": self.failed
            }),

            "printer.info" => json!({
                "state": self.state,
                "state_message": "why",
                "hostname": "shed",
                "software_version": "v0.13.0-10"
            }),

            "printer.objects.list" => json!({"objects": ["print_stats", "extruder"]}),

            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "print_stats": {"state": self.printing, "filename": "benchy.gcode"},
                "extruder": {"temperature": 20.0, "target": 0.0}
            }}),

            "server.temperature_store" => json!({}),
            "server.gcode_store" => json!({"gcode_store": []}),
            "tiller.power.waiting" => json!({"waiting": null}),
            "machine.system_info" => json!({"system_info": self.system}),
            "machine.proc_stats" => self.stats(),
            "machine.device_power.devices" => json!({"devices": self.power}),

            "machine.device_power.post_device" => {
                json!({params["device"].as_str().unwrap(): params["action"]})
            }

            "machine.peripherals.usb" => json!({"usb_devices": [
                usb("1d6b", "Root hub"),
                usb("1d50", "stm32f446xx")
            ]}),

            "machine.peripherals.serial" => json!({"serial_devices": [{
                "device_type": "usb",
                "device_path": "/dev/ttyACM0",
                "device_name": "ttyACM0",
                "driver_name": "cdc_acm",
                "path_by_hardware": null,
                "path_by_id": "/dev/serial/by-id/usb-Klipper_stm32f446xx-if00",
                "usb_location": "1:3"
            }]}),

            "machine.peripherals.video" => json!({
                "v4l2_devices": [],
                "libcamera_devices": []
            }),

            "machine.peripherals.canbus" => json!({"can_uuids": self.boards}),
            "printer.query_endstops.status" => json!({"z": "open", "x": "TRIGGERED"}),
            "server.logs.rollover" => self.rollover.clone(),

            "server.files.roots" => json!([
                {"name": "logs", "path": "/srv/logs", "permissions": "r"}
            ]),

            "server.files.get_directory" => json!({
                "dirs": [],
                "files": [
                    log("klippy.log.2026-12-20", 4_000_000),
                    log("tillerd.log", 12_000),
                    log("klippy.log", 1_600_000)
                ],
                "disk_usage": {"total": 64_000_000_000_u64, "used": 1, "free": 31_900_000_000_u64},
                "root_info": {"name": "logs", "permissions": "r"}
            }),

            _ => json!("ok"),
        }
    }

    fn stats(&self) -> Value {
        json!({
            "moonraker_stats": [],
            "throttled_state": {"bits": self.throttled, "flags": []},
            "cpu_temp": 48.3,
            "network": {"lo": {"bandwidth": 900.0}, "eth0": {"bandwidth": 1200.0}},
            "system_cpu_usage": {"cpu": 12.0, "cpu0": 40.0},
            "system_memory": {"total": 4_000_000, "available": 3_000_000, "used": 1_000_000},
            "system_uptime": 7200.0,
            "websocket_connections": 1
        })
    }

    fn tell(&mut self, method: &str, params: &Value) {
        let frame = json!({"jsonrpc": "2.0", "method": method, "params": params});

        self.session.received(self.now, &frame.to_string()).unwrap();
    }

    fn load(&mut self, processor: f64) {
        let mut stats = self.stats();

        stats["system_cpu_usage"]["cpu"] = json!(processor);
        stats["moonraker_stats"] = json!({"time": 1.0, "cpu_usage": 1.0});
        self.tell("notify_proc_stat_update", &json!([stats]));
    }

    fn press(&mut self, deed: MachineDeed) -> Result<Offer, String> {
        let action = deed.action();
        let offer = self.session.offer(&action);

        let ticket = self
            .session
            .press(self.now, &action, offer.question())
            .map_err(|error| error.to_string())?;

        self.converse();

        match ticket.outcome() {
            Some(Err(CallError::Refused(refusal))) => Err(refusal.message.clone()),
            Some(Err(problem)) => Err(problem.to_string()),
            Some(Ok(_)) | None => Ok(offer),
        }
    }

    fn offer(&self, deed: MachineDeed) -> Offer {
        self.session.offer(&deed.action())
    }

    fn methods(&self) -> Vec<&str> {
        self.asked
            .iter()
            .map(|(method, _)| method.as_str())
            .collect()
    }

    fn service(&self, name: &str) -> ServiceRow {
        ServiceRow::all(&self.session)
            .unwrap()
            .into_iter()
            .find(|row| row.name == name)
            .unwrap()
    }

    fn power(&self, name: &str) -> PowerRow {
        PowerRow::all(&self.session)
            .unwrap()
            .into_iter()
            .find(|row| row.name == name)
            .unwrap()
    }
}

fn system() -> Value {
    json!({
        "provider": "systemd_dbus",
        "cpu_info": {
            "cpu_count": 4,
            "cpu_desc": "Cortex-A72",
            "model": "Raspberry Pi 4 Model B Rev 1.4",
            "total_memory": 4_000_000,
            "memory_units": "kB"
        },
        "distribution": {"name": "Debian GNU/Linux 13 (trixie)", "version": "13", "kernel_version": "6.12"},
        "virtualization": {"virt_type": "none", "virt_identifier": "none"},
        "network": {
            "lo": {"ip_addresses": [address("ipv4", "127.0.0.1", false)]},
            "eth0": {"ip_addresses": [
                address("ipv6", "fe80::1", true),
                address("ipv6", "2001:db8::7", false),
                address("ipv4", "192.0.2.7", false)
            ]}
        },
        "canbus": {"can0": {"tx_queue_len": 128, "bitrate": 1_000_000, "driver": "mcp251x"}},
        "available_services": ["klipper", "tillerd@pi", "crowsnest", "klipper_mcu"],
        "service_state": {
            "klipper": {"active_state": "active", "sub_state": "running"},
            "klipper_mcu": {"active_state": "active", "sub_state": "running"},
            "tillerd@pi": {"active_state": "active", "sub_state": "running"},
            "crowsnest": {"active_state": "failed", "sub_state": "failed"}
        },
        "instance_ids": {"moonraker": "tillerd@pi", "klipper": "klipper"}
    })
}

fn address(family: &str, address: &str, is_link_local: bool) -> Value {
    json!({"family": family, "address": address, "is_link_local": is_link_local})
}

fn device(name: &str, status: &str, is_locked: bool) -> Value {
    json!({
        "device": name,
        "status": status,
        "locked_while_printing": is_locked,
        "type": "gpio"
    })
}

fn usb(vendor: &str, product: &str) -> Value {
    json!({
        "device_num": 1,
        "bus_num": 1,
        "vendor_id": vendor,
        "product_id": "614e",
        "usb_location": "1:1",
        "product": product,
        "manufacturer": "Klipper"
    })
}

fn log(name: &str, size: u64) -> Value {
    json!({
        "filename": name,
        "size": size,
        "modified": START.as_secs_f64() - 3600.0,
        "permissions": "r"
    })
}

fn named(deed: fn(String) -> MachineDeed, name: &str) -> MachineDeed {
    deed(name.to_owned())
}

fn restart(name: &str) -> MachineDeed {
    named(|name| MachineDeed::RestartService { name }, name)
}

fn stop(name: &str) -> MachineDeed {
    named(|name| MachineDeed::StopService { name }, name)
}

fn switch(name: &str, is_on: bool) -> MachineDeed {
    MachineDeed::SwitchDevice {
        name: name.to_owned(),
        is_on,
    }
}

fn boards_on(interface: &str) -> MachineDeed {
    MachineDeed::LookForBoards {
        interface: interface.to_owned(),
    }
}

#[test]
fn the_computer_is_asked_about_once_the_page_is_opened_and_the_can_bus_not_even_then() {
    let mut bench = Bench::new();

    bench.connect();

    assert!(!bench.methods().iter().any(|method| {
        method.starts_with("machine.") || method.starts_with("server.files.roots")
    }));

    bench.asked.clear();
    bench.session.read_computer();
    bench.converse();

    let mut asked = bench.methods();

    asked.sort_unstable();

    assert_eq!(
        asked,
        [
            "machine.device_power.devices",
            "machine.peripherals.serial",
            "machine.peripherals.usb",
            "machine.peripherals.video",
            "machine.proc_stats",
            "machine.system_info",
            "server.files.get_directory",
            "server.files.roots",
            "server.info",
        ]
    );
}

#[test]
fn every_section_is_filled_from_what_the_host_says() {
    let bench = Bench::new().open();
    let session = &bench.session;

    let computer = Section::about_the_computer(session, |_| 0).unwrap();
    let versions = Section::about_the_versions(session);
    let load = Load::of(session, PLOT).unwrap();
    let logs = Logs::of(session, |_| 0).unwrap();
    let devices = DeviceGroup::all(session);
    let can = CanRow::all(session);

    let told = |label: &str| {
        computer
            .facts
            .iter()
            .filter(|(known, _)| known == label)
            .map(|(_, value)| value.as_str())
            .collect::<Vec<_>>()
    };
    let names: Vec<_> = logs.rows.iter().map(|row| row.name.as_str()).collect();
    let shown: Vec<_> = load
        .curves
        .iter()
        .map(|curve| format!("{} {} {}", curve.name, curve.now, curve.beside))
        .collect();

    assert_eq!(MachineBlank::of(session), None);
    assert_eq!(told("Name"), ["shed"]);
    assert_eq!(told("Processor"), ["Cortex-A72, 4 cores"]);
    assert_eq!(told("Memory"), ["4.0 GB"]);
    assert_eq!(told("System"), ["Debian GNU/Linux 13 (trixie)"]);
    assert_eq!(
        told("Address"),
        ["192.0.2.7 on eth0", "2001:db8::7 on eth0"]
    );
    assert_eq!(told("On since").len(), 1);
    assert_eq!(told("Runs inside"), Vec::<&str>::new());

    assert_eq!(
        versions.facts,
        [
            ("Klipper".to_owned(), "v0.13.0-10".to_owned()),
            ("tillerd".to_owned(), "0.1.0".to_owned()),
            ("This app".to_owned(), "1.2.3".to_owned())
        ]
    );

    assert_eq!(
        shown,
        [
            "Processor 12 % of 4 cores",
            "Memory 25 % of 4.0 GB",
            "Temperature 48.3 °C of the processor",
            "Network 1.2 kB/s in and out"
        ]
    );

    assert_eq!(
        names,
        ["klippy.log", "tillerd.log", "klippy.log.2026-12-20"]
    );
    assert_eq!(logs.rows[0].size, "1.6 MB");
    assert_eq!(logs.free.as_deref(), Some("31.9 GB are free on its disk"));

    assert_eq!(devices[0].rows.len(), 1);
    assert_eq!(devices[0].rows[0].name, "stm32f446xx");
    assert_eq!(
        devices[1].rows[0].path.as_deref(),
        Some("/dev/serial/by-id/usb-Klipper_stm32f446xx-if00")
    );
    assert_eq!(devices[2].blank, "No camera is plugged in.");

    assert_eq!(can[0].words, "1 Mbit/s · mcp251x");
    assert_eq!(can[0].boards, None);
}

#[test]
fn a_service_says_its_state_in_words_and_changes_while_it_is_looked_at() {
    let mut bench = Bench::new().open();

    let klipper = bench.service("klipper");
    let ours = bench.service("tillerd@pi");
    let failed = bench.service("crowsnest");

    assert_eq!((klipper.headline, klipper.tone), ("Running", Tone::Good));
    assert_eq!(klipper.deeds, [restart("klipper"), stop("klipper")]);
    assert_eq!(ours.deeds, [restart("tillerd@pi")]);
    assert_eq!((failed.headline, failed.tone), ("Failed", Tone::Danger));
    assert_eq!(
        failed.deeds,
        [named(
            |name| MachineDeed::StartService { name },
            "crowsnest"
        )]
    );

    let running = json!([{"crowsnest": {"active_state": "active", "sub_state": "running"}}]);

    bench.tell("notify_service_state_changed", &running);

    assert!(bench.session.take_changes().is_about(Topic::Machine));
    assert_eq!(bench.service("crowsnest").headline, "Running");

    bench.tell("notify_service_state_changed", &running);

    assert!(bench.session.take_changes().is_empty());
}

#[test]
fn what_would_end_a_print_is_refused_during_one_and_what_would_not_is_offered() {
    let mut bench = Bench::printing().open();

    for state in ["printing", "paused"] {
        bench.tell(
            "notify_status_update",
            &json!([{"print_stats": {"state": state}}, 2.0]),
        );

        for deed in [
            MachineDeed::Reboot,
            MachineDeed::ShutDown,
            MachineDeed::RollKlippersLogOver,
            MachineDeed::AskEndstops,
            boards_on("can0"),
            restart("klipper"),
            stop("klipper"),
            stop("klipper_mcu"),
            switch("psu", false),
        ] {
            assert_eq!(
                bench.offer(deed.clone()),
                Offer::Refused(Reason::Printing),
                "{deed:?}"
            );
            assert!(bench.press(deed).is_err());
        }

        assert!(bench.offer(MachineDeed::RestartServer).is_offered());
        assert!(bench.offer(restart("tillerd@pi")).is_offered());
        assert!(bench.offer(stop("crowsnest")).is_offered());
        assert!(bench.offer(switch("lamp", true)).is_offered());
    }

    assert!(!bench.methods().iter().any(|method| {
        method.contains("services") || method.contains("reboot") || method.contains("shutdown")
    }));
}

#[test]
fn what_cuts_somebody_off_is_asked_about_by_name() {
    let mut bench = Bench::new().open();

    let question = |bench: &Bench, deed| bench.offer(deed).question().cloned().unwrap();
    let off = question(&bench, MachineDeed::ShutDown);

    assert_eq!(off.title, "Switch the computer shed off?");
    assert!(off.consequence.contains("by hand"));
    assert_eq!(
        question(&bench, restart("klipper")).title,
        "Restart the service klipper?"
    );
    assert_eq!(
        question(&bench, switch("psu", false)).title,
        "Switch psu off?"
    );
    assert_eq!(bench.offer(switch("lamp", true)), Offer::Ready);

    bench
        .session
        .press(bench.now, &MachineDeed::ShutDown.action(), None)
        .unwrap_err();

    assert_eq!(bench.session.next_frame(), None);
}

#[test]
fn a_device_is_switched_and_shown_as_it_is_now_whoever_switched_it() {
    let mut bench = Bench::new().open();

    assert_eq!(bench.power("lamp").is_on, Some(false));
    assert_eq!(bench.power("lamp").next(), Some(switch("lamp", true)));

    bench.press(switch("lamp", true)).unwrap();

    assert_eq!(
        bench.asked,
        [(
            "machine.device_power.post_device".to_owned(),
            json!({"device": "lamp", "action": "on"})
        )]
    );
    assert_eq!(bench.power("lamp").is_on, Some(true));

    bench.session.take_changes();
    bench.tell(
        "notify_power_changed",
        &json!([device("lamp", "off", false)]),
    );

    assert!(bench.session.take_changes().is_about(Topic::Machine));
    assert_eq!(bench.power("lamp").is_on, Some(false));
}

#[test]
fn a_device_is_turned_over_when_its_state_is_known_and_offered_both_ways_when_not() {
    let both = [true, false];
    let cases: [(&str, &[bool]); 6] = [
        ("on", &[false]),
        ("off", &[true]),
        ("init", &both),
        ("error", &both),
        ("device_not_found", &both),
        ("asleep", &both),
    ];

    for (status, turns) in cases {
        let bench = Bench {
            power: json!([device("lamp", status, false)]),
            ..Bench::new()
        }
        .open();

        let offered = bench.power("lamp").offered();
        let expected: Vec<_> = turns.iter().map(|is_on| switch("lamp", *is_on)).collect();

        assert_eq!(offered, expected, "{status}");
    }
}

#[test]
fn a_device_that_does_not_answer_says_so_and_may_be_switched_either_way() {
    let bench = Bench::new().open();

    let silent = bench.power("plug");

    assert_eq!(silent.is_on, None);
    assert_eq!(
        (silent.state, silent.tone),
        ("Does not answer", Tone::Danger)
    );
    assert!(silent.trouble.is_some());
    assert_eq!(silent.next(), None);
    assert!(bench.offer(silent.switching(false)).is_offered());
    assert!(bench.offer(silent.switching(true)).is_offered());
}

#[test]
fn the_word_of_the_server_that_refuses_reaches_the_person() {
    let words = "systemd says: Access denied";
    let mut bench = Bench {
        refused: Some(("machine.services.restart", words)),
        rollover: json!({"rolled_over": [], "failed": {"klipper": "the log is a pipe"}}),
        ..Bench::new()
    }
    .open();

    assert_eq!(bench.press(restart("klipper")), Err(words.to_owned()));
    assert_eq!(
        bench.press(MachineDeed::RollKlippersLogOver),
        Err("the log is a pipe".to_owned())
    );
    assert_eq!(bench.session.computer().parting(), None);
}

#[test]
fn a_computer_that_restarts_is_waited_for_until_it_is_back() {
    let mut bench = Bench::new().open();

    bench.press(MachineDeed::Reboot).unwrap();
    bench.session.closed();

    let over = |bench: &Bench, line| Trouble::over(line, &bench.session);
    let waiting = over(&bench, Line::Missed).unwrap();

    assert_eq!(
        waiting.headline("shed"),
        "The computer of shed is restarting"
    );
    assert_eq!(waiting.icon(), Icon::Waiting);
    assert_eq!(over(&bench, Line::Reaching), Some(waiting));

    bench.connect();

    assert_eq!(bench.session.phase(), Phase::Live);
    assert_eq!(over(&bench, Line::Up), None);
}

#[test]
fn a_link_that_ends_before_the_answer_is_the_answer_of_a_computer_that_goes() {
    let mut bench = Bench::new().open();

    let mut press = |deed: MachineDeed| {
        let action = deed.action();
        let question = bench.session.offer(&action).question().cloned();

        bench
            .session
            .press(bench.now, &action, question.as_ref())
            .unwrap()
    };

    let off = press(MachineDeed::ShutDown);
    let stopped = press(stop("crowsnest"));

    bench.session.closed();

    assert!(off.outcome().unwrap().is_ok());
    assert!(matches!(
        stopped.outcome().unwrap().as_ref(),
        Err(CallError::Lost)
    ));
    assert_eq!(bench.session.computer().parting(), Some(Parting::ShutDown));
}

#[test]
fn a_farewell_that_came_to_nothing_is_forgotten() {
    let mut bench = Bench::new().open();

    bench.press(MachineDeed::RestartServer).unwrap();

    assert_eq!(
        bench.session.computer().parting(),
        Some(Parting::ServerRestart)
    );

    bench.now += Duration::from_mins(3);
    bench.load(1.0);

    assert_eq!(bench.session.computer().parting(), None);
}

#[test]
fn what_the_host_runs_inside_is_told_only_where_it_is_known() {
    let told = |kind: &str, name: &str| {
        let mut host = Bench::new();

        host.system["virtualization"] = json!({"virt_type": kind, "virt_identifier": name});

        Section::about_the_computer(&host.open().session, |_| 0)
            .unwrap()
            .facts
            .into_iter()
            .find_map(|(label, value)| (label == "Runs inside").then_some(value))
    };

    assert_eq!(told("unknown", "unknown"), None);
    assert_eq!(told("none", "none"), None);
    assert_eq!(told("container", "unknown").as_deref(), Some("container"));
    assert_eq!(
        told("container", "docker").as_deref(),
        Some("docker, a container")
    );
}

#[test]
fn a_server_inside_a_container_offers_no_power_over_the_computer_around_it() {
    let mut inside = Bench::new();

    inside.system["virtualization"] =
        json!({"virt_type": "container", "virt_identifier": "docker"});

    let bench = inside.open();

    for deed in [MachineDeed::Reboot, MachineDeed::ShutDown] {
        assert_eq!(bench.offer(deed), Offer::Refused(Reason::InsideAContainer));
    }
}

#[test]
fn warnings_are_told_with_what_to_do_about_them_and_mark_the_page() {
    let mut bench = Bench {
        warnings: vec!["polkit does not let tillerd do it."],
        failed: vec!["cameras"],
        throttled: 1 | 1 << 19,
        ..Bench::new()
    }
    .open();

    let told = |bench: &Bench| {
        MachineNote::all(&bench.session)
            .into_iter()
            .map(|note| (note.tone, note.title))
            .collect::<Vec<_>>()
    };

    assert_eq!(
        told(&bench),
        [
            (
                Tone::Danger,
                "The computer gets too little voltage".to_owned()
            ),
            (
                Tone::Quiet,
                "The computer was too hot since it was switched on".to_owned()
            ),
            (
                Tone::Warning,
                "The server could not start cameras".to_owned()
            ),
            (Tone::Warning, "The server warns".to_owned()),
        ]
    );
    assert_eq!(
        MachineNote::mark(&bench.session).as_deref(),
        Some("3 warnings")
    );

    bench.tell(
        "notify_cpu_throttled",
        &json!([{"bits": 1 << 16, "flags": []}]),
    );

    assert_eq!(
        MachineNote::mark(&bench.session).as_deref(),
        Some("2 warnings")
    );
}

#[test]
fn a_warning_that_is_gone_goes_once_the_page_is_looked_at_again() {
    let mut bench = Bench {
        warnings: vec!["something is amiss"],
        ..Bench::new()
    }
    .open();

    bench.warnings.clear();
    bench.session.look_at_the_computer_again();
    bench.converse();

    assert_eq!(MachineNote::mark(&bench.session), None);
    assert_eq!(
        bench.methods(),
        [
            "server.info",
            "machine.system_info",
            "machine.device_power.devices"
        ]
    );
}

#[test]
fn the_curves_begin_before_the_page_is_opened_and_break_where_nothing_was_heard() {
    let mut bench = Bench::new();

    bench.connect();
    bench.session.take_changes();

    for second in 0..20 {
        bench.now = START + Duration::from_secs(second);
        bench.load(50.0);
    }

    assert!(!bench.session.take_changes().is_about(Topic::Load));

    bench.now += Duration::from_mins(1);
    bench.load(100.0);

    let load = Load::of(&bench.session, PLOT).unwrap();
    let processor = &load.curves[0];

    assert_eq!(processor.now, "100 %");
    assert_eq!(processor.strokes.len(), 2);
    assert_eq!(processor.strokes[0].len(), 2);
    assert_eq!(processor.strokes[1], [[300.0, 0.0]]);
    assert_eq!(
        processor.words,
        "Processor: 100 %, lowest 50 %, highest 100 %"
    );
}

#[test]
fn a_second_that_looks_like_the_last_one_changes_nothing_that_is_drawn() {
    let mut bench = Bench::new().open();

    for second in 0..400 {
        bench.now = START + Duration::from_secs(second);
        bench.load(12.0);
    }

    let before = Load::of(&bench.session, PLOT);

    bench.session.take_changes();
    bench.now += Duration::from_secs(1);
    bench.load(12.1);

    let changes = bench.session.take_changes();

    assert!(changes.is_about(Topic::Load));
    assert!(!changes.is_about(Topic::Machine));
    assert_eq!(Load::of(&bench.session, PLOT), before);
}

#[test]
fn the_endstops_are_asked_once_and_forgotten_when_klipper_goes() {
    let mut bench = Bench::new().open();

    assert_eq!(Endstops::of(&bench.session, |_| 0), None);

    bench.press(MachineDeed::AskEndstops).unwrap();

    let asked = Endstops::of(&bench.session, |_| 0).unwrap();
    let shown: Vec<_> = asked
        .rows
        .iter()
        .map(|row| (row.name.as_str(), row.state))
        .collect();

    assert_eq!(shown, [("x", "Triggered"), ("z", "Open")]);
    assert!(asked.asked.starts_with("As they were at "));

    bench.tell("notify_klippy_disconnected", &json!([]));

    assert_eq!(Endstops::of(&bench.session, |_| 0), None);
    assert_eq!(
        bench.offer(MachineDeed::AskEndstops),
        Offer::Refused(Reason::KlipperNotRunning)
    );
}

#[test]
fn boards_on_the_can_bus_are_looked_for_on_a_press() {
    let mut bench = Bench {
        boards: json!([{"uuid": "11aa22bb33cc", "application": "Klipper"}]),
        ..Bench::new()
    }
    .open();

    bench.press(boards_on("can0")).unwrap();

    let found = CanRow::all(&bench.session).remove(0);

    assert_eq!(
        bench.asked,
        [(
            "machine.peripherals.canbus".to_owned(),
            json!({"interface": "can0"})
        )]
    );
    assert_eq!(found.boards.as_ref().unwrap()[0].name, "Klipper");
    assert_eq!(
        found.boards.as_ref().unwrap()[0].path.as_deref(),
        Some("11aa22bb33cc")
    );
    assert_eq!(
        found.found().as_deref(),
        Some("1 board answered that Klipper does not hold already.")
    );
}

#[test]
fn a_stock_moonraker_shows_what_it_knows_and_leaves_out_the_rest() {
    let mut bench = Bench::stock_moonraker();

    bench.connect();
    bench.session.read_computer();
    bench.converse();

    let session = &bench.session;

    assert_eq!(MachineBlank::of(session), None);
    assert_eq!(PowerRow::all(session), None);
    assert_eq!(DeviceGroup::all(session), []);
    assert_eq!(Logs::of(session, |_| 0), None);
    assert!(ServiceRow::all(session).is_some());
    assert!(!bench.methods().contains(&"machine.device_power.devices"));
}

#[test]
fn a_reading_that_failed_is_told_and_tried_again() {
    let mut bench = Bench {
        refused: Some(("machine.system_info", "the disk is gone")),
        ..Bench::new()
    }
    .open();

    let blank = MachineBlank::of(&bench.session).unwrap();

    assert_eq!(blank.words, "the disk is gone");
    assert!(blank.can_try_again);

    bench.refused = None;
    bench.session.read_computer_again();
    bench.converse();

    assert_eq!(MachineBlank::of(&bench.session), None);
}

#[test]
fn a_lost_link_keeps_what_was_shown_offers_nothing_and_reads_it_anew() {
    let mut bench = Bench::new().open();

    bench.session.closed();

    assert_eq!(bench.service("klipper").tone, Tone::Quiet);
    assert_eq!(
        bench.offer(restart("klipper")),
        Offer::Refused(Reason::NotConnected)
    );

    bench.system["service_state"]["klipper"]["active_state"] = json!("inactive");
    bench.connect();

    assert_eq!(bench.service("klipper").headline, "Stopped");
}

#[test]
fn nothing_is_shown_as_the_computer_before_a_printer_answered() {
    let mut bench = Bench::new();

    bench.session.read_computer();

    let blank = MachineBlank::of(&bench.session).unwrap();

    assert_eq!(blank.title, "No computer to show");
    assert_eq!(bench.session.next_frame(), None);
    assert!(matches!(
        bench.session.offer(&Action::Machine(MachineDeed::Reboot)),
        Offer::Refused(Reason::NotConnected)
    ));
}
