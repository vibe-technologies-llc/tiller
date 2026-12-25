use std::{fs, sync::Arc, time::Duration};

use serde_json::{Map, Value, json};
use tiller_config::{Config, MqttSection, PowerSection, SensorSection};
use tiller_machine::Machine;
use tiller_protocol::{KlippyState, StatusTree, objects::JobState};
use tiller_server::{Host, Limits, MqttLimits, WayOut};
use tiller_sim::Arrival;
use tokio::time::{sleep, timeout};
use tokio_rustls::rustls::RootCertStore;

use crate::{
    held_port::HeldPort,
    printer::{
        bench::{Bench, Client, PATIENCE},
        broker::Broker,
        host::hears_line,
    },
};

const REQUEST: &str = "workshop/moonraker/api/request";
const RESPONSE: &str = "workshop/moonraker/api/response";
const SERVER: &str = "workshop/moonraker/status";
const STATUS: &str = "workshop/klipper/status";
const PUBLISH: &str = "server.mqtt.publish";
const HEAR: &str = "server.mqtt.subscribe";
const DEVICES: &str = "machine.device_power.devices";
const SWITCH: &str = "machine.device_power.post_device";
const LONG_ENOUGH_TO_SEE_NOTHING: Duration = Duration::from_millis(60);

fn quick() -> Limits {
    Limits {
        power_answer: Duration::from_millis(500),
        power_followed_every: Duration::from_millis(20),
        power_asked_again_after: Duration::from_millis(50),
        rest_before_power: Duration::from_millis(50),
        rest_after_power_on: Duration::from_millis(50),
        klipper_met_within: Duration::from_millis(500),
        sensor_every: Duration::from_millis(10),
        mqtt: MqttLimits {
            again_after: Duration::from_millis(20),
            again_after_at_most: Duration::from_millis(50),
            home_assistant_told_every: Duration::from_millis(50),
            ..MqttLimits::default()
        },
        ..Limits::default()
    }
}

fn reaching(broker: &Broker) -> Host {
    Host::new(Machine::absent()).with_way_out(WayOut::Only {
        address: broker.address,
        authorities: Arc::new(RootCertStore::empty()),
    })
}

fn section(broker: &Broker, more: Value) -> MqttSection {
    let mut fields = Map::from_iter([
        ("address".to_owned(), json!("localhost")),
        ("port".to_owned(), json!(broker.address.port())),
        ("instance_name".to_owned(), json!("workshop")),
    ]);

    fields.extend(serde_json::from_value::<Map<_, _>>(more).unwrap());

    serde_json::from_value(Value::Object(fields)).unwrap()
}

async fn workshop(broker: &Broker, more: Value) -> Bench {
    workshop_with(broker, more, |_| {}).await
}

async fn workshop_with(broker: &Broker, more: Value, configure: impl FnOnce(&mut Config)) -> Bench {
    let mqtt = section(broker, more);

    let bench = Bench::start_in(
        tempfile::tempdir().unwrap(),
        reaching(broker),
        |config| {
            config.mqtt = Some(mqtt);
            configure(config);
        },
        Arrival::Ready,
        quick(),
    )
    .await;

    bench.reaches(KlippyState::Ready).await;
    bench
}

fn call(id: u64, method: &str, params: &Value) -> String {
    json!({"jsonrpc": "2.0", "method": method, "params": params, "id": id}).to_string()
}

async fn answer_to(broker: &Broker, id: u64) -> Value {
    broker
        .is_told(RESPONSE, |said| said.json()["id"] == id)
        .await
        .json()
}

async fn warnings(client: &mut Client) -> String {
    client.ask("server.info", json!({})).await.unwrap()["warnings"].to_string()
}

async fn is_told_as(client: &mut Client, state: &str) {
    let told = timeout(PATIENCE, async {
        loop {
            let list = client.ask(DEVICES, json!({})).await.unwrap();

            if list["devices"][0]["status"] == state {
                return;
            }

            sleep(Duration::from_millis(5)).await;
        }
    });

    assert!(told.await.is_ok(), "the device is never told as {state}");
}

#[tokio::test]
async fn a_print_is_told_to_the_broker_from_its_start_to_its_end() {
    let broker = Broker::start().await;
    let bench = workshop(
        &broker,
        json!({"status_objects": ["print_stats=state,filename", "webhooks"]}),
    )
    .await;
    let mut client = bench.connect().await;

    let online = broker.is_told(SERVER, |_| true).await;
    let first = broker.is_told(STATUS, |_| true).await.json();

    assert_eq!(online.json(), json!({"server": "online"}));
    assert!(online.is_retained);
    assert_eq!(first["status"]["print_stats"]["state"], "standby");
    assert_eq!(first["status"]["webhooks"]["state"], "ready");
    assert!(first["eventtime"].is_number());

    let shows = |state: &'static str| {
        broker.is_told(STATUS, move |said| {
            said.json()["status"]["print_stats"]["state"] == state
        })
    };

    bench.write_long_print("long.gcode");
    client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await
        .unwrap();
    bench.advance(5.0);

    let begun = shows("printing").await;

    bench.advance(300.0);
    bench.sees_job(JobState::Complete).await;
    shows("complete").await;

    let mut whole = StatusTree::default();

    for said in broker.all_said(STATUS) {
        assert!(!said.is_retained);

        whole.merge(serde_json::from_value(said.json()["status"].take()).unwrap());
    }

    assert!(!begun.is_retained);
    assert_eq!(
        whole.raw("print_stats"),
        Some(&json!({"state": "complete", "filename": "long.gcode"}))
    );
}

#[tokio::test]
async fn split_status_is_kept_by_the_broker_field_by_field() {
    let broker = Broker::start().await;
    let bench = workshop(
        &broker,
        json!({
            "status_objects": ["print_stats=state", "webhooks"],
            "publish_split_status": true,
            "default_qos": 1
        }),
    )
    .await;

    let state = "workshop/klipper/state/print_stats/state";
    let told = broker.is_told(state, |_| true).await;

    assert!(told.is_retained);
    assert_eq!(told.json()["value"], "standby");
    assert!(told.json()["eventtime"].is_number());
    assert_eq!(broker.all_said(STATUS), []);
    assert_eq!(broker.last_to_connect().last_will.unwrap().topic, SERVER);

    drop(bench);
}

#[tokio::test]
async fn an_interval_merges_what_changed_meanwhile() {
    let broker = Broker::start().await;
    let bench = workshop(
        &broker,
        json!({"status_objects": ["toolhead=homed_axes,print_time"], "status_interval": 0.3}),
    )
    .await;

    broker.is_told(STATUS, |_| true).await;

    for _ in 0..20 {
        bench.advance(0.5);
        sleep(Duration::from_millis(20)).await;
    }

    let told = broker.all_said(STATUS).len();

    assert!(told <= 4, "{told}");
}

#[tokio::test]
async fn a_call_is_answered_when_it_is_named_and_refused_when_not() {
    let broker = Broker::start().await;
    let bench = workshop(
        &broker,
        json!({
            "enable_moonraker_api": true,
            "api_methods": ["printer.info", "access.get_api_key"]
        }),
    )
    .await;

    broker.has_a_listener_at(REQUEST).await;
    broker.say(REQUEST, &call(1, "printer.info", &json!({})));
    broker.say(
        REQUEST,
        &call(2, "printer.gcode.script", &json!({"script": "G28"})),
    );
    broker.say(REQUEST, &call(3, "access.get_api_key", &json!({})));
    broker.say(REQUEST, &call(4, "nothing.like_that", &json!({})));

    let allowed = answer_to(&broker, 1).await;
    let refused = answer_to(&broker, 2).await;
    let secret = answer_to(&broker, 3).await;
    let unknown = answer_to(&broker, 4).await;

    assert_eq!(allowed["result"]["state"], "ready");
    assert_eq!(
        refused["error"],
        json!({"code": 403, "message": "printer.gcode.script may not be called over MQTT"})
    );
    assert_eq!(secret["error"]["code"], 403);
    assert_eq!(unknown["error"]["code"], -32601);
    assert_eq!(bench.simulator.scripts(), [""; 0]);
}

#[tokio::test]
async fn a_command_the_broker_kept_does_nothing() {
    let broker = Broker::start().await;
    let script = |id, script| call(id, "printer.gcode.script", &json!({"script": script}));

    broker.keep(REQUEST, &script(1, "G28"));

    let bench = workshop(
        &broker,
        json!({"enable_moonraker_api": true, "api_methods": ["printer.gcode.script"]}),
    )
    .await;

    broker.has_a_listener_at(REQUEST).await;
    broker.say(REQUEST, &script(2, "M400"));
    answer_to(&broker, 2).await;

    assert_eq!(bench.simulator.scripts(), ["M400"]);
    assert!(
        broker
            .all_said(RESPONSE)
            .iter()
            .all(|said| said.json()["id"] == 2)
    );
}

#[tokio::test]
async fn nobody_listens_for_calls_unless_that_is_turned_on() {
    let broker = Broker::start().await;
    let bench = workshop(&broker, json!({})).await;

    broker.is_told(SERVER, |_| true).await;
    broker.say(REQUEST, &call(1, "printer.emergency_stop", &json!({})));
    sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;

    assert_eq!(broker.all_said(RESPONSE), []);
    assert_eq!(
        bench.app.firmware().read(|snapshot| snapshot.state),
        KlippyState::Ready
    );
}

#[tokio::test]
async fn the_emergency_stop_needs_no_mention_and_no_known_user() {
    let broker = Broker::start().await;
    let bench = workshop(
        &broker,
        json!({"enable_moonraker_api": true, "api_user": "nobody_here", "api_methods": []}),
    )
    .await;
    let mut client = bench.connect().await;

    broker.has_a_listener_at(REQUEST).await;

    assert!(warnings(&mut client).await.contains("nobody_here"));

    broker.say(REQUEST, &call(1, "printer.emergency_stop", &json!({})));
    bench.reaches(KlippyState::Shutdown).await;
}

#[tokio::test]
async fn a_named_user_lends_the_broker_their_rights_for_as_long_as_they_exist() {
    let broker = Broker::start().await;
    let bench = workshop(
        &broker,
        json!({"enable_moonraker_api": true, "api_user": "printbot"}),
    )
    .await;
    let mut client = bench.connect().await;

    broker.has_a_listener_at(REQUEST).await;
    broker.say(REQUEST, &call(1, "printer.info", &json!({})));

    assert_eq!(answer_to(&broker, 1).await["error"]["code"], -32602);

    client
        .ask(
            "access.post_user",
            json!({"username": "printbot", "password": "let-me-print"}),
        )
        .await
        .unwrap();
    broker.say(REQUEST, &call(2, "printer.info", &json!({})));

    assert_eq!(answer_to(&broker, 2).await["result"]["state"], "ready");
}

#[tokio::test]
async fn an_app_publishes_and_hears_through_the_server() {
    let broker = Broker::start().await;
    let bench = workshop(&broker, json!({})).await;
    let mut client = bench.connect().await;

    broker.is_told(SERVER, |_| true).await;

    let published = client
        .ask(
            PUBLISH,
            json!({"topic": "home/light", "payload": {"on": true}, "qos": 2, "retain": true}),
        )
        .await;
    let kept = client.ask(HEAR, json!({"topic": "home/light"})).await;

    assert_eq!(published, Ok(json!({"topic": "home/light"})));
    assert_eq!(
        kept,
        Ok(json!({"topic": "home/light", "payload": {"on": true}}))
    );

    let waiting = client.call(HEAR, json!({"topic": "home/door"})).await;

    broker.has_a_listener_at("home/door").await;
    broker.say("home/door", "open");

    assert_eq!(
        client.reply_to(waiting).await,
        Ok(json!({"topic": "home/door", "payload": "open"}))
    );

    broker.has_nobody_at("home/door").await;

    assert_eq!(
        client
            .ask(HEAR, json!({"topic": "home/door", "timeout": 0.05}))
            .await,
        Err((504, "MQTT Subscribe Timed Out".to_owned()))
    );
    assert_eq!(
        client.ask(HEAR, json!({"topic": "home/+"})).await,
        Err((400, "Wildcards may not be used".to_owned()))
    );
}

#[tokio::test]
async fn without_a_broker_the_calls_are_not_there() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    let refused = client.ask(PUBLISH, json!({"topic": "a"})).await;
    let info = client.ask("server.info", json!({})).await.unwrap();

    assert_eq!(refused, Err((-32601, "Method not found".to_owned())));
    assert!(!info["components"].to_string().contains("mqtt"));
}

#[tokio::test]
async fn a_macro_publishes_below_the_name_of_the_printer_if_it_asks_to() {
    let broker = Broker::start().await;
    let bench = workshop(&broker, json!({})).await;

    broker.is_told(SERVER, |_| true).await;

    for use_prefix in [true, false] {
        let params = json!({
            "topic": "chamber/door",
            "payload": true,
            "use_prefix": use_prefix,
            "retain": use_prefix
        });

        bench
            .simulator
            .call_remote_method("publish_mqtt_topic", params.as_object().unwrap())
            .unwrap();
    }

    let below = broker.is_told("workshop/chamber/door", |_| true).await;
    let plain = broker.is_told("chamber/door", |_| true).await;

    assert_eq!((&*below.payload, below.is_retained), (&b"true"[..], true));
    assert_eq!((&*plain.payload, plain.is_retained), (&b"true"[..], false));
}

#[tokio::test]
async fn a_macro_is_told_when_the_broker_got_nothing() {
    let port = HeldPort::take();
    let broker = Broker::on(port.listen(), None);
    let bench = workshop(&broker, json!({})).await;
    let mut client = bench.connect().await;

    broker.is_told(SERVER, |_| true).await;
    broker.end().await;

    while !warnings(&mut client).await.contains("MQTT") {
        sleep(Duration::from_millis(5)).await;
    }

    let params = json!({"topic": "a", "payload": "b"});

    bench
        .simulator
        .call_remote_method("publish_mqtt_topic", params.as_object().unwrap())
        .unwrap();
    hears_line(
        &mut client,
        "!! nothing was sent to the MQTT broker: there is no connection to the broker",
    )
    .await;

    assert_eq!(
        client.ask(PUBLISH, json!({"topic": "a"})).await,
        Err((503, "there is no connection to the broker".to_owned()))
    );
}

#[tokio::test]
async fn a_broker_that_comes_back_hears_the_present_and_nothing_of_the_meantime() {
    let port = HeldPort::take();
    let broker = Broker::on(port.listen(), None);
    let bench = workshop(
        &broker,
        json!({
            "status_objects": ["gcode_move=speed_factor"],
            "enable_moonraker_api": true,
            "api_methods": ["printer.info"]
        }),
    )
    .await;
    let mut client = bench.connect().await;

    broker.is_told(STATUS, |_| true).await;
    broker.end().await;

    let _seen_by_somebody_else = bench
        .app
        .firmware()
        .hold([("gcode_move".to_owned(), None)].into());

    for percent in [120, 130, 140] {
        client.run(&format!("M220 S{percent}")).await.unwrap();
    }

    bench.advance(1.0);
    bench
        .sees("the last speed", |snapshot| {
            snapshot
                .status
                .raw("gcode_move")
                .is_some_and(|told| told["speed_factor"] == json!(1.4))
        })
        .await;

    let again = Broker::on(port.listen(), None);
    let first = again.is_told(STATUS, |_| true).await;

    again.has_a_listener_at(REQUEST).await;
    again.say(REQUEST, &call(1, "printer.info", &json!({})));
    answer_to(&again, 1).await;

    assert_eq!(first.json()["status"]["gcode_move"]["speed_factor"], 1.4);
    assert_eq!(again.all_said(STATUS).len(), 1);
    assert_eq!(
        again.kept(SERVER).as_deref(),
        Some("{\"server\":\"online\"}")
    );
}

#[tokio::test]
async fn whoever_ends_leaves_word_that_it_is_offline() {
    let broker = Broker::start().await;
    let bench = workshop(&broker, json!({})).await;

    broker.is_told(SERVER, |_| true).await;
    drop(bench);

    let last = broker
        .is_told(SERVER, |said| said.json()["server"] == "offline")
        .await;

    assert!(last.is_retained);
}

#[tokio::test]
async fn a_broker_that_reads_nothing_holds_nothing_up() {
    let broker = Broker::start().await;
    let bench = workshop(
        &broker,
        json!({"status_objects": ["toolhead", "gcode_move"]}),
    )
    .await;
    let mut client = bench.connect().await;

    broker.is_told(STATUS, |_| true).await;
    broker.hears_nothing_from_now_on();
    bench.write_long_print("long.gcode");
    client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await
        .unwrap();

    for _ in 0..200 {
        bench.advance(0.25);
        client.ask("printer.info", json!({})).await.unwrap();
    }

    client
        .ask("printer.emergency_stop", json!({}))
        .await
        .unwrap();
    bench.reaches(KlippyState::Shutdown).await;
}

#[tokio::test]
async fn a_flood_of_calls_is_cut_short_and_the_stop_still_comes_through() {
    let broker = Broker::start().await;
    let bench = workshop(
        &broker,
        json!({"enable_moonraker_api": true, "api_methods": ["printer.gcode.script"]}),
    )
    .await;

    broker.has_a_listener_at(REQUEST).await;

    for id in 1..=500 {
        broker.say(
            REQUEST,
            &call(id, "printer.gcode.script", &json!({"script": "G4 P100000"})),
        );
    }

    broker.say(REQUEST, &call(501, "printer.emergency_stop", &json!({})));
    bench.reaches(KlippyState::Shutdown).await;

    let refused = broker
        .all_said(RESPONSE)
        .iter()
        .filter(|said| said.json()["error"]["code"] == 429)
        .count();

    assert!(refused > 400, "{refused}");
}

#[tokio::test]
async fn a_wrong_login_is_told_without_the_password() {
    let broker = Broker::start().await.with_login("printer", "open-sesame");
    let bench = workshop(
        &broker,
        json!({"username": "printer", "password": "hunter2"}),
    )
    .await;
    let mut client = bench.connect().await;

    broker.has_been_joined(2).await;

    let told = warnings(&mut client).await;
    let config = client.ask("server.config", json!({})).await.unwrap();

    assert!(told.contains("it refused the login"), "{told}");
    assert!(!format!("{told}{config}").contains("hunter2"));
    assert_eq!(config["config"]["mqtt"]["password"], "hidden");
}

#[tokio::test]
async fn a_right_login_is_let_in_and_the_client_id_names_the_software_only() {
    let broker = Broker::start().await.with_login("printer", "open-sesame");
    let _bench = workshop(
        &broker,
        json!({"username": "printer", "password": "open-sesame"}),
    )
    .await;

    broker.is_told(SERVER, |_| true).await;

    let connect = broker.last_to_connect();

    assert!(connect.client_id.starts_with("tillerd"));
    assert!(connect.client_id.len() <= 23);
    assert!(connect.clean_session);
}

#[tokio::test]
async fn a_broker_behind_a_certificate_of_its_own_is_trusted_once_that_is_named() {
    let (broker, certificate) = Broker::start_encrypted().await;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("broker.pem");

    fs::write(&path, certificate).unwrap();

    let stranger = workshop(&broker, json!({"enable_tls": true})).await;
    let mut client = stranger.connect().await;

    while !warnings(&mut client)
        .await
        .contains("no encrypted connection")
    {
        sleep(Duration::from_millis(5)).await;
    }

    let _friend = workshop(&broker, json!({"enable_tls": true, "certificate": path})).await;

    broker.is_told(SERVER, |_| true).await;
}

fn plug(more: Value) -> PowerSection {
    let mut fields = Map::from_iter([
        ("type".to_owned(), json!("mqtt")),
        ("command_topic".to_owned(), json!("plug/set")),
        ("state_topic".to_owned(), json!("plug")),
        ("payload_on".to_owned(), json!("ON")),
        ("payload_off".to_owned(), json!("OFF")),
        ("status_key".to_owned(), json!("state")),
        ("state_timeout".to_owned(), json!(0.3)),
    ]);

    fields.extend(serde_json::from_value::<Map<_, _>>(more).unwrap());

    serde_json::from_value(Value::Object(fields)).unwrap()
}

fn obeys(broker: &Broker) {
    broker.react("plug/set", |payload| {
        Some(("plug".to_owned(), json!({"state": payload}).to_string()))
    });
}

#[tokio::test]
async fn a_plug_behind_the_broker_is_switched_and_locked_during_a_print() {
    let broker = Broker::start().await;

    broker.keep("plug", r#"{"state": "OFF"}"#);
    obeys(&broker);

    let bench = workshop_with(&broker, json!({}), |config| {
        config.power.insert(
            "printer".to_owned(),
            plug(json!({"on_when_job_queued": true, "locked_while_printing": true})),
        );
    })
    .await;
    let mut client = bench.connect().await;

    is_told_as(&mut client, "off").await;

    let list = client.ask(DEVICES, json!({})).await.unwrap();

    assert_eq!(list["devices"][0]["type"], "mqtt");

    bench.write_long_print("long.gcode");
    client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await
        .unwrap();

    assert_eq!(broker.all_said("plug/set").len(), 1);

    is_told_as(&mut client, "on").await;

    bench.advance(5.0);
    bench.sees_job(JobState::Printing).await;

    let refused = client
        .ask(SWITCH, json!({"device": "printer", "action": "off"}))
        .await;

    assert_eq!(
        refused,
        Err((
            400,
            "Refused during a print: long.gcode is printing".to_owned()
        ))
    );
    assert_eq!(broker.all_said("plug/set").len(), 1);

    bench.advance(300.0);
    bench.sees_job(JobState::Complete).await;
    client
        .ask(SWITCH, json!({"device": "printer", "action": "off"}))
        .await
        .unwrap();

    let commands = broker.all_said("plug/set");

    assert_eq!(&*commands[1].payload, b"OFF");
    assert!(commands.iter().all(|command| !command.is_retained));
}

#[tokio::test]
async fn a_plug_switched_by_hand_is_told_at_once_and_an_absent_broker_is_said() {
    let port = HeldPort::take();
    let broker = Broker::on(port.listen(), None);

    broker.keep("plug", r#"{"state": "OFF"}"#);

    let bench = workshop_with(&broker, json!({}), |config| {
        config.power.insert("lamp".to_owned(), plug(json!({})));
    })
    .await;
    let mut client = bench.connect().await;

    is_told_as(&mut client, "off").await;
    broker.say("plug", r#"{"state": "ON"}"#);
    is_told_as(&mut client, "on").await;
    broker.end().await;
    is_told_as(&mut client, "error").await;

    let refused = client
        .ask(SWITCH, json!({"device": "lamp", "action": "off"}))
        .await;

    assert_eq!(
        refused,
        Err((
            400,
            "power device lamp: there is no connection to the broker".to_owned()
        ))
    );

    let again = Broker::on(port.listen(), None);

    again.has_a_listener_at("plug").await;
    sleep(LONG_ENOUGH_TO_SEE_NOTHING).await;

    assert_eq!(again.all_said("plug/set"), []);

    again.say("plug", r#"{"state": "OFF"}"#);
    is_told_as(&mut client, "off").await;
}

#[tokio::test]
async fn a_plug_that_does_not_follow_or_says_nothing_is_told_apart() {
    let broker = Broker::start().await;
    let bench = workshop_with(&broker, json!({}), |config| {
        config.power.insert("lamp".to_owned(), plug(json!({})));
    })
    .await;
    let mut client = bench.connect().await;
    let on = json!({"device": "lamp", "action": "on"});

    broker.has_a_listener_at("plug").await;

    let silent = client.ask(SWITCH, on.clone()).await;

    broker.react("plug/set", |_| {
        Some(("plug".to_owned(), r#"{"state": "OFF"}"#.to_owned()))
    });

    let stubborn = client.ask(SWITCH, on).await;

    assert_eq!(
        silent,
        Err((
            400,
            "power device lamp: it said nothing on `plug` within 0.3 s".to_owned()
        ))
    );
    assert_eq!(
        stubborn,
        Err((
            400,
            "power device lamp: it was told to switch on and did not".to_owned()
        ))
    );
}

#[tokio::test]
async fn a_plug_that_only_answers_is_asked() {
    let broker = Broker::start().await;
    let state = Arc::new(parking_lot::Mutex::new("OFF".to_owned()));
    let (asked, told) = (Arc::clone(&state), Arc::clone(&state));

    broker.react("plug/get", move |_| {
        Some((
            "plug".to_owned(),
            json!({"state": asked.lock().clone()}).to_string(),
        ))
    });
    broker.react("plug/set", move |payload| {
        payload.clone_into(&mut told.lock());
        None
    });

    let bench = workshop_with(&broker, json!({}), |config| {
        config.power.insert(
            "lamp".to_owned(),
            plug(json!({"query_topic": "plug/get", "query_after_command": true})),
        );
    })
    .await;
    let mut client = bench.connect().await;

    is_told_as(&mut client, "off").await;

    let switched = client
        .ask(SWITCH, json!({"device": "lamp", "action": "toggle"}))
        .await;

    assert_eq!(switched, Ok(json!({"lamp": "on"})));
    assert_eq!(*state.lock(), "ON");
}

fn meter() -> SensorSection {
    serde_json::from_value(json!({
        "type": "mqtt",
        "state_topic": "plug/energy",
        "parameters": {
            "power": {"path": "ENERGY.Power", "units": "W"},
            "voltage": {"path": "ENERGY.Voltage.0", "units": "V", "scale": 0.1}
        },
        "history": {"highest": {"parameter": "power", "strategy": "maximum"}}
    }))
    .unwrap()
}

async fn values_of_the_meter(client: &mut Client, wanted: Value) {
    let told = timeout(PATIENCE, async {
        loop {
            let asked = json!({"sensor": "meter"});
            let told = client.ask("server.sensors.info", asked).await.unwrap();

            if told["values"] == wanted {
                return;
            }

            sleep(Duration::from_millis(5)).await;
        }
    });

    assert!(told.await.is_ok(), "the meter never shows {wanted}");
}

#[tokio::test]
async fn a_meter_behind_the_broker_is_read_as_it_speaks() {
    let broker = Broker::start().await;

    broker.keep(
        "plug/energy",
        r#"{"ENERGY": {"Power": 900, "Voltage": [2300]}}"#,
    );

    let bench = workshop_with(&broker, json!({}), |config| {
        config.sensor.insert("meter".to_owned(), meter());
    })
    .await;
    let mut client = bench.connect().await;

    values_of_the_meter(&mut client, json!({"power": 900.0, "voltage": 230.0})).await;

    bench.write_long_print("long.gcode");
    client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await
        .unwrap();
    bench.advance(5.0);
    bench.sees_job(JobState::Printing).await;
    broker.say(
        "plug/energy",
        r#"{"ENERGY": {"Power": 120, "Voltage": [2310]}}"#,
    );
    values_of_the_meter(&mut client, json!({"power": 120.0, "voltage": 231.0})).await;
    bench.advance(300.0);
    bench.sees_job(JobState::Complete).await;

    let highest = timeout(PATIENCE, async {
        loop {
            let jobs = client.ask("server.history.list", json!({})).await.unwrap();
            let job = &jobs["jobs"][0];

            if job["status"] == "completed" {
                return job["auxiliary_data"][0]["value"].clone();
            }

            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();

    assert_eq!(highest, 120.0);
}

#[tokio::test]
async fn home_assistant_is_shown_the_printer_and_given_nothing_to_press() {
    let broker = Broker::start().await;
    let bench = workshop(&broker, json!({"home_assistant": true})).await;
    let mut client = bench.connect().await;

    let is_a_configuration = |topic: &String| topic.starts_with("homeassistant/device/tiller_");

    let ready = broker
        .is_told("workshop/tiller/state", |said| {
            said.json()["state"] == "standby"
        })
        .await;
    let configured = timeout(PATIENCE, async {
        loop {
            if let Some(topic) = broker.topics().into_iter().find(is_a_configuration)
                && broker
                    .kept(&topic)
                    .is_some_and(|kept| kept.contains("temperature_extruder"))
            {
                return topic;
            }

            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    let configuration = serde_json::from_str::<Value>(&broker.kept(&configured).unwrap()).unwrap();

    assert!(ready.is_retained);
    assert_eq!(ready.json()["file"], Value::Null);
    assert_eq!(configuration["device"]["name"], "workshop");
    assert_eq!(configuration["state_topic"], "workshop/tiller/state");
    assert_eq!(configuration["availability"][0]["topic"], SERVER);
    assert_eq!(
        configuration["components"]["temperature_heater_bed"]["name"],
        "Bed"
    );
    assert!(configuration["components"]["camera"].is_null());
    assert!(!configuration.to_string().contains("command"));

    bench.write_gcode(
        "long.gcode",
        "M109 S200\nG28\nG1 X100 E10 F300\nG1 X0 E20\nG1 X100 E30\nG1 X0 E40\n",
    );
    client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await
        .unwrap();
    bench.advance_until(|status| {
        status
            .raw("print_stats")
            .is_some_and(|print| print["print_duration"].as_f64() > Some(5.0))
    });

    let on_the_way = broker
        .is_told("workshop/tiller/state", |said| {
            said.json()["ends_at"].is_string()
        })
        .await
        .json();

    assert_eq!(on_the_way["state"], "printing");
    assert_eq!(on_the_way["file"], "long.gcode");
    assert!(on_the_way["progress"].as_f64() > Some(0.0));
    assert!(on_the_way["temperatures"]["extruder"].is_number());

    bench.advance(300.0);

    let done = broker
        .is_told("workshop/tiller/state", |said| {
            said.json()["state"] == "complete"
        })
        .await
        .json();

    assert_eq!(done["progress"], 100.0);
    assert_eq!(done["ends_at"], Value::Null);
}
