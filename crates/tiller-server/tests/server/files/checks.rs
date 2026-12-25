use std::{
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tiller_gcode::check::{RenderedLine, Rendering};
use tiller_protocol::{
    KlippyState, StatusTree,
    calls::checks::MacroRendering,
    objects::{JobState, PRINT_STATS},
};
use tiller_server::{Host, Limits};
use tiller_sim::Arrival;
use tokio::time::{sleep, timeout};

use crate::files::printer::{Client, Form, LONG_PRINT, PATIENCE, Printer, no_computer};

const CHECK: &str = "tiller.files.check";
const TRY_OUT: &str = "tiller.macros.try_out";
const CHECKED: &str = "notify_tiller_file_checked";
const STORE: &str = "server.database.post_item";
const FORGET: &str = "server.database.delete_item";
const SETTINGS: &str = "tiller_settings";

const LONGEST_PRINT: Duration = Duration::from_hours(1);
const FOR_A_LARGER_PRINTER: &str =
    "G28\nG90\nM83\nG1 Z0.2 F600\nG1 X10 Y10 F6000\nG1 X990 Y10 F6000\n";
const NOTHING_WRONG: &str = "G28\nG90\nG1 Z10 F600\nG1 X10 Y10 F6000\n";
const FILLS_THE_MEMORY: &str = "{% set ns = namespace(text='xxxxxxxxxxxxxxxx') %}\n\
     {% for _ in range(40) %}{% set ns.text = ns.text ~ ns.text %}{% endfor %}\nM117 { ns.text }\n";
const HOTTER_THAN_THE_OWNER_WANTS: &str = "G28\nM104 S270\nM104 S0\n";
const TOO_HOT: &str = "Your own test: Nozzle at most 260 °C";
const OUT_OF_REACH: &str = "X 990 mm is out of reach";
const TAKES_FOREVER: &str = "{% for a in range(100000) %}{% for b in range(100000) %}\
     { a * b }{% endfor %}{% endfor %}\n";

fn a_computer() -> Host {
    no_computer().with_own_program(PathBuf::from(env!("CARGO_BIN_EXE_tillerd")))
}

fn limits() -> Limits {
    Limits {
        look_for_klipper_every: Duration::from_millis(20),
        ..Limits::default()
    }
}

async fn printer() -> Printer {
    Printer::start_beside_klipper_on(a_computer(), limits()).await
}

async fn standing(client: &mut Client, file: &str) -> Value {
    client.ask(CHECK, json!({"filename": file})).await["result"].take()
}

async fn once(client: &mut Client, file: &str, holds: impl Fn(&Value) -> bool) -> Value {
    let told = async {
        loop {
            let standing = standing(client, file).await;

            if holds(&standing) {
                return standing;
            }

            sleep(Duration::from_millis(10)).await;
        }
    };

    timeout(PATIENCE, told).await.unwrap()
}

async fn once_checked(client: &mut Client, file: &str) -> Value {
    once(client, file, |standing| standing["standing"] == "checked").await["report"].take()
}

fn job_of(status: &StatusTree) -> JobState {
    status
        .raw(PRINT_STATS)
        .and_then(|job| serde_json::from_value(job["state"].clone()).ok())
        .unwrap_or_default()
}

fn titles(report: &Value) -> Vec<&str> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["title"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn an_upload_for_a_larger_printer_is_told_to_leave_the_axis_without_anybody_asking() {
    let printer = printer().await;
    let mut client = printer.connect().await;

    let uploaded = printer
        .upload(&Form::default().file("large.gcode", FOR_A_LARGER_PRINTER))
        .await;
    let told = async {
        loop {
            let message = client.receive().await;

            if message["method"] == CHECKED {
                return message;
            }
        }
    };
    let told = timeout(PATIENCE, told).await.unwrap();

    let report = once_checked(&mut client, "large.gcode").await;

    assert_eq!(uploaded.status, 201);
    assert_eq!(
        told["params"],
        json!([{"filename": "large.gcode", "standing": "checked"}])
    );
    assert_eq!(titles(&report), ["X 990 mm is out of reach"]);
    assert_eq!(report["findings"][0]["severity"], "ends_the_print");
    assert_eq!(report["findings"][0]["place"]["line"], 6);
    assert_eq!(report["knows_the_printer"], true);
}

#[tokio::test]
async fn a_file_with_nothing_found_is_not_called_safe() {
    let printer = printer().await;
    let mut client = printer.connect().await;

    printer.put("gcodes/fine.gcode", NOTHING_WRONG);

    let report = once_checked(&mut client, "fine.gcode").await;
    let words = report.to_string().to_lowercase();

    assert_eq!(titles(&report), Vec::<&str>::new());
    assert!(!words.contains("safe"), "{words}");
    assert!(words.contains("klipper has the last word"), "{words}");
}

#[tokio::test]
async fn a_changed_configuration_has_a_file_checked_anew() {
    let printer = printer().await;
    let mut client = printer.connect().await;

    printer.put("gcodes/own.gcode", "G28\nCLEAN_THE_NOZZLE\n");

    let before = once_checked(&mut client, "own.gcode").await;

    printer
        .klipper()
        .include("[gcode_macro CLEAN_THE_NOZZLE]\ngcode:\n    M117 clean\n")
        .unwrap();
    printer.klipper().vanish().unwrap();
    printer.reaches(KlippyState::Disconnected).await;

    let meanwhile = standing(&mut client, "own.gcode").await;

    printer.klipper().come_back(Arrival::Ready).unwrap();

    let after = once(&mut client, "own.gcode", |standing| {
        standing["standing"] == "checked" && titles(&standing["report"]).is_empty()
    });

    assert_eq!(titles(&before), ["CLEAN_THE_NOZZLE is not known"]);
    assert_eq!(meanwhile["standing"], "checked");

    after.await;
}

async fn keep(client: &mut Client, key: &str, value: Value) {
    let item = json!({"namespace": SETTINGS, "key": key, "value": value});
    let stored = client.ask(STORE, item).await;

    assert!(stored["error"].is_null(), "{stored}");
}

async fn forget(client: &mut Client, key: &str) {
    let removed = client
        .ask(FORGET, json!({"namespace": SETTINGS, "key": key}))
        .await;

    assert!(removed["error"].is_null(), "{removed}");
}

async fn once_told(client: &mut Client, file: &str, expected: &[&str]) -> Value {
    once(client, file, |standing| {
        standing["standing"] == "checked" && titles(&standing["report"]) == expected
    })
    .await["report"]
        .take()
}

async fn keep_the_nozzle_below_260(client: &mut Client) {
    keep(
        client,
        "checks.own.nozzle_at_most",
        json!({"nozzle_at_most": 260.0}),
    )
    .await;
}

#[tokio::test]
async fn a_test_of_the_owners_counts_before_a_print_until_it_is_taken_back() {
    let printer = printer().await;
    let mut client = printer.connect().await;

    printer.put("gcodes/hot.gcode", HOTTER_THAN_THE_OWNER_WANTS);
    once_told(&mut client, "hot.gcode", &[]).await;

    keep_the_nozzle_below_260(&mut client).await;

    once_told(&mut client, "hot.gcode", &[TOO_HOT]).await;

    let tried = client
        .ask(TRY_OUT, json!({"name": "HEAT", "gcode": "M104 S270\n"}))
        .await["result"]
        .take();

    assert!(titles(&tried["report"]).contains(&TOO_HOT), "{tried}");

    forget(&mut client, "checks").await;

    once_told(&mut client, "hot.gcode", &[]).await;
}

#[tokio::test]
async fn a_check_switched_off_is_said_to_be_and_finds_nothing_until_it_is_on_again() {
    let printer = printer().await;
    let mut client = printer.connect().await;

    printer.put("gcodes/large.gcode", FOR_A_LARGER_PRINTER);
    once_told(&mut client, "large.gcode", &[OUT_OF_REACH]).await;

    keep(&mut client, "checks.switched_off.reach", json!(true)).await;

    let without = once_told(&mut client, "large.gcode", &[]).await;

    forget(&mut client, "checks.switched_off.reach").await;

    once_told(&mut client, "large.gcode", &[OUT_OF_REACH]).await;

    assert!(
        without["looked_at"].to_string().contains("Switched off"),
        "{without}"
    );
}

#[tokio::test]
async fn a_restart_keeps_the_reports_made_for_what_is_still_checked() {
    let printer = printer().await;
    let mut client = printer.connect().await;

    keep_the_nozzle_below_260(&mut client).await;
    printer.put("gcodes/hot.gcode", HOTTER_THAN_THE_OWNER_WANTS);
    once_told(&mut client, "hot.gcode", &[TOO_HOT]).await;
    drop(client);

    let none_could_be_made = Limits {
        file_checked_within: Duration::ZERO,
        ..limits()
    };
    let printer = printer
        .started_anew_on(a_computer(), none_could_be_made)
        .await;
    let mut client = printer.connect().await;

    let kept = once(&mut client, "hot.gcode", |standing| {
        standing["standing"] == "checked" || standing["standing"] == "failed"
    })
    .await;

    assert_eq!(titles(&kept["report"]), [TOO_HOT]);
}

#[tokio::test]
async fn what_cannot_be_read_of_the_checks_is_passed_over() {
    let printer = printer().await;
    let mut client = printer.connect().await;

    keep(&mut client, "checks", json!("everything")).await;
    printer.put("gcodes/large.gcode", FOR_A_LARGER_PRINTER);
    once_told(&mut client, "large.gcode", &[OUT_OF_REACH]).await;

    keep(
        &mut client,
        "checks",
        json!({
            "switched_off": {"nonsense": true, "reach": "yes"},
            "own": {"bed_at_most": "hot", "nozzle_at_most": {"nozzle_at_most": 260.0}}
        }),
    )
    .await;
    printer.put("gcodes/hot.gcode", HOTTER_THAN_THE_OWNER_WANTS);

    once_told(&mut client, "hot.gcode", &[TOO_HOT]).await;
    once_told(&mut client, "large.gcode", &[OUT_OF_REACH]).await;
}

#[tokio::test]
async fn a_restored_store_brings_its_checks_back_with_it() {
    let printer = printer().await;
    let mut client = printer.connect().await;
    let backup = json!({"filename": "with_the_test"});

    keep_the_nozzle_below_260(&mut client).await;
    client
        .ask("server.database.post_backup", backup.clone())
        .await;
    forget(&mut client, "checks").await;
    printer.put("gcodes/hot.gcode", HOTTER_THAN_THE_OWNER_WANTS);
    once_told(&mut client, "hot.gcode", &[]).await;

    let restored = client.ask("server.database.restore", backup).await;
    let mut client = printer.connect().await;

    assert!(restored["error"].is_null(), "{restored}");

    once_told(&mut client, "hot.gcode", &[TOO_HOT]).await;
}

#[tokio::test]
async fn a_changed_file_is_checked_anew_and_a_missing_one_is_said_to_be_missing() {
    let printer = printer().await;
    let mut client = printer.connect().await;

    printer.put("gcodes/plate.gcode", NOTHING_WRONG);
    once_checked(&mut client, "plate.gcode").await;
    printer.put("gcodes/plate.gcode", FOR_A_LARGER_PRINTER);

    let changed = once(&mut client, "plate.gcode", |standing| {
        standing["standing"] == "checked" && !titles(&standing["report"]).is_empty()
    });

    changed.await;

    let missing = client.ask(CHECK, json!({"filename": "gone.gcode"})).await;
    let other = client.ask(CHECK, json!({"filename": "notes.txt"})).await;

    assert_eq!(missing["error"]["code"], 400);
    assert_eq!(
        missing["error"]["message"],
        "File gone.gcode does not exist"
    );
    assert_eq!(other["error"]["code"], 400);
}

#[tokio::test]
async fn nothing_is_checked_while_a_print_is_on() {
    let printer = printer().await;
    let mut client = printer.connect().await;

    printer.put("gcodes/long.gcode", LONG_PRINT);
    once_checked(&mut client, "long.gcode").await;
    printer.starts_to_print("long.gcode").await;
    printer.put("gcodes/next.gcode", FOR_A_LARGER_PRINTER);

    let meanwhile = standing(&mut client, "next.gcode").await;

    printer
        .klipper()
        .advance_until(LONGEST_PRINT, |status| job_of(status) == JobState::Complete)
        .unwrap();
    printer.sees_job(JobState::Complete).await;

    let after = once_checked(&mut client, "next.gcode").await;

    assert_eq!(meanwhile["standing"], "after_the_print");
    assert_eq!(meanwhile["report"], Value::Null);
    assert_eq!(titles(&after), ["X 990 mm is out of reach"]);
}

#[tokio::test]
async fn a_check_that_is_under_way_gives_way_to_a_print() {
    let printer = printer().await;
    let mut client = printer.connect().await;

    printer.put("gcodes/long.gcode", LONG_PRINT);
    once_checked(&mut client, "long.gcode").await;
    printer.put("gcodes/huge.gcode", NOTHING_WRONG.repeat(200_000));

    let is_running = once(&mut client, "huge.gcode", |standing| {
        standing["standing"] == "running"
    });

    is_running.await;
    printer.starts_to_print("long.gcode").await;

    let is_put_off = once(&mut client, "huge.gcode", |standing| {
        standing["standing"] == "after_the_print"
    });

    is_put_off.await;
}

#[tokio::test]
async fn a_file_that_takes_too_long_to_check_says_so_and_is_not_tried_again_and_again() {
    let limits = Limits {
        file_checked_within: Duration::ZERO,
        ..limits()
    };
    let printer = Printer::start_beside_klipper_on(a_computer(), limits).await;
    let mut client = printer.connect().await;

    printer.put("gcodes/plate.gcode", NOTHING_WRONG);

    let failed = once(&mut client, "plate.gcode", |standing| {
        standing["standing"] == "failed"
    })
    .await;
    let again = standing(&mut client, "plate.gcode").await;

    assert_eq!(failed["reason"], "it takes more than 0 s");
    assert_eq!(failed["report"], Value::Null);
    assert_eq!(again, failed);
}

#[tokio::test]
async fn a_macro_that_leaves_the_axis_only_once_it_is_worked_out_is_told() {
    let printer = printer().await;
    let mut client = printer.connect().await;
    let gcode = "{% set top = printer.toolhead.axis_maximum.z %}\nG28\nG90\nG1 Z{top + 5} F600\n";

    printer.put("gcodes/known.gcode", NOTHING_WRONG);
    once_checked(&mut client, "known.gcode").await;

    let tried = client
        .ask(TRY_OUT, json!({"name": "PARK", "gcode": gcode}))
        .await["result"]
        .take();

    assert!(tried["rendering"]["done"].is_array(), "{tried}");
    assert_eq!(titles(&tried["report"]), ["Z 255 mm is out of reach"]);
    assert_eq!(tried["report"]["findings"][0]["place"]["line"], 4);
}

#[tokio::test]
async fn a_macro_that_fills_the_memory_or_never_ends_is_told_in_words_and_tillerd_goes_on() {
    let limits = Limits {
        macro_tried_within: Duration::from_secs(5),
        ..limits()
    };
    let printer = Printer::start_beside_klipper_on(a_computer(), limits).await;
    let mut client = printer.connect().await;

    let filling = client
        .ask(TRY_OUT, json!({"name": "FILL", "gcode": FILLS_THE_MEMORY}))
        .await;
    let endless = client
        .ask(TRY_OUT, json!({"name": "LOOP", "gcode": TAKES_FOREVER}))
        .await;
    let long = client
        .ask(
            TRY_OUT,
            json!({"name": "LONG", "gcode": "M117 long\n".repeat(30_000)}),
        )
        .await;
    let after = client
        .ask(TRY_OUT, json!({"name": "FINE", "gcode": "M117 fine\n"}))
        .await;

    assert_eq!(
        filling["error"]["message"],
        "the macro was not tried out, since it needs more than 64 MiB of memory"
    );
    assert_eq!(
        endless["result"]["rendering"].as_object().unwrap().len(),
        1,
        "{endless}"
    );
    assert_eq!(
        long["error"]["message"],
        "a macro to be tried out has 262144 bytes at most"
    );
    assert_eq!(
        after["result"]["rendering"]["done"][0]["text"], "M117 fine",
        "{after}"
    );
}

#[test]
fn a_rendering_has_the_shape_the_checks_read() {
    let renderings = [
        Rendering::NotHere,
        Rendering::Done(vec![RenderedLine {
            text: "G28".to_owned(),
            written_in_line: 1,
        }]),
        Rendering::NotUnderstood {
            line: Some(2),
            reason: "a".to_owned(),
        },
        Rendering::Refused {
            said: "b".to_owned(),
        },
        Rendering::Failed {
            reason: "c".to_owned(),
        },
    ];

    for rendering in renderings {
        let written = serde_json::to_value(&rendering).unwrap();
        let on_the_wire: MacroRendering = serde_json::from_value(written.clone()).unwrap();

        assert_eq!(serde_json::to_value(&on_the_wire).unwrap(), written);
    }
}

#[test]
fn the_program_that_works_apart_opens_nothing_of_what_tillerd_opens() {
    let folder = tempfile::tempdir().unwrap();
    let config = folder.path().join("tiller.toml");
    let errand = json!({
        "printer": {"settings": {}, "instructions": [], "has_every_instruction": false},
        "tests": {},
        "work": {"try_macro": {"name": "FINE", "gcode": "M117 fine\n"}}
    });

    fs::write(
        &config,
        format!(
            "[files]\ndata = \"{}\"\n",
            folder.path().join("data").display()
        ),
    )
    .unwrap();

    let mut apart = Command::new(env!("CARGO_BIN_EXE_tillerd"))
        .arg("--work-apart")
        .arg("--config")
        .arg(&config)
        .env("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/nonexistent")
        .current_dir(folder.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    apart
        .stdin
        .take()
        .unwrap()
        .write_all(format!("{errand}\n").as_bytes())
        .unwrap();

    let ended = apart.wait_with_output().unwrap();
    let answer: Value = serde_json::from_slice(&ended.stdout).unwrap();
    let left = fs::read_dir(folder.path()).unwrap().count();

    assert!(ended.status.success());
    assert_eq!(String::from_utf8(ended.stderr).unwrap(), "");
    assert_eq!(answer["rendering"]["done"][0]["text"], "M117 fine");
    assert_eq!(left, 1);
}

#[test]
fn programs_that_work_apart_at_once_all_put_their_groups_at_the_lowest_priority() {
    if !Path::new("/proc/self/autogroup").exists() {
        return;
    }

    let mut programs: Vec<Child> = (0..8)
        .map(|_| {
            Command::new(env!("CARGO_BIN_EXE_tillerd"))
                .arg("--work-apart")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        })
        .collect();
    let given_up = Instant::now() + PATIENCE;

    let lowered = |program: &Child| {
        fs::read_to_string(format!("/proc/{}/autogroup", program.id()))
            .is_ok_and(|group| group.trim_end().ends_with(" nice 19"))
    };

    while !programs.iter().all(lowered) {
        assert!(Instant::now() < given_up, "a group keeps its priority");

        thread::sleep(Duration::from_millis(10));
    }

    for program in &mut programs {
        program.kill().unwrap();
        program.wait().unwrap();
    }
}
