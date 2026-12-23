use serde_json::{Value, json};
use tiller_protocol::{
    Notification,
    calls::webcams::{PostWebcam, Rotation, WebcamItem, WebcamList, WebcamSource, WebcamTest},
};

fn documented_camera() -> Value {
    json!({
        "name": "testcam3",
        "location": "door",
        "service": "mjpegstreamer",
        "enabled": true,
        "icon": "mdiWebcam",
        "target_fps": 20,
        "target_fps_idle": 5,
        "stream_url": "http://camera.lan/webcam?action=stream",
        "snapshot_url": "http://camera.lan/webcam?action=snapshot",
        "flip_horizontal": false,
        "flip_vertical": true,
        "rotation": 90,
        "aspect_ratio": "4:3",
        "extra_data": {},
        "source": "config",
        "uid": "55d3801e-fdc1-438d-8728-2fff8b83b909"
    })
}

#[test]
fn the_documented_replies_are_read_and_written_back() {
    let list = json!({"webcams": [documented_camera()]});
    let tested = json!({
        "name": "TestCam",
        "snapshot_reachable": true,
        "snapshot_url": "http://127.0.0.1:80/webcam/?action=snapshot",
        "stream_url": "http://127.0.0.1:80/webcam/?action=stream"
    });

    let listed: WebcamList = serde_json::from_value(list.clone()).unwrap();
    let item: WebcamItem = serde_json::from_value(json!({"webcam": documented_camera()})).unwrap();
    let test: WebcamTest = serde_json::from_value(tested.clone()).unwrap();

    assert_eq!(item.webcam.source, WebcamSource::Config);
    assert_eq!(item.webcam.rotation, Rotation::Clockwise);
    assert_eq!(serde_json::to_value(&listed).unwrap(), list);
    assert_eq!(serde_json::to_value(&test).unwrap(), tested);
}

#[test]
fn an_announced_change_carries_every_camera() {
    let params = json!([{"webcams": [documented_camera()]}]);

    let heard = Notification::read("notify_webcams_changed", params.clone()).unwrap();

    assert!(matches!(&heard, Notification::WebcamsChanged { list } if list.webcams.len() == 1));
    assert_eq!(heard.method(), "notify_webcams_changed");
    assert_eq!(heard.params(), params);
}

#[test]
fn a_change_sends_only_what_it_changes() {
    let change = PostWebcam {
        uid: Some("a".to_owned()),
        rotation: Some(Rotation::UpsideDown),
        ..PostWebcam::default()
    };

    assert_eq!(
        serde_json::to_value(&change).unwrap(),
        json!({"uid": "a", "rotation": 180})
    );
}
