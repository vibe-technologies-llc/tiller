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

use crate::{
    dropped_link::attentive,
    history::{EXTRUDING, ended, listed, metadata, told},
    printer::{Client, PATIENCE, Printer},
};

const AN_HOUR: Duration = Duration::from_hours(1);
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
