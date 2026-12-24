use std::fs;

use super::*;
use crate::{Config, ConfigError, ConfigFile};

const PARAMETER: &str = "parameters.temperature = {}\n";

fn file(text: &str) -> Result<ConfigFile, ConfigError> {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tiller.toml");

    fs::write(&path, text).unwrap();

    ConfigFile::load(&path)
}

fn sensor(options: &str) -> SensorSection {
    file(&format!("[sensor.chamber]\n{options}\n"))
        .unwrap()
        .config
        .sensor
        .remove("chamber")
        .unwrap()
}

fn refusal(options: &str) -> String {
    let ConfigError::Parse { source, .. } =
        file(&format!("[sensor.chamber]\n{options}\n")).unwrap_err()
    else {
        panic!("a parse error was expected");
    };

    source.to_string()
}

#[test]
fn every_example_for_the_owner_is_a_configuration() {
    let page = include_str!("../../../../docs/sensors.md");
    let examples = page
        .split("```toml\n")
        .skip(1)
        .map(|rest| rest.split("```").next().unwrap())
        .collect::<Vec<_>>();

    assert_eq!(examples.len(), 5);

    for example in examples {
        assert_eq!(file(example).unwrap().config.sensor.len(), 1, "{example}");
    }
}

#[test]
fn an_address_is_read_with_the_place_of_each_value() {
    let chamber = sensor(
        "type = \"http\"\nurl = \"http://chamber.lan/state?key=hunter2\"\ntoken = \"hunter2\"\n\
         name = \"The chamber\"\npoll_interval = 2.5\nsensor_store_size = 60\n\
         parameters.temperature = { path = \"bme.0.t\", units = \"°C\" }\n\
         parameters.humidity = { path = \"bme.0.h\", units = \"%\", scale = 0.1 }",
    );

    let SensorKind::Http(http) = &chamber.kind else {
        panic!("an address was expected");
    };

    assert_eq!(http.url.get().path_and_query(), "/state?key=hunter2");
    assert!(matches!(
        &http.credential,
        Some(SensorCredential::Token(token)) if token.reveal() == "hunter2"
    ));
    assert_eq!(http.paths["temperature"].as_deref(), Some("bme.0.t"));
    assert_eq!(chamber.friendly_name.as_deref(), Some("The chamber"));
    assert_eq!(chamber.poll_interval, Duration::from_millis(2500));
    assert_eq!(chamber.store_size.get(), 60);
    assert_eq!(
        chamber.parameters["humidity"],
        SensorParameter {
            units: Some("%".to_owned()),
            scale: 0.1
        }
    );
}

#[test]
fn a_file_is_named_by_its_device_and_moonrakers_store_size_holds() {
    let board = sensor(
        "type = \"file\"\n\
         parameters.temperature = { file = \"/sys/bus/w1/devices/28-0316a2795bff/temperature\" }",
    );

    let SensorKind::File(board_files) = &board.kind else {
        panic!("a file was expected");
    };

    assert_eq!(
        board_files.files["temperature"],
        SensorFile {
            folder: SensorFolder::OneWire,
            device: "28-0316a2795bff".to_owned(),
            file: "temperature".to_owned()
        }
    );
    assert_eq!(board.poll_interval, Duration::from_secs(10));
    assert_eq!(board.store_size.get(), 1200);
    assert_eq!(
        board.parameters["temperature"].scale.to_bits(),
        1.0_f64.to_bits()
    );
}

#[test]
fn what_the_history_keeps_of_a_sensor_has_moonrakers_defaults_and_the_units_of_its_parameter() {
    let plug = sensor(
        "type = \"http\"\nurl = \"http://plug.lan/\"\n\
         parameters.energy = { path = \"e\", units = \"kWh\" }\n\
         parameters.power = { path = \"p\" }\n\
         history.used = { parameter = \"energy\", description = \"Energy used\", strategy = \"delta\", \
         units = \"Wh\", init_tracker = true, exclude_paused = true, report_total = true, \
         report_maximum = true, precision = 3 }\n\
         history.meter = { parameter = \"energy\" }",
    );

    assert_eq!(
        plug.history["used"],
        HistoryField {
            parameter: "energy".to_owned(),
            description: "Energy used".to_owned(),
            strategy: HistoryStrategy::Delta,
            units: Some("Wh".to_owned()),
            init_tracker: true,
            exclude_paused: true,
            reports: ReportedTotals {
                total: true,
                maximum: true
            },
            precision: Some(3),
        }
    );
    assert_eq!(
        plug.history["meter"],
        HistoryField {
            parameter: "energy".to_owned(),
            description: "energy tracker".to_owned(),
            strategy: HistoryStrategy::Basic,
            units: Some("kWh".to_owned()),
            init_tracker: false,
            exclude_paused: false,
            reports: ReportedTotals::default(),
            precision: None,
        }
    );
}

#[test]
fn only_what_measures_is_read_from_this_computer() {
    for path in [
        "/etc/shadow",
        "/sys/class/hwmon",
        "/sys/class/hwmon/hwmon0",
        "/sys/class/hwmon/hwmon0/",
        "/sys/class/hwmon//temp1_input",
        "/sys/class/hwmon/../thermal/thermal_zone0/temp",
        "/sys/class/hwmon/hwmon0/../../../../etc/shadow",
        "/sys/class/hwmon/hwmon0/device/model",
        "/sys/class/hwmonx/hwmon0/temp1_input",
        "/sys/class/net/eth0/address",
        "sys/class/hwmon/hwmon0/temp1_input",
    ] {
        let refused = refusal(&format!(
            "type = \"file\"\nparameters.t = {{ file = \"{path}\" }}"
        ));

        assert!(refused.contains("is not read"), "{path}: {refused}");
    }
}

#[test]
fn what_a_sensor_cannot_do_is_refused_by_name() {
    let http = "type = \"http\"\nurl = \"http://a/\"\n";

    for (options, reason) in [
        ("type = \"mqtt\"".to_owned(), "needs `state_topic`"),
        (
            format!("type = \"mqtt\"\nstate_topic = \"a\"\n{PARAMETER}poll_interval = 5"),
            "does not take `poll_interval`",
        ),
        (
            format!("{http}{PARAMETER}state_topic = \"a\""),
            "does not take `state_topic`",
        ),
        ("type = \"zigbee\"".to_owned(), "zigbee"),
        (format!("type = \"http\"\n{PARAMETER}"), "needs `url`"),
        (http.to_owned(), "needs `parameters`"),
        (format!("type = \"file\"\n{PARAMETER}"), "needs `file`"),
        (
            format!("{http}parameters.t = {{ file = \"/sys/class/hwmon/a/b\" }}"),
            "does not take `file`",
        ),
        (
            "type = \"file\"\ntoken = \"a\"\nparameters.t = { file = \"/sys/class/hwmon/a/b\" }"
                .to_owned(),
            "does not take `token`",
        ),
        (
            format!("{http}{PARAMETER}user = \"me\""),
            "`user` with `password`",
        ),
        (
            format!("{http}{PARAMETER}user = \"me\"\npassword = \"a\"\ntoken = \"a\""),
            "`user` with `password`",
        ),
        (
            format!("{http}parameters.\"a b\" = {{}}"),
            "cannot be named \"a b\"",
        ),
        (
            format!("{http}parameters.t = {{ scale = 0 }}"),
            "other than 0",
        ),
        (
            format!("{http}parameters.t = {{ scale = nan }}"),
            "other than 0",
        ),
        (
            format!("{http}parameters.t = {{ units = \"\\n\" }}"),
            "cannot be the units",
        ),
        (format!("{http}parameters.t = {{ unit = \"%\" }}"), "unit"),
        (
            format!("{http}{PARAMETER}poll_interval = 0.5"),
            "from 1 to 86400",
        ),
        (
            format!("{http}{PARAMETER}sensor_store_size = 21601"),
            "21600 is the most",
        ),
        (
            format!("{http}{PARAMETER}name = \"\""),
            "cannot be named \"\"",
        ),
        (
            "type = \"http\"\nurl = \"a.lan/state\"".to_owned(),
            "`url` of a sensor",
        ),
    ] {
        let refused = refusal(&options);

        assert!(refused.contains(reason), "{options}: {refused}");
        assert!(refused.contains("sensor.chamber"), "{options}: {refused}");
    }

    assert!(matches!(
        file("[sensor.\"\"]\ntype = \"http\"\nurl = \"http://a/\"\nparameters.t = {}\n"),
        Err(ConfigError::SensorName { .. })
    ));
}

#[test]
fn what_the_history_cannot_keep_of_a_sensor_is_refused_by_name() {
    let http = "type = \"http\"\nurl = \"http://a/\"\n";

    for (options, reason) in [
        (
            format!("{http}{PARAMETER}history.\"a b\" = {{ parameter = \"temperature\" }}"),
            "cannot be named \"a b\"",
        ),
        (
            format!("{http}{PARAMETER}history.warmest = {{ parameter = \"humidity\" }}"),
            "which is no parameter",
        ),
        (
            format!("{http}{PARAMETER}history.warmest = {{ strategy = \"maximum\" }}"),
            "parameter",
        ),
        (
            format!(
                "{http}{PARAMETER}history.warmest = {{ parameter = \"temperature\", \
                 strategy = \"median\" }}"
            ),
            "median",
        ),
        (
            format!(
                "{http}{PARAMETER}history.warmest = {{ parameter = \"temperature\", desc = \"a\" }}"
            ),
            "desc",
        ),
        (
            format!(
                "{http}{PARAMETER}history.warmest = {{ parameter = \"temperature\", \
                 description = \"\" }}"
            ),
            "cannot be a `description`",
        ),
        (
            format!(
                "{http}{PARAMETER}history.warmest = {{ parameter = \"temperature\", \
                 precision = 16 }}"
            ),
            "15 decimal places",
        ),
    ] {
        let refused = refusal(&options);

        assert!(refused.contains(reason), "{options}: {refused}");
        assert!(refused.contains("sensor.chamber"), "{options}: {refused}");
    }
}

#[test]
fn no_secret_of_a_sensor_is_shown_wherever_the_configuration_is() {
    let text = "[sensor.a]\ntype = \"http\"\nurl = \"http://a.lan/hunter2?key=hunter2\"\n\
        token = \"hunter2\"\nparameters.t = { units = \"%\" }\n\
        [sensor.b]\ntype = \"http\"\nurl = \"http://b.lan/\"\nuser = \"me\"\n\
        password = \"hunter2\"\nparameters.t = {}\n";

    let read = file(text).unwrap();
    let told = toml::to_string(&read.config).unwrap();
    let written = &read.written["sensor"];

    assert!(!told.contains("hunter2"), "{told}");
    assert!(!format!("{read:?}").contains("hunter2"));
    assert!(written["a"].contains("http://a.lan"));
    assert!(written["a"].contains("token = \"hidden\""));
    assert!(!written["a"].contains("poll_interval"));
}

#[test]
fn a_configuration_without_sensors_has_none() {
    assert!(Config::default().sensor.is_empty());
}
