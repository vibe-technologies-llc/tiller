use std::{fs, time::Duration};

use rustix::process::{Resource, Rlimit, Signal, getrlimit, setrlimit};
use serde_json::{Value, json};
use tiller_protocol::objects::JobState;
use tiller_server::Limits;
use tiller_store::{Bounds, Store};
use tokio::{
    signal::unix::{SignalKind, signal},
    time::{sleep, timeout},
};

use crate::files::{
    dropped_link::{Computer, attentive, is_still_held_after_many_looks},
    history::{EXTRUDING, ended, listed, metadata, told},
    klipper::{installed_at, unconfigured_within, until_remembered, until_served},
    printer::{Client, Form, PATIENCE, Printer},
};

const AN_HOUR: Duration = Duration::from_hours(1);
const ROOM_FOR_A_SMALL_FILE: u64 = 4096;
const MOST_SAVES: usize = 2000;
const POST: &str = "server.database.post_item";
const GET: &str = "server.database.get_item";
const OUT_OF_ORDER: &str = "nothing can be read or saved: the store met a fault, most likely a \
    full disk, and could not be opened again yet";

struct Disk {
    before: Rlimit,
}

impl Disk {
    fn whose_errors_do_not_end_us() -> Self {
        let _handled_from_now_on = signal(SignalKind::from_raw(Signal::XFSZ.as_raw())).unwrap();

        Self {
            before: getrlimit(Resource::Fsize),
        }
    }

    fn lets_files_grow_to(&self, bytes: u64) {
        let limit = Rlimit {
            current: Some(bytes),
            maximum: self.before.maximum,
        };

        setrlimit(Resource::Fsize, limit).unwrap();
    }

    fn takes_nothing(&self) {
        self.lets_files_grow_to(0);
    }

    fn has_room(&self) {
        setrlimit(Resource::Fsize, self.before).unwrap();
    }
}

fn impatient() -> Limits {
    Limits {
        reopen_store_every: Duration::ZERO,
        save_again_after: Duration::from_millis(20),
        ..attentive()
    }
}

async fn save(client: &mut Client, key: &str, value: Value) -> Value {
    client
        .ask(
            POST,
            json!({"namespace": "app", "key": key, "value": value}),
        )
        .await
}

async fn saved(client: &mut Client, key: &str) -> Value {
    client
        .ask(GET, json!({"namespace": "app", "key": key}))
        .await["result"]["value"]
        .take()
}

#[tokio::test]
async fn a_print_not_yet_saved_when_we_are_stopped_is_saved_then_and_still_counts() {
    let computer = Computer::that_sees_klipper();
    let disk = Disk::whose_errors_do_not_end_us();
    let limits = Limits {
        save_again_after: AN_HOUR,
        ..impatient()
    };

    let printer = Printer::start_beside_klipper_on(computer.host(), limits.clone()).await;

    printer.put("gcodes/job/now.gcode", EXTRUDING);
    disk.takes_nothing();
    printer.starts_to_print("job/now.gcode").await;
    printer.cut_the_link().await;
    is_still_held_after_many_looks(&printer).await;
    disk.has_room();

    let printer = printer.started_anew_on(computer.host(), limits).await;

    is_still_held_after_many_looks(&printer).await;
}

#[tokio::test]
async fn saving_works_again_by_itself_once_there_is_room() {
    let disk = Disk::whose_errors_do_not_end_us();
    let printer = Printer::start_with(impatient()).await;
    let mut client = printer.connect().await;

    let store = fs::metadata(printer.at("tiller.redb")).unwrap();

    disk.lets_files_grow_to(store.len());

    let mut acknowledged = 0;

    while save(
        &mut client,
        &format!("k{acknowledged}"),
        json!("x".repeat(2_000)),
    )
    .await["error"]
        .is_null()
    {
        acknowledged += 1;

        assert!(acknowledged < MOST_SAVES);
    }

    assert!(acknowledged > 0);
    assert_eq!(saved(&mut client, "k0").await, "x".repeat(2_000));

    disk.has_room();

    assert_eq!(
        save(&mut client, "after", json!(1)).await["error"],
        Value::Null
    );
    assert_eq!(saved(&mut client, "after").await, 1);

    for number in 0..acknowledged {
        assert_eq!(
            saved(&mut client, &format!("k{number}")).await,
            "x".repeat(2_000)
        );
    }

    drop(client);

    let home = printer.stopped().await;
    let printer = Printer::start_in(home, impatient()).await;
    let mut client = printer.connect().await;

    assert_eq!(saved(&mut client, "after").await, 1);
}

#[tokio::test]
async fn a_store_that_cannot_be_opened_yet_is_left_to_rest_and_calls_are_told_so() {
    let disk = Disk::whose_errors_do_not_end_us();
    let printer = Printer::start_with(Limits {
        reopen_store_every: Duration::from_secs(1),
        ..impatient()
    })
    .await;
    let mut client = printer.connect().await;

    save(&mut client, "a", json!(1)).await;
    disk.takes_nothing();

    let met_the_fault = save(&mut client, "a", json!(2)).await;
    let not_opened = saved_or_refused(&mut client).await;

    disk.has_room();

    let resting = saved_or_refused(&mut client).await;

    assert!(met_the_fault["error"].is_object());

    for refused in [not_opened, resting] {
        assert_eq!(refused["error"]["code"], 503);
        assert_eq!(refused["error"]["message"], OUT_OF_ORDER);
    }

    let healed = timeout(PATIENCE, async {
        while saved_or_refused(&mut client).await["error"].is_object() {
            sleep(Duration::from_millis(20)).await;
        }
    });

    healed.await.unwrap();

    assert!(save(&mut client, "a", json!(3)).await["error"].is_null());
    assert_eq!(saved(&mut client, "a").await, 3);
}

async fn saved_or_refused(client: &mut Client) -> Value {
    client
        .ask(GET, json!({"namespace": "app", "key": "a"}))
        .await
}

#[tokio::test]
async fn jobs_and_the_print_met_by_a_full_disk_are_written_once_there_is_room() {
    let disk = Disk::whose_errors_do_not_end_us();
    let printer = Printer::start_beside_klipper(impatient()).await;

    printer.put("gcodes/job/now.gcode", EXTRUDING);

    metadata(&printer, "job/now.gcode").await;

    let mut client = printer.connect().await;

    disk.takes_nothing();
    printer.starts_to_print("job/now.gcode").await;
    printer.klipper().advance(AN_HOUR).unwrap();
    printer.sees_job(JobState::Complete).await;
    sleep(Duration::from_millis(100)).await;
    printer.starts_to_print("job/now.gcode").await;
    sleep(Duration::from_millis(100)).await;
    disk.has_room();

    let mut changes = Vec::new();

    for _ in 0..3 {
        let change = told(&mut client).await;

        changes.push((change["action"].clone(), change["job"]["job_id"].clone()));
    }

    let jobs = listed(&printer).await;

    assert_eq!(
        changes,
        [
            (json!("added"), json!("000001")),
            (json!("finished"), json!("000001")),
            (json!("added"), json!("000002")),
        ]
    );
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[1]["status"], "completed");
    assert_eq!(jobs[1]["user"], "_TRUSTED_USER_");
    assert_eq!(jobs[1]["metadata"]["slicer"], "PrusaSlicer");
    assert_eq!(jobs[0]["status"], "in_progress");

    printer.klipper().advance(AN_HOUR).unwrap();

    let jobs = ended(&printer, 2).await;

    assert_eq!(jobs[0]["job_id"], "000002");
    assert_eq!(jobs[0]["status"], "completed");
}

#[tokio::test]
async fn that_a_print_is_on_is_saved_once_there_is_room_though_nothing_changes() {
    let disk = Disk::whose_errors_do_not_end_us();
    let printer = Printer::start_beside_klipper(impatient()).await;

    printer.put("gcodes/job/now.gcode", EXTRUDING);
    disk.takes_nothing();
    printer.starts_to_print("job/now.gcode").await;
    sleep(Duration::from_millis(200)).await;
    disk.has_room();
    sleep(Duration::from_millis(500)).await;

    let home = printer.stopped().await;
    let store = Store::open(&home.path().join("data"), Bounds::default()).unwrap();
    let last = store.last_print().unwrap().unwrap();

    assert_eq!(last.file.as_deref(), Some("job/now.gcode"));
}

async fn queue_on_disk_becomes(printer: &Printer, names: &[&str]) {
    let is_saved = async {
        loop {
            let jobs = printer.job_queue_after_a_crash_now().await;

            if jobs.iter().map(|job| &job.file).eq(names) {
                return;
            }

            sleep(Duration::from_millis(5)).await;
        }
    };

    timeout(PATIENCE, is_saved).await.unwrap();
}

async fn press(printer: &Printer, line: &str) -> Value {
    let reply = printer.http(line, &[], b"").await;

    assert_eq!(reply.status, 200, "{line}");

    reply.json()["result"].take()
}

#[tokio::test]
async fn a_queue_changed_while_nothing_could_be_saved_is_whole_once_there_is_room() {
    let disk = Disk::whose_errors_do_not_end_us();
    let printer = Printer::start_with(impatient()).await;

    for name in ["a", "b", "c", "d"] {
        printer.put(&format!("gcodes/{name}.gcode"), "G28");
    }

    press(
        &printer,
        "POST /server/job_queue/job?filenames=a.gcode,b.gcode,c.gcode",
    )
    .await;
    queue_on_disk_becomes(&printer, &["a.gcode", "b.gcode", "c.gcode"]).await;
    disk.takes_nothing();

    let queued = press(&printer, "POST /server/job_queue/job?filenames=d.gcode").await;
    let id_of = |place: usize| {
        queued["queued_jobs"][place]["job_id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let jump = format!("POST /server/job_queue/jump?job_id={}", id_of(2));
    let delete = format!("DELETE /server/job_queue/job?job_ids={}", id_of(0));

    press(&printer, &jump).await;
    press(&printer, &delete).await;
    sleep(Duration::from_millis(100)).await;
    disk.has_room();
    queue_on_disk_becomes(&printer, &["c.gcode", "b.gcode", "d.gcode"]).await;
}

#[tokio::test]
async fn a_job_that_cannot_be_taken_off_the_disk_first_is_not_started() {
    let disk = Disk::whose_errors_do_not_end_us();
    let printer = Printer::start_beside_klipper(impatient()).await;

    printer.put("gcodes/a.gcode", "G28");
    press(&printer, "POST /server/job_queue/job?filenames=a.gcode").await;
    queue_on_disk_becomes(&printer, &["a.gcode"]).await;
    disk.takes_nothing();
    press(&printer, "POST /server/job_queue/start").await;
    printer
        .says_in_the_console(
            "// Job queue paused: a.gcode was not started, as the queue could not be saved: ",
        )
        .await;

    let waiting = press(&printer, "GET /server/job_queue/status").await;

    assert_eq!(waiting["queue_state"], "paused");
    assert_eq!(waiting["queued_jobs"][0]["filename"], "a.gcode");
    assert_eq!(printer.klipper().scripts(), Vec::<String>::new());

    disk.has_room();
    press(&printer, "POST /server/job_queue/start").await;

    let is_started = printer
        .klipper()
        .until(|klipper| klipper.scripts().len() == 1);

    timeout(PATIENCE, is_started).await.unwrap();
    queue_on_disk_becomes(&printer, &[]).await;
}

async fn uuids_listed(client: &mut Client) -> Vec<(String, Value)> {
    let listed = client
        .ask(
            "server.files.get_directory",
            json!({"path": "gcodes", "extended": true}),
        )
        .await;

    listed["result"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| {
            (
                file["filename"].as_str().unwrap().to_owned(),
                file["uuid"].clone(),
            )
        })
        .collect()
}

#[tokio::test]
async fn metadata_that_came_during_a_fault_is_kept_once_there_is_room_though_nobody_asks() {
    let disk = Disk::whose_errors_do_not_end_us();
    let printer = Printer::start_with(impatient()).await;
    let mut client = printer.connect().await;

    for name in ["doomed.gcode", "old.gcode"] {
        let form = Form::default().file(name, EXTRUDING);

        assert_eq!(printer.upload(&form).await.status, 201);
    }

    let before = uuids_listed(&mut client).await;

    disk.lets_files_grow_to(ROOM_FOR_A_SMALL_FILE);

    for (method, params) in [
        ("delete_file", json!({"path": "gcodes/doomed.gcode"})),
        (
            "move",
            json!({"source": "gcodes/old.gcode", "dest": "gcodes/moved.gcode"}),
        ),
    ] {
        let changed = client.ask(&format!("server.files.{method}"), params).await;

        assert!(changed["error"].is_null(), "{changed}");
    }

    let uploaded = printer
        .upload(&Form::default().file("new.gcode", EXTRUDING))
        .await;
    let during = uuids_listed(&mut client).await;

    disk.has_room();

    while client.changed().await["action"] != "root_update" {}

    let after = uuids_listed(&mut client).await;

    assert_eq!(uploaded.status, 201);
    assert_eq!(
        during,
        [
            ("moved.gcode".to_owned(), Value::Null),
            ("new.gcode".to_owned(), Value::Null),
        ]
    );
    assert_eq!(after[0], ("moved.gcode".to_owned(), before[1].1.clone()));
    assert_eq!(after[1].0, "new.gcode");
    assert!(after[1].1.is_string());

    drop(client);

    let home = printer.stopped().await;
    let store = Store::open(&home.path().join("data"), Bounds::default()).unwrap();
    let kept = store
        .gcode_stamps()
        .unwrap()
        .into_iter()
        .map(|(name, _)| name)
        .collect::<Vec<_>>();

    assert_eq!(kept, ["moved.gcode", "new.gcode"]);
}

#[tokio::test]
async fn klippers_folders_met_by_a_full_disk_are_remembered_once_there_is_room() {
    let disk = Disk::whose_errors_do_not_end_us();
    let mut printer = unconfigured_within(tempfile::tempdir().unwrap(), impatient()).await;

    let installation = installed_at(&printer.home, "elsewhere", "voron.log");

    disk.takes_nothing();
    printer.klipper_arrives(installation);
    until_served(&printer, "docs/Features.md", "elsewhere").await;
    sleep(Duration::from_millis(200)).await;
    disk.has_room();

    until_remembered(&printer).await;
}
