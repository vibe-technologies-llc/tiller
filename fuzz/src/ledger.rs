use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde_json::Value;
use tiller_client::{Action, Session};

const ONLY_READS: [&str; 50] = [
    "access.get_api_key",
    "access.get_user",
    "access.login",
    "access.logout",
    "access.refresh_jwt",
    "access.users.list",
    "machine.device_power.devices",
    "machine.peripherals.canbus",
    "machine.peripherals.serial",
    "machine.peripherals.usb",
    "machine.peripherals.video",
    "machine.proc_stats",
    "machine.system_info",
    "machine.timelapse.get_settings",
    "machine.timelapse.lastframeinfo",
    "machine.update.status",
    "printer.gcode.help",
    "printer.info",
    "printer.objects.list",
    "printer.objects.subscribe",
    "server.config",
    "server.connection.identify",
    "server.database.get_item",
    "server.files.get_directory",
    "server.files.metadata",
    "server.files.roots",
    "server.gcode_store",
    "server.history.get_job",
    "server.history.list",
    "server.history.totals",
    "server.info",
    "server.job_queue.status",
    "server.sensors.list",
    "server.sensors.measurements",
    "server.spoolman.get_spool_id",
    "server.spoolman.proxy",
    "server.spoolman.status",
    "server.temperature_store",
    "server.webcams.list",
    "tiller.access.prove_identity",
    "tiller.cameras.list",
    "tiller.cameras.options",
    "tiller.files.check",
    "tiller.lights.status",
    "tiller.macros.look",
    "tiller.notices.list",
    "tiller.power.waiting",
    "tiller.queue.people",
    "tiller.timelapse.status",
    "tiller.updates.recovery",
];
const STOP: &str = "printer.emergency_stop";
const SCRIPT: &str = "printer.gcode.script";

#[derive(Debug, Default)]
pub struct Ledger {
    pressed: BTreeMap<&'static str, u32>,
    families: BTreeSet<&'static str>,
    stop_is_waiting: bool,
    seen: HashSet<i64>,
    finite_scripts_only: bool,
}

impl Ledger {
    pub fn the_link_changed(&mut self) {
        self.pressed.clear();
        self.families.clear();
        self.stop_is_waiting = false;
    }

    fn grant(&mut self, method: &'static str) {
        *self.pressed.entry(method).or_default() += 1;
    }

    pub fn stop_was_pressed(&mut self) {
        self.grant(STOP);
        self.stop_is_waiting = true;
    }

    pub fn was_typed(&mut self, text: &str) {
        if Session::asks_for_a_stop(text) {
            self.stop_was_pressed();
        } else {
            self.grant(SCRIPT);
            self.finite_scripts_only = false;
        }
    }

    pub fn was_called(&mut self, method: &'static str) {
        self.grant(method);
    }

    pub fn may_write(&mut self, family: &'static str) {
        self.families.insert(family);
    }

    pub fn was_pressed(&mut self, action: &Action) {
        match action {
            Action::EmergencyStop => self.stop_was_pressed(),
            Action::Pause => self.grant("printer.print.pause"),
            Action::Resume => self.grant("printer.print.resume"),
            Action::Cancel => self.grant("printer.print.cancel"),
            Action::Start { .. } => self.grant("printer.print.start"),
            Action::DeletePrint { .. } => self.grant("server.history.delete_job"),
            Action::RestartKlipper => self.grant("printer.restart"),
            Action::RestartFirmware => self.grant("printer.firmware_restart"),
            Action::CallOffPower => self.grant("tiller.power.call_off"),

            Action::Files(_) => {
                self.may_write("server.files.");
                self.may_write("server.job_queue.post_job");
            }

            Action::Queue(_) => {
                self.may_write("server.job_queue.");
                self.may_write("tiller.queue.order");
            }

            Action::SetUp(_) => self.may_write("tiller.macros."),

            Action::Machine(_) => {
                self.may_write("machine.services.");
                self.may_write("machine.device_power.");
                self.may_write("machine.reboot");
                self.may_write("machine.shutdown");
                self.may_write("machine.peripherals.");
                self.may_write("printer.query_endstops.");
                self.may_write("server.restart");
                self.may_write("server.logs.rollover");
                self.may_write("printer.restart");
                self.may_write("printer.firmware_restart");
            }

            Action::Timelapse(_) => {
                self.may_write("machine.timelapse.");
                self.may_write("server.files.delete_file");
            }

            Action::Camera(_) => {
                self.may_write("tiller.cameras.");
                self.may_write("server.webcams.");
            }

            Action::Settings(_) => self.may_write("server.database."),
            Action::Update(_) => self.may_write("machine.update."),
            Action::Users(_) => self.may_write("access."),
            Action::Receiver(_) => self.may_write("tiller.notices."),
            Action::Lights(_) => self.may_write("tiller.lights."),
            Action::Spool(_) => self.may_write("server.spoolman.post_spool_id"),

            Action::SaveConfig => {
                self.grant(SCRIPT);
                self.may_write("tiller.printer.save_config");
            }

            Action::KeepZOffset => {
                self.grant(SCRIPT);
                self.grant(SCRIPT);
                self.may_write("tiller.printer.save_config");
            }

            Action::Jog { .. } | Action::Extrude { .. } | Action::Retract { .. } => {
                self.grant(SCRIPT);
                self.grant(SCRIPT);
                self.finite_scripts_only = true;
            }

            Action::RunMacro { .. } | Action::ExcludeObject { .. } | Action::Mesh(_) => {
                self.grant(SCRIPT);
                self.finite_scripts_only = false;
            }

            _ => {
                self.grant(SCRIPT);
                self.finite_scripts_only = true;
            }
        }
    }

    fn take(&mut self, method: &str) -> bool {
        let left = self.pressed.get_mut(method);

        match left {
            Some(left) if *left > 0 => {
                *left -= 1;
                true
            }

            _ => false,
        }
    }

    pub fn has_gone_out(&mut self, frame: &Value) {
        let method = frame["method"].as_str().unwrap();
        let id = frame["id"].as_i64().unwrap();

        assert!(self.seen.insert(id), "{frame} was sent twice");

        if self.stop_is_waiting {
            assert_eq!(method, STOP, "the stop did not go first");

            self.stop_is_waiting = false;
        }

        if method == SCRIPT && self.finite_scripts_only {
            assert_has_only_finite_numbers(frame["params"]["script"].as_str().unwrap());
        }

        let is_written_for_a_press = self
            .families
            .iter()
            .any(|family| method.starts_with(family));
        let is_allowed =
            ONLY_READS.contains(&method) || self.take(method) || is_written_for_a_press;

        assert!(is_allowed, "nothing that was pressed asked for {frame}");
    }
}

fn assert_has_only_finite_numbers(script: &str) {
    let is_endless = script.split_whitespace().any(|word| {
        word.split_once('=')
            .map_or(word.get(1..).unwrap_or_default(), |(_, value)| value)
            .parse::<f64>()
            .is_ok_and(|number| !number.is_finite())
    });

    assert!(!is_endless, "{script:?}");
}
