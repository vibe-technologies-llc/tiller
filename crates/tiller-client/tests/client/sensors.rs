use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{
    Chart, ChartMoment, Degrees, Plot, SensorRow, Session, SessionOptions, Thermal,
};
use tiller_protocol::calls::server::ClientKind;

const NOW: Duration = Duration::from_hours(499_475);
const LIST: &str = "server.sensors.list";
const MEASUREMENTS: &str = "server.sensors.measurements";
const CONFIG: &str = "server.config";

struct Bench {
    session: Session,
    now: Duration,
    components: Vec<&'static str>,
    sensors: Value,
    measurements: Value,
    config: Value,
    degrees: Degrees,
    asked: Vec<String>,
}

fn sensor(name: &str, values: &Value, units: &Value) -> Value {
    let info: Vec<_> = units
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, units)| json!({"name": name, "units": units}))
        .collect();

    json!({
        "id": name, "friendly_name": name, "type": "file",
        "values": values, "parameter_info": info
    })
}

fn enclosure() -> Value {
    json!({"enclosure": sensor(
        "Enclosure",
        &json!({"humidity": 45.5, "temperature": 30.25}),
        &json!({"humidity": "%", "temperature": "°C"}),
    )})
}

impl Bench {
    fn new(sensors: Value) -> Self {
        let mut options = SessionOptions::new("test", "1", ClientKind::Other);

        options.reads_the_settings = true;

        Self {
            session: Session::new(options),
            now: NOW,
            components: vec!["sensor"],
            sensors,
            measurements: json!({}),
            config: json!({}),
            degrees: Degrees::Celsius,
            asked: Vec::new(),
        }
    }

    fn open(mut self) -> Self {
        self.session.opened(self.now);
        self.converse();
        self
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let request: Value = serde_json::from_str(&frame).unwrap();
            let method = request["method"].as_str().unwrap().to_owned();
            let mut answer = self.answer(&method);

            answer["jsonrpc"] = json!("2.0");
            answer["id"] = request["id"].clone();

            self.asked.push(method);
            self.session
                .received(self.now, &answer.to_string())
                .unwrap();
        }
    }

    fn answer(&mut self, method: &str) -> Value {
        let result = match method {
            "server.info" => json!({
                "klippy_connected": true, "klippy_state": "ready",
                "moonraker_version": "v0.9.3", "components": self.components
            }),
            "printer.info" => json!({"state": "ready", "state_message": ""}),
            "printer.objects.list" => json!({"objects": ["extruder", "heater_bed"]}),
            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "extruder": {"temperature": 20.0, "target": 0.0, "power": 0.0},
                "heater_bed": {"temperature": 20.0, "target": 0.0, "power": 0.0}
            }}),
            "server.database.get_item" => json!({
                "namespace": "tiller", "key": null,
                "value": {"units": {"temperature": self.degrees}}
            }),
            "server.gcode_store" => json!({"gcode_store": []}),
            "server.temperature_store" => json!({}),
            LIST => json!({"sensors": self.sensors}),
            MEASUREMENTS => self.measurements.clone(),
            CONFIG => json!({"config": self.config, "orig": {}, "files": []}),
            _ => return json!({"error": {"code": -32601, "message": "Method not found"}}),
        };

        json!({ "result": result })
    }

    fn notify(&mut self, changed: &Value) {
        let notification = json!({
            "jsonrpc": "2.0", "method": "notify_sensor_update", "params": [changed]
        });

        self.session
            .received(self.now, &notification.to_string())
            .unwrap();
        self.converse();
    }

    fn pass(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.now += Duration::from_secs(1);
            self.session.tick(self.now);
        }

        self.converse();
    }

    fn rows(&self) -> Vec<SensorRow> {
        SensorRow::all(&self.session)
    }

    fn told(&self) -> Vec<(String, String)> {
        self.rows()
            .into_iter()
            .map(|row| (row.name, row.value))
            .collect()
    }

    fn times_asked(&self, method: &str) -> usize {
        self.asked.iter().filter(|asked| *asked == method).count()
    }

    fn chart(&self) -> Chart {
        Chart::of(
            &self.session,
            Plot {
                width: 300.0,
                height: 200.0,
                span: Chart::SPAN,
            },
        )
    }
}

fn pair(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}

#[test]
fn without_the_component_nothing_is_asked_and_nothing_shown() {
    let mut bench = Bench::new(enclosure());

    bench.components = Vec::new();

    let bench = bench.open();

    assert_eq!(bench.rows(), []);
    assert_eq!(bench.times_asked(LIST), 0);
    assert_eq!(bench.times_asked(MEASUREMENTS), 0);
}

#[test]
fn one_value_is_named_after_its_sensor_and_several_after_their_parameter_too() {
    let mut sensors = enclosure();

    sensors["plug"] = sensor("Plug", &json!({"power": 120.0}), &json!({"power": "W"}));

    let bench = Bench::new(sensors).open();

    assert_eq!(
        bench.told(),
        [
            pair("Enclosure · humidity", "45.5 %"),
            pair("Enclosure · temperature", "30.2 °C"),
            pair("Plug", "120 W"),
        ]
    );
    assert_eq!(bench.times_asked(CONFIG), 0);
}

#[test]
fn a_temperature_is_drawn_among_the_others_and_nothing_else_is() {
    let mut bench = Bench::new(enclosure());

    bench.measurements = json!({"enclosure": {
        "temperature": [29.0, 29.5, 30.25],
        "humidity": [40.0, 45.5, 45.5]
    }});

    let mut bench = bench.open();

    bench.pass(1);

    let rows = bench.rows();
    let chart = bench.chart();
    let moment = ChartMoment::of(&bench.session, Chart::SPAN, 1.0).unwrap();

    assert_eq!(rows[1].line, Some(2));
    assert_eq!(rows[1].trace, None);
    assert_eq!(rows[0].line, None);
    assert_eq!(chart.lines.len(), Thermal::all(&bench.session).len() + 1);
    assert_eq!(chart.lines[2].name, "Enclosure · temperature");
    assert_eq!(chart.lines[2].colour, 2);
    assert!(
        chart.lines[2]
            .words
            .contains("30.2 °C, lowest 29.0 °C, highest 30.2 °C")
    );
    assert_eq!(moment.values.len(), 3);
}

#[test]
fn what_is_no_temperature_has_a_line_of_its_own_with_its_range_in_words() {
    let mut bench = Bench::new(enclosure());

    bench.measurements = json!({"enclosure": {"humidity": [40.0, 45.5]}});

    let bench = bench.open();
    let trace = bench.rows()[0].trace.clone().unwrap();

    assert_eq!(trace.range, "40.0 % to 45.5 %");
    assert_eq!(
        trace.words,
        "Enclosure · humidity: 45.5 %, lowest 40.0 %, highest 45.5 %"
    );
    assert_ne!(trace.strokes, Vec::<tiller_client::Stroke>::new());
}

#[test]
fn a_fahrenheit_owner_reads_a_celsius_sensor_in_fahrenheit_and_the_other_way_round() {
    let mut bench = Bench::new(enclosure());

    bench.degrees = Degrees::Fahrenheit;

    let bench = bench.open();

    assert_eq!(bench.told()[1].1, "86.5 °F");

    let fahrenheit = sensor("Shed", &json!({"air": 86.0}), &json!({"air": "°F"}));
    let mut bench = Bench::new(json!({"shed": fahrenheit})).open();

    assert_eq!(bench.told(), [pair("Shed", "30.0 °C")]);

    bench.pass(1);

    assert!(bench.chart().lines[2].words.contains("30.0 °C"));
}

#[test]
fn a_value_that_changes_keeps_its_decimals_and_room() {
    let plug = sensor("Plug", &json!({"power": 120.125}), &json!({"power": "W"}));
    let mut bench = Bench::new(json!({"plug": plug})).open();

    bench.notify(&json!({"plug": {"power": 5}}));

    let row = bench.rows().remove(0);

    assert_eq!(row.value, "5.000 W");
    assert_eq!(row.room, "120.125 W".len());
}

#[test]
fn a_silent_value_says_so_and_is_never_nought_until_it_speaks_again() {
    let mut bench = Bench::new(enclosure()).open();

    bench.notify(&json!({"enclosure": {"temperature": 31.0}}));

    let silent = bench.rows().remove(0);

    assert!(silent.is_silent);
    assert_eq!(silent.value, "no value");
    assert_eq!(bench.told()[1].1, "31.0 °C");

    bench.notify(&json!({"enclosure": {"humidity": 50.0, "temperature": 31.0}}));

    assert_eq!(bench.told()[0].1, "50.0 %");
}

#[test]
fn the_curve_is_read_once_and_gone_on_with_once_a_second() {
    let mut bench = Bench::new(enclosure());

    bench.measurements = json!({"enclosure": {"temperature": [20.0, 21.0]}});

    let mut bench = bench.open();

    bench.pass(1);
    bench.notify(&json!({"enclosure": {"temperature": 40.0, "humidity": 45.5}}));
    bench.pass(1);

    let words = bench.chart().lines[2].words.clone();

    assert_eq!(
        words,
        "Enclosure · temperature: 40.0 °C, lowest 20.0 °C, highest 40.0 °C"
    );
    assert_eq!(bench.times_asked(MEASUREMENTS), 1);
    assert_eq!(bench.times_asked(LIST), 1);
}

#[test]
fn an_older_moonraker_without_parameter_info_is_asked_for_units_in_its_configuration() {
    let mut bench = Bench::new(json!({"plug": {
        "id": "plug", "friendly_name": "Plug", "type": "mqtt",
        "values": {"power": 4.0}
    }}));

    bench.config = json!({"sensor plug": {
        "type": "mqtt",
        "parameter_power": {"units": "W"},
        "parameter_energy": {"units": "kWh"}
    }});

    let bench = bench.open();

    assert_eq!(
        bench.told(),
        [
            pair("Plug · energy", "no value"),
            pair("Plug · power", "4 W"),
        ]
    );
}

#[test]
fn odd_values_and_names_are_passed_over_or_made_harmless() {
    let odd = json!({
        "id": "odd", "friendly_name": format!("a\n\u{202e}b{}", "x".repeat(300)), "type": "mqtt",
        "values": {"text": "warm", "flag": true, "huge": 1e300, "fine": 2.5},
        "parameter_info": [{"name": "fine", "units": "u".repeat(100)}]
    });
    let mut bench = Bench::new(json!({"odd": odd})).open();

    let rows = bench.rows();

    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.name.chars().count() < 130));
    assert!(!rows[0].name.contains(['\n', '\u{202e}']));
    assert_eq!(rows[0].value.chars().count(), "2.5 ".len() + 12);
    assert_eq!(rows[1].value, "no value");

    bench.notify(&json!({"odd": {"fine": "no", "huge": 3}}));

    assert_eq!(bench.rows()[0].value, "no value");
}

#[test]
fn a_sensor_that_comes_or_goes_changes_the_rows() {
    let mut bench = Bench::new(enclosure()).open();

    bench.session.closed();

    assert!(bench.rows().iter().all(|row| row.is_old));

    bench.sensors = json!({"shed": sensor("Shed", &json!({"air": 4.0}), &json!({"air": "C"}))});

    let mut bench = bench.open();

    assert_eq!(bench.told(), [pair("Shed", "4.0 °C")]);

    bench.sensors["plug"] = sensor("Plug", &json!({"power": 1.0}), &json!({"power": "W"}));
    bench.notify(&json!({"plug": {"power": 1.0}}));

    assert_eq!(bench.rows().len(), 2);

    bench.components = Vec::new();
    bench.session.closed();

    let bench = bench.open();

    assert_eq!(bench.rows(), []);
}

#[test]
fn two_sensors_called_alike_are_told_apart() {
    let one = sensor("Box", &json!({"air": 1.0}), &json!({"air": "C"}));
    let bench = Bench::new(json!({"one": one.clone(), "two": one})).open();

    assert_eq!(
        bench.told(),
        [pair("Box (one)", "1.0 °C"), pair("Box (two)", "1.0 °C")]
    );
}
