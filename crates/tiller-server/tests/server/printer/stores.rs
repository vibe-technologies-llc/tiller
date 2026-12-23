use std::time::Duration;

use serde_json::{Value, json};
use tiller_config::{Config, StoreSize};
use tiller_protocol::{KlippyState, StatusTree};
use tiller_server::Limits;
use tiller_sim::Arrival;
use tokio::time::{sleep, timeout};

use crate::printer::bench::{Bench, Client, PATIENCE, SCRIPT};

const TEMPERATURES: &str = "server.temperature_store";
const CONSOLE: &str = "server.gcode_store";

fn sampling_often() -> Limits {
    Limits {
        temperature_every: Duration::from_millis(10),
        ..Limits::default()
    }
}

fn length_of(store: &Value, sensor: &str) -> usize {
    store[sensor]["temperatures"].as_array().map_or(0, Vec::len)
}

async fn temperatures_until(client: &mut Client, holds: impl Fn(&Value) -> bool) -> Value {
    let seen = timeout(PATIENCE, async {
        loop {
            let store = client.ask(TEMPERATURES, json!({})).await.unwrap();

            if holds(&store) {
                return store;
            }

            sleep(Duration::from_millis(5)).await;
        }
    });

    seen.await
        .expect("the store never held what was waited for")
}

async fn ready_with(configure: impl FnOnce(&mut Config), limits: Limits) -> Bench {
    let bench = Bench::start_configured(configure, Arrival::Ready, limits).await;

    bench.reaches(KlippyState::Ready).await;
    bench
}

async fn restart_klipper(bench: &Bench, client: &mut Client) {
    client.call(SCRIPT, json!({"script": "RESTART"})).await;
    bench
        .simulator_shows("the restart", |simulator| {
            simulator.scripts().iter().any(|script| script == "RESTART")
        })
        .await;
    bench.advance_until(StatusTree::is_empty);
    bench.reaches(KlippyState::Disconnected).await;
}

fn messages(store: &Value) -> Vec<(String, String)> {
    store["gcode_store"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            (
                line["type"].as_str().unwrap().to_owned(),
                line["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn line(origin: &str, message: &str) -> (String, String) {
    (origin.to_owned(), message.to_owned())
}

#[tokio::test]
async fn a_client_that_just_connected_draws_the_whole_curve() {
    let bench = ready_with(
        |config| config.data_store.temperature_store_size = StoreSize::try_from(5).unwrap(),
        sampling_often(),
    )
    .await;
    let mut client = bench.connect().await;

    let store = temperatures_until(&mut client, |store| length_of(store, "extruder") == 5).await;
    let (code, over_http) = bench
        .get("/server/temperature_store?include_monitors=true")
        .await;
    let shown = client.ask("server.config", json!({})).await.unwrap();

    let mut sensors: Vec<_> = store.as_object().unwrap().keys().collect();

    sensors.sort();

    assert_eq!(
        sensors,
        ["extruder", "heater_bed", "temperature_sensor chamber"]
    );
    assert_eq!(
        store["extruder"]["targets"],
        json!([0.0, 0.0, 0.0, 0.0, 0.0])
    );
    assert_eq!(
        store["extruder"]["powers"],
        json!([0.0, 0.0, 0.0, 0.0, 0.0])
    );
    assert!(store["temperature_sensor chamber"]["targets"].is_null());
    assert_eq!(shown["config"]["data_store"]["temperature_store_size"], 5);
    assert_eq!(code, 200);
    assert_eq!(length_of(&over_http["result"], "heater_bed"), 5);
}

#[tokio::test]
async fn the_curve_follows_the_heaters_and_goes_on_through_a_restart_of_klipper() {
    let bench = ready_with(|_| {}, sampling_often()).await;
    let mut client = bench.connect().await;

    client.run("M104 S200").await.unwrap();
    bench.advance(5.0);

    let heating = temperatures_until(&mut client, |store| {
        store["extruder"]["targets"]
            .as_array()
            .is_some_and(|targets| targets.last() == Some(&json!(200.0)))
    })
    .await;

    restart_klipper(&bench, &mut client).await;

    let before = length_of(&heating, "extruder");
    let away = temperatures_until(&mut client, |store| {
        length_of(store, "extruder") > before + 3
    })
    .await;

    let temperatures = away["extruder"]["temperatures"].as_array().unwrap();

    assert_eq!(
        temperatures.last(),
        temperatures.get(temperatures.len() - 2)
    );
    assert!(temperatures.last().unwrap().is_number());
}

#[tokio::test]
async fn commands_and_responses_are_kept_in_order_and_counted_from_the_newest() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    client.run("M105").await.unwrap();

    let response = client.hears("notify_gcode_response").await;

    client.run("G90").await.unwrap();

    let store = client.ask(CONSOLE, json!({})).await.unwrap();
    let newest = client.ask(CONSOLE, json!({"count": 1})).await.unwrap();
    let (code, over_http) = bench.get("/server/gcode_store?count=2").await;
    let answered = line("response", response[0].as_str().unwrap());

    assert_eq!(
        messages(&store),
        [
            line("command", "M105"),
            answered.clone(),
            line("command", "G90")
        ]
    );
    assert!(store["gcode_store"][0]["time"].as_f64().unwrap() > 1_700_000_000.0);
    assert_eq!(messages(&newest), [line("command", "G90")]);
    assert_eq!(code, 200);
    assert_eq!(
        messages(&over_http["result"]),
        [answered, line("command", "G90")]
    );
}

#[tokio::test]
async fn what_the_siblings_of_a_script_send_is_a_command_and_a_pause_is_not() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    bench.write_long_print("long.gcode");

    let (code, _) = bench
        .post("/printer/gcode/script", &json!({"script": "G90"}))
        .await;

    client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await
        .unwrap();
    client.call("printer.print.pause", json!({})).await;
    bench.advance(10.0);

    let store = client.ask(CONSOLE, json!({})).await.unwrap();
    let commands: Vec<_> = messages(&store)
        .into_iter()
        .filter(|(origin, _)| origin == "command")
        .map(|(_, message)| message)
        .collect();

    assert_eq!(code, 200);
    assert_eq!(
        commands,
        ["G90", "SDCARD_PRINT_FILE FILENAME=\"long.gcode\""]
    );
}

#[tokio::test]
async fn a_full_console_drops_its_oldest_lines() {
    let bench = ready_with(
        |config| config.data_store.gcode_store_size = StoreSize::try_from(2).unwrap(),
        Limits::default(),
    )
    .await;
    let mut client = bench.connect().await;

    for script in ["G90", "G91", "G92"] {
        client.run(script).await.unwrap();
    }

    let store = client.ask(CONSOLE, json!({})).await.unwrap();

    assert_eq!(
        messages(&store),
        [line("command", "G91"), line("command", "G92")]
    );
}

#[tokio::test]
async fn a_script_klipper_never_got_is_not_kept() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    restart_klipper(&bench, &mut client).await;

    let refused = client.run("G28").await;
    let store = client.ask(CONSOLE, json!({})).await.unwrap();
    let commands: Vec<_> = messages(&store)
        .into_iter()
        .filter(|(origin, _)| origin == "command")
        .collect();

    assert!(refused.is_err());
    assert_eq!(commands, [line("command", "RESTART")]);
}
