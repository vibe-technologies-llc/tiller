use std::time::Duration;

use serde_json::{Value, json};
use tiller_config::Config;
use tiller_server::{Host, Limits};
use tokio::time::{sleep, timeout};

use crate::{
    files::{
        dropped_link::{Computer, attentive},
        history::{EXTRUDING, ask, ended, listed, told},
        printer::{PATIENCE, Printer},
    },
    printer::sensors::{PretendSensor, within_reach},
};

const AN_HOUR: Duration = Duration::from_hours(1);
const PLUG: &str = "sensor plug";

fn meter(energy: f64, temperature: f64) -> Value {
    json!({"energy": energy, "temperature": temperature})
}

fn with_a_plug(sensor: &PretendSensor) -> Config {
    let section = json!({
        "type": "http",
        "url": sensor.url(),
        "poll_interval": 1,
        "parameters": {
            "energy": {"path": "energy", "units": "kWh"},
            "temperature": {"path": "temperature", "units": "°C"}
        },
        "history": {
            "used": {
                "parameter": "energy",
                "description": "Energy used",
                "strategy": "delta",
                "init_tracker": true,
                "report_total": true,
                "report_maximum": true,
                "precision": 3
            },
            "warmest": {"parameter": "temperature", "strategy": "maximum"}
        }
    });
    let mut config = Config::default();

    config
        .sensor
        .insert("plug".to_owned(), serde_json::from_value(section).unwrap());

    config
}

fn limits() -> Limits {
    Limits {
        keep_job_every: Duration::ZERO,
        sensor_poll_at_most: Some(Duration::from_millis(20)),
        ..attentive()
    }
}

fn host(computer: &Computer) -> Host {
    within_reach(computer.host())
}

async fn beside(computer: &Computer, sensor: &PretendSensor) -> Printer {
    let printer =
        Printer::start_beside_klipper_configured(host(computer), limits(), with_a_plug(sensor))
            .await;

    printer.put("gcodes/job/now.gcode", EXTRUDING);
    printer
}

async fn measures(printer: &Printer, values: &Value) {
    timeout(PATIENCE, async {
        while ask(printer, "GET /server/sensors/info?sensor=plug").await["values"] != *values {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
}

async fn history_shows(printer: &Printer, used: f64) {
    timeout(PATIENCE, async {
        while listed(printer).await[0]["auxiliary_data"][0]["value"] != json!(used) {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
}

fn measured(used: f64, warmest: f64) -> Value {
    json!([
        {
            "provider": PLUG,
            "name": "used",
            "value": used,
            "description": "Energy used",
            "units": "kWh"
        },
        {
            "provider": PLUG,
            "name": "warmest",
            "value": warmest,
            "description": "temperature tracker",
            "units": "°C"
        }
    ])
}

fn totals(maximum: f64, total: f64) -> Value {
    json!([{"provider": PLUG, "field": "used", "maximum": maximum, "total": total}])
}

#[tokio::test]
async fn the_history_shows_what_each_job_used_by_a_meter_and_the_totals_of_all() {
    let sensor = PretendSensor::start(meter(100.5, 30.0)).await;
    let printer = beside(&Computer::that_sees_klipper(), &sensor).await;
    let mut client = printer.connect().await;

    measures(&printer, &meter(100.5, 30.0)).await;

    let before = ask(&printer, "GET /server/history/totals").await;

    printer.starts_to_print("job/now.gcode").await;

    let added = told(&mut client).await;

    sensor.says(Some(meter(100.75, 44.0)));
    history_shows(&printer, 0.25).await;
    sensor.says(Some(meter(101.0, 41.0)));
    history_shows(&printer, 0.5).await;
    printer.klipper().advance(AN_HOUR).unwrap();

    let finished = told(&mut client).await;

    sensor.says(Some(meter(103.0, 20.0)));
    measures(&printer, &meter(103.0, 20.0)).await;
    printer.starts_to_print("job/now.gcode").await;

    let second = told(&mut client).await;

    sensor.says(Some(meter(103.125, 21.0)));
    history_shows(&printer, 0.125).await;
    printer.klipper().advance(AN_HOUR).unwrap();

    let jobs = ended(&printer, 2).await;
    let after = ask(&printer, "GET /server/history/totals").await;
    let reset = printer
        .json("POST /server/history/reset_totals", json!({}))
        .await
        .json();
    let anew = ask(&printer, "GET /server/history/totals").await;

    assert_eq!(before["auxiliary_totals"], totals(0.0, 0.0));
    assert_eq!(added["job"]["auxiliary_data"], measured(0.0, 0.0));
    assert_eq!(finished["job"]["auxiliary_data"], measured(0.5, 44.0));
    assert_eq!(second["job"]["auxiliary_data"], measured(0.0, 0.0));
    assert_eq!(jobs[0]["auxiliary_data"], measured(0.125, 21.0));
    assert_eq!(jobs[1]["auxiliary_data"], measured(0.5, 44.0));
    assert_eq!(after["auxiliary_totals"], totals(0.5, 0.625));
    assert_eq!(
        reset["result"]["last_auxiliary_totals"],
        after["auxiliary_totals"]
    );
    assert_eq!(anew["auxiliary_totals"], totals(0.0, 0.0));
}

#[tokio::test]
async fn what_a_print_uses_goes_on_counting_when_we_start_again_in_the_middle() {
    let sensor = PretendSensor::start(meter(100.0, 40.0)).await;
    let computer = Computer::that_sees_klipper();

    let printer = beside(&computer, &sensor).await;

    measures(&printer, &meter(100.0, 40.0)).await;
    printer.starts_to_print("job/now.gcode").await;
    sensor.says(Some(meter(100.5, 55.0)));
    history_shows(&printer, 0.5).await;

    let stopped = printer
        .stopped_while(|_klipper| sensor.says(Some(meter(102.0, 35.0))))
        .await;
    let printer = stopped
        .started_configured(host(&computer), limits(), with_a_plug(&sensor))
        .await;

    history_shows(&printer, 2.0).await;
    printer.klipper().advance(AN_HOUR).unwrap();

    let jobs = ended(&printer, 1).await;
    let after = ask(&printer, "GET /server/history/totals").await;

    assert_eq!(jobs[0]["status"], "completed");
    assert_eq!(jobs[0]["auxiliary_data"], measured(2.0, 55.0));
    assert_eq!(after["auxiliary_totals"], totals(2.0, 2.0));
}

#[tokio::test]
async fn mainsail_finds_the_columns_of_a_meter_in_the_configuration() {
    let sensor = PretendSensor::start(meter(100.0, 40.0)).await;
    let printer = beside(&Computer::that_sees_klipper(), &sensor).await;

    let config = ask(&printer, "GET /server/config").await;
    let told = ask(
        &printer,
        "GET /server/sensors/info?sensor=plug&extended=true",
    )
    .await;

    let used = &config["config"][PLUG]["history_field_used"];

    assert_eq!(
        (&used["desc"], &used["units"], &used["parameter"]),
        (&json!("Energy used"), &json!("kWh"), &json!("energy"))
    );
    assert_eq!(
        told["history_fields"],
        json!([
            {
                "field": "used",
                "provider": PLUG,
                "description": "Energy used",
                "strategy": "delta",
                "units": "kWh",
                "init_tracker": true,
                "exclude_paused": false,
                "report_total": true,
                "report_maximum": true,
                "precision": 3,
                "parameter": "energy"
            },
            {
                "field": "warmest",
                "provider": PLUG,
                "description": "temperature tracker",
                "strategy": "maximum",
                "units": "°C",
                "init_tracker": false,
                "exclude_paused": false,
                "report_total": false,
                "report_maximum": false,
                "precision": null,
                "parameter": "temperature"
            }
        ])
    );
}
