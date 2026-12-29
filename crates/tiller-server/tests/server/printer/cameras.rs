use std::{
    fs,
    os::unix::fs::{PermissionsExt as _, symlink},
    path::Path,
    time::Duration,
};

use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_camera::Priority;
use tiller_config::Config;
use tiller_machine::{Camera, Kernel, Machine, Moment, NoServiceManager};
use tiller_protocol::{
    KlippyState,
    calls::cameras::{
        CameraFormat, CameraSize, ControlKind, DeviceControl, FrameSize, InputFormat,
    },
};
use tiller_server::{Host, Limits};
use tiller_sim::Arrival;
use tiller_store::{Bounds, KeyPath, Namespace, Store};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::TcpStream,
    time::timeout,
};
use tokio_tungstenite::tungstenite::Message;

use crate::{
    ffmpeg::install_ffmpeg,
    printer::bench::{Bench, Client, PATIENCE},
};

const LIST: &str = "tiller.cameras.list";
const OPTIONS: &str = "tiller.cameras.options";
const ADD: &str = "tiller.cameras.add";
const SAVE: &str = "tiller.cameras.save";
const TRY: &str = "tiller.cameras.try";
const CHANGED: &str = "notify_tiller_cameras_changed";
const WEBCAMS: &str = "server.webcams.list";
const BY_ID: &str = "/dev/v4l/by-id/usb-HD_Webcam-video-index0";
const VIDEO_CAPTURE: u32 = 0x0420_0001;
const LISTS_A_MODULE: &str = "#!/bin/sh\n\
    echo '0 : imx708 [4608x2592 10-bit RGGB] (/base/axi/i2c@88000)'\n\
    echo \"    Modes: 'SRGGB10_CSI2P' : 1536x864 [120.13 fps - (768, 432)/3072x1728 crop]\"\n\
    echo '                             2304x1296 [56.03 fps - (0, 0)/4608x2592 crop]'\n";

struct WithACamera;

impl Kernel for WithACamera {
    fn camera(&self, device: &Path) -> Option<Camera> {
        device.ends_with("dev/video0").then(|| Camera {
            name: "HD Webcam".to_owned(),
            driver: "uvcvideo".to_owned(),
            bus: "usb-1".to_owned(),
            version: "7.0.0".to_owned(),
            capabilities: VIDEO_CAPTURE,
            modes: Vec::new(),
            formats: vec![CameraFormat {
                format: InputFormat::Mjpeg,
                description: "Motion-JPEG".to_owned(),
                sizes: vec![CameraSize {
                    size: FrameSize::new(1280, 720).unwrap(),
                    frame_rates: vec![30.0],
                }],
            }],
        })
    }

    fn camera_controls(&self, _device: &Path) -> Vec<DeviceControl> {
        vec![DeviceControl {
            key: "brightness".to_owned(),
            name: "Brightness".to_owned(),
            kind: ControlKind::Number,
            lowest: -64,
            highest: 64,
            step: 1,
            default: 0,
            value: 3,
            choices: Vec::new(),
            is_inactive: false,
        }]
    }
}

struct Computer {
    _root: TempDir,
    programs: TempDir,
}

impl Computer {
    fn build() -> (Self, Host) {
        let root = tempfile::tempdir().unwrap();
        let programs = tempfile::tempdir().unwrap();
        let link = root.path().join(BY_ID.trim_start_matches('/'));

        fs::create_dir_all(root.path().join("sys/class/video4linux/video0")).unwrap();
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        fs::write(root.path().join("dev/video0"), "").unwrap();
        fs::write(root.path().join("dev/nvidiactl"), "").unwrap();
        symlink("../../video0", link).unwrap();
        install_ffmpeg(programs.path());

        let start = Moment {
            unix: 0.0,
            since_start: Duration::ZERO,
        };
        let machine = Machine::new(
            root.path(),
            WithACamera,
            NoServiceManager,
            Vec::new(),
            start,
        );
        let computer = Self {
            _root: root,
            programs,
        };

        (
            computer,
            Host::new(machine).with_programs_at(Priority::Inherited),
        )
    }

    fn put(&self, name: &str, text: &str) {
        fs::write(self.programs.path().join(name), text).unwrap();
    }

    fn lists_a_module(&self) {
        let program = self.programs.path().join("rpicam-hello");

        fs::write(&program, LISTS_A_MODULE).unwrap();
        fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn limits() -> Limits {
    let mut limits = Limits::default();

    limits.cameras.settling = Duration::ZERO;
    limits.cameras.linger = Duration::from_millis(200);
    limits.tell_of_cameras_after = Duration::from_millis(5);
    limits.save_again_after = Duration::from_millis(50);
    limits
}

async fn start() -> (Computer, Bench) {
    start_with(|_| {}).await
}

async fn start_with(fill: impl FnOnce(&Store)) -> (Computer, Bench) {
    let (computer, host) = Computer::build();
    let folder = tempfile::tempdir().unwrap();
    let programs = computer.programs.path().to_owned();

    fill(&Store::open(&folder.path().join("data"), Bounds::default()).unwrap());

    let configure = |config: &mut Config| config.cameras.programs = Some(programs);
    let bench = Bench::start_in(folder, host, configure, Arrival::Ready, limits()).await;

    bench.reaches(KlippyState::Ready).await;

    (computer, bench)
}

async fn added(client: &mut Client, source: Value) -> Value {
    client.ask(ADD, json!({"source": source})).await.unwrap()["camera"].take()
}

async fn open(bench: &Bench, target: &str) -> TcpStream {
    let mut stream = TcpStream::connect(bench.address).await.unwrap();
    let request = format!("GET {target} HTTP/1.1\r\nhost: {}\r\n\r\n", bench.address);

    stream.write_all(request.as_bytes()).await.unwrap();
    stream
}

async fn read_until(stream: &mut TcpStream, holds: impl Fn(&str) -> bool) -> String {
    let mut read = Vec::new();

    timeout(PATIENCE, async {
        while !holds(&String::from_utf8_lossy(&read)) {
            assert_ne!(stream.read_buf(&mut read).await.unwrap(), 0, "it ended");
        }
    })
    .await
    .unwrap_or_else(|_| panic!("only this came: {}", String::from_utf8_lossy(&read)));

    String::from_utf8_lossy(&read).into_owned()
}

async fn until(client: &mut Client, holds: impl Fn(&Value) -> bool) -> Value {
    loop {
        let mut change = client.hears(CHANGED).await;

        let cameras = change[0]["cameras"].take();

        if holds(&cameras) {
            return cameras;
        }
    }
}

#[tokio::test]
async fn a_camera_found_is_put_on_with_nothing_but_its_device() {
    let (_computer, bench) = start().await;
    let mut client = bench.connect().await;

    let found = client.ask(LIST, json!({})).await.unwrap();

    assert_eq!(
        found,
        json!({
            "cameras": [],
            "found": [{"source": {"device": BY_ID}, "name": "HD Webcam", "used_by": null}],
            "ffmpeg": "7.1-pretend",
            "trouble": null,
        })
    );

    let camera = added(&mut client, json!({"device": "/dev/video0"})).await;
    let uid = camera["uid"].as_str().unwrap();
    let shown = client.hears("notify_webcams_changed").await;
    let at = bench.address;

    assert_eq!(camera["settings"]["source"], json!({"device": BY_ID}));
    assert_eq!(camera["settings"]["name"], "HD Webcam");
    assert_eq!(camera["best_shown_as"], "pictures");
    assert_eq!(camera["standing"]["phase"], "resting");
    assert_eq!(
        shown[0]["webcams"],
        json!([{
            "name": "HD Webcam",
            "location": "printer",
            "service": "mjpegstreamer",
            "enabled": true,
            "icon": "mdiWebcam",
            "target_fps": 15,
            "target_fps_idle": 15,
            "stream_url": format!("http://{at}/tiller/camera/{uid}?action=stream"),
            "snapshot_url": format!("http://{at}/tiller/camera/{uid}?action=snapshot"),
            "flip_horizontal": false,
            "flip_vertical": false,
            "rotation": 0,
            "aspect_ratio": "4:3",
            "extra_data": {},
            "source": "database",
            "uid": uid,
        }])
    );
    assert_eq!(
        client.ask(LIST, json!({})).await.unwrap()["found"][0]["used_by"],
        uid
    );

    let mut stream = open(&bench, camera["stream_url"].as_str().unwrap()).await;

    let shown = read_until(&mut stream, |read| read.matches("image/jpeg").count() > 3).await;

    assert!(shown.starts_with("HTTP/1.1 200"), "{shown}");
    assert!(shown.contains("multipart/x-mixed-replace;boundary=tiller"));
    assert!(shown.contains("Content-Type: image/jpeg\r\nContent-Length: 27\r\n\r\n"));
    assert!(shown.contains("\r\n--tiller\r\n"));

    let cameras = until(&mut client, |cameras| {
        cameras[0]["standing"]["phase"] == "live"
    })
    .await;

    assert_eq!(cameras[0]["standing"]["viewers"], 1);
    assert_eq!(cameras[0]["standing"]["running"]["pictures"], "untouched");

    drop(stream);
    until(&mut client, |cameras| {
        cameras[0]["standing"]["phase"] == "resting"
    })
    .await;
}

#[tokio::test]
async fn a_snapshot_and_the_usual_address_of_a_camera_work_without_nginx() {
    let (_computer, bench) = start().await;
    let mut client = bench.connect().await;
    let (status, refused) = bench.get("/webcam/?action=snapshot").await;

    assert_eq!(status, 404, "{refused}");

    let camera = added(&mut client, json!("test_picture")).await;

    for target in [
        camera["snapshot_url"].as_str().unwrap(),
        "/webcam/?action=snapshot",
        "/webcam?action=snapshot",
    ] {
        let mut answer = open(&bench, target).await;

        let head = read_until(&mut answer, |read| read.contains("\r\n\r\n")).await;

        assert!(head.starts_with("HTTP/1.1 200"), "{target} {head}");
        assert!(head.contains("content-type: image/jpeg"), "{head}");
        assert!(head.contains("content-length: 27"), "{head}");
    }

    let (status, refused) = bench
        .get(
            &camera["stream_url"]
                .as_str()
                .unwrap()
                .replace("stream", "move"),
        )
        .await;

    assert_eq!(status, 400, "{refused}");

    let tested = client
        .ask("server.webcams.test", json!({"uid": camera["uid"]}))
        .await
        .unwrap();

    assert_eq!(tested["snapshot_reachable"], true);
}

#[tokio::test]
async fn video_comes_over_a_websocket_a_head_first() {
    let (_computer, bench) = start().await;
    let mut client = bench.connect().await;

    let camera = added(&mut client, json!("test_picture")).await;

    let mut video = bench
        .connect_to(camera["video_url"].as_str().unwrap())
        .await
        .unwrap();

    assert_eq!(
        video.receive().await,
        json!({"begins": {"codec": "avc1.64001F"}})
    );

    let mut pieces = Vec::new();

    for _ in 0..3 {
        match video.next_frame().await {
            Some(Message::Binary(piece)) => pieces.push(piece),
            other => panic!("a piece of video was expected, not {other:?}"),
        }
    }

    assert_eq!(&pieces[0][4..8], b"ftyp");
    assert_eq!(&pieces[1][4..8], b"moof");
    assert_eq!(
        bench.connect_to("/tiller/camera/nobody/video").await.err(),
        Some(404)
    );
}

#[tokio::test]
async fn the_options_carry_a_whole_settings_page() {
    let (_computer, bench) = start().await;
    let mut client = bench.connect().await;

    let options = client
        .ask(OPTIONS, json!({"source": {"device": "/dev/video0"}}))
        .await
        .unwrap();
    let encoder = |name: &str| {
        options["encoders"]
            .as_array()
            .unwrap()
            .iter()
            .find(|offer| offer["encoder"] == name)
            .unwrap()
            .clone()
    };

    assert_eq!(options["formats"][0]["format"], "mjpeg");
    assert_eq!(
        options["formats"][0]["sizes"][0],
        json!({"size": {"width": 1280, "height": 720}, "frame_rates": [30.0]})
    );
    assert_eq!(options["controls"][0]["key"], "brightness");
    assert_eq!(options["automatic_encoder"], "x264");
    assert_eq!(encoder("x264")["works"], true);
    assert_eq!(
        encoder("nvenc")["why_not"],
        "Cannot open what h264_nvenc needs"
    );
    assert_eq!(
        encoder("vaapi")["why_not"],
        "this ffmpeg was built without it"
    );
    assert_eq!(options["ranges"]["frame_rate"]["highest"], 120);
    assert_eq!(options["defaults"]["name"], "HD Webcam");
    assert_eq!(options["trouble"], json!(null));

    timeout(PATIENCE, async {
        let kept = json!({"namespace": "tiller", "key": "encoders"});

        while client
            .ask("server.database.get_item", kept.clone())
            .await
            .is_err()
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn settings_on_trial_end_with_whoever_tried_them() {
    let (_computer, bench) = start().await;
    let mut client = bench.connect().await;
    let mut other = bench.connect().await;
    let mut camera = added(&mut client, json!("test_picture")).await;

    let mut settings = camera["settings"].take();

    settings["frame_rate"] = json!(5);

    let tried = other
        .ask(TRY, json!({"uid": camera["uid"], "settings": settings}))
        .await
        .unwrap();

    assert_eq!(tried["camera"]["standing"]["is_on_trial"], true);
    assert_eq!(tried["camera"]["settings"]["frame_rate"], 15);

    settings["name"] = json!("Second");

    let new = other.ask(TRY, json!({"settings": settings})).await.unwrap();

    assert_eq!(new["camera"]["is_saved"], false);

    until(&mut client, |cameras| {
        cameras.as_array().unwrap().len() == 2 && cameras[0]["standing"]["is_on_trial"] == false
    })
    .await;

    assert_eq!(
        client.ask(WEBCAMS, json!({})).await.unwrap()["webcams"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let stream = new["camera"]["snapshot_url"].as_str().unwrap();
    let mut answer = open(&bench, stream).await;

    read_until(&mut answer, |read| read.starts_with("HTTP/1.1 200")).await;

    other.leave().await;
    until(&mut client, |cameras| {
        cameras.as_array().unwrap().len() == 1
    })
    .await;

    assert_eq!(bench.get(stream).await.0, 404);
}

#[tokio::test]
async fn what_was_tried_is_kept_when_it_is_saved() {
    let (_computer, bench) = start().await;
    let mut client = bench.connect().await;

    let tried = client
        .ask(
            TRY,
            json!({"settings": {"name": "Bed", "source": "test_picture"}}),
        )
        .await
        .unwrap();
    let saved = client
        .ask(
            SAVE,
            json!({
                "uid": tried["camera"]["uid"],
                "settings": {"name": "Bed", "source": "test_picture", "frame_rate": 10},
            }),
        )
        .await
        .unwrap();

    assert_eq!(saved["camera"]["uid"], tried["camera"]["uid"]);
    assert_eq!(saved["camera"]["is_saved"], true);
    assert_eq!(saved["camera"]["standing"]["is_on_trial"], false);
    assert_eq!(saved["camera"]["settings"]["frame_rate"], 10);
}

#[tokio::test]
async fn a_password_is_kept_and_never_told() {
    let (_computer, bench) = start().await;
    let mut client = bench.connect().await;

    let mut camera = added(
        &mut client,
        json!({"network": {"address": "rtsp://viewer:hunter2@camera.lan/live"}}),
    )
    .await;

    assert_eq!(
        camera["settings"]["source"],
        json!({"network": {
            "address": "rtsp://camera.lan/live",
            "user": "viewer",
            "has_password": true,
        }})
    );

    let mut settings = camera["settings"].take();

    settings["name"] = json!("Door");
    client
        .ask(SAVE, json!({"uid": camera["uid"], "settings": settings}))
        .await
        .unwrap();

    for told in [
        client.ask(LIST, json!({})).await.unwrap(),
        client.ask(WEBCAMS, json!({})).await.unwrap(),
        client
            .ask(OPTIONS, json!({"uid": camera["uid"]}))
            .await
            .unwrap(),
        client.ask("server.database.list", json!({})).await.unwrap(),
        client.ask("server.config", json!({})).await.unwrap(),
    ] {
        assert!(!told.to_string().contains("hunter2"), "{told}");
    }

    assert_eq!(
        client
            .ask("server.database.get_item", json!({"namespace": "cameras"}))
            .await,
        Err((
            403,
            "Read/Write access to namespace 'cameras' is forbidden".to_owned()
        ))
    );
}

#[tokio::test]
async fn a_raspberry_pi_camera_is_offered_the_usual_sizes_beside_its_modes() {
    let (computer, bench) = start().await;

    computer.lists_a_module();

    let mut client = bench.connect().await;
    let source = json!({"raspberry_pi": 0});

    let options = client
        .ask(OPTIONS, json!({"source": source}))
        .await
        .unwrap();

    let offered = |width: u32, height: u32, frame_rate: f32| json!({"size": {"width": width, "height": height}, "frame_rates": [frame_rate]});

    assert_eq!(
        options["formats"],
        json!([{
            "format": "yuv420",
            "description": "YUV 4:2:0",
            "sizes": [
                offered(640, 480, 120.13),
                offered(854, 480, 120.13),
                offered(1280, 720, 120.13),
                offered(1536, 864, 120.13),
                offered(1920, 1080, 56.03),
                offered(2304, 1296, 56.03)
            ]
        }])
    );
    assert_eq!(options["controls"], json!([]));
    assert_eq!(options["defaults"]["name"], "Raspberry Pi camera");

    let settings = json!({
        "name": "Bed",
        "source": source,
        "size": {"width": 1920, "height": 1080},
        "frame_rate": 90
    });
    let saved = client
        .ask(SAVE, json!({"settings": settings}))
        .await
        .unwrap();

    assert_eq!(saved["camera"]["settings"]["frame_rate"], 90);
}

#[tokio::test]
async fn an_address_or_device_that_is_no_camera_is_refused() {
    let (_computer, bench) = start().await;
    let mut client = bench.connect().await;

    for source in [
        json!({"device": "/dev/sda"}),
        json!({"device": "/etc/passwd"}),
        json!({"device": "/dev/../etc/passwd"}),
        json!({"device": "-i"}),
        json!({"raspberry_pi": 0}),
        json!({"network": {"address": "file:///etc/passwd"}}),
        json!({"network": {"address": "concat:/etc/passwd|/etc/shadow"}}),
        json!({"network": {"address": "tcp://camera.lan/"}}),
        json!({"network": {"address": "http://camera.lan/ -f null"}}),
        json!({"lavfi": "movie=/etc/passwd"}),
    ] {
        for (method, asked) in [
            (ADD, json!({"source": source})),
            (TRY, json!({"settings": {"name": "x", "source": source}})),
            (SAVE, json!({"settings": {"name": "x", "source": source}})),
        ] {
            let refused = client.ask(method, asked).await.unwrap_err();

            assert_eq!(refused.0, 400, "{method} {source} {refused:?}");
        }
    }

    added(&mut client, json!({"device": BY_ID})).await;

    assert_eq!(
        client
            .ask(ADD, json!({"source": {"device": "/dev/video0"}}))
            .await,
        Err((
            400,
            "the camera is used by \"HD Webcam\" already".to_owned()
        ))
    );
    assert_eq!(
        client
            .ask(
                SAVE,
                json!({"settings": {"name": "HD Webcam", "source": "test_picture"}})
            )
            .await,
        Err((
            400,
            "a camera named \"HD Webcam\" is there already".to_owned()
        ))
    );
}

#[tokio::test]
async fn mainsail_changes_what_it_shows_of_our_camera_but_not_its_address() {
    let (_computer, bench) = start().await;
    let mut client = bench.connect().await;

    let camera = added(&mut client, json!("test_picture")).await;

    let mut webcam = client.ask(WEBCAMS, json!({})).await.unwrap()["webcams"][0].take();

    webcam["name"] = json!("Bed");
    webcam["rotation"] = json!(180);
    webcam["flip_horizontal"] = json!(true);
    webcam["target_fps"] = json!(10);
    webcam["icon"] = json!("mdiPrinter3d");
    webcam["extra_data"] = json!({"hideFps": true});

    assert!(
        webcam["stream_url"]
            .as_str()
            .unwrap()
            .starts_with("http://127.0.0.1:")
    );

    let edited = client
        .ask("server.webcams.post_item", webcam.clone())
        .await
        .unwrap();
    let settings = &client.ask(LIST, json!({})).await.unwrap()["cameras"][0]["settings"];

    assert_eq!(edited["webcam"]["extra_data"], json!({"hideFps": true}));
    assert_eq!(edited["webcam"]["icon"], "mdiPrinter3d");
    assert_eq!(settings["name"], "Bed");
    assert_eq!(settings["rotation"], 180);
    assert_eq!(settings["flip_horizontal"], true);
    assert_eq!(settings["flip_vertical"], false);
    assert_eq!(settings["frame_rate"], 10);

    webcam["stream_url"] = json!("http://elsewhere.lan/");

    assert_eq!(
        client
            .ask("server.webcams.post_item", webcam)
            .await
            .unwrap_err()
            .0,
        400
    );

    client
        .ask("server.webcams.delete_item", json!({"uid": camera["uid"]}))
        .await
        .unwrap();

    assert_eq!(
        client.ask(LIST, json!({})).await.unwrap()["cameras"],
        json!([])
    );
}

#[tokio::test]
async fn cura_is_told_where_our_camera_is_with_a_whole_address() {
    let (_computer, bench) = start().await;
    let mut client = bench.connect().await;

    let camera = added(&mut client, json!("test_picture")).await;
    let (_, settings) = bench.get("/api/settings").await;
    let told = settings["webcam"]["streamUrl"].as_str().unwrap();

    assert!(told.starts_with("http://"));
    assert!(told.ends_with(camera["stream_url"].as_str().unwrap()));
}

#[tokio::test]
async fn cameras_kept_before_the_start_are_there_and_follow_a_restore() {
    let kept = json!({
        "settings": {"name": "Bed", "source": "test_picture", "frame_rate": 10},
    });
    let (_computer, bench) = start_with(|store| {
        store
            .insert(
                &Namespace::parse("cameras").unwrap(),
                &KeyPath::listed(vec!["bed".to_owned()]).unwrap(),
                &kept,
            )
            .unwrap();
    })
    .await;
    let mut client = bench.connect().await;

    let backup = client
        .ask(
            "server.database.post_backup",
            json!({"filename": "with_bed"}),
        )
        .await;
    let (status, deleted) = bench.delete("/tiller/cameras/item?uid=bed").await;

    assert!(backup.is_ok(), "{backup:?}");
    assert_eq!(status, 200, "{deleted}");
    assert_eq!(deleted["result"]["camera"]["settings"]["frame_rate"], 10);
    assert_eq!(bench.get("/tiller/camera/bed?action=snapshot").await.0, 404);

    client
        .ask("server.database.restore", json!({"filename": "with_bed"}))
        .await
        .unwrap();

    let mut answer = open(&bench, "/tiller/camera/bed?action=snapshot").await;

    read_until(&mut answer, |read| read.starts_with("HTTP/1.1 200")).await;
}

#[tokio::test]
async fn a_program_that_fails_is_told_in_its_own_words() {
    let (computer, bench) = start().await;
    let mut client = bench.connect().await;

    let camera = added(&mut client, json!("test_picture")).await;

    computer.put("crash", "[in#0 @ 0x5] The lens fell off\n");

    let (status, refused) = bench.get(camera["snapshot_url"].as_str().unwrap()).await;

    assert_eq!(status, 503);
    assert_eq!(refused["error"]["message"], "The lens fell off");
}

#[tokio::test]
async fn deleting_a_camera_on_trial_ends_the_trial_and_refuses_saving_it_again() {
    let (_computer, bench) = start().await;
    let mut client = bench.connect().await;

    let mut camera = added(&mut client, json!("test_picture")).await;

    let uid = camera["uid"].as_str().unwrap().to_owned();
    let mut settings = camera["settings"].take();

    settings["name"] = json!("Nozzle");

    client
        .ask(TRY, json!({"uid": uid, "settings": settings}))
        .await
        .unwrap();
    client
        .ask("tiller.cameras.delete", json!({"uid": uid}))
        .await
        .unwrap();

    assert_eq!(
        client.ask(LIST, json!({})).await.unwrap()["cameras"],
        json!([])
    );

    let saved = client
        .ask(SAVE, json!({"uid": uid, "settings": settings}))
        .await;
    let tried = client
        .ask(TRY, json!({"uid": uid, "settings": settings}))
        .await;

    assert_eq!(saved.unwrap_err().0, -32601);
    assert_eq!(tried.unwrap_err().0, -32601);
    assert_eq!(
        client.ask(LIST, json!({})).await.unwrap()["cameras"],
        json!([])
    );
}
