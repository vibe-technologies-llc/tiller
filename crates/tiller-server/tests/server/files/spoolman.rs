use std::{sync::Arc, time::Duration};

use serde_json::{Map, Value, json};
use tiller_config::Config;
use tiller_protocol::objects::JobState;
use tiller_server::{Host, Limits, WayOut};
use tokio::time::{sleep, timeout};
use tokio_rustls::rustls::RootCertStore;

use crate::files::{
    history::{EXTRUDING, ended, number},
    pretend_spoolman::{Mood, PretendSpoolman},
    printer::{Client, PATIENCE, Printer, no_computer},
};

const STATUS: &str = "server.spoolman.status";
const ACTIVATE: &str = "server.spoolman.post_spool_id";
const ACTIVE: &str = "server.spoolman.get_spool_id";
const PROXY: &str = "server.spoolman.proxy";
const FILE: &str = "job/now.gcode";
const USED_IN_ALL: f64 = 40.0;
const AN_HOUR: Duration = Duration::from_hours(1);

fn here() -> Host {
    no_computer().with_way_out(WayOut::Only {
        address: "127.0.0.1:1".parse().unwrap(),
        authorities: Arc::new(RootCertStore::empty()),
    })
}

fn quick() -> Limits {
    Limits {
        spoolman_answer: Duration::from_millis(300),
        spoolman_again_after: Duration::from_millis(10),
        spoolman_settles_within: Duration::from_millis(50),
        ..Limits::default()
    }
}

fn beside(spoolman: &PretendSpoolman) -> Config {
    let section = json!({"server": spoolman.address(), "sync_rate": 0.1});

    Config {
        spoolman: Some(serde_json::from_value(section).unwrap()),
        ..Config::default()
    }
}

async fn start(spoolman: &PretendSpoolman) -> (Printer, Client) {
    let printer = Printer::start_beside_klipper_configured(here(), quick(), beside(spoolman)).await;

    printer.put(&format!("gcodes/{FILE}"), EXTRUDING);

    let client = printer.connect().await;

    (printer, client)
}

async fn activates(client: &mut Client, spool: i64) {
    let now = client.ask(ACTIVATE, json!({"spool_id": spool})).await;

    assert_eq!(now["result"], json!({"spool_id": spool}));
}

async fn is_connected(client: &mut Client, is_connected: bool) {
    let becomes = timeout(PATIENCE, async {
        while status(client).await["spoolman_connected"] != is_connected {
            sleep(Duration::from_millis(5)).await;
        }
    });

    assert!(becomes.await.is_ok(), "never became {is_connected}");
}

async fn status(client: &mut Client) -> Value {
    client.ask(STATUS, json!({})).await["result"].take()
}

async fn hears(client: &mut Client, method: &str) -> Value {
    loop {
        let mut message = client.receive().await;

        if message["method"] == method {
            return message["params"].take();
        }
    }
}

fn extruded(printer: &Printer) -> f64 {
    let status = printer.klipper().status();

    number(&status.raw("toolhead").unwrap()["position"][3])
}

async fn is_seen(printer: &Printer, extruded: f64) {
    let mut snapshots = printer.app.firmware().watch();

    let seen = snapshots.wait_for(|snapshot| {
        snapshot
            .status
            .raw("toolhead")
            .is_some_and(|toolhead| toolhead["position"][3] == json!(extruded))
    });

    timeout(PATIENCE, seen).await.unwrap().unwrap();
}

async fn extrudes_until(printer: &Printer, position: f64) {
    printer
        .klipper()
        .advance_until(AN_HOUR, |status| {
            status
                .raw("toolhead")
                .is_some_and(|toolhead| number(&toolhead["position"][3]) >= position)
        })
        .unwrap();
    is_seen(printer, extruded(printer)).await;
}

async fn prints_to_the_end(printer: &Printer) {
    extrudes_until(printer, USED_IN_ALL).await;
    printer.klipper().advance(AN_HOUR).unwrap();
    printer.sees_job(JobState::Complete).await;
}

fn a_macro_activates(printer: &Printer, spool: &Value) {
    let arguments = Map::from_iter([("spool_id".to_owned(), spool.clone())]);

    printer
        .klipper()
        .call_remote_method("spoolman_set_active_spool", &arguments)
        .unwrap();
}

const PIECES: &str = "M109 S200\nG28\nM83\nG1 X100 E5 F300\nG1 E-2\nG1 X0 E7 F300\nG1 X100 E5 F300\n\
    G1 X0 E5 F300\nG1 X100 E5 F300\nG1 X0 E5 F300\nG1 X100 E5 F300\nG1 X0 E5 F300\nG1 E-1\n";

#[tokio::test]
async fn a_print_takes_its_filament_off_once_with_spoolman_away_and_us_started_again_in_its_middle()
{
    let mut spoolman = PretendSpoolman::there();

    let (printer, mut client) = start(&spoolman).await;
    let before = spoolman.used(1);

    printer.put("gcodes/job/pieces.gcode", PIECES);
    activates(&mut client, 1).await;
    is_connected(&mut client, true).await;
    printer.starts_to_print("job/pieces.gcode").await;
    extrudes_until(&printer, 5.0).await;
    spoolman.has_taken(1, before, extruded(&printer)).await;
    spoolman.goes_away().await;
    is_connected(&mut client, false).await;
    extrudes_until(&printer, 15.0).await;

    let away_from = extruded(&printer);

    assert_eq!(status(&mut client).await["spool_id"], 1);

    drop(client);

    let printer = printer
        .stopped_while(|klipper| klipper.advance(Duration::from_secs(20)).unwrap())
        .await
        .started_configured(here(), quick(), beside(&spoolman))
        .await;
    let mut client = printer.connect().await;

    is_seen(&printer, extruded(&printer)).await;

    assert!(extruded(&printer) > away_from);
    assert_eq!(status(&mut client).await["spool_id"], 1);

    spoolman.comes();
    spoolman.has_taken(1, before, extruded(&printer)).await;
    prints_to_the_end(&printer).await;
    spoolman.has_taken(1, before, USED_IN_ALL).await;

    let job = ended(&printer, 1).await.remove(0);

    assert_eq!(job["status"], "completed");
    assert_eq!(
        job["auxiliary_data"],
        json!([{
            "provider": "spoolman",
            "name": "spool_ids",
            "value": [1],
            "description": "Spool IDs used",
            "units": null
        }])
    );
    assert_eq!(status(&mut client).await["pending_reports"], json!([]));
}

#[tokio::test]
async fn an_answer_that_is_lost_or_a_failure_counts_what_spoolman_took_and_nothing_twice() {
    for mood in [Mood::LosesAnswers, Mood::TakesNothing, Mood::Fails] {
        let spoolman = PretendSpoolman::there();
        let (printer, mut client) = start(&spoolman).await;
        let before = spoolman.used(3);

        activates(&mut client, 3).await;
        spoolman.is_in_the_mood(mood);
        printer.starts_to_print(FILE).await;
        extrudes_until(&printer, 20.0).await;
        spoolman
            .reaches("two sendings", || {
                let sent = spoolman.asked();

                sent.iter().filter(|line| line.starts_with("PUT")).count()
                    >= if mood == Mood::LosesAnswers { 1 } else { 2 }
            })
            .await;
        spoolman.is_in_the_mood(Mood::Well);
        printer.klipper().advance(AN_HOUR).unwrap();
        printer.sees_job(JobState::Complete).await;
        spoolman.has_taken(3, before, USED_IN_ALL).await;

        while status(&mut client).await["pending_reports"] != json!([]) {
            sleep(Duration::from_millis(5)).await;
        }

        spoolman.has_taken(3, before, USED_IN_ALL).await;
    }
}

#[tokio::test]
async fn a_crash_between_a_sending_and_its_answer_counts_nothing_twice() {
    let spoolman = PretendSpoolman::there();
    let printer = Printer::start_beside_klipper_configured(
        here(),
        Limits {
            spoolman_answer: AN_HOUR,
            ..quick()
        },
        beside(&spoolman),
    )
    .await;
    let mut client = printer.connect().await;
    let before = spoolman.used(2);

    printer.put("gcodes/job/pieces.gcode", PIECES);
    activates(&mut client, 2).await;
    drop(client);
    printer.starts_to_print("job/pieces.gcode").await;
    extrudes_until(&printer, 5.0).await;
    spoolman.has_taken(2, before, extruded(&printer)).await;
    spoolman.is_in_the_mood(Mood::LosesAnswers);
    extrudes_until(&printer, 10.0).await;
    spoolman.has_taken(2, before, extruded(&printer)).await;

    let crashed = printer.a_crash_leaves().await;

    spoolman.is_in_the_mood(Mood::Well);
    extrudes_until(&printer, 15.0).await;

    let stopped = printer
        .stopped_while(|klipper| klipper.advance(Duration::from_secs(20)).unwrap())
        .await;

    stopped.finds(crashed);

    let printer = stopped
        .started_configured(here(), quick(), beside(&spoolman))
        .await;
    let mut client = printer.connect().await;

    prints_to_the_end(&printer).await;
    spoolman.has_taken(2, before, USED_IN_ALL).await;

    while status(&mut client).await["pending_reports"] != json!([]) {
        sleep(Duration::from_millis(5)).await;
    }

    spoolman.has_taken(2, before, USED_IN_ALL).await;
}

#[tokio::test]
async fn a_macro_changes_the_spool_in_the_middle_of_a_print() {
    let spoolman = PretendSpoolman::there();
    let (printer, mut client) = start(&spoolman).await;
    let before = [spoolman.used(1), spoolman.used(2)];

    printer.put("gcodes/job/pieces.gcode", PIECES);
    activates(&mut client, 1).await;
    printer.starts_to_print("job/pieces.gcode").await;
    extrudes_until(&printer, 10.0).await;

    let off_the_first = extruded(&printer);

    a_macro_activates(&printer, &json!("the red one"));
    printer
        .says_in_the_console("!! spoolman_set_active_spool needs a spool_id")
        .await;
    a_macro_activates(&printer, &json!(2));

    let told = loop {
        let told = hears(&mut client, "notify_active_spool_set").await;

        if told != json!([{"spool_id": 1}]) {
            break told;
        }
    };

    assert_eq!(told, json!([{"spool_id": 2}]));

    prints_to_the_end(&printer).await;
    spoolman.has_taken(1, before[0], off_the_first).await;
    spoolman
        .has_taken(2, before[1], USED_IN_ALL - off_the_first)
        .await;

    let job = ended(&printer, 1).await.remove(0);

    assert_eq!(job["auxiliary_data"][0]["value"], json!([1, 2]));

    a_macro_activates(&printer, &Value::Null);

    assert_eq!(
        hears(&mut client, "notify_active_spool_set").await,
        json!([{"spool_id": null}])
    );
}

#[tokio::test]
async fn a_spool_deleted_in_spoolman_is_taken_off_the_printer() {
    let mut spoolman = PretendSpoolman::there();

    let (printer, mut client) = start(&spoolman).await;

    activates(&mut client, 1).await;
    is_connected(&mut client, true).await;
    spoolman.deletes(3);
    spoolman.deletes(1);

    assert_eq!(
        hears(&mut client, "notify_active_spool_set").await,
        json!([{"spool_id": null}])
    );

    printer
        .says_in_the_console("!! Spool 1 is not in Spoolman any more")
        .await;
    activates(&mut client, 2).await;
    spoolman.goes_away().await;
    is_connected(&mut client, false).await;
    spoolman.loses(2);
    spoolman.comes();
    is_connected(&mut client, true).await;
    printer
        .says_in_the_console("!! Spool 2 is not in Spoolman any more")
        .await;

    assert_eq!(
        client.ask(ACTIVE, json!({})).await["result"],
        json!({"spool_id": null})
    );
}

#[tokio::test]
async fn the_calls_answer_as_moonraker_documents_them() {
    let mut spoolman = PretendSpoolman::away();

    let (printer, mut client) = start(&spoolman).await;
    let path = "/server/spoolman/spool_id";

    let info = client.ask("server.info", json!({})).await;

    assert!(
        info["result"]["components"]
            .as_array()
            .unwrap()
            .contains(&json!("spoolman"))
    );
    assert_eq!(
        status(&mut client).await,
        json!({"spoolman_connected": false, "pending_reports": [], "spool_id": null})
    );

    let posted = printer
        .json(&format!("POST {path}"), json!({"spool_id": 2}))
        .await;

    assert_eq!(posted.json(), json!({"result": {"spool_id": 2}}));
    assert_eq!(
        hears(&mut client, "notify_active_spool_set").await,
        json!([{"spool_id": 2}])
    );
    assert_eq!(
        printer.get(path).await.json(),
        json!({"result": {"spool_id": 2}})
    );
    assert_eq!(
        client.ask(ACTIVATE, json!({})).await["result"],
        json!({"spool_id": null})
    );
    assert_eq!(
        client.ask(ACTIVATE, json!({"spool_id": null})).await["result"],
        json!({"spool_id": null})
    );

    let list = json!({"request_method": "GET", "path": "/v1/spool"});
    let refused = client.ask(PROXY, list.clone()).await;

    assert_eq!(
        (&refused["error"]["code"], &refused["error"]["message"]),
        (&json!(503), &json!("Spoolman server not available"))
    );

    spoolman.comes();

    assert_eq!(
        hears(&mut client, "notify_spoolman_status_changed").await,
        json!([{"spoolman_connected": true}])
    );
    assert_eq!(
        client.ask(PROXY, list).await["result"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[tokio::test]
async fn the_proxy_tells_spoolmans_words_from_ours() {
    let spoolman = PretendSpoolman::there();
    let (_printer, mut client) = start(&spoolman).await;

    is_connected(&mut client, true).await;

    let second = |method: &str, path: &str| json!({"use_v2_response": true, "request_method": method, "path": path});
    let mut found = client.ask(PROXY, second("GET", "/v1/spool/2")).await["result"].take();

    assert_eq!(found["response"]["id"], 2);
    assert_eq!(found["error"], Value::Null);
    assert_eq!(
        found["response_headers"]["Content-Type"].take(),
        "application/json"
    );
    assert_eq!(
        client.ask(PROXY, second("GET", "/v1/spool/9")).await["result"],
        json!({
            "response": null,
            "error": {"status_code": 404, "message": "No spool with ID 9 found."}
        })
    );

    let elsewhere = client.ask(PROXY, second("GET", "/v1/elsewhere")).await["result"].take();
    let unreadable = client.ask(PROXY, second("GET", "/v1/export")).await["result"].take();

    assert_eq!(elsewhere["error"]["status_code"], 502);
    assert_eq!(unreadable["error"]["status_code"], 500);

    for (method, path, words) in [
        ("TRACE", "/v1/spool", "Invalid HTTP method: TRACE"),
        (
            "GET",
            "/admin",
            "Invalid path, must start with the API version, e.g. /v1",
        ),
        (
            "GET",
            "/v1/../../admin",
            "Invalid path, it has to be a plain one that leads nowhere else",
        ),
    ] {
        let refused = client.ask(PROXY, second(method, path)).await;

        assert_eq!(refused["error"]["code"], 400);
        assert_eq!(refused["error"]["message"], words);
    }

    let first = client
        .ask(
            PROXY,
            json!({"request_method": "GET", "path": "/v1/spool/9"}),
        )
        .await;

    assert_eq!(first["error"]["code"], -32601);
    assert_eq!(first["error"]["message"], "No spool with ID 9 found.");
}

#[tokio::test]
async fn a_print_never_waits_for_a_spoolman_that_hangs() {
    let spoolman = PretendSpoolman::there();
    let printer = Printer::start_beside_klipper_configured(
        here(),
        Limits {
            spoolman_answer: AN_HOUR,
            ..quick()
        },
        beside(&spoolman),
    )
    .await;
    let mut client = printer.connect().await;

    printer.put(&format!("gcodes/{FILE}"), EXTRUDING);
    activates(&mut client, 1).await;
    spoolman.is_in_the_mood(Mood::TakesNothing);
    printer.starts_to_print(FILE).await;
    extrudes_until(&printer, 20.0).await;
    spoolman
        .reaches("a sending", || {
            spoolman.asked().iter().any(|line| line.starts_with("PUT"))
        })
        .await;
    printer.klipper().advance(AN_HOUR).unwrap();

    assert_eq!(ended(&printer, 1).await[0]["status"], "completed");

    let used = status(&mut client).await["pending_reports"][0].take();

    assert!((number(&used["filament_used"]) - USED_IN_ALL).abs() < 0.001);
}

#[tokio::test]
async fn without_a_server_nothing_is_offered() {
    let printer = Printer::start_beside_klipper(Limits::default()).await;
    let mut client = printer.connect().await;

    let info = client.ask("server.info", json!({})).await;

    assert!(
        !info["result"]["components"]
            .as_array()
            .unwrap()
            .contains(&json!("spoolman"))
    );
    assert_eq!(client.ask(STATUS, json!({})).await["error"]["code"], -32601);
}
