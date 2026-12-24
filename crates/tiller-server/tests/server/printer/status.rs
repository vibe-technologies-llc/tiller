use std::collections::BTreeSet;

use serde_json::{Value, json};
use tiller_firmware::Request;
use tiller_protocol::{
    KlippyState, StatusTree, calls::printer::ObjectSelection, objects::JobState,
};
use tiller_server::Limits;
use tiller_sim::Arrival;

use crate::printer::bench::{Bench, Client, SUBSCRIBE, job_of, status};

async fn klipper_holds(bench: &Bench, object: &str, wanted: Option<Value>) {
    let wanted: Option<BTreeSet<String>> =
        wanted.map(|fields| serde_json::from_value(fields).unwrap());

    bench
        .simulator_shows("the subscription", |simulator| {
            let [held] = simulator.subscriptions().try_into().unwrap();
            let held: ObjectSelection = held;
            let fields = held
                .get(object)
                .map(|fields| BTreeSet::from_iter(fields.clone().unwrap_or_default()));

            fields == wanted
        })
        .await;
}

async fn print_to_the_end(bench: &Bench, client: &mut Client, seen: &mut StatusTree) {
    let started = client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await;

    assert_eq!(started, Ok(json!("ok")));

    bench.advance(10.0);
    client
        .follow(seen, |seen| job_of(seen) == JobState::Printing)
        .await;

    assert_eq!(
        seen.raw("print_stats").unwrap()["filename"],
        json!("long.gcode")
    );

    bench.advance_until(|status| job_of(status) == JobState::Complete);
    bench.advance(0.25);
    client
        .follow(seen, |seen| job_of(seen) == JobState::Complete)
        .await;
}

#[tokio::test]
async fn a_client_follows_a_print_from_its_start_to_its_end() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    bench.write_long_print("long.gcode");

    let mut seen = client
        .subscribe(json!({"print_stats": null, "virtual_sdcard": ["progress"]}))
        .await;

    assert_eq!(job_of(&seen), JobState::Standby);

    print_to_the_end(&bench, &mut client, &mut seen).await;

    let now = bench.simulator.status();

    assert_eq!(seen.raw("print_stats"), now.raw("print_stats"));

    while client.hears("notify_gcode_response").await != json!(["Done printing file"]) {}
}

#[tokio::test]
async fn a_subscription_goes_on_after_klipper_restarted() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    bench.write_long_print("long.gcode");

    let mut seen = client.subscribe(json!({"print_stats": null})).await;

    print_to_the_end(&bench, &mut client, &mut seen).await;

    let restarting = client.call("printer.firmware_restart", json!({})).await;

    bench
        .simulator_shows("the restart", |simulator| {
            simulator.scripts().last().unwrap() == "FIRMWARE_RESTART"
        })
        .await;
    bench.advance_until(StatusTree::is_empty);
    client.hears("notify_klippy_disconnected").await;

    assert_eq!(client.reply_to(restarting).await, Ok(json!("ok")));

    let away = client.ask("server.info", json!({})).await.unwrap();

    assert_eq!(away["klippy_connected"], false);
    assert_eq!(away["klippy_state"], "disconnected");

    bench.advance(1.0);
    bench.reaches(KlippyState::Startup).await;

    let starting = client.ask("server.info", json!({})).await.unwrap();

    assert_eq!(starting["klippy_connected"], true);
    assert_eq!(starting["klippy_state"], "startup");

    bench.advance(2.0);
    client
        .hears_while_following("notify_klippy_ready", &mut seen)
        .await;

    assert_eq!(
        client.ask("server.info", json!({})).await.unwrap()["klippy_state"],
        "ready"
    );

    client
        .follow(&mut seen, |seen| job_of(seen) == JobState::Standby)
        .await;
    print_to_the_end(&bench, &mut client, &mut seen).await;
}

#[tokio::test]
async fn each_client_hears_what_it_asked_for_and_only_what_changed() {
    let bench = Bench::ready().await;
    let mut fan = bench.connect().await;
    let mut heaters = bench.connect().await;

    let initial_fan = fan
        .subscribe(json!({
            "fan": ["speed"],
            "extruder": ["target"],
            "gcode_move": ["speed_factor"],
            "nonsense": null
        }))
        .await;
    let initial_heaters = heaters
        .subscribe(json!({
            "extruder": ["target", "power"],
            "gcode_move": ["extrude_factor"],
            "heater_bed": ["target"]
        }))
        .await;

    assert_eq!(
        initial_fan,
        status(json!({
            "fan": {"speed": 0.0},
            "extruder": {"target": 0.0},
            "gcode_move": {"speed_factor": 1.0},
            "nonsense": {}
        }))
    );
    assert_eq!(
        initial_heaters,
        status(json!({
            "extruder": {"target": 0.0, "power": 0.0},
            "gcode_move": {"extrude_factor": 1.0},
            "heater_bed": {"target": 0.0}
        }))
    );

    fan.run("M106 S255\nM140 S60").await.unwrap();
    bench.advance(0.25);

    let (changes, eventtime) = fan.next_update().await;

    assert_eq!(changes, status(json!({"fan": {"speed": 1.0}})));
    assert!((eventtime - bench.simulator.now().as_secs_f64()).abs() < 0.001);
    assert_eq!(
        heaters.next_update().await.0,
        status(json!({"heater_bed": {"target": 60.0}}))
    );

    fan.leave().await;
    klipper_holds(&bench, "fan", None).await;
    klipper_holds(&bench, "gcode_move", Some(json!(["extrude_factor"]))).await;

    heaters.run("M104 S50").await.unwrap();
    bench.advance(0.25);

    let (changes, _) = heaters.next_update().await;

    assert_eq!(changes.raw("extruder").unwrap()["target"], 50.0);
}

#[tokio::test]
async fn a_new_subscription_replaces_the_one_before_and_an_empty_one_ends_it() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    client.subscribe(json!({"fan": ["speed"]})).await;
    client
        .subscribe(json!({"gcode_move": ["speed_factor"]}))
        .await;
    klipper_holds(&bench, "fan", None).await;
    client.run("M106 S255\nM220 S50").await.unwrap();
    bench.advance(0.25);

    assert_eq!(
        client.next_update().await.0,
        status(json!({"gcode_move": {"speed_factor": 0.5}}))
    );
    assert_eq!(client.subscribe(json!({})).await, StatusTree::default());

    klipper_holds(&bench, "gcode_move", None).await;
}

#[tokio::test]
async fn the_answer_to_a_subscription_comes_before_its_first_update() {
    let bench = Bench::ready().await;

    for round in 1..=30 {
        let mut client = bench.connect().await;
        let target = f64::from(round);

        bench
            .app
            .firmware()
            .ask(Request::RunScript(&format!("M104 S{round}")))
            .await
            .unwrap();

        client
            .call(SUBSCRIBE, json!({"objects": {"extruder": ["target"]}}))
            .await;
        bench.advance(0.25);

        let first = loop {
            let message = client.receive().await;

            if message["method"] != "notify_tiller_lights_changed" {
                break message;
            }
        };

        assert_eq!(first["id"], 1);

        let mut seen = status(first["result"]["status"].clone());

        client
            .follow(&mut seen, |seen| {
                seen.raw("extruder").unwrap()["target"] == target
            })
            .await;
    }
}

#[tokio::test]
async fn objects_are_named_in_the_query_of_a_request() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    let id = client.ask("server.websocket.id", json!({})).await.unwrap()["websocket_id"].clone();

    let (code, queried) = bench
        .get("/printer/objects/query?webhooks&fan=&extruder=target,power&nonsense=size&empty")
        .await;

    assert_eq!(code, 200);
    assert!(queried["result"]["eventtime"].is_number());
    assert_eq!(
        queried["result"]["status"],
        json!({
            "webhooks": {"state": "ready", "state_message": "Printer is ready"},
            "fan": {"speed": 0.0, "rpm": null},
            "extruder": {"target": 0.0, "power": 0.0},
            "nonsense": {"size": null},
            "empty": {}
        })
    );

    let body = json!({"objects": {"fan": ["speed"]}});
    let (_, posted) = bench.post("/printer/objects/query", &body).await;

    assert_eq!(posted["result"]["status"], json!({"fan": {"speed": 0.0}}));

    let target = format!("/printer/objects/subscribe?connection_id={id}&webhooks&fan=speed");
    let (code, subscribed) = bench.post(&target, &json!({})).await;

    assert_eq!(code, 200);
    assert_eq!(subscribed["result"]["status"]["fan"], json!({"speed": 0.0}));

    client.run("M106 S255").await.unwrap();
    bench.advance(0.25);

    assert_eq!(
        client.next_update().await.0,
        status(json!({"fan": {"speed": 1.0}}))
    );

    let (code, nobody) = bench
        .post("/printer/objects/subscribe?webhooks", &json!({}))
        .await;

    assert_eq!(code, 400);
    assert_eq!(
        nobody["error"]["message"],
        "No connection associated with subscription request"
    );
}

#[tokio::test]
async fn a_klipper_that_starts_is_asked_for_nothing_it_has_not_loaded() {
    let bench = Bench::start(Arrival::Starting, Limits::default()).await;
    let mut client = bench.connect().await;
    let objects = json!({"webhooks": ["state"], "extruder": ["target"]});

    bench.reaches(KlippyState::Startup).await;

    let early = json!({"webhooks": {"state": "startup"}, "extruder": {}});
    let queried = client
        .ask("printer.objects.query", json!({"objects": objects}))
        .await
        .unwrap();
    let mut seen = client.subscribe(objects).await;

    assert_eq!(queried["status"], early);
    assert_eq!(seen, status(early));

    bench.simulator.finish_startup().unwrap();
    bench.advance(0.25);
    client
        .follow(&mut seen, |seen| {
            *seen == status(json!({"webhooks": {"state": "ready"}, "extruder": {"target": 0.0}}))
        })
        .await;
}

#[tokio::test]
async fn without_klipper_every_endpoint_says_so_and_the_server_goes_on() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    client.subscribe(json!({"fan": ["speed"]})).await;
    bench.simulator.vanish().unwrap();
    client.hears("notify_klippy_disconnected").await;

    for (method, params) in [
        ("printer.info", json!({})),
        ("printer.objects.list", json!({})),
        ("printer.objects.query", json!({"objects": {"fan": null}})),
        (SUBSCRIBE, json!({"objects": {"toolhead": null}})),
        ("printer.gcode.script", json!({"script": "G28"})),
        ("printer.restart", json!({})),
        ("printer.print.start", json!({"filename": "a.gcode"})),
        ("printer.emergency_stop", json!({})),
    ] {
        assert_eq!(
            client.ask(method, params).await,
            Err((503, "Klippy Host not connected".to_owned())),
            "{method}"
        );
    }

    bench.simulator.come_back(Arrival::Ready).unwrap();
    client.hears("notify_klippy_ready").await;

    assert_eq!(bench.simulator.scripts(), Vec::<String>::new());

    klipper_holds(&bench, "fan", Some(json!(["speed"]))).await;
    klipper_holds(&bench, "toolhead", None).await;
}
