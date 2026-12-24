use std::fs;

use super::*;
use crate::{Config, ConfigError, ConfigFile};

const PRINTER: &str = "[power.printer]\n";

fn file(text: &str) -> Result<ConfigFile, ConfigError> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tiller.toml");

    fs::write(&path, text).unwrap();

    ConfigFile::load(&path)
}

fn device(options: &str) -> PowerSection {
    file(&format!("{PRINTER}{options}\n"))
        .unwrap()
        .config
        .power
        .remove("printer")
        .unwrap()
}

fn refusal(options: &str) -> String {
    let ConfigError::Parse { source, .. } = file(&format!("{PRINTER}{options}\n")).unwrap_err()
    else {
        panic!("a parse error was expected");
    };

    source.to_string()
}

#[test]
fn a_device_takes_moonrakers_names_and_defaults() {
    let plug = device("type = \"tasmota\"\naddress = \"192.168.1.124\"\npassword = \"hunter2\"");

    let PowerKind::Tasmota(tasmota) = &plug.kind else {
        panic!("a Tasmota was expected");
    };
    let login = tasmota.login.as_ref().unwrap();

    assert_eq!(tasmota.address.host, "192.168.1.124");
    assert_eq!(
        (login.user.as_str(), login.password.reveal()),
        ("admin", "hunter2")
    );
    assert_eq!((tasmota.output, tasmota.off_seconds_later), (1, None));
    assert_eq!(plug.initial_state, None);
    assert_eq!(plug.off_when_shutdown_after, None);
    assert_eq!(plug.restart_klipper_after, None);
    assert!(plug.restrict_action_processing);
    assert!(!plug.locked_while_printing && !plug.on_when_job_queued);
}

#[test]
fn what_a_device_does_beside_switching_is_read() {
    let relay = device(
        "type = \"gpio\"\npin = \"!gpiochip4/gpio26\"\ninitial_state = \"off\"\n\
         off_when_shutdown = true\noff_when_shutdown_delay = 30\nlocked_while_printing = true\n\
         restart_klipper_when_powered = true\nrestart_delay = 2.5\ntimer = 0.5\n\
         bound_services = [\"KlipperScreen.service\"]\non_when_job_queued = true\n\
         restrict_action_processing = false",
    );
    let pin = GpioPin {
        chip: "gpiochip4".to_owned(),
        line: 26,
        is_inverted: true,
    };

    assert_eq!(
        relay.kind,
        PowerKind::Gpio(GpioSection {
            pin,
            on_for_at_most: Some(Duration::from_millis(500))
        })
    );
    assert_eq!(relay.initial_state, Some(InitialState::Off));
    assert_eq!(relay.off_when_shutdown_after, Some(Duration::from_secs(30)));
    assert_eq!(
        relay.restart_klipper_after,
        Some(Duration::from_millis(2500))
    );
    assert_eq!(relay.bound_services[0].as_str(), "KlipperScreen");
    assert!(relay.locked_while_printing && relay.on_when_job_queued);
    assert!(!relay.restrict_action_processing);
}

#[test]
fn every_kind_is_read_with_its_own_options() {
    let home = device(
        "type = \"homeassistant\"\naddress = \"home.lan\"\ndevice = \"switch.printer\"\n\
         token = \"hunter2\"",
    );
    let PowerKind::HomeAssistant(home) = home.kind else {
        panic!("a Home Assistant was expected");
    };

    assert_eq!(home.address.to_string(), "home.lan:8123");
    assert_eq!(
        (home.entity.as_str(), home.domain.as_str()),
        ("switch.printer", "switch")
    );
    assert_eq!(home.status_delay, Duration::from_secs(1));

    for fits in [
        "type = \"klipper_device\"\nobject_name = \"output_pin my_pin\"\ntimer = 3",
        "type = \"klipper_device\"\nobject_name = \"gcode_macro SET_FLARE\"",
        "type = \"shelly\"\naddress = \"plug.lan\"\noutput_id = 1\ntimer = 5\nuser = \"me\"",
        "type = \"http\"\non_url = \"http://a/on\"\noff_url = \"http://a/off\"\n\
         status_url = \"http://a/\"\nmethod = \"POST\"\nstatus_key = \"relay.state\"",
    ] {
        device(fits);
    }
}

#[test]
fn what_a_device_cannot_do_is_refused_by_name() {
    for (options, reason) in [
        ("type = \"tasmota\"", "tasmota needs `address`"),
        ("type = \"mqtt\"", "mqtt needs `command_topic`"),
        (
            "type = \"mqtt\"\ncommand_topic = \"a\"\nstate_topic = \"b/#\"",
            "is not a topic",
        ),
        (
            "type = \"mqtt\"\ncommand_topic = \"a\"\nstate_topic = \"b\"\npoll_interval = 5",
            "does not take `poll_interval`",
        ),
        (
            "type = \"mqtt\"\ncommand_topic = \"a\"\nstate_topic = \"b\"\npayload_on = \"off\"",
            "are the same",
        ),
        (
            "type = \"mqtt\"\ncommand_topic = \"a\"\nstate_topic = \"b\"\nquery_payload = \"?\"",
            "needs `query_topic`",
        ),
        (
            "type = \"gpio\"\npin = \"gpio1\"\nstate_topic = \"a\"",
            "does not take `state_topic`",
        ),
        ("type = \"hue\"", "hue"),
        ("type = \"gpio\"\npin = \"26\"", "\"26\" is not a pin"),
        ("type = \"gpio\"\npin = \"gpio+1\"", "is not a pin"),
        ("type = \"gpio\"\npin = \"gpio1\"\nfoo = 1", "foo"),
        (
            "type = \"gpio\"\npin = \"gpio1\"\naddress = \"a\"",
            "does not take `address`",
        ),
        ("type = \"gpio\"\npin = \"gpio1\"\ntimer = 0", "timer"),
        (
            "type = \"gpio\"\npin = \"gpio1\"\ninitial_state = 1",
            "\"on\" or \"off\"",
        ),
        (
            "type = \"tasmota\"\naddress = \"a\"\ntimer = 1.5",
            "whole seconds",
        ),
        (
            "type = \"tasmota\"\naddress = \"a\"\ntimer = 400",
            "from 1 to 360",
        ),
        (
            "type = \"tasmota\"\naddress = \"a\"\npoll_interval = 0.5",
            "from 1 to",
        ),
        (
            "type = \"klipper_device\"\nobject_name = \"output_pin a b\"",
            "cannot be switched",
        ),
        (
            "type = \"klipper_device\"\nobject_name = \"output_pin a\"\noff_when_shutdown = true",
            "does not take `off_when_shutdown`",
        ),
        (
            "type = \"klipper_device\"\nobject_name = \"output_pin a\"\n\
             bound_services = [\"klipper\"]",
            "cannot be bound to klipper",
        ),
        (
            "type = \"homeassistant\"\naddress = \"a\"\ntoken = \"b\"\ndevice = \"switch/../x\"",
            "`device` cannot be",
        ),
    ] {
        let refused = refusal(options);

        assert!(refused.contains(reason), "{options}: {refused}");
        assert!(refused.contains("power.printer"), "{options}: {refused}");
    }

    assert!(matches!(
        file("[power.\"\"]\ntype = \"gpio\"\npin = \"gpio1\"\n"),
        Err(ConfigError::PowerName { .. })
    ));
}

#[test]
fn no_secret_is_shown_wherever_the_configuration_is() {
    let text = "[power.home]\ntype = \"homeassistant\"\naddress = \"home.lan\"\n\
        device = \"switch.printer\"\ntoken = \"hunter2\"\n\
        [power.plug]\ntype = \"shelly\"\naddress = \"plug.lan\"\npassword = \"hunter2\"\n\
        [power.relay]\ntype = \"http\"\non_url = \"http://relay.lan/hunter2/on\"\n\
        off_url = \"http://relay.lan/hunter2/off\"\nstatus_url = \"http://relay.lan/?key=hunter2\"\n";

    let read = file(text).unwrap();
    let told = toml::to_string(&read.config).unwrap();
    let written = &read.written["power"];

    assert!(!told.contains("hunter2"), "{told}");
    assert!(!format!("{read:?}").contains("hunter2"));
    assert!(told.contains("password = \"hidden\""));
    assert!(written["relay"].contains("http://relay.lan"));
    assert!(written["home"].contains("token = \"hidden\""));
    assert!(!written["home"].contains("locked_while_printing"));
}

#[test]
fn a_fault_beside_a_secret_does_not_repeat_it() {
    for options in [
        "type = \"shelly\"\naddress = \"plug.lan\"\npasswrd = \"hunter2\"",
        "type = \"shelly\"\naddress = \"plug.lan\"\npassword = [\"hunter2\"]",
        "type = \"shelly\"\naddress = \"pi:hunter2@plug.lan\"",
        "type = \"shelly\"\npassword = \"hunter2",
        "type = \"http\"\non_url = \"plug.lan/hunter2\"",
    ] {
        let fault = file(&format!("{PRINTER}{options}\n")).unwrap_err();

        assert!(
            !format!("{fault} {fault:?}").contains("hunter2"),
            "{options}"
        );
        assert!(!refusal(options).contains("hunter2"), "{options}");
    }
}

#[test]
fn a_configuration_without_devices_has_none() {
    assert!(Config::default().power.is_empty());
}

#[test]
fn every_example_for_the_owner_is_a_configuration() {
    let page = include_str!("../../../../docs/power.md");
    let examples = page
        .split("```toml\n")
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap())
        .collect::<Vec<_>>();

    assert_eq!(examples.len(), 7);

    for example in examples {
        assert_eq!(file(example).unwrap().config.power.len(), 1, "{example}");
    }
}
