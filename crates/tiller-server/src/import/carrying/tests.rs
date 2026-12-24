use std::fs;

use tempfile::TempDir;
use tiller_config::{Config, HistoryField, HistoryStrategy, PowerKind, ReportedTotals};

use super::*;

const EVERY_KIND: &str = r"
[server]
host: 0.0.0.0
port: 7125
ssl_port: 7130
klippy_uds_address: /home/pi/printer_data/comms/klippy.sock
max_upload_size: 1024
enable_debug_logging: False
use_xheaders: False

[file_manager]
queue_gcode_uploads: True
enable_object_processing: True
file_system_observer: inotify
enable_config_write_access: False

[machine]
provider: systemd_dbus
sudo_password: {secrets.host.password}

[data_store]
temperature_store_size: 600
gcode_store_size: 99999999

[job_queue]
load_on_startup: True
automatic_transition: True
job_transition_delay: 90
job_transition_gcode:
  M400
  G28 X

[authorization]
trusted_clients:
  127.0.0.1
  192.168.1.0/24
  my-printer.lan
cors_domains:
  http://*.local
  https://my.mainsail.xyz
  http://printer.*
allowed_hosts:
  voron.lan:7125
force_logins: True
login_timeout: 90
default_source: ldap

[announcements]
subscriptions: mainsail
[octoprint_compat]
[history]
[secrets]

[webcam door]
stream_url: /webcam/?action=stream
snapshot_url: /webcam/?action=snapshot
rotation: 180
flip_horizontal: True

[webcam broken]
snapshot_url: /webcam/?action=snapshot

[power printer]
type: gpio
pin: !gpiochip0/gpio26  # inverted
initial_state: off
off_when_shutdown: True
bound_service: KlipperScreen

[power plug]
type: tasmota
address: 192.168.1.124
port: 8080
password: {secrets.plug.password}

[power lamp]
type: homeassistant
address: ha.lan
port: 8123
device: switch.lamp
token: {secrets.nobody.token}

[power web]
type: http
on_url: http://a.lan/on
off_url: http://a.lan/off
status_url: http://a.lan/
response_template: {http_request.last_response().text()}

[power radio]
type: rf
[power queue]
type: mqtt
[power macro]
type: klipper_device
object_name: gcode_macro SET_FLARE
off_when_shutdown: True

[spoolman]
server: http://192.168.0.123:7912/
sync_rate: 7

[sensor meter]
type: mqtt
[mqtt]
address: broker.lan
[zeroconf]
mdns_hostname: voron
[simplyprint]
[ldap]
ldap_host: ldap.lan
[paneldue]
[wled case]
[button estop]
[analysis]
[update_manager]
[update_manager mainsail]
type: web

[notifier phone]
url: ntfy://ntfy.lan/{secrets.phone.topic}
events: complete, started
body: {event_name}

[notifier mail]
url: mailto://ada:hunter2@example.com

[timelapse]
output_framerate: 24
output_path: ~/timelapse/
parkhead: True
mode: sideways

[something else]
a: 1
";

struct House(TempDir);

impl House {
    fn new() -> Self {
        let house = Self(tempfile::tempdir().unwrap());

        house.write(
            "moonraker.secrets",
            r#"{"plug": {"password": "p\"w"}, "phone": {"topic": "voron"}, "host": {"password": "hunter2"}}"#,
        );
        house.write(
            "moonraker.asvc",
            "klipper\nmoonraker\ncrowsnest\nKlipperScreen\nmoonraker-obico\n",
        );

        house
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.path().join(name), text).unwrap();
    }

    fn carry(&self, text: &str) -> Carried {
        self.write("moonraker.conf", text);

        carry(
            &Conf::read(&self.0.path().join("moonraker.conf")).unwrap(),
            self.0.path(),
        )
        .unwrap()
    }
}

fn loaded(carried: &Carried) -> Config {
    let text = toml::to_string_pretty(&carried.table).unwrap();

    ConfigFile::read(Path::new(""), &text).unwrap().config
}

fn why<'a>(carried: &'a Carried, place: &str) -> Vec<&'a str> {
    carried
        .left_out
        .iter()
        .filter(|told| told.place == place)
        .map(|told| told.why.as_str())
        .collect()
}

#[test]
fn a_configuration_with_a_section_of_every_kind_gives_one_of_ours_that_loads() {
    let carried = House::new().carry(EVERY_KIND);
    let config = loaded(&carried);

    let written = Value::Table(carried.table.clone());
    let access = &written["access"];

    assert_eq!(config.server.address.to_string(), "0.0.0.0");
    assert_eq!(config.data_store.temperature_store_size.get(), 600);
    assert_eq!(config.data_store.gcode_store_size.get(), 1000);
    assert!(config.files.queue_gcode_uploads && config.files.enable_object_processing);
    assert!(config.job_queue.load_on_startup && config.job_queue.automatic_transition);
    assert_eq!(config.job_queue.job_transition_gcode, "M400\nG28 X");
    assert!(config.access.force_logins);
    assert_eq!(config.access.trusted_proxies, []);
    assert_eq!(access["trusted_networks"].as_array().unwrap().len(), 2);
    assert_eq!(config.server.allowed_origins.len(), 2);
    assert_eq!(config.server.allowed_hosts.len(), 1);
    assert_eq!(
        config
            .machine
            .services
            .iter()
            .map(tiller_config::ServiceName::as_str)
            .collect::<Vec<_>>(),
        ["KlipperScreen", "moonraker-obico"]
    );
    assert!(config.spoolman.is_some());

    assert_eq!(config.webcam.keys().collect::<Vec<_>>(), ["door"]);
    assert!(config.webcam["door"].flip_horizontal);
    assert_eq!(config.power.keys().collect::<Vec<_>>(), ["plug", "printer"]);
    assert_eq!(config.power["printer"].bound_services.len(), 1);

    let PowerKind::Tasmota(plug) = &config.power["plug"].kind else {
        panic!("a plug of Tasmota's was expected");
    };

    assert_eq!(plug.address.to_string(), "192.168.1.124:8080");
    assert_eq!(plug.login.as_ref().unwrap().password.reveal(), "p\"w");

    assert_eq!(carried.notifiers.len(), 1);
    assert_eq!(carried.notifiers[0].record["service"]["topic"], "voron");
    assert_eq!(
        serde_json::Value::from(carried.timelapse.clone()),
        serde_json::json!({"output_framerate": 24, "parkhead": true})
    );
}

#[test]
fn everything_that_stays_behind_is_named_with_its_reason() {
    let carried = House::new().carry(EVERY_KIND);

    for place in [
        "[server] ssl_port",
        "[server] max_upload_size",
        "[file_manager] enable_config_write_access",
        "[machine] sudo_password",
        "[data_store] gcode_store_size",
        "[authorization] trusted_clients",
        "[authorization] cors_domains",
        "[authorization] login_timeout",
        "[authorization] default_source",
        "[announcements]",
        "[webcam broken]",
        "[power lamp] token",
        "[power lamp]",
        "[power web]",
        "[power radio]",
        "[power queue]",
        "[power macro]",
        "[sensor meter]",
        "[mqtt]",
        "[zeroconf] mdns_hostname",
        "[simplyprint]",
        "[ldap]",
        "[paneldue]",
        "[wled case]",
        "[button estop]",
        "[analysis]",
        "[update_manager]",
        "[notifier phone] events",
        "[notifier phone] body",
        "[notifier mail]",
        "[timelapse] output_path",
        "[timelapse] mode",
        "[something else]",
    ] {
        let told = why(&carried, place);

        assert_eq!(told.len(), 1, "{place}: {told:?}");
        assert!(!told[0].is_empty(), "{place}");
    }

    for silent in [
        "[history]",
        "[octoprint_compat]",
        "[update_manager mainsail]",
    ] {
        assert_eq!(why(&carried, silent), Vec::<&str>::new());
    }

    assert_eq!(carried.left_out.len(), 33, "{:#?}", carried.left_out);
    assert!(!format!("{:?}", carried.left_out).contains("hunter2"));
}

#[test]
fn a_bare_configuration_lets_only_this_computer_in_and_says_so() {
    let carried = House(tempfile::tempdir().unwrap()).carry("[server]\nhost: all\n");
    let config = loaded(&carried);

    assert_eq!(
        config.access.trusted_networks,
        Config::default().access.trusted_proxies
    );
    assert_eq!(config.server.address.to_string(), "::");
    assert_eq!(why(&carried, "[authorization] trusted_clients").len(), 1);
    assert_eq!(why(&carried, "[zeroconf]").len(), 1);
}

#[test]
fn options_of_an_older_moonraker_are_found_where_they_used_to_be() {
    let carried = House::new().carry(
        "[server]\ntemperature_store_size: 700\nenable_object_processing: yes\nconfig_path: ~/a\n",
    );
    let config = loaded(&carried);

    assert_eq!(config.data_store.temperature_store_size.get(), 700);
    assert!(config.files.enable_object_processing);
    assert_eq!(why(&carried, "[server] config_path").len(), 1);
}

const A_POWER_METER: &str = "
[sensor mqtt_powermeter]
type: mqtt
name: Powermeter
parameter_power:
  units=W
parameter_energy:
  units=kWh
history_field_energy_consumption:
  parameter=energy
  desc=Printer energy consumption
  strategy=DELTA
  units=kWh
  init_tracker=false
  exclude_paused=false
  report_total=true
  report_maximum=true
  precision=6
history_field_most:
  parameter=current
  strategy=maximum
  colour=red
history_field_broken:
  parameter=power
  strategy=median
history_field_forgotten:
  desc=Of nothing
state_topic: shellypro1pm-8cb113caba09/status/switch:0
";

#[test]
fn what_the_history_kept_of_a_sensor_is_told_as_our_configuration_writes_it() {
    let carried = House::new().carry(A_POWER_METER);
    let told = why(&carried, "[sensor mqtt_powermeter]");
    let fields = told[0]
        .lines()
        .skip(1)
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n");

    let ours = format!(
        "[sensor.mqtt_powermeter]\ntype = \"http\"\nurl = \"http://a.lan/\"\nparameters.energy = {{}}\n\
         parameters.current = {{}}\n{fields}\n"
    );
    let config = ConfigFile::read(Path::new(""), &ours).unwrap().config;
    let history = &config.sensor["mqtt_powermeter"].history;

    assert_eq!(told.len(), 1);
    assert!(told[0].contains("[sensor.mqtt_powermeter]"), "{}", told[0]);
    assert!(loaded(&carried).sensor.is_empty());
    assert_eq!(
        history.keys().collect::<Vec<_>>(),
        ["energy_consumption", "most"]
    );
    assert_eq!(
        history["energy_consumption"],
        HistoryField {
            parameter: "energy".to_owned(),
            description: "Printer energy consumption".to_owned(),
            strategy: HistoryStrategy::Delta,
            units: Some("kWh".to_owned()),
            init_tracker: false,
            exclude_paused: false,
            reports: ReportedTotals {
                total: true,
                maximum: true
            },
            precision: Some(6),
        }
    );

    for (place, reason) in [
        ("history_field_most, colour", NO_SUCH_OPTION),
        ("history_field_broken", "median"),
        ("history_field_forgotten", "parameter"),
    ] {
        let told = why(&carried, &format!("[sensor mqtt_powermeter] {place}"));

        assert!(told[0].contains(reason), "{place}: {told:?}");
    }
}
