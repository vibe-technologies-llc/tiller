use serde_json::json;
use tempfile::TempDir;
use tiller_server::Limits;

use crate::{
    access::bench::{KEY, Printer, nobody_trusted},
    ffmpeg::install_ffmpeg,
};

async fn with_a_camera() -> (TempDir, Printer, String) {
    let programs = tempfile::tempdir().unwrap();
    let mut config = nobody_trusted();

    install_ffmpeg(programs.path());
    config.cameras.programs = Some(programs.path().to_owned());

    let printer = Printer::start(config, Limits::default()).await;
    let added = printer
        .with_key(
            "POST /tiller/cameras/add",
            json!({"source": "test_picture"}),
        )
        .await;
    let uid = added["camera"]["uid"].as_str().unwrap().to_owned();

    (programs, printer, uid)
}

#[tokio::test]
async fn a_stranger_does_not_look_into_a_home() {
    let (programs, printer, uid) = with_a_camera().await;

    for line in [
        "GET /tiller/cameras/list".to_owned(),
        "POST /tiller/cameras/options".to_owned(),
        "POST /tiller/cameras/add".to_owned(),
        "POST /tiller/cameras/item".to_owned(),
        format!("DELETE /tiller/cameras/item?uid={uid}"),
        format!("GET /tiller/camera/{uid}?action=stream"),
        format!("GET /tiller/camera/{uid}?action=snapshot"),
        "GET /webcam/?action=stream".to_owned(),
        "GET /webcam?action=snapshot".to_owned(),
    ] {
        assert_eq!(printer.send(&line, &[], "").await.0, 401, "{line}");
    }

    let video = format!("/tiller/camera/{uid}/video");

    assert_eq!(printer.connect_to(&video, &[]).await.err(), Some(401));
    assert!(!programs.path().join("started").exists());
    assert!(
        printer
            .connect_to(&video, &[("x-api-key", KEY)])
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn whoever_signs_out_sees_nothing_more() {
    let (_programs, printer, uid) = with_a_camera().await;
    let ada = printer.create("ada").await;
    let video = format!("/tiller/camera/{uid}/video?access_token={}", ada.token);

    let mut watching = printer.connect_to(&video, &[]).await.unwrap();

    assert!(watching.next_frame().await.is_some());
    assert_eq!(
        printer
            .with_token("POST /access/logout", &ada.token)
            .await
            .0,
        200
    );

    while watching
        .next_frame()
        .await
        .is_some_and(|frame| !frame.is_close())
    {}
}
