use std::{fs, path::Path};

use super::*;
use crate::{ConfigError, ConfigFile, PowerKind, SensorKind};

const BROKER: &str = "[mqtt]\naddress = \"broker.lan\"\n";

fn file(text: &str) -> Result<ConfigFile, ConfigError> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tiller.toml");

    fs::write(&path, text).unwrap();

    ConfigFile::load(&path)
}

fn mqtt(options: &str) -> MqttSection {
    file(&format!("{BROKER}{options}\n"))
        .unwrap()
        .config
        .mqtt
        .unwrap()
}

fn topic(name: &str) -> MqttTopic {
    name.to_owned().try_into().unwrap()
}

#[test]
fn a_broker_needs_only_an_address_and_nobody_outside_may_do_anything() {
    let plain = mqtt("");

    assert_eq!((plain.host.as_str(), plain.port), ("broker.lan", 1883));
    assert_eq!(plain.encryption, None);
    assert_eq!(plain.login, None);
    assert_eq!(plain.api, None);
    assert_eq!(plain.home_assistant, None);
    assert_eq!(plain.status_interval, None);
    assert_eq!(plain.status_objects, []);
    assert!(!plain.publish_split_status);
    assert_eq!(
        (plain.default_qos, plain.api_qos),
        (MqttQos::AtMostOnce, MqttQos::AtMostOnce)
    );
}

#[test]
fn a_broker_takes_moonrakers_names() {
    let whole = mqtt(
        "port = 2883\nenable_tls = true\ncertificate = \"/etc/broker.pem\"\nusername = \"me\"\n\
         password = \"hunter2\"\ninstance_name = \"workshop/voron\"\ndefault_qos = 1\n\
         status_objects = [\"webhooks\", \"toolhead = position, print_time\", \"extruder=\"]\n\
         status_interval = 2\npublish_split_status = true\nenable_moonraker_api = true\n\
         api_methods = [\"printer.info\"]\nhome_assistant = true",
    );
    let login = whole.login.unwrap();
    let objects = whole
        .status_objects
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();

    assert_eq!(whole.port, 2883);
    assert_eq!(
        whole.encryption.unwrap().certificate.as_deref(),
        Some(Path::new("/etc/broker.pem"))
    );
    assert_eq!(login.user, "me");
    assert_eq!(login.password.unwrap().reveal(), "hunter2");
    assert_eq!(whole.instance_name, Some(topic("workshop/voron")));
    assert_eq!(
        objects,
        ["webhooks", "toolhead=position,print_time", "extruder"]
    );
    assert_eq!(whole.status_interval, Some(Duration::from_secs(2)));
    assert_eq!(whole.api_qos, MqttQos::AtLeastOnce);
    assert_eq!(
        whole.api,
        Some(MqttApi {
            user: None,
            methods: Some(vec!["printer.info".to_owned()])
        })
    );
    assert_eq!(whole.home_assistant, Some(topic("homeassistant")));
}

#[test]
fn tls_has_a_port_of_its_own() {
    assert_eq!(mqtt("enable_tls = true").port, 8883);
    assert_eq!(mqtt("enable_tls = true\nport = 1883").port, 1883);
}

#[test]
fn what_cannot_be_said_to_a_broker_is_refused_by_name() {
    for (options, reason) in [
        ("enable_moonraker_api = true", "needs `api_user`"),
        ("password = \"hunter2\"", "needs `username`"),
        ("certificate = \"/a.pem\"", "needs `enable_tls = true`"),
        ("enable_tls = true\ncertificate = \"a.pem\"", "a whole path"),
        ("instance_name = \"a/+\"", "is not a topic"),
        ("instance_name = \"\"", "is not a topic"),
        ("discovery_prefix = \"$SYS\"", "is not a topic"),
        ("default_qos = 3", "0, 1 or 2, not 3"),
        ("status_interval = 0.1", "from 0.25 to 3600"),
        ("status_interval = nan", "from 0.25 to 3600"),
        ("status_objects = [\"=position\"]", "is no object"),
        ("status_objects = [\"toolhead=a,,b\"]", "is no object"),
        ("client_id = \"\"", "`client_id`"),
        ("port = 0", "cannot be 0"),
        ("mqtt_protocol = \"v5\"", "mqtt_protocol"),
    ] {
        let ConfigError::Parse { source, .. } = file(&format!("{BROKER}{options}\n")).unwrap_err()
        else {
            panic!("a parse error was expected");
        };
        let refused = source.to_string();

        assert!(refused.contains(reason), "{options}: {refused}");
        assert!(!refused.contains("hunter2"), "{options}: {refused}");
    }
}

#[test]
fn a_password_of_the_broker_is_shown_nowhere() {
    let read = file(&format!(
        "{BROKER}username = \"me\"\npassword = \"hunter2\"\n"
    ))
    .unwrap();

    let told = toml::to_string(&read.config).unwrap();

    assert!(!told.contains("hunter2"), "{told}");
    assert!(!format!("{read:?}").contains("hunter2"));
    assert_eq!(read.written["mqtt"]["password"], "hidden");
    assert_eq!(read.written["mqtt"].len(), 3);
}

#[test]
fn a_device_over_mqtt_needs_a_broker() {
    let plug = "[power.plug]\ntype = \"mqtt\"\ncommand_topic = \"plug/set\"\n\
        state_topic = \"plug\"\n";
    let meter = "[sensor.meter]\ntype = \"mqtt\"\nstate_topic = \"plug/energy\"\n\
        parameters.power = { path = \"ENERGY.Power\" }\n";

    for alone in [plug, meter] {
        let refused = file(alone).unwrap_err();

        assert!(matches!(refused, ConfigError::MqttMissing { .. }));
    }

    let whole = file(&format!("{BROKER}{plug}{meter}")).unwrap().config;
    let PowerKind::Mqtt(plug) = &whole.power["plug"].kind else {
        panic!("a device over MQTT was expected");
    };
    let SensorKind::Mqtt(meter) = &whole.sensor["meter"].kind else {
        panic!("a sensor over MQTT was expected");
    };

    assert_eq!(plug.command_topic, topic("plug/set"));
    assert_eq!(
        (plug.payload_on.as_str(), plug.payload_off.as_str()),
        ("on", "off")
    );
    assert!(!plug.retain_command_state && plug.query.is_none());
    assert_eq!(plug.state_timeout, Duration::from_secs(2));
    assert_eq!(meter.topic, topic("plug/energy"));
    assert_eq!(meter.paths["power"].as_deref(), Some("ENERGY.Power"));
}

#[test]
fn every_example_for_the_owner_is_a_configuration() {
    let page = include_str!("../../../../docs/mqtt.md");
    let examples = page
        .split("```toml\n")
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap())
        .collect::<Vec<_>>();

    assert_eq!(examples.len(), 6);

    for example in examples {
        assert!(file(example).unwrap().config.mqtt.is_some(), "{example}");
    }
}
