use serde_json::{Value, json};
use tiller_protocol::KlippyState;
use tiller_server::Limits;
use tiller_sim::Arrival;

use crate::printer::bench::{Bench, SCRIPT};

const STOP: &str = "printer.emergency_stop";

#[tokio::test]
async fn klipper_describes_itself_over_both_transports() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    for (method, path, field) in [
        ("printer.info", "/printer/info", "software_version"),
        ("printer.objects.list", "/printer/objects/list", "objects"),
        ("printer.gcode.help", "/printer/gcode/help", "RESTART"),
        (
            "printer.query_endstops.status",
            "/printer/query_endstops/status",
            "x",
        ),
    ] {
        let called = client.ask(method, json!({})).await.unwrap();
        let (got_code, got) = bench.get(path).await;
        let (posted_code, posted) = bench.post(path, &json!({})).await;

        assert!(!called[field].is_null(), "{method} has no {field}");
        assert_eq!((got_code, &got["result"]), (200, &called));
        assert_eq!((posted_code, &posted["result"]), (200, &called));
    }

    let info = client.ask("printer.info", json!({})).await.unwrap();

    for field in [
        "state",
        "state_message",
        "hostname",
        "klipper_path",
        "python_path",
        "log_file",
        "config_file",
        "software_version",
        "cpu_info",
    ] {
        assert!(info[field].is_string(), "{field}");
    }

    for field in ["process_id", "user_id", "group_id"] {
        assert!(info[field].is_number(), "{field}");
    }
}

#[tokio::test]
async fn a_get_changes_nothing() {
    let bench = Bench::ready().await;

    for path in [
        "/printer/emergency_stop",
        "/printer/restart",
        "/printer/firmware_restart",
        "/printer/gcode/script?script=M112",
        "/printer/gcode/restart",
        "/printer/gcode/firmware_restart",
        "/printer/objects/subscribe?webhooks&connection_id=1",
        "/printer/print/start?filename=a.gcode",
        "/printer/print/pause",
        "/printer/print/resume",
        "/printer/print/cancel",
        "/printer/pause_resume/cancel",
    ] {
        let (code, refused) = bench.get(path).await;

        assert_eq!(code, 405, "{path}");
        assert_eq!(refused["error"]["message"], "Method Not Allowed");
    }

    bench.advance(0.5);

    assert_eq!(bench.simulator.scripts(), Vec::<String>::new());
    assert_eq!(
        bench.simulator.status().raw("webhooks").unwrap()["state"],
        "ready"
    );
}

#[tokio::test]
async fn scripts_reach_klipper_as_written_and_in_the_order_they_were_sent() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let scripts: Vec<String> = (0..300)
        .map(|index| format!("M117 step {index} ; \"as\" typed\nM118 {index}"))
        .collect();
    let mut calls = Vec::new();

    for script in &scripts {
        calls.push(client.call(SCRIPT, json!({"script": script})).await);
    }

    for call in calls {
        assert_eq!(client.reply_to(call).await, Ok(json!("ok")));
    }

    assert_eq!(bench.simulator.scripts(), scripts);
}

#[tokio::test]
async fn a_batch_of_scripts_keeps_its_order() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let scripts: Vec<String> = (0..100).map(|index| format!("M117 {index}")).collect();
    let batch: Vec<Value> = scripts
        .iter()
        .map(|script| {
            json!({
                "jsonrpc": "2.0",
                "method": SCRIPT,
                "params": {"script": script},
                "id": script
            })
        })
        .collect();

    client.send(&Value::Array(batch)).await;

    let answers = loop {
        if let Value::Array(answers) = client.receive().await {
            break answers;
        }
    };

    assert_eq!(answers.len(), 100);
    assert_eq!(bench.simulator.scripts(), scripts);
}

#[tokio::test]
async fn klippers_refusal_comes_back_in_its_own_words() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    let (code, message) = client.run("G1 X10").await.unwrap_err();
    let (status, refused) = bench
        .post("/printer/gcode/script", &json!({"script": "G1 X10"}))
        .await;

    assert_eq!(code, 400);
    assert!(message.starts_with("Must home axis first"));
    assert_eq!(status, 400);
    assert_eq!(refused, json!({"error": {"code": 400, "message": message}}));
    assert_eq!(
        client.hears("notify_gcode_response").await,
        json!([format!("!! {message}")])
    );
}

#[tokio::test]
async fn the_stop_overtakes_a_thousand_waiting_scripts_and_a_full_connection() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let mut other = bench.connect().await;
    let mut scripts = Vec::new();

    for _ in 0..1100 {
        scripts.push(client.call(SCRIPT, json!({"script": "M109 S200"})).await);
    }

    let stop = client.call(STOP, json!({})).await;

    assert_eq!(client.reply_to(stop).await, Ok(json!("ok")));

    bench.advance(0.25);
    other.hears("notify_klippy_shutdown").await;

    let mut cut_short = 0;
    let mut stopped = 0;
    let mut refused = 0;

    for script in scripts {
        match client.reply_to(script).await {
            Err((400, reason)) => {
                assert!(reason.starts_with("Shutdown due to webhooks request"));

                stopped += 1;
            }

            Err((429, _)) => refused += 1,
            Ok(_) => cut_short += 1,
            Err(other) => panic!("{other:?} was not expected"),
        }
    }

    assert_eq!((cut_short, stopped, refused), (1, 1023, 76));

    let status = bench.simulator.status();

    assert_eq!(status.raw("webhooks").unwrap()["state"], "shutdown");
}

#[tokio::test]
async fn the_stop_is_allowed_in_every_state() {
    for arrival in [
        Arrival::Ready,
        Arrival::Starting,
        Arrival::Failed("broken".to_owned()),
    ] {
        let bench = Bench::start(arrival, Limits::default()).await;

        bench
            .sees("a connection", |snapshot| {
                snapshot.state != KlippyState::Disconnected
            })
            .await;

        for _ in 0..2 {
            let (code, stopped) = bench.post("/printer/emergency_stop", &json!({})).await;

            assert_eq!((code, &stopped["result"]), (200, &json!("ok")));
        }

        bench.advance(0.25);
        bench.reaches(KlippyState::Shutdown).await;
    }
}

#[tokio::test]
async fn a_stopped_printer_comes_back_with_a_firmware_restart() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    client.ask(STOP, json!({})).await.unwrap();
    bench.advance(0.25);
    client.hears("notify_klippy_shutdown").await;

    let restarting = client.call("printer.firmware_restart", json!({})).await;

    bench
        .simulator_shows("the restart", |simulator| !simulator.scripts().is_empty())
        .await;
    bench.come_back_from_restart().await;

    assert_eq!(client.reply_to(restarting).await, Ok(json!("ok")));
}

#[tokio::test]
async fn an_endpoint_only_klipper_knows_is_passed_on_while_klipper_lists_it() {
    let bench = Bench::start(Arrival::Starting, Limits::default()).await;
    let mut client = bench.connect().await;
    let not_found = Err((-32601, "Method not found".to_owned()));

    bench.reaches(KlippyState::Startup).await;

    assert_eq!(
        client.ask("printer.pause_resume.pause", json!({})).await,
        not_found
    );
    assert_eq!(
        bench
            .post("/printer/pause_resume/pause", &json!({}))
            .await
            .0,
        404
    );

    bench.simulator.finish_startup().unwrap();
    bench.advance(0.25);
    bench.reaches(KlippyState::Ready).await;

    assert_eq!(
        client.ask("printer.pause_resume.pause", json!({})).await,
        Ok(json!("ok"))
    );
    assert_eq!(
        bench.post("/printer/pause_resume/resume", &json!({})).await,
        (200, json!({"result": "ok"}))
    );

    for kept in [
        "list_endpoints",
        "gcode.subscribe_output",
        "register_remote_method",
        "nothing.at.all",
    ] {
        let method = format!("printer.{kept}");
        let path = format!("/printer/{}", kept.replace('.', "/"));

        assert_eq!(client.ask(&method, json!({})).await, not_found, "{kept}");
        assert_eq!(bench.post(&path, &json!({})).await.0, 404, "{kept}");
        assert_eq!(bench.get(&path).await.0, 404, "{kept}");
    }

    assert_eq!(bench.post("/printer/gcode.script", &json!({})).await.0, 404);

    let forged = json!({"response_template": {"update": "status"}});

    assert_eq!(
        client
            .ask("printer.pause_resume.pause", forged)
            .await
            .unwrap_err()
            .0,
        400
    );
}
