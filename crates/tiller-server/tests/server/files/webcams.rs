use std::time::Duration;

use serde_json::json;
use tiller_server::Limits;

use crate::files::{
    pretend_services::{Answer, CAMERA, Pretend},
    printer::{Printer, no_computer},
};

fn patient() -> Limits {
    Limits {
        camera_answer: Duration::from_secs(20),
        ..Limits::default()
    }
}

#[tokio::test]
async fn a_camera_from_a_client_survives_a_restart() {
    let printer = Printer::start().await;

    let added = printer
        .json(
            "POST /server/webcams/item",
            json!({"name": "bed", "stream_url": "/webcam/?action=stream", "rotation": 180}),
        )
        .await
        .json();

    let printer = printer
        .started_anew_on(no_computer(), Limits::default())
        .await;
    let listed = printer.get("/server/webcams/list").await.json();

    assert_eq!(
        listed["result"]["webcams"],
        json!([added["result"]["webcam"]])
    );
}

async fn is_reachable(printer: &Printer, snapshot_url: &str) -> bool {
    let camera = json!({"name": "door", "stream_url": "/s", "snapshot_url": snapshot_url});

    printer.json("POST /server/webcams/item", camera).await;

    let tested = printer
        .json("POST /server/webcams/test", json!({"name": "door"}))
        .await
        .json();

    assert_eq!(tested["result"]["snapshot_url"], snapshot_url);

    tested["result"]["snapshot_reachable"].as_bool().unwrap()
}

#[tokio::test]
async fn a_camera_behind_https_is_found_and_hears_no_password() {
    let pretend = Pretend::start().await;
    let printer = Printer::start_beside_klipper_on(pretend.host(), patient()).await;

    pretend.answers(CAMERA, Answer::says("200 OK", vec![0xff; 300_000]));

    assert!(is_reachable(&printer, "https://camera.example/snap?n=1").await);
    assert!(is_reachable(&printer, "https://viewer:secret@camera.example/snap").await);

    pretend.answers(CAMERA, Answer::says("401 Unauthorized", ""));

    assert!(is_reachable(&printer, "https://viewer:secret@camera.example/snap").await);
    assert!(!is_reachable(&printer, "https://camera.example/snap").await);

    pretend.answers(CAMERA, Answer::says("404 Not Found", ""));

    assert!(!is_reachable(&printer, "https://viewer:secret@camera.example/snap").await);

    pretend.answers(CAMERA, Answer::leads_to("https://hook.example/"));

    assert!(!is_reachable(&printer, "https://camera.example/snap").await);

    let asked = pretend.letters_to(CAMERA);

    assert_eq!(asked[0].line, "GET /snap?n=1 HTTP/1.1");
    assert_eq!(asked.len(), 6);
    assert!(
        asked
            .iter()
            .all(|letter| letter.header("authorization").is_empty())
    );
    assert!(pretend.letters_to("hook.example").is_empty());
}

#[tokio::test]
async fn a_camera_whose_certificate_nobody_vouches_for_is_out_of_reach_and_asked_nothing() {
    let pretend = Pretend::start().await;
    let host = pretend.with_a_certificate_nobody_vouches_for();
    let printer = Printer::start_beside_klipper_on(host, patient()).await;

    assert!(!is_reachable(&printer, "https://camera.example/snap").await);
    assert!(pretend.letters_to(CAMERA).is_empty());
}
