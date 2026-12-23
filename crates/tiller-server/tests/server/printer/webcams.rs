use std::{net::SocketAddr, sync::Arc, time::Duration};

use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_config::WebcamSection;
use tiller_server::Limits;
use tiller_sim::Arrival;
use tiller_store::{KeyPath, Namespace, Store};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::TcpListener,
    task::JoinHandle,
};

use crate::printer::bench::Bench;

const LIST: &str = "server.webcams.list";
const ITEM: &str = "/server/webcams/item";
const DOOR: &str = "testcam3";

fn section(written: Value) -> WebcamSection {
    serde_json::from_value(written).unwrap()
}

async fn with_door_camera() -> Bench {
    let door = section(json!({
        "location": "door",
        "target_fps": 20,
        "stream_url": "http://camera.lan/webcam?action=stream",
        "snapshot_url": "http://camera.lan/webcam?action=snapshot",
        "flip_vertical": true,
        "rotation": 90,
    }));

    Bench::start_configured(
        |config| {
            config.webcam.insert(DOOR.to_owned(), door);
        },
        Arrival::Ready,
        Limits::default(),
    )
    .await
}

fn documented_test_camera() -> Value {
    json!({
        "name": "TestCam",
        "location": "printer",
        "service": "mjpegstreamer",
        "enabled": true,
        "icon": "mdiWebcam",
        "target_fps": 15,
        "target_fps_idle": 5,
        "stream_url": "/webcam/?action=stream",
        "snapshot_url": "/webcam/?action=snapshot",
        "flip_horizontal": false,
        "flip_vertical": false,
        "rotation": 0,
        "aspect_ratio": "4:3",
        "extra_data": {},
        "source": "database",
    })
}

fn without_uid(mut webcam: Value) -> Value {
    let uid = webcam.as_object_mut().unwrap().remove("uid").unwrap();

    assert_eq!(uid.as_str().unwrap().len(), 36);
    webcam
}

async fn added(bench: &Bench, webcam: Value) -> Value {
    let (status, mut reply) = bench.post(ITEM, &webcam).await;

    assert_eq!(status, 200, "{reply}");
    reply["result"]["webcam"].take()
}

async fn listed(bench: &Bench) -> Vec<Value> {
    let (status, mut reply) = bench.get("/server/webcams/list").await;

    assert_eq!(status, 200, "{reply}");
    reply["result"]["webcams"]
        .as_array_mut()
        .unwrap()
        .split_off(0)
}

async fn names(bench: &Bench) -> Vec<Value> {
    listed(bench)
        .await
        .into_iter()
        .map(|webcam| webcam["name"].clone())
        .collect()
}

fn minimal(name: &str) -> Value {
    json!({"name": name, "stream_url": "/webcam/?action=stream"})
}

fn refusal((status, reply): (u16, Value)) -> (u16, String) {
    (
        status,
        reply["error"]["message"].as_str().unwrap().to_owned(),
    )
}

#[tokio::test]
async fn cameras_are_listed_as_moonraker_documents_them() {
    let bench = with_door_camera().await;

    added(&bench, documented_test_camera()).await;
    added(
        &bench,
        json!({
            "name": "tc2",
            "stream_url": "http://printer.lan/webcam?action=stream",
            "snapshot_url": "http://printer.lan/webcam?action=snapshot",
        }),
    )
    .await;

    let webcams = listed(&bench)
        .await
        .into_iter()
        .map(without_uid)
        .collect::<Vec<_>>();

    assert_eq!(
        webcams,
        [
            json!({
                "name": DOOR,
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
            }),
            json!({
                "name": "tc2",
                "location": "printer",
                "service": "mjpegstreamer",
                "enabled": true,
                "icon": "mdiWebcam",
                "target_fps": 15,
                "target_fps_idle": 5,
                "stream_url": "http://printer.lan/webcam?action=stream",
                "snapshot_url": "http://printer.lan/webcam?action=snapshot",
                "flip_horizontal": false,
                "flip_vertical": false,
                "rotation": 0,
                "aspect_ratio": "4:3",
                "extra_data": {},
                "source": "database",
            }),
            documented_test_camera(),
        ]
    );
}

#[tokio::test]
async fn one_camera_is_found_by_its_uid_or_by_its_name() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    let webcam = added(&bench, documented_test_camera()).await;
    let uid = webcam["uid"].as_str().unwrap();

    let (_, by_uid) = bench.get(&format!("{ITEM}?uid={uid}")).await;
    let by_name = client
        .ask("server.webcams.get_item", json!({"name": "TestCam"}))
        .await
        .unwrap();
    let unknown_uid = client
        .ask("server.webcams.get_item", json!({"uid": "nobody"}))
        .await
        .unwrap_err();
    let unknown_name = refusal(bench.get(&format!("{ITEM}?name=nobody")).await);
    let unnamed = refusal(bench.get(ITEM).await);

    assert_eq!(without_uid(webcam.clone()), documented_test_camera());
    assert_eq!(by_uid["result"], json!({"webcam": webcam}));
    assert_eq!(by_name, json!({"webcam": webcam}));
    assert_eq!(
        unknown_uid,
        (-32601, "Webcam with UID nobody not found".to_owned())
    );
    assert_eq!(unknown_name, (404, "Webcam nobody not found".to_owned()));
    assert_eq!(unnamed, (400, "No data for argument: name".to_owned()));
}

#[tokio::test]
async fn an_update_changes_only_what_it_says() {
    let bench = Bench::ready().await;
    let mut webcam = added(&bench, documented_test_camera()).await;

    let uid = webcam["uid"].as_str().unwrap().to_owned();

    let (status, by_uid) = bench
        .post(
            &format!("{ITEM}?uid={uid}&rotation=270&enabled=false&target_fps=30&name=Nozzle"),
            &json!({"extra_data": {"hideFps": true}, "source": "config", "uid": uid}),
        )
        .await;
    let by_name = added(
        &bench,
        json!({"name": "Nozzle", "location": "bed", "aspect_ratio": "16:9"}),
    )
    .await;

    for (field, value) in [
        ("name", json!("Nozzle")),
        ("rotation", json!(270)),
        ("enabled", json!(false)),
        ("target_fps", json!(30)),
        ("extra_data", json!({"hideFps": true})),
    ] {
        webcam[field] = value;
    }

    assert_eq!(status, 200);
    assert_eq!(by_uid["result"]["webcam"], webcam);

    webcam["location"] = json!("bed");
    webcam["aspect_ratio"] = json!("16:9");

    assert_eq!(by_name, webcam);
    assert_eq!(listed(&bench).await, [webcam]);
}

#[tokio::test]
async fn what_cannot_be_a_camera_is_refused_and_changes_nothing() {
    let bench = Bench::ready().await;
    let first = added(&bench, minimal("first")).await;

    added(&bench, minimal("second")).await;

    let before = listed(&bench).await;

    for (said, message) in [
        (json!({}), "No data for argument: name"),
        (json!({"name": "third"}), "No data for argument: stream_url"),
        (
            json!({"name": "first", "rotation": 45}),
            "Invalid value for 'rotation': 45",
        ),
        (
            json!({"name": "first", "aspect_ratio": "wide"}),
            "Invalid value for 'aspect_ratio': wide",
        ),
        (
            json!({"uid": first["uid"], "name": "second"}),
            "Cannot rename webcam from 'first' to 'second'.  Webcam with requested name 'second' \
             already exists.",
        ),
    ] {
        let (status, told) = refusal(bench.post(ITEM, &said).await);

        assert_eq!(status, 400, "{said}");
        assert!(told.contains(message), "{said}: {told}");
    }

    assert_eq!(listed(&bench).await, before);
}

#[tokio::test]
async fn a_camera_from_the_configuration_refuses_change() {
    let bench = with_door_camera().await;
    let again = with_door_camera().await;
    let door = listed(&bench).await.remove(0);
    let uid = door["uid"].as_str().unwrap();

    let by_uid = refusal(
        bench
            .post(ITEM, &json!({"uid": uid, "enabled": false}))
            .await,
    );
    let by_name = refusal(bench.post(ITEM, &minimal(DOOR)).await);
    let deleted = refusal(bench.delete(&format!("{ITEM}?uid={uid}")).await);

    let overwrite = "Cannot overwrite webcam 'testcam3' sourced from Moonraker configuration";

    assert_eq!(by_uid, (400, overwrite.to_owned()));
    assert_eq!(by_name, (400, overwrite.to_owned()));
    assert_eq!(
        deleted,
        (
            400,
            "Cannot delete webcam 'testcam3' sourced from Moonraker configuration".to_owned()
        )
    );
    assert_eq!(listed(&bench).await, std::slice::from_ref(&door));
    assert_eq!(listed(&again).await, [door]);
}

#[tokio::test]
async fn a_change_is_announced_to_every_client() {
    let bench = Bench::ready().await;
    let mut asking = bench.connect().await;
    let mut watching = bench.connect().await;

    watching.ask("server.info", json!({})).await.unwrap();

    let added = asking
        .ask("server.webcams.post_item", minimal("bed"))
        .await
        .unwrap();
    let after_adding = [
        asking.hears("notify_webcams_changed").await,
        watching.hears("notify_webcams_changed").await,
    ];
    let deleted = asking
        .ask(
            "server.webcams.delete_item",
            json!({"uid": added["webcam"]["uid"]}),
        )
        .await
        .unwrap();
    let after_deleting = watching.hears("notify_webcams_changed").await;
    let left = watching.ask(LIST, json!({})).await.unwrap();

    for heard in after_adding {
        assert_eq!(heard, json!([{"webcams": [added["webcam"]]}]));
    }

    assert_eq!(deleted, added);
    assert_eq!(after_deleting, json!([{"webcams": []}]));
    assert_eq!(left, json!({"webcams": []}));
}

#[tokio::test]
async fn a_clients_camera_is_stored_as_moonraker_stores_it() {
    let bench = Bench::ready().await;
    let webcam = added(&bench, documented_test_camera()).await;
    let uid = webcam["uid"].as_str().unwrap();

    let (_, stored) = bench
        .get(&format!(
            "/server/database/item?namespace=webcams&key={uid}"
        ))
        .await;

    assert_eq!(
        stored["result"]["value"],
        json!({
            "name": "TestCam",
            "location": "printer",
            "service": "mjpegstreamer",
            "enabled": true,
            "icon": "mdiWebcam",
            "targetFps": 15,
            "targetFpsIdle": 5,
            "urlStream": "/webcam/?action=stream",
            "urlSnapshot": "/webcam/?action=snapshot",
            "flipX": false,
            "flipY": false,
            "rotation": 0,
            "aspectRatio": "4:3",
            "extra_data": {},
        })
    );
}

fn keep(store: &Store, uid: &str, record: &Value) {
    let namespace = Namespace::parse("webcams").unwrap();
    let key = KeyPath::listed(vec![uid.to_owned()]).unwrap();

    store.insert(&namespace, &key, record).unwrap();
}

#[tokio::test]
async fn cameras_written_in_older_shapes_are_read() {
    let bench = Bench::start_with_store(|store| {
        keep(
            store,
            "older",
            &json!({
                "name": "older",
                "urlStream": "/webcam/?action=stream",
                "targetFps": "20",
                "flipX": true,
                "rotate": 90,
                "webRtcUrl": "unknown to us",
            }),
        );
        keep(store, "nameless", &json!({"urlStream": "/webcam"}));
        keep(store, "tilted", &json!({"name": "tilted", "rotation": 45}));
        keep(store, "scalar", &json!("not a camera"));
    })
    .await;

    let webcams = listed(&bench).await;

    assert_eq!(
        webcams,
        [json!({
            "name": "older",
            "location": "printer",
            "service": "mjpegstreamer",
            "enabled": true,
            "icon": "mdiWebcam",
            "target_fps": 20,
            "target_fps_idle": 5,
            "stream_url": "/webcam/?action=stream",
            "snapshot_url": "",
            "flip_horizontal": true,
            "flip_vertical": false,
            "rotation": 90,
            "aspect_ratio": "4:3",
            "extra_data": {},
            "source": "database",
            "uid": "older",
        })]
    );
}

#[tokio::test]
async fn the_configuration_wins_over_a_stored_camera_of_the_same_name() {
    let bench = with_door_camera().await;
    let namespace = json!({
        "namespace": "webcams",
        "key": "shadowed",
        "value": {"name": DOOR, "urlStream": "/elsewhere"},
    });

    let (status, _) = bench.post("/server/database/item", &namespace).await;

    assert_eq!(status, 200);
    assert_eq!(names(&bench).await, [DOOR]);
    assert_eq!(listed(&bench).await[0]["source"], "config");
}

struct PretendCamera {
    address: SocketAddr,
    asked: Arc<Mutex<Vec<String>>>,
    answering: JoinHandle<()>,
}

impl Drop for PretendCamera {
    fn drop(&mut self) {
        self.answering.abort();
    }
}

impl PretendCamera {
    async fn answering(answer: Option<&'static str>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let heard = asked.clone();

        let answering = tokio::spawn(async move {
            let mut held = Vec::new();

            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();

                while !request.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];

                    stream.read_exact(&mut byte).await.unwrap();
                    request.extend(byte);
                }

                heard.lock().push(String::from_utf8(request).unwrap());

                match answer {
                    Some(answer) => stream.write_all(answer.as_bytes()).await.unwrap(),
                    None => held.push(stream),
                }
            }
        });

        Self {
            address,
            asked,
            answering,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    fn request_lines(&self) -> Vec<String> {
        self.asked
            .lock()
            .iter()
            .map(|request| request.lines().next().unwrap().to_owned())
            .collect()
    }
}

async fn tested(bench: &Bench, snapshot_url: &str) -> Value {
    let webcam = added(
        bench,
        json!({
            "name": "TestCam",
            "stream_url": "/webcam/?action=stream",
            "snapshot_url": snapshot_url,
        }),
    )
    .await;

    let (status, mut reply) = bench
        .post(
            &format!(
                "/server/webcams/test?uid={}",
                webcam["uid"].as_str().unwrap()
            ),
            &json!({}),
        )
        .await;

    assert_eq!(status, 200, "{reply}");
    reply["result"].take()
}

#[tokio::test]
async fn testing_a_camera_asks_for_its_snapshot_alone_and_hands_no_picture_back() {
    let camera = PretendCamera::answering(Some(
        "HTTP/1.1 200 OK\r\ncontent-type: image/jpeg\r\ncontent-length: 6\r\n\r\nSECRET",
    ))
    .await;
    let bench = Bench::ready().await;
    let snapshot_url = camera.url("/webcam/?action=snapshot");

    let reply = tested(&bench, &snapshot_url).await;

    assert_eq!(
        reply,
        json!({
            "name": "TestCam",
            "snapshot_reachable": true,
            "snapshot_url": snapshot_url,
            "stream_url": "http://127.0.0.1:80/webcam/?action=stream",
        })
    );
    assert_eq!(
        camera.request_lines(),
        ["GET /webcam/?action=snapshot HTTP/1.1"]
    );
}

#[tokio::test]
async fn a_camera_that_does_not_answer_with_a_picture_is_not_reachable() {
    let limits = Limits {
        camera_answer: Duration::from_millis(200),
        ..Limits::default()
    };
    let bench = Bench::start(Arrival::Ready, limits).await;
    let elsewhere = PretendCamera::answering(Some("HTTP/1.1 200 OK\r\n\r\n")).await;
    let moved = Box::leak(
        format!(
            "HTTP/1.1 302 Found\r\nlocation: {}\r\n\r\n",
            elsewhere.url("/")
        )
        .into_boxed_str(),
    );

    for answer in [
        Some("HTTP/1.1 404 Not Found\r\n\r\n"),
        Some("SSH-2.0-OpenSSH 200\r\n"),
        Some(&*moved),
        None,
    ] {
        let camera = PretendCamera::answering(answer).await;

        let reply = tested(&bench, &camera.url("/snapshot")).await;

        assert_eq!(reply["snapshot_reachable"], false, "{answer:?}");
        assert_eq!(camera.request_lines().len(), 1, "{answer:?}");
    }

    let without = tested(&bench, "").await;

    assert_eq!(elsewhere.request_lines(), Vec::<String>::new());
    assert_eq!(without["snapshot_url"], "");
    assert_eq!(without["snapshot_reachable"], false);
}

#[tokio::test]
async fn a_relative_snapshot_is_not_looked_for_on_our_own_port() {
    let bench = Bench::start_configured(
        |config| config.server.port = 80,
        Arrival::Ready,
        Limits::default(),
    )
    .await;

    let reply = tested(&bench, "/webcam/?action=snapshot").await;

    assert_eq!(reply["snapshot_reachable"], false);
    assert_eq!(
        reply["snapshot_url"],
        "http://127.0.0.1:80/webcam/?action=snapshot"
    );
}

#[tokio::test]
async fn octoprint_clients_are_told_of_the_first_camera_that_is_on() {
    let bench = Bench::ready().await;

    let (_, none) = bench.get("/api/settings").await;

    added(
        &bench,
        json!({"name": "a", "stream_url": "/off", "enabled": false}),
    )
    .await;
    added(
        &bench,
        json!({
            "name": "b",
            "stream_url": "http://camera.lan/stream",
            "rotation": 90,
            "flip_horizontal": true,
        }),
    )
    .await;

    let (_, one) = bench.get("/api/settings").await;

    assert_eq!(
        none["webcam"],
        json!({
            "flipH": false,
            "flipV": false,
            "rotate90": false,
            "streamUrl": "/webcam/?action=stream",
            "webcamEnabled": false,
        })
    );
    assert_eq!(
        one["webcam"],
        json!({
            "flipH": false,
            "flipV": true,
            "rotate90": true,
            "streamUrl": "http://camera.lan/stream",
            "webcamEnabled": true,
        })
    );
}
