use std::path::PathBuf;

use serde_json::json;
use tiller_files::RelativePath;
use tiller_protocol::{KlippyState, objects::JobState};
use tiller_server::{CurrentPrint, PrintStage};

use crate::bench::{Bench, Client};

const START: &str = "printer.print.start";
const RESTARTS: [&str; 4] = [
    "printer.restart",
    "printer.firmware_restart",
    "printer.gcode.restart",
    "printer.gcode.firmware_restart",
];

async fn starts_and_restarts_are_refused(bench: &Bench, client: &mut Client, words: &str) {
    let scripts = bench.simulator.scripts();

    for method in RESTARTS {
        assert_eq!(
            client.ask(method, json!({})).await,
            Err((400, format!("Refused during a print: {words}"))),
            "{method}"
        );
    }

    assert_eq!(
        bench.post("/printer/firmware_restart", &json!({})).await.0,
        400
    );
    assert_eq!(bench.simulator.scripts(), scripts);
}

#[tokio::test]
async fn nothing_disruptive_runs_from_the_moment_a_print_starts_until_it_ends() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let ok = Ok(json!("ok"));

    bench.write_long_print("parts/long.gcode");

    let starting = client
        .call(START, json!({"filename": "/parts//long.gcode"}))
        .await;

    bench
        .simulator_shows("the start", |simulator| !simulator.scripts().is_empty())
        .await;
    starts_and_restarts_are_refused(&bench, &mut client, "parts/long.gcode is starting").await;

    assert_eq!(client.reply_to(starting).await, ok);

    bench.advance(5.0);
    bench.sees_job(JobState::Printing).await;
    starts_and_restarts_are_refused(&bench, &mut client, "parts/long.gcode is printing").await;

    let print = bench.app.print();
    let held = |path| print.holds(&RelativePath::parse(path).unwrap());

    assert_eq!(
        print.current(),
        Some(CurrentPrint {
            stage: PrintStage::Printing,
            file: Some(PathBuf::from("parts/long.gcode")),
        })
    );
    assert!(held("parts/long.gcode"));
    assert!(held("parts"));
    assert!(!held("long.gcode"));
    assert!(!held("parts/other.gcode"));

    let pausing = client
        .call_until_klipper_has_it("printer.print.pause")
        .await;

    bench.advance(60.0);

    assert_eq!(client.reply_to(pausing).await, ok);

    bench.sees_job(JobState::Paused).await;
    starts_and_restarts_are_refused(&bench, &mut client, "parts/long.gcode is paused").await;

    let resuming = client
        .call_until_klipper_has_it("printer.print.resume")
        .await;

    bench.advance(20.0);

    assert_eq!(client.reply_to(resuming).await, ok);

    bench.sees_job(JobState::Printing).await;

    let cancelling = client
        .call_until_klipper_has_it("printer.print.cancel")
        .await;

    bench.advance(60.0);

    assert_eq!(client.reply_to(cancelling).await, ok);

    bench.sees_job(JobState::Cancelled).await;

    assert_eq!(print.current(), None);

    client.call("printer.firmware_restart", json!({})).await;
    bench
        .simulator_shows("the restart after the print", |simulator| {
            simulator.scripts().last().unwrap() == "FIRMWARE_RESTART"
        })
        .await;
    bench.come_back_from_restart().await;
}

#[tokio::test]
async fn a_print_cut_off_by_a_stop_is_over() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    bench.write_long_print("long.gcode");
    client
        .ask(START, json!({"filename": "long.gcode"}))
        .await
        .unwrap();
    bench.advance(5.0);
    bench.sees_job(JobState::Printing).await;
    client
        .ask("printer.emergency_stop", json!({}))
        .await
        .unwrap();
    bench.advance(0.25);
    bench.reaches(KlippyState::Shutdown).await;

    assert_eq!(bench.app.print().current(), None);

    client.call("printer.firmware_restart", json!({})).await;
    bench
        .simulator_shows("the restart after the stop", |simulator| {
            simulator.scripts().last().unwrap() == "FIRMWARE_RESTART"
        })
        .await;
    bench.come_back_from_restart().await;
}

#[tokio::test]
async fn a_start_klipper_refuses_leaves_no_print_behind() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    assert_eq!(
        client.ask(START, json!({"filename": "gone.gcode"})).await,
        Err((400, "Unable to open file".to_owned()))
    );
    assert_eq!(bench.app.print().current(), None);
}

#[tokio::test]
async fn a_file_is_printed_whatever_its_name_and_no_name_is_a_second_command() {
    let names = [
        "with spaces.gcode",
        "a\" FILENAME=\"b.gcode",
        "\"; M112 ;\".gcode",
        "it's # a *99.gcode",
        "N1 M112.gcode",
        "$(reboot) %s {x}.gcode",
        "Żółć 部品.gcode",
        "FILENAME=x.gcode",
        " leading.gcode",
    ];

    for name in names {
        let bench = Bench::ready().await;
        let mut client = bench.connect().await;

        bench.write_long_print(name);

        let started = client.ask(START, json!({"filename": name})).await;

        assert_eq!(started, Ok(json!("ok")), "{name:?}");
        assert_eq!(bench.simulator.scripts().len(), 1);

        let status = bench.simulator.status();

        assert_eq!(status.raw("print_stats").unwrap()["filename"], name);
        assert_eq!(status.raw("webhooks").unwrap()["state"], "ready");
    }
}

#[tokio::test]
async fn a_name_that_is_no_file_in_gcodes_never_reaches_klipper() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    for name in [
        "",
        "/",
        ".",
        "../printer.cfg",
        "a/../../b.gcode",
        "a\nM112",
        "a.gcode\r",
        "a\u{3}.gcode",
        "a\0.gcode",
        "a\\\"\nM112.gcode",
    ] {
        let (code, _) = client
            .ask(START, json!({"filename": name}))
            .await
            .unwrap_err();
        let (status, _) = bench
            .post("/printer/print/start", &json!({"filename": name}))
            .await;

        assert_eq!((code, status), (400, 400), "{name:?}");
    }

    assert_eq!(
        client.ask(START, json!({})).await,
        Err((400, "No data for argument: filename".to_owned()))
    );
    assert_eq!(bench.simulator.scripts(), Vec::<String>::new());
}
