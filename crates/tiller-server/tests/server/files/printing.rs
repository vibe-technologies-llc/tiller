use std::time::Duration;

use serde_json::{Value, json};
use tiller_protocol::{
    KlippyState,
    objects::{JobState, PRINT_STATS},
};
use tiller_server::{Limits, PrintStage};
use tokio::time::timeout;

use crate::files::printer::{Form, LONG_PRINT, PATIENCE, Printer, Reply};

const AN_HOUR: Duration = Duration::from_secs(3600);

async fn beside_klipper() -> Printer {
    Printer::start_beside_klipper(Limits::default()).await
}

pub async fn attempts_on_the_print(printer: &Printer) -> Vec<Reply> {
    let from_to = |source, dest| json!({"source": source, "dest": dest});
    let over_it = Form::default()
        .field("root", "gcodes")
        .field("path", "job")
        .file("now.gcode", "new");
    let over_it_as_mainsail = Form::default()
        .file("now.gcode", "new")
        .field("root", "gcodes")
        .field("path", "job");

    vec![
        printer.upload(&over_it).await,
        printer.upload(&over_it_as_mainsail).await,
        printer
            .json(
                "POST /server/files/copy",
                from_to("gcodes/other.gcode", "gcodes/job/now.gcode"),
            )
            .await,
        printer
            .json(
                "POST /server/files/move",
                from_to("gcodes/job/now.gcode", "gcodes/job/later.gcode"),
            )
            .await,
        printer
            .json(
                "POST /server/files/move",
                from_to("gcodes/job", "config/job"),
            )
            .await,
        printer
            .http(
                "DELETE /server/files/directory?path=gcodes/job&force=true",
                &[],
                b"",
            )
            .await,
        printer
            .http("DELETE /server/files/gcodes/job/now.gcode", &[], b"")
            .await,
    ]
}

pub async fn the_print_keeps_its_file(printer: &Printer) {
    let answers = attempts_on_the_print(printer)
        .await
        .iter()
        .map(|reply| (reply.status, reply.message()))
        .collect::<Vec<_>>();

    let loaded = (403, "File is loaded, upload not permitted".to_owned());
    let in_use = (403, "File currently in use".to_owned());

    assert_eq!(answers[..2], [loaded.clone(), loaded]);
    assert_eq!(answers[2..], vec![in_use; 5]);
    assert_eq!(printer.text("gcodes/job/now.gcode"), LONG_PRINT);
    assert_eq!(printer.names("gcodes/job"), ["now.gcode"]);
}

fn job(printer: &Printer) -> Value {
    printer.klipper().status().raw(PRINT_STATS).unwrap().clone()
}

#[tokio::test]
async fn a_print_keeps_its_file_until_it_is_over() {
    let printer = beside_klipper().await;

    printer.put("gcodes/job/now.gcode", LONG_PRINT);
    printer.put("gcodes/other.gcode", "G28");
    printer.starts_to_print("job/now.gcode").await;

    the_print_keeps_its_file(&printer).await;

    let other = Form::default().file("other.gcode", "new");
    let moved = json!({"source": "gcodes/other.gcode", "dest": "gcodes/b.gcode"});

    assert_eq!(printer.upload(&other).await.status, 201);
    assert_eq!(
        printer.json("POST /server/files/move", moved).await.status,
        200
    );
    assert_eq!(
        printer
            .http("DELETE /server/files/gcodes/b.gcode", &[], b"")
            .await
            .status,
        200
    );

    printer.klipper().advance(AN_HOUR).unwrap();
    printer.sees_job(JobState::Complete).await;
    printer.put("gcodes/other.gcode", "G28");

    let statuses = attempts_on_the_print(&printer)
        .await
        .iter()
        .map(|reply| reply.status)
        .collect::<Vec<_>>();

    assert_eq!(statuses, [201, 201, 200, 200, 200, 400, 400]);
    assert_eq!(printer.names("config/job"), ["later.gcode"]);
    assert_eq!(printer.text("config/job/later.gcode"), "G28");
}

#[tokio::test]
async fn a_print_keeps_its_file_before_klipper_shows_it() {
    let printer = beside_klipper().await;
    let mut client = printer.connect().await;

    printer.put("gcodes/job/now.gcode", LONG_PRINT);
    printer.put("gcodes/other.gcode", "G28");
    client
        .send("printer.gcode.script", json!({"script": "M109 S200"}))
        .await;
    client
        .send("printer.print.start", json!({"filename": "job/now.gcode"}))
        .await;
    timeout(
        PATIENCE,
        printer
            .klipper()
            .until(|klipper| klipper.scripts().len() == 2),
    )
    .await
    .unwrap();

    assert_eq!(
        printer.app.print().current().unwrap().stage,
        PrintStage::Starting
    );
    assert_eq!(job(&printer)["state"], "standby");

    the_print_keeps_its_file(&printer).await;

    printer
        .klipper()
        .advance_until(AN_HOUR, |status| {
            status.raw(PRINT_STATS).unwrap()["state"] == "printing"
        })
        .unwrap();
    printer.sees_job(JobState::Printing).await;

    the_print_keeps_its_file(&printer).await;
}

#[tokio::test]
async fn an_upload_over_the_print_is_refused_before_its_body_is_taken_in() {
    let printer = Printer::start_beside_klipper(Limits {
        upload_bytes: 64 * 1024,
        ..Limits::default()
    })
    .await;
    let too_much = vec![b'G'; 100_000];

    printer.put("gcodes/now.gcode", LONG_PRINT);
    printer.starts_to_print("now.gcode").await;

    let said_first = Form::default()
        .field("root", "gcodes")
        .field("path", "")
        .file("now.gcode", &too_much);
    let said_later = Form::default().file("now.gcode", &too_much);
    let elsewhere = Form::default()
        .field("root", "gcodes")
        .file("now.gcode", "G28")
        .field("path", "job");

    assert_eq!(printer.upload(&said_first).await.status, 403);
    assert_eq!(printer.upload(&said_later).await.status, 413);
    assert_eq!(printer.upload(&elsewhere).await.status, 201);
    assert_eq!(printer.text("gcodes/job/now.gcode"), "G28");
}

#[tokio::test]
async fn an_upload_asked_to_print_prints_and_one_during_a_print_is_only_stored() {
    let printer = beside_klipper().await;
    let form = |name: &str| {
        Form::default()
            .field("root", "gcodes")
            .field("path", "from slicer")
            .field("print", "true")
            .file(name, LONG_PRINT)
    };

    let first = printer.upload(&form("a.gcode")).await;

    printer.klipper().advance(Duration::from_secs(5)).unwrap();
    printer.sees_job(JobState::Printing).await;

    let second = printer.upload(&form("b.gcode")).await;

    assert_eq!((first.status, second.status), (201, 201));
    assert_eq!(first.json()["print_started"], true);
    assert_eq!(first.json()["print_queued"], false);
    assert_eq!(second.json()["print_started"], false);
    assert_eq!(second.json()["print_queued"], false);
    assert_eq!(printer.names("gcodes/from slicer"), ["a.gcode", "b.gcode"]);
    assert_eq!(job(&printer)["filename"], "from slicer/a.gcode");
    assert_eq!(printer.klipper().scripts().len(), 1);
}

#[tokio::test]
async fn an_upload_klipper_will_not_print_is_stored_all_the_same() {
    let printer = beside_klipper().await;
    let form = |name: &str| Form::default().field("print", "true").file(name, "G28\n");

    let no_gcode = printer.upload(&form("notes.txt")).await;

    printer.klipper().shut_down("Lost communication").unwrap();
    printer.klipper().advance(Duration::from_secs(1)).unwrap();
    timeout(
        PATIENCE,
        printer
            .app
            .firmware()
            .watch()
            .wait_for(|snapshot| snapshot.state == KlippyState::Shutdown),
    )
    .await
    .unwrap()
    .unwrap();

    let after_a_shutdown = printer.upload(&form("a.gcode")).await;

    assert_eq!((no_gcode.status, after_a_shutdown.status), (201, 201));
    assert_eq!(no_gcode.json()["print_started"], false);
    assert_eq!(after_a_shutdown.json()["print_started"], false);
    assert_eq!(printer.names("gcodes"), ["a.gcode", "notes.txt"]);
    assert_eq!(printer.app.print().current(), None);
}

#[tokio::test]
async fn an_upload_is_answered_while_klipper_is_still_busy_starting_it() {
    let printer = Printer::start_beside_klipper(Limits {
        start_answer: Duration::from_millis(50),
        ..Limits::default()
    })
    .await;
    let mut client = printer.connect().await;
    let form = Form::default()
        .field("print", "true")
        .file("a.gcode", LONG_PRINT);

    client
        .send("printer.gcode.script", json!({"script": "M109 S200"}))
        .await;
    timeout(
        PATIENCE,
        printer
            .klipper()
            .until(|klipper| klipper.scripts().len() == 1),
    )
    .await
    .unwrap();

    let uploaded = printer.upload(&form).await;

    assert_eq!(uploaded.json()["print_started"], true);
    assert_eq!(job(&printer)["state"], "standby");
    assert_eq!(
        printer.app.print().current().unwrap().stage,
        PrintStage::Starting
    );

    printer
        .klipper()
        .advance_until(AN_HOUR, |status| {
            status.raw(PRINT_STATS).unwrap()["state"] == "printing"
        })
        .unwrap();
    printer.sees_job(JobState::Printing).await;
}
