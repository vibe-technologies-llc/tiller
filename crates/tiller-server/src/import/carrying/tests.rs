use std::fs;

use tempfile::TempDir;
use tiller_config::{Config, HistoryField, HistoryStrategy, PowerKind, ReportedTotals, SensorKind};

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
state_topic: meter/state
state_response_template: {set_result('degrees', payload|float)}
[sensor scale]
type: serial
[mqtt]
address: broker.lan
username: voron
password: {secrets.broker.password}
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
            r#"{"plug": {"password": "p\"w"}, "phone": {"topic": "voron"}, "host": {"password": "hunter2"}, "broker": {"password": "hunter2"}}"#,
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
    assert_eq!(config.sensor.keys().collect::<Vec<_>>(), ["meter"]);
    assert!(config.mqtt.is_some());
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
        "[power queue] command_payload",
        "[sensor scale]",
        "[mqtt] enable_moonraker_api",
        "[zeroconf] mdns_hostname",
        "[simplyprint]",
        "[ldap]",
        "[paneldue]",
        "[wled case]",
        "[button estop]",
        "[analysis]",
        "[update_manager]",
        "[update_manager mainsail]",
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

    for silent in ["[history]", "[octoprint_compat]"] {
        assert_eq!(why(&carried, silent), Vec::<&str>::new());
    }

    assert_eq!(carried.left_out.len(), 35, "{:#?}", carried.left_out);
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

const A_BROKER: &str = "
[mqtt]
address: broker.lan
";

const A_POWER_METER: &str = "
[sensor mqtt_powermeter]
type: mqtt
name: Powermeter
parameter_power:
  units=W
  colour=red
parameter_energy:
  units=kWh
parameter_frequency:
  units=Hz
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
state_response_template:
  {% set notification = payload|fromjson %}
  {set_result(\"power\", notification[\"apower\"]|float)}
  {set_result(\"voltage\", notification[\"voltage\"]|round(1))}
  {set_result(\"current\", notification[\"current\"]|float)}
  {set_result(\"energy\", notification[\"aenergy\"][\"by_minute\"][0]|float * 0.000001)}
";

#[test]
fn a_sensor_comes_with_what_it_measures_and_what_the_history_kept_of_it() {
    let carried = House::new().carry(&format!("{A_POWER_METER}{A_BROKER}"));
    let config = loaded(&carried);

    let sensor = &config.sensor["mqtt_powermeter"];
    let history = &sensor.history;

    let SensorKind::Mqtt(kind) = &sensor.kind else {
        panic!("a sensor over MQTT was expected");
    };

    assert_eq!(sensor.friendly_name.as_deref(), Some("Powermeter"));
    assert_eq!(
        kind.topic.as_str(),
        "shellypro1pm-8cb113caba09/status/switch:0"
    );
    assert_eq!(
        kind.paths
            .iter()
            .map(|(name, path)| (name.as_str(), path.as_deref()))
            .collect::<Vec<_>>(),
        [
            ("current", Some("current")),
            ("energy", Some("aenergy.by_minute.0")),
            ("power", Some("apower")),
        ]
    );
    assert_eq!(sensor.parameters["energy"].units.as_deref(), Some("kWh"));
    assert!((sensor.parameters["energy"].scale - 0.000_001).abs() < 1e-12);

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
        ("parameter_power, colour", NO_SUCH_OPTION),
        ("parameter_frequency", "no value"),
        ("state_response_template, voltage", "`path`"),
    ] {
        let told = why(&carried, &format!("[sensor mqtt_powermeter] {place}"));

        assert_eq!(told.len(), 1, "{place}: {told:?}");
        assert!(told[0].contains(reason), "{place}: {told:?}");
    }
}

#[test]
fn the_broker_comes_first_and_without_letting_anybody_in() {
    let house = House::new();

    house.write("mqttpass", "from {a} file\n");

    let carried = house.carry(&format!(
        "[power lamp]\ntype: mqtt\ncommand_topic: lamp/set\nstate_topic: lamp\ncommand_payload: {{command}}\n\
         [mqtt]\naddress: broker.lan\nenable_tls: True\nusername: voron\npassword_file: {}\n\
         mqtt_protocol: v5\ninstance_name: voron\ndefault_qos: 1\nstatus_interval: 1.5\n\
         status_objects:\n  webhooks\n  toolhead=position, homed_axes\npublish_split_status: yes\n",
        house.0.path().join("mqttpass").display()
    ));

    let broker = loaded(&carried).mqtt.unwrap();
    let login = broker.login.as_ref().unwrap();

    assert_eq!((broker.host.as_str(), broker.port), ("broker.lan", 1883));
    assert!(broker.encryption.is_some() && broker.publish_split_status);
    assert!(broker.api.is_none() && broker.home_assistant.is_none());
    assert_eq!(login.user, "voron");
    assert_eq!(login.password.as_ref().unwrap().reveal(), "from {a} file");
    assert_eq!(broker.status_objects.len(), 2);
    assert_eq!(loaded(&carried).power.keys().collect::<Vec<_>>(), ["lamp"]);

    assert_eq!(why(&carried, "[mqtt] enable_moonraker_api").len(), 1);
    assert_eq!(why(&carried, "[mqtt] mqtt_protocol").len(), 1);
    assert!(!format!("{:?}", carried.left_out).contains("from {a} file"));
}

#[test]
fn a_broker_that_moonraker_reached_without_a_name_is_reached_without_a_password() {
    let carried = House::new().carry(
        "[mqtt]\naddress: broker.lan\npassword: hunter2\nenable_moonraker_api: no\nmqtt_protocol: v3.1.1\n",
    );

    assert!(loaded(&carried).mqtt.unwrap().login.is_none());
    assert_eq!(why(&carried, "[mqtt] password").len(), 1);
    assert_eq!(
        why(&carried, "[mqtt] enable_moonraker_api"),
        Vec::<&str>::new()
    );
    assert_eq!(why(&carried, "[mqtt] mqtt_protocol"), Vec::<&str>::new());
    assert!(!format!("{:?}", carried.left_out).contains("hunter2"));
}

#[test]
fn what_needs_a_broker_stays_behind_with_it() {
    let carried = House::new().carry(&format!(
        "{A_POWER_METER}[power lamp]\ntype: mqtt\ncommand_topic: a\nstate_topic: b\ncommand_payload: {{command}}\n"
    ));
    let config = loaded(&carried);

    assert!(config.sensor.is_empty() && config.power.is_empty());

    for place in ["[sensor mqtt_powermeter]", "[power lamp]"] {
        let told = why(&carried, place);

        assert_eq!(told.len(), 1, "{place}: {told:?}");
        assert!(told[0].contains("[mqtt]"), "{place}: {told:?}");
    }
}

#[test]
fn a_plug_over_mqtt_is_switched_and_read_as_its_templates_did() {
    let carried = House::new().carry(&format!(
        "{A_BROKER}
[power plug]
type: mqtt
qos: 1
command_topic: cmnd/plug/POWER
command_payload:
  {{% if command == \"on\" %}}
    TURN_ON
  {{% else %}}
    TURN_OFF
  {{% endif %}}
retain_command_state: False
query_topic: cmnd/plug/STATE
query_payload: ?
query_after_command: True
state_topic: stat/plug/RESULT
state_timeout: 3
state_response_template:
  {{% set resp = payload|fromjson %}}
  {{resp[\"POWER\"]}}
off_when_shutdown: True
locked_while_printing: True
bound_service: KlipperScreen
[power opposite]
type: mqtt
command_topic: a
command_payload: {{'off' if command == 'on' else 'on'}}
state_topic: b
[power computed]
type: mqtt
command_topic: a
command_payload: {{command}}
state_topic: b
state_response_template: {{'on' if payload == '1' else 'off'}}
"
    ));

    let config = loaded(&carried);
    let device = &config.power["plug"];

    let PowerKind::Mqtt(plug) = &device.kind else {
        panic!("a plug over MQTT was expected");
    };
    let query = plug.query.as_ref().unwrap();

    assert_eq!(config.power.len(), 1);
    assert!(device.locked_while_printing && device.off_when_shutdown_after.is_some());
    assert_eq!(device.bound_services.len(), 1);
    assert_eq!(
        (plug.payload_on.as_str(), plug.payload_off.as_str()),
        ("TURN_ON", "TURN_OFF")
    );
    assert_eq!(plug.status_key.as_deref(), Some("POWER"));
    assert_eq!(plug.state_timeout.as_secs(), 3);
    assert_eq!((query.payload.as_str(), query.after_command), ("?", true));

    for place in [
        "[power opposite] command_payload",
        "[power opposite]",
        "[power computed] state_response_template",
        "[power computed]",
    ] {
        assert_eq!(why(&carried, place).len(), 1, "{place}");
    }
}

fn a_repository_in(house: &House, name: &str) -> String {
    let folder = house.0.path().join(name);

    fs::create_dir_all(folder.join(".git")).unwrap();
    folder.display().to_string()
}

#[test]
fn a_git_repository_comes_with_its_environment_and_what_an_update_restarts() {
    let house = House::new();

    let screen = a_repository_in(&house, "screen");
    let plugin = a_repository_in(&house, "plugin");
    let environment = house.0.path().join("screen-env");

    fs::create_dir_all(environment.join("bin")).unwrap();
    fs::write(environment.join("bin/python"), "").unwrap();

    let carried = house.carry(&format!(
        "[update_manager KlipperScreen]\ntype: git_repo\npath: {screen}\norigin: https://a.example/s.git\n\
         virtualenv: {}\nrequirements: scripts/requirements.txt\nmanaged_services: KlipperScreen\n\
         [update_manager moonraker-obico]\ntype: git_repo\npath: {plugin}\nmanaged_services:\n  klipper\n  moonraker-obico\n\
         [update_manager klipper]\nchannel: dev\n[update_manager moonraker]\nchannel: beta\n",
        environment.display()
    ));
    let config = loaded(&carried);

    let screen_section = &config.repository["KlipperScreen"];
    let services = |name: &str| {
        config.repository[name]
            .services
            .iter()
            .flatten()
            .map(tiller_config::ServiceName::as_str)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        config.repository.keys().collect::<Vec<_>>(),
        ["KlipperScreen", "moonraker-obico"]
    );
    assert_eq!(screen_section.path.as_deref(), Some(Path::new(&screen)));
    assert_eq!(screen_section.virtualenv, Some(environment));
    assert_eq!(
        screen_section.requirements.as_deref(),
        Some("scripts/requirements.txt")
    );
    assert_eq!(services("KlipperScreen"), ["KlipperScreen"]);
    assert_eq!(services("moonraker-obico"), ["klipper", "moonraker-obico"]);
    assert!(
        !carried
            .left_out
            .iter()
            .any(|told| told.place.starts_with("[update_manager")),
        "{:#?}",
        carried.left_out
    );
}

#[test]
fn what_a_repository_loses_and_what_is_none_is_named() {
    let house = House::new();

    let kept = a_repository_in(&house, "kept");
    let plain = house.0.path().join("plain");

    fs::create_dir(&plain).unwrap();

    let carried = house.carry(&format!(
        "[update_manager kept]\ntype: git_repo\npath: {kept}\nenv: ~/kept-env/bin/python\n\
         requirements: requirements.txt\ninstall_script: scripts/install.sh\n\
         system_dependencies: deps.json\nenable_node_updates: True\npinned_commit: 79930ed99a\n\
         channel: stable\nmanaged_services: moonraker kept nginx\nsomething: 1\n\
         [update_manager klipper]\npinned_commit: 79930ed99a\n\
         [update_manager mainsail]\ntype: web\npath: ~/mainsail\n\
         [update_manager spoolman]\ntype: zip\n\
         [update_manager gone]\ntype: git_repo\npath: {kept}-gone\n\
         [update_manager plain]\ntype: git_repo\npath: {}\n",
        plain.display()
    ));
    let config = loaded(&carried);

    assert_eq!(config.repository.keys().collect::<Vec<_>>(), ["kept"]);
    assert_eq!(
        config.repository["kept"].requirements.as_deref(),
        Some("requirements.txt")
    );
    assert_eq!(config.repository["kept"].services, None);

    for (place, reason) in [
        ("[update_manager kept] env", "`virtualenv`"),
        ("[update_manager kept] install_script", "packages"),
        ("[update_manager kept] system_dependencies", "packages"),
        ("[update_manager kept] enable_node_updates", "`npm`"),
        ("[update_manager kept] pinned_commit", "commit"),
        ("[update_manager kept] channel", "tagged"),
        ("[update_manager kept] something", NO_SUCH_OPTION),
        ("[update_manager klipper] pinned_commit", "commit"),
        ("[update_manager mainsail]", "release"),
        ("[update_manager spoolman]", "release"),
        ("[update_manager gone]", "no folder"),
        ("[update_manager plain]", "no Git repository"),
    ] {
        let told = why(&carried, place);

        assert_eq!(told.len(), 1, "{place}: {told:?}");
        assert!(told[0].contains(reason), "{place}: {told:?}");
    }

    let services = why(&carried, "[update_manager kept] managed_services");

    assert_eq!(services.len(), 3, "{services:?}");
}

#[test]
fn a_wled_comes_along_with_where_it_is_and_what_it_starts_with() {
    let carried = House::new().carry(
        "
[wled case]
type: http
address: wled.lan
port: 8080
initial_preset: -1
initial_red: 0.25
chain_count: 60
timeout: 3

[wled desk]
type: http
address: 192.168.1.9
port: 80
initial_preset: 4

[wled shelf]
type: serial
serial: /dev/ttyUSB0
",
    );

    let config = loaded(&carried);
    let case = &config.wled["case"];

    assert_eq!(config.wled.keys().collect::<Vec<_>>(), ["case", "desk"]);
    assert_eq!(case.address.to_string(), "wled.lan:8080");
    assert_eq!(case.initial_preset, None);
    assert!((case.initial_red.get() - 0.25).abs() < f64::EPSILON);
    assert_eq!(config.wled["desk"].address.to_string(), "192.168.1.9");
    assert_eq!(config.wled["desk"].initial_preset.unwrap().get(), 4);

    assert_eq!(
        why(&carried, "[wled case] chain_count"),
        ["the WLED says that itself"]
    );
    assert_eq!(
        why(&carried, "[wled case] timeout"),
        ["tillerd has no such option"]
    );
    assert_eq!(
        why(&carried, "[wled shelf]"),
        ["tillerd speaks to a WLED over HTTP in the network alone"]
    );
}
