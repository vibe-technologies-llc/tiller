use std::{fs, path::PathBuf, process, time::Duration};

use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_protocol::{KlippyState, objects::JobState};
use tiller_server::{Host, Limits};
use tiller_sim::{Arrival, Installation};
use tokio::time::{sleep, timeout};

use crate::printer::{
    bench::{Bench, Client, PATIENCE},
    host::Computer,
};

const ROLLOVER: &str = "server.logs.rollover";
const WRITTEN: &str = "Start printer";

struct Log {
    folder: TempDir,
}

impl Log {
    fn path(&self) -> PathBuf {
        self.folder.path().join("klippy.log")
    }

    fn names(&self) -> Vec<String> {
        let mut names = fs::read_dir(self.folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect::<Vec<_>>();

        names.sort();
        names
    }
}

async fn bench_with_a_log(host: Host, limits: Limits) -> (Bench, Client, Log) {
    let bench = Bench::start_on(host, Arrival::Ready, limits).await;
    let log = Log {
        folder: tempfile::tempdir().unwrap(),
    };

    fs::write(log.path(), WRITTEN).unwrap();
    bench.reaches(KlippyState::Ready).await;
    bench.simulator.vanish().unwrap();
    bench.reaches(KlippyState::Disconnected).await;
    bench
        .simulator
        .install(Installation {
            klipper_path: log.folder.path().join("klipper"),
            log_file: log.path(),
        })
        .unwrap();
    bench.simulator.come_back(Arrival::Ready).unwrap();
    bench.reaches(KlippyState::Ready).await;

    let is_known = timeout(PATIENCE, async {
        let kept = "/server/database/item?namespace=tiller&key=klipper";
        let named = json!(log.path());

        while bench.get(kept).await.1["result"]["value"]["log"]["path"] != named {
            sleep(Duration::from_millis(5)).await;
        }
    });

    is_known.await.unwrap();

    let client = bench.connect().await;

    (bench, client, log)
}

async fn roll_klippers_over(client: &mut Client) -> Value {
    client
        .ask(ROLLOVER, json!({"application": "klipper"}))
        .await
        .unwrap()
}

fn rolled() -> Value {
    json!({"rolled_over": ["klipper"], "failed": {}})
}

fn not_rolled(why: &str) -> Value {
    json!({"rolled_over": [], "failed": {"klipper": why}})
}

fn is_stamped(name: &str) -> bool {
    name.strip_prefix("klippy.log.").is_some_and(|stamp| {
        stamp.len() == "2026-01-31_23-59-59".len()
            && stamp
                .bytes()
                .all(|sign| sign.is_ascii_digit() || matches!(sign, b'-' | b'_'))
    })
}

#[tokio::test]
async fn klippers_log_is_renamed_while_klipper_is_stopped() {
    let (computer, host) = Computer::build(false);
    let (_bench, mut client, log) = bench_with_a_log(host, Limits::default()).await;

    computer.services.lock().watched = Some(log.folder.path().to_owned());

    let reply = roll_klippers_over(&mut client).await;
    let names = log.names();
    let seen = computer.services.lock().seen.clone();

    assert_eq!(reply, rolled());
    assert_eq!(computer.done(), ["stop klipper", "start klipper"]);
    assert_eq!(seen, [vec!["klippy.log".to_owned()], names.clone()]);
    assert_eq!(names.len(), 1);
    assert!(is_stamped(&names[0]), "{names:?}");
    assert_eq!(
        fs::read_to_string(log.folder.path().join(&names[0])).unwrap(),
        WRITTEN
    );
}

#[tokio::test]
async fn both_logs_are_answered_for_when_none_is_named() {
    let (_computer, host) = Computer::build(false);
    let (bench, _client, _log) = bench_with_a_log(host, Limits::default()).await;

    let (status, reply) = bench.post("/server/logs/rollover", &json!({})).await;

    assert_eq!(status, 200);
    assert_eq!(
        reply["result"],
        json!({"rolled_over": ["klipper"], "failed": {"moonraker": "File Logging Disabled"}})
    );
}

#[tokio::test]
async fn a_print_keeps_klippers_log_where_it_is_and_nothing_is_stopped() {
    let (computer, host) = Computer::build(false);
    let (bench, mut client, log) = bench_with_a_log(host, Limits::default()).await;

    bench.write_long_print("long.gcode");
    client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await
        .unwrap();
    bench.advance(5.0);
    bench.sees_job(JobState::Printing).await;

    assert_eq!(
        roll_klippers_over(&mut client).await,
        not_rolled("Refused during a print: long.gcode is printing")
    );
    assert_eq!(computer.done(), Vec::<String>::new());
    assert_eq!(log.names(), ["klippy.log"]);
}

#[tokio::test]
async fn klipper_is_started_again_when_its_log_cannot_be_renamed() {
    let (computer, host) = Computer::build(false);
    let (_bench, mut client, log) = bench_with_a_log(host, Limits::default()).await;

    computer.services.lock().taken_at_a_stop = Some(log.path());

    let gone = format!(
        "No file at {} exists, cannot perform rollover",
        log.path().display()
    );

    assert_eq!(roll_klippers_over(&mut client).await, not_rolled(&gone));
    assert_eq!(computer.done(), ["stop klipper", "start klipper"]);
}

#[tokio::test]
async fn a_klipper_that_does_not_stop_keeps_its_log_and_is_started() {
    let (computer, host) = Computer::build(false);
    let limits = Limits {
        klipper_stops_within: Duration::from_millis(50),
        ..Limits::default()
    };

    let (_bench, mut client, log) = bench_with_a_log(host, limits).await;

    computer.services.lock().never_stop = true;

    assert_eq!(
        roll_klippers_over(&mut client).await,
        not_rolled("klipper did not stop in time")
    );
    assert_eq!(computer.done(), ["stop klipper", "start klipper"]);
    assert_eq!(log.names(), ["klippy.log"]);
}

#[tokio::test]
async fn a_klipper_left_stopped_is_said_loudly() {
    let (computer, host) = Computer::build(false);
    let (_bench, mut client, _log) = bench_with_a_log(host, Limits::default()).await;

    computer.services.lock().cannot_start = true;

    assert_eq!(
        roll_klippers_over(&mut client).await,
        not_rolled(
            "KLIPPER IS STOPPED: klipper could not be started again, start it by hand: systemd \
             did not start klipper: Unit is masked."
        )
    );
}

#[tokio::test]
async fn a_klipper_of_no_known_service_is_not_stopped() {
    let (computer, host) = Computer::build(false);

    computer.forget(&format!("proc/{}", process::id()));

    let (_bench, mut client, log) = bench_with_a_log(host, Limits::default()).await;

    assert_eq!(
        roll_klippers_over(&mut client).await,
        not_rolled("Unable to detect Klipper Service, cannot perform manual rollover")
    );
    assert_eq!(computer.done(), Vec::<String>::new());
    assert_eq!(log.names(), ["klippy.log"]);
}

#[tokio::test]
async fn a_service_manager_that_refuses_leaves_klipper_as_it_is() {
    let (computer, host) = Computer::build(true);
    let (_bench, mut client, log) = bench_with_a_log(host, Limits::default()).await;

    let reply = roll_klippers_over(&mut client).await;
    let why = reply["failed"]["klipper"].as_str().unwrap();

    assert!(
        why.starts_with("polkit does not let tillerd stop klipper"),
        "{why}"
    );
    assert_eq!(computer.done(), Vec::<String>::new());
    assert_eq!(log.names(), ["klippy.log"]);
}
