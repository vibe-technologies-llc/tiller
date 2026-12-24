use std::{collections::BTreeMap, time::Duration};

use serde_json::{Value, json};
use tiller_client::{
    Action, CallError, CameraChange, CameraDeed, CameraFeed, CameraKnob, CameraPlace, CameraReason,
    CameraSetting, CameraSetup, CamerasBlank, DashboardCard, NetworkCameraForm, OfferedCamera,
    Onlooker, Phase, Reason, Session, SessionError, SessionOptions, ShownCamera, ShownDashboard,
    Tone, Topic, WebRtcTrouble,
};
use tiller_protocol::{
    Request,
    calls::{
        cameras::{
            CameraName, CameraRanges, CameraSettings, CameraSource, snapshot_path, stream_path,
            video_path,
        },
        server::ClientKind,
        webcams::{Rotation, Signalling},
    },
};

const NOW: Duration = Duration::from_hours(499_475);
const NOTHING_ASKED: [Value; 0] = [];
const LIST: &str = "tiller.cameras.list";
const OPTIONS: &str = "tiller.cameras.options";
const ADD: &str = "tiller.cameras.add";
const TRY: &str = "tiller.cameras.try";
const SAVE: &str = "tiller.cameras.save";
const DELETE: &str = "tiller.cameras.delete";
const END_TRIAL: &str = "tiller.cameras.end_trial";
const WEBCAMS: &str = "server.webcams.list";

struct Bench {
    session: Session,
    components: Vec<&'static str>,
    cameras: Vec<Value>,
    others: Vec<Value>,
    found: Value,
    trouble: Option<&'static str>,
    options: Value,
    paths: Value,
    refusals: BTreeMap<&'static str, &'static str>,
    asked: Vec<(String, Value)>,
}

fn camera(uid: &str, source: &Value) -> Value {
    json!({
        "uid": uid, "is_saved": true,
        "settings": {"name": uid, "source": source},
        "standing": {
            "phase": "resting", "trouble": null, "viewers": 0, "is_on_trial": false, "running": null
        },
        "best_shown_as": "video",
        "stream_url": stream_path(uid), "snapshot_url": snapshot_path(uid), "video_url": video_path(uid)
    })
}

fn test_picture() -> Value {
    json!("test_picture")
}

fn usb() -> Value {
    json!({"device": "/dev/v4l/by-id/usb-HD_Webcam-video-index0"})
}

fn webcam(uid: &str, service: &str, stream: &str, snapshot: &str) -> Value {
    json!({
        "name": uid, "location": "printer", "service": service, "enabled": true,
        "icon": "mdiWebcam", "target_fps": 15, "target_fps_idle": 5, "stream_url": stream,
        "snapshot_url": snapshot, "flip_horizontal": false, "flip_vertical": true, "rotation": 90,
        "aspect_ratio": "4:3", "extra_data": {}, "source": "database", "uid": uid
    })
}

fn encoder(name: &str, why_not: Option<&str>) -> Value {
    json!({
        "encoder": name, "works": why_not.is_none(), "why_not": why_not, "devices": [],
        "rates": ["bitrate"], "presets": ["fastest", "best"], "profiles": [], "has_threads": false
    })
}

fn options() -> Value {
    json!({
        "formats": [{
            "format": "mjpeg", "description": "Motion-JPEG", "sizes": [
                {"size": {"width": 1280, "height": 720}, "frame_rates": [30.0, 10.0]},
                {"size": {"width": 1920, "height": 1080}, "frame_rates": [7.5]}
            ]
        }],
        "controls": [
            {
                "key": "focus_absolute", "name": "Focus, Absolute", "kind": "number", "lowest": 0,
                "highest": 250, "step": 5, "default": 0, "value": 40, "choices": [],
                "is_inactive": true
            },
            {
                "key": "auto_exposure", "name": "Auto Exposure", "kind": "choice", "lowest": 0,
                "highest": 3, "step": 1, "default": 3, "value": 3, "is_inactive": false,
                "choices": [{"value": 1, "name": "Manual"}, {"value": 3, "name": "Automatic"}]
            }
        ],
        "encoders": [
            encoder("vaapi", Some("no graphics chip was found")),
            encoder("x264", None)
        ],
        "automatic_encoder": "x264",
        "ranges": CameraRanges::default(),
        "defaults": {"name": "Camera", "source": usb()},
        "trouble": null
    })
}

fn onlooker() -> Onlooker {
    Onlooker {
        host: "printer.local".to_owned(),
        plays_video: true,
        ..Onlooker::default()
    }
}

impl Bench {
    fn new() -> Self {
        Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            components: vec!["file_manager", "webcam", "tiller"],
            cameras: Vec::new(),
            others: Vec::new(),
            found: json!([]),
            trouble: None,
            options: options(),
            paths: json!({}),
            refusals: BTreeMap::new(),
            asked: Vec::new(),
        }
    }

    fn stock(mut self) -> Self {
        self.components.retain(|component| *component != "tiller");
        self
    }

    fn with(mut self, uid: &str, source: &Value) -> Self {
        self.cameras.push(camera(uid, source));
        self
    }

    fn beside(mut self, webcam: Value) -> Self {
        self.others.push(webcam);
        self
    }

    fn open(mut self) -> Self {
        self.connect();
        self
    }

    fn setting_up(mut self, uid: &str) -> Self {
        self.session.set_up_a_camera(uid);
        self.converse();
        self.asked.clear();
        self
    }

    fn connect(&mut self) {
        self.session.opened(NOW);
        self.session.read_cameras();
        self.converse();

        assert_eq!(self.session.phase(), Phase::Live);

        self.session.take_changes();
        self.asked.clear();
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            self.answer(&frame);
        }
    }

    fn answer(&mut self, frame: &str) {
        let request: Request = serde_json::from_str(frame).unwrap();
        let params = serde_json::to_value(&request).unwrap()["params"].clone();

        let mut answer = match self.refusals.get(request.method.as_str()) {
            Some(words) => json!({"error": {"code": 400, "message": words}}),
            None => match self.result(&request.method, &params) {
                Some(result) => json!({"result": result}),
                None => json!({"error": {"code": -32601, "message": "Method not found"}}),
            },
        };

        answer["jsonrpc"] = json!("2.0");
        answer["id"] = serde_json::to_value(&request.id).unwrap();

        self.asked.push((request.method, params));
        self.session.received(NOW, &answer.to_string()).unwrap();
    }

    fn result(&mut self, method: &str, params: &Value) -> Option<Value> {
        let is_ours = self.components.contains(&"tiller");

        Some(match method {
            "server.info" => json!({
                "klippy_connected": true, "klippy_state": "ready",
                "moonraker_version": "v0.9.3", "components": self.components
            }),
            "printer.info" => json!({"state": "ready", "state_message": ""}),
            "printer.objects.list" => json!({"objects": ["print_stats"]}),
            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "print_stats": {"state": "standby", "filename": ""}
            }}),
            "server.gcode_store" => json!({"gcode_store": []}),
            "server.temperature_store" => json!({}),
            "server.config" => json!({
                "config": {"cameras": {"paths": self.paths}}, "orig": {}, "files": []
            }),

            WEBCAMS => json!({"webcams": self.webcams()}),

            LIST if is_ours => json!({
                "cameras": self.cameras, "found": self.found,
                "ffmpeg": self.trouble.is_none().then_some("7.1"), "trouble": self.trouble
            }),

            OPTIONS if is_ours => self.options.clone(),

            ADD if is_ours => {
                let added = camera("added", &params["source"]);

                self.cameras.push(added.clone());
                json!({"camera": added})
            }

            TRY if is_ours => {
                let mut tried = self.called(params);

                tried["standing"]["is_on_trial"] = json!(true);
                json!({"camera": tried})
            }

            SAVE if is_ours => {
                let mut saved = self.called(params);

                saved["settings"] = params["settings"].clone();
                self.cameras
                    .iter_mut()
                    .filter(|camera| camera["uid"] == params["uid"])
                    .for_each(|camera| *camera = saved.clone());

                json!({"camera": saved})
            }

            DELETE if is_ours => {
                let removed = self.called(params);

                self.cameras.retain(|camera| camera["uid"] != params["uid"]);
                json!({"camera": removed})
            }

            END_TRIAL if is_ours => json!("ok"),
            _ => return None,
        })
    }

    fn called(&self, params: &Value) -> Value {
        self.cameras
            .iter()
            .find(|camera| camera["uid"] == params["uid"])
            .unwrap()
            .clone()
    }

    fn webcams(&self) -> Vec<Value> {
        let ours = self.cameras.iter().map(|camera| {
            let uid = camera["uid"].as_str().unwrap();

            webcam(uid, "mjpegstreamer", &stream_path(uid), &snapshot_path(uid))
        });

        self.others.iter().cloned().chain(ours).collect()
    }

    fn hear(&mut self, method: &str, params: &Value) {
        let told = json!({"jsonrpc": "2.0", "method": method, "params": params});

        self.session.received(NOW, &told.to_string()).unwrap();
    }

    fn asked_for(&mut self, method: &str) -> Vec<Value> {
        self.converse();

        self.asked
            .iter()
            .filter(|(asked, _)| asked == method)
            .map(|(_, params)| params.clone())
            .collect()
    }

    fn press(&mut self, action: &Action) -> Result<(), SessionError> {
        self.session.press(NOW, action, None).map(|_| ())
    }

    fn reason(&self, action: &Action) -> Option<Reason> {
        self.session.offer(action).reason().cloned()
    }

    fn shown(&self) -> Vec<ShownCamera> {
        ShownCamera::all(&self.session, &onlooker())
    }

    fn only(&self) -> ShownCamera {
        let mut shown = self.shown();

        assert_eq!(shown.len(), 1);
        shown.remove(0)
    }

    fn names(&self) -> Vec<String> {
        self.shown().into_iter().map(|camera| camera.name).collect()
    }

    fn setup(&self) -> CameraSetup {
        CameraSetup::of(&self.session).unwrap()
    }

    fn setting(&self, key: &str) -> CameraSetting {
        let setup = self.setup();

        setup
            .first
            .into_iter()
            .chain(setup.folds.into_iter().flat_map(|fold| fold.settings))
            .find(|setting| setting.key == key)
            .unwrap_or_else(|| panic!("{key} is not shown"))
    }

    fn turn(&mut self, key: &str, is_on: bool) {
        let action = self.setting(key).turned(is_on).unwrap();

        self.press(&action).unwrap();
    }

    fn put_at(&mut self, key: &str, value: f64) {
        let action = self.setting(key).at(value).unwrap();

        self.press(&action).unwrap();
    }
}

fn value_of(setting: &CameraSetting) -> f64 {
    match setting.knob {
        CameraKnob::Number { value, .. } | CameraKnob::Slider { value, .. } => value,
        _ => panic!("{} is no number", setting.key),
    }
}

fn settings(params: &Value) -> CameraSettings {
    serde_json::from_value(params["settings"].clone()).unwrap()
}

#[test]
fn a_camera_that_is_plugged_in_is_put_on_with_one_press_and_then_no_longer_offered() {
    let mut bench = Bench::new();

    bench.found = json!([{"source": usb(), "name": "HD Webcam", "used_by": null}]);
    bench = bench.open();

    let blank = CamerasBlank::of(&bench.session).unwrap();
    let offered = OfferedCamera::all(&bench.session);

    assert_eq!(blank.title, "No camera is on yet");
    assert_eq!(blank.words, "One is plugged in already. Put it on below.");
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].name, "HD Webcam");

    bench.press(&offered[0].action).unwrap();

    assert_eq!(bench.asked_for(ADD), [json!({"source": usb()})]);
    assert_eq!(bench.names(), ["added"]);
    assert_eq!(CamerasBlank::of(&bench.session), None);
    assert_eq!(OfferedCamera::all(&bench.session), []);
    assert_eq!(
        bench.reason(&offered[0].action),
        Some(CameraReason::OnAlready.into())
    );
}

#[test]
fn without_its_program_no_camera_is_put_on_and_the_page_says_what_is_missing() {
    let mut bench = Bench::new();

    bench.trouble = Some("ffmpeg is not installed");
    bench = bench.open();

    let test_picture = OfferedCamera::test_picture();

    assert_eq!(
        OfferedCamera::missing_program(&bench.session).as_deref(),
        Some("Ffmpeg is not installed.")
    );
    assert_eq!(
        bench.reason(&test_picture.action),
        Some(CameraReason::NoProgram.into())
    );
    assert!(bench.press(&test_picture.action).is_err());
    assert_eq!(bench.asked_for(ADD), NOTHING_ASKED);
}

#[test]
fn looking_at_the_list_starts_nothing_of_a_camera() {
    let mut bench = Bench::new().with("nozzle", &usb());

    bench.session.opened(NOW);
    bench.session.read_cameras();
    bench.converse();

    assert_eq!(bench.asked_for(LIST), [json!({})]);
    assert_eq!(bench.asked_for(OPTIONS), NOTHING_ASKED);
    assert_eq!(bench.asked_for(TRY), NOTHING_ASKED);
}

#[test]
fn ours_and_those_of_others_stand_in_the_order_of_the_server_without_what_is_off_there() {
    let mut off = webcam("off", "mjpegstreamer", "http://a.lan/off", "");

    off["enabled"] = json!(false);

    let bench = Bench::new()
        .with("nozzle", &test_picture())
        .beside(webcam("door", "mjpegstreamer", "http://a.lan/door", ""))
        .beside(off)
        .open();

    let shown = bench.shown();

    assert_eq!(bench.names(), ["door", "nozzle"]);
    assert_eq!([shown[0].is_ours, shown[1].is_ours], [false, true]);
    assert_eq!(shown[0].shape, (4, 3));
    assert_eq!(shown[0].turn.rotation, Rotation::Clockwise);
    assert!(shown[0].turn.is_mirrored_down);
}

#[test]
fn one_of_ours_is_shown_as_video_and_as_pictures_where_video_does_not_play() {
    let bench = Bench::new().with("nozzle", &test_picture()).open();

    let without_video = Onlooker {
        plays_video: false,
        ..onlooker()
    };
    let mut gave_up = onlooker();

    gave_up.give_up_the_video_of("nozzle", Some("No encoder works.".to_owned()));

    let pictures = CameraFeed::Pictures {
        stream: CameraPlace::AtTheServer(stream_path("nozzle")),
        still: Some(CameraPlace::AtTheServer(snapshot_path("nozzle"))),
    };

    assert_eq!(
        bench.only().feed,
        CameraFeed::Video {
            path: video_path("nozzle")
        }
    );

    let without = ShownCamera::first(&bench.session, &without_video).unwrap();
    let given_up = ShownCamera::first(&bench.session, &gave_up).unwrap();

    assert_eq!([&without.feed, &given_up.feed], [&pictures, &pictures]);
    assert_eq!(without.trouble, None);
    assert_eq!(
        given_up.trouble.as_deref(),
        Some("Shown as pictures. No encoder works.")
    );

    gave_up.try_the_video_again("nozzle");

    assert_eq!(ShownCamera::all(&bench.session, &gave_up), [bench.only()]);
}

#[test]
fn a_camera_that_runs_with_trouble_has_no_video_and_one_that_does_not_run_may_have_it_again() {
    let mut bench = Bench::new().with("nozzle", &test_picture()).open();

    let mut stands = |phase: &str| {
        let mut now = camera("nozzle", &test_picture());

        now["standing"]["phase"] = json!(phase);
        now["standing"]["trouble"] = json!("no encoder works");
        bench.hear(
            "notify_tiller_cameras_changed",
            &json!([{"cameras": [now]}]),
        );

        bench.only().is_without_video
    };

    assert!(stands("live"));
    assert!(!stands("trying_again"));
}

#[test]
fn a_camera_says_how_it_stands_in_words() {
    let mut bench = Bench::new().with("nozzle", &test_picture()).open();

    assert_eq!(bench.only().state, "Rests until somebody looks");

    let mut live = camera("nozzle", &test_picture());

    live["standing"]["phase"] = json!("live");
    live["standing"]["running"] = json!({
        "format": null, "size": {"width": 1280, "height": 720}, "frame_rate": 15.0, "pictures": "made",
        "video": null, "encoder": null, "encoder_device": null
    });
    bench.hear(
        "notify_tiller_cameras_changed",
        &json!([{"cameras": [live]}]),
    );

    assert!(bench.session.take_changes().is_about(Topic::Cameras));
    assert_eq!(bench.only().state, "Live, 1280 × 720, 15 a second");
    assert_eq!(bench.only().tone, Tone::Good);
    assert_eq!(bench.only().shape, (1280, 720));

    live["standing"]["phase"] = json!("trying_again");
    live["standing"]["trouble"] = json!("the camera is not plugged in");
    bench.hear(
        "notify_tiller_cameras_changed",
        &json!([{"cameras": [live]}]),
    );

    assert_eq!(bench.only().state, "Trying again");
    assert_eq!(
        bench.only().trouble.as_deref(),
        Some("The camera is not plugged in.")
    );

    bench.session.closed();

    assert!(bench.session.take_changes().is_about(Topic::Cameras));
    assert_eq!(bench.only().state, "Not known without a connection");
    assert_eq!(bench.only().trouble, None);

    bench.connect();

    assert_eq!(bench.only().state, "Rests until somebody looks");
}

#[test]
fn a_camera_of_another_streamer_is_shown_as_the_app_can_or_told_in_words_with_a_link() {
    let still = "http://a.lan/still";
    let stream = "http://a.lan/stream";
    let feed = |service: &str, snapshot: &str, onlooker: &Onlooker| {
        let bench = Bench::new()
            .stock()
            .beside(webcam("door", service, stream, snapshot))
            .open();

        ShownCamera::all(&bench.session, onlooker).remove(0).feed
    };
    let elsewhere = |address: &str| CameraPlace::Elsewhere(address.to_owned());
    let unseen = |words: &str| CameraFeed::Unseen {
        words: words.to_owned(),
        link: Some(stream.to_owned()),
    };
    let plays_playlists = Onlooker {
        plays_playlists: true,
        ..onlooker()
    };
    let plays_addresses = Onlooker {
        plays_addresses: true,
        ..onlooker()
    };
    let protected = Onlooker {
        is_protected: true,
        ..onlooker()
    };

    assert_eq!(
        feed("mjpegstreamer", still, &onlooker()),
        CameraFeed::Pictures {
            stream: elsewhere(stream),
            still: Some(elsewhere(still))
        }
    );
    assert_eq!(
        feed("mjpegstreamer-adaptive", still, &onlooker()),
        CameraFeed::Stills {
            still: elsewhere(still),
            every: Duration::from_millis(200)
        }
    );
    assert_eq!(
        feed("hlsstream", "", &plays_playlists),
        CameraFeed::Played {
            address: elsewhere(stream)
        }
    );
    assert_eq!(
        feed("hlsstream", "", &onlooker()),
        unseen("Its kind of video (HLS) cannot be played here.")
    );
    assert_eq!(
        feed("ipstream", still, &plays_addresses),
        CameraFeed::Played {
            address: elsewhere(stream)
        }
    );
    assert_eq!(
        feed("ipstream", still, &onlooker()),
        CameraFeed::Stills {
            still: elsewhere(still),
            every: Duration::from_secs(1)
        }
    );
    assert_eq!(
        feed("ipstream", "", &onlooker()),
        unseen("Its kind of video cannot be played here.")
    );
    assert_eq!(
        feed("webrtc-mediamtx", "", &onlooker()),
        unseen("It speaks WebRTC only, which cannot be shown here.")
    );
    assert_eq!(
        feed("webrtc-mediamtx", still, &onlooker()),
        CameraFeed::Stills {
            still: elsewhere(still),
            every: Duration::from_secs(1)
        }
    );
    assert!(matches!(
        feed("mjpegstreamer", still, &protected),
        CameraFeed::Unseen { words, link: Some(link) }
            if words.contains("protected by https") && link == stream
    ));
}

#[test]
fn a_camera_that_speaks_webrtc_is_seen_through_it_until_it_is_given_up() {
    let still = "http://a.lan/still";
    let shown = |service: &str, snapshot: &str, onlooker: &Onlooker| {
        let bench = Bench::new()
            .stock()
            .beside(webcam("door", service, "http://a.lan/bed", snapshot))
            .open();

        ShownCamera::all(&bench.session, onlooker).remove(0)
    };
    let stills = CameraFeed::Stills {
        still: CameraPlace::Elsewhere(still.to_owned()),
        every: Duration::from_secs(1),
    };
    let unseen = |words: &str| CameraFeed::Unseen {
        words: words.to_owned(),
        link: Some("http://a.lan/bed".to_owned()),
    };

    let mut watching = Onlooker {
        plays_webrtc: true,
        ..onlooker()
    };

    for (service, signalling, address) in [
        (
            "webrtc-camerastreamer",
            Signalling::CameraStreamer,
            "http://a.lan/bed",
        ),
        (
            "webrtc-go2rtc",
            Signalling::Go2Rtc,
            "http://a.lan/api/webrtc",
        ),
        ("webrtc-mediamtx", Signalling::Whep, "http://a.lan/bed/whep"),
    ] {
        assert_eq!(
            shown(service, still, &watching).feed,
            CameraFeed::WebRtc {
                signalling,
                address: CameraPlace::Elsewhere(address.to_owned())
            }
        );
    }

    assert_eq!(shown("webrtc-janus", still, &watching).feed, stills);
    assert_eq!(
        shown("webrtc-janus", "", &watching).feed,
        unseen("Its kind of WebRTC is not known here.")
    );

    let why = WebRtcTrouble::NoWayThrough.to_string();

    watching.give_up_the_video_of("door", Some(why.clone()));

    let instead = shown("webrtc-mediamtx", still, &watching);

    assert_eq!(instead.feed, stills);
    assert_eq!(
        instead.trouble,
        Some(format!("Shown as single pictures. {why}"))
    );
    assert_eq!(shown("webrtc-mediamtx", "", &watching).feed, unseen(&why));

    let protected = Onlooker {
        is_protected: true,
        plays_webrtc: true,
        ..onlooker()
    };

    assert_eq!(
        shown("webrtc-mediamtx", "https://a.lan/still", &protected).feed,
        CameraFeed::Stills {
            still: CameraPlace::Elsewhere("https://a.lan/still".to_owned()),
            every: Duration::from_secs(1),
        }
    );
    assert!(matches!(
        shown("webrtc-mediamtx", still, &protected).feed,
        CameraFeed::Unseen { words, .. } if words.contains("protected by https")
    ));
}

#[test]
fn an_address_without_a_host_is_ours_only_below_a_path_that_is_passed_on() {
    let mut bench = Bench::new().beside(webcam(
        "door",
        "mjpegstreamer",
        "/webcam/?action=stream",
        "/webcam/?action=snapshot",
    ));

    let stream = |bench: &Bench| match bench.only().feed {
        CameraFeed::Pictures { stream, .. } => stream,
        other => panic!("{other:?}"),
    };

    bench = bench.open();

    assert_eq!(
        stream(&bench),
        CameraPlace::Elsewhere("http://printer.local/webcam/?action=stream".to_owned())
    );

    bench.paths = json!({"/webcam": "http://127.0.0.1:8080"});
    bench.session.look_at_the_cameras_again();
    bench.converse();

    assert_eq!(
        stream(&bench),
        CameraPlace::AtTheServer("/webcam/?action=stream".to_owned())
    );
}

#[test]
fn a_camera_on_a_named_path_is_not_called_before_the_paths_are_known() {
    let mut bench = Bench::new().beside(webcam(
        "door",
        "webrtc-mediamtx",
        "/streamer/door",
        "/streamer/still",
    ));

    let watching = Onlooker {
        plays_webrtc: true,
        ..onlooker()
    };

    bench.paths = json!({"/streamer": "http://127.0.0.1:8889"});
    bench.session.opened(NOW);
    bench.session.read_cameras();

    let mut feeds = Vec::new();

    while let Some(frame) = bench.session.next_frame() {
        bench.answer(&frame);
        feeds.extend(
            ShownCamera::all(&bench.session, &watching)
                .into_iter()
                .map(|camera| camera.feed),
        );
    }

    feeds.dedup();

    let waiting = CameraFeed::Unseen {
        words: "Getting the picture".to_owned(),
        link: None,
    };
    let seen = CameraFeed::WebRtc {
        signalling: Signalling::Whep,
        address: CameraPlace::AtTheServer("/streamer/door/whep".to_owned()),
    };

    assert_eq!(feeds, [waiting, seen]);
}

#[test]
fn a_stock_moonraker_shows_its_cameras_and_offers_none_to_put_on() {
    let mut bench = Bench::new()
        .stock()
        .beside(webcam("door", "mjpegstreamer", "http://a.lan/door", ""))
        .open();

    assert_eq!(bench.names(), ["door"]);
    assert!(!OfferedCamera::can_be_added(&bench.session));
    assert_eq!(
        bench.reason(&OfferedCamera::test_picture().action),
        Some(CameraReason::NoneOfItsOwn.into())
    );
    assert_eq!(bench.asked_for(LIST), NOTHING_ASKED);

    let empty = Bench::new().stock().open();
    let blank = CamerasBlank::of(&empty.session).unwrap();

    assert!(blank.words.contains("Mainsail or Fluidd"));
}

#[test]
fn a_list_that_could_not_be_read_is_told_and_read_again_with_a_press() {
    let mut bench = Bench::new().with("nozzle", &test_picture());

    bench.refusals.insert(LIST, "the store is busy");
    bench = bench.open();

    let blank = CamerasBlank::of(&bench.session).unwrap();

    assert!(blank.can_try_again);
    assert!(blank.words.contains("the store is busy"));

    bench.refusals.clear();
    bench.session.read_cameras_again();
    bench.converse();

    assert_eq!(bench.names(), ["nozzle"]);
}

#[test]
fn a_change_is_seen_at_once_tried_and_kept_only_when_somebody_says_so() {
    let mut bench = Bench::new()
        .with("nozzle", &test_picture())
        .open()
        .setting_up("nozzle");

    assert!(!bench.setup().is_changed);
    assert_eq!(
        bench.reason(&CameraSetup::keep()),
        Some(CameraReason::NothingChanged.into())
    );

    bench.turn("mirror_across", true);

    assert!(bench.setting("mirror_across").is_on());
    assert!(bench.only().turn.is_mirrored_across);
    assert!(bench.setup().is_changed);

    let tried = bench.asked_for(TRY);

    assert_eq!(tried.len(), 1);
    assert_eq!(tried[0]["uid"], json!("nozzle"));
    assert!(settings(&tried[0]).flip_horizontal);
    assert_eq!(bench.asked_for(SAVE), NOTHING_ASKED);

    bench.press(&CameraSetup::keep()).unwrap();

    let kept = bench.asked_for(SAVE);

    assert_eq!(kept.len(), 1);
    assert!(settings(&kept[0]).flip_horizontal);
    assert!(!bench.setup().is_changed);
    assert!(bench.setting("mirror_across").is_on());
    assert_eq!(bench.asked_for(END_TRIAL), NOTHING_ASKED);
}

#[test]
fn changes_made_while_one_is_tried_go_together_after_it() {
    let mut bench = Bench::new()
        .with("nozzle", &test_picture())
        .open()
        .setting_up("nozzle");

    for rate in [10.0, 20.0, 25.0] {
        bench.put_at("frame_rate", rate);
    }

    bench.put_at("picture_quality", 60.0);

    assert!((value_of(&bench.setting("frame_rate")) - 25.0).abs() < f64::EPSILON);

    let rates: Vec<_> = bench
        .asked_for(TRY)
        .iter()
        .map(settings)
        .map(|settings| (settings.frame_rate.get(), settings.picture_quality.get()))
        .collect();
    let usual = CameraSettings::new(CameraName::nearest("nozzle"), CameraSource::TestPicture);

    assert_eq!(rates, [(10, usual.picture_quality.get()), (25, 60)]);
}

#[test]
fn a_change_that_is_refused_springs_back_with_the_words_of_the_server() {
    let mut bench = Bench::new()
        .with("nozzle", &test_picture())
        .open()
        .setting_up("nozzle");

    bench.refusals.insert(TRY, "the camera is not plugged in");

    let action = bench.setting("mirror_down").turned(true).unwrap();
    let ticket = bench.session.press(NOW, &action, None).unwrap();

    bench.converse();

    assert!(matches!(
        ticket.outcome(),
        Some(Err(CallError::Refused(refusal))) if refusal.message == "the camera is not plugged in"
    ));
    assert!(!bench.setting("mirror_down").is_on());
    assert!(!bench.setup().is_changed);
}

#[test]
fn what_was_tried_is_taken_back_with_a_press_and_by_leaving() {
    let mut bench = Bench::new()
        .with("nozzle", &test_picture())
        .open()
        .setting_up("nozzle");

    bench.turn("mirror_across", true);
    bench.converse();
    bench.press(&CameraSetup::take_back()).unwrap();

    assert!(!bench.setting("mirror_across").is_on());
    assert_eq!(bench.asked_for(END_TRIAL).len(), 1);

    bench.turn("mirror_across", true);
    bench.converse();
    bench.session.leave_the_camera_settings();

    assert!(!bench.only().turn.is_mirrored_across);
    assert_eq!(bench.asked_for(END_TRIAL).len(), 2);
    assert_eq!(bench.asked_for(SAVE), NOTHING_ASKED);
    assert!(CameraSetup::of(&bench.session).is_none());
}

#[test]
fn a_link_that_drops_takes_the_changes_back_and_nothing_is_sent_again() {
    let mut bench = Bench::new()
        .with("nozzle", &test_picture())
        .open()
        .setting_up("nozzle");

    bench.turn("mirror_across", true);

    let action = bench.setting("mirror_down").turned(true).unwrap();
    let waiting = bench.session.press(NOW, &action, None).unwrap();

    bench.session.closed();

    assert!(matches!(waiting.outcome(), Some(Err(CallError::Lost))));

    bench.connect();

    assert_eq!(bench.asked_for(TRY), NOTHING_ASKED);
    assert!(!bench.setup().is_changed);
    assert!(bench.setup().news.contains("connection was lost"));

    bench.turn("mirror_across", true);

    assert!(!bench.setup().news.contains("connection was lost"));
}

#[test]
fn what_another_app_changed_meanwhile_stays_when_our_change_is_kept() {
    let mut bench = Bench::new()
        .with("nozzle", &test_picture())
        .open()
        .setting_up("nozzle");

    bench.turn("mirror_across", true);
    bench.converse();
    bench.cameras[0]["settings"]["rotation"] = json!(180);

    let changed = json!([{"cameras": bench.cameras}]);

    bench.hear("notify_tiller_cameras_changed", &changed);
    bench.press(&CameraSetup::keep()).unwrap();

    let kept = settings(&bench.asked_for(SAVE)[0]);

    assert_eq!(kept.rotation, Rotation::UpsideDown);
    assert!(kept.flip_horizontal);
}

#[test]
fn a_camera_is_switched_off_and_on_without_being_removed_but_not_with_changes_open() {
    let mut bench = Bench::new()
        .with("nozzle", &test_picture())
        .open()
        .setting_up("nozzle");

    let switch = bench.setup().switch;

    bench.turn("mirror_across", true);

    assert_eq!(
        bench.reason(&switch),
        Some(CameraReason::ChangesOpen.into())
    );

    bench.press(&CameraSetup::take_back()).unwrap();
    bench.converse();
    bench.press(&switch).unwrap();

    assert!(!settings(&bench.asked_for(SAVE)[0]).enabled);
    assert!(!bench.only().is_on);
    assert!(matches!(bench.only().feed, CameraFeed::Unseen { .. }));
    assert_eq!(bench.only().snapshot, None);
    assert_eq!(bench.setup().switch.label(), "Switch on");
}

#[test]
fn removing_a_camera_asks_and_names_it() {
    let mut bench = Bench::new()
        .with("nozzle", &test_picture())
        .open()
        .setting_up("nozzle");

    let remove = bench.setup().remove;

    let Err(SessionError::NotAgreedTo(question)) = bench.press(&remove) else {
        panic!("nothing was asked");
    };

    assert_eq!(question.title, "Remove nozzle?");
    assert_eq!(bench.asked_for(DELETE), NOTHING_ASKED);

    bench.session.press(NOW, &remove, Some(&question)).unwrap();

    assert_eq!(bench.asked_for(DELETE), [json!({"uid": "nozzle"})]);
    assert_eq!(bench.shown(), []);
    assert!(CameraSetup::of(&bench.session).is_none());
    assert!(CamerasBlank::of(&bench.session).is_some());
}

#[test]
fn what_this_computer_cannot_do_is_refused_with_the_reason_and_the_rest_is_offered() {
    let mut bench = Bench::new()
        .with("nozzle", &usb())
        .open()
        .setting_up("nozzle");

    let encoders = bench.setting("encoder");
    let labels: Vec<_> = encoders
        .options()
        .iter()
        .map(|option| (option.label.as_str(), option.refused.as_deref()))
        .collect();

    assert_eq!(
        labels,
        [
            ("Automatic", None),
            ("VAAPI (AMD, Intel)", Some("No graphics chip was found.")),
            ("x264", None)
        ]
    );
    assert_eq!(encoders.chosen(), Some(0));
    assert_eq!(encoders.options()[0].note.as_deref(), Some("x264 here"));
    assert_eq!(encoders.choosing(1), None);
    assert!(bench.setting("control focus_absolute").refused.is_some());
    assert_eq!(bench.setting("control auto_exposure").refused, None);

    assert!(bench.setting("rate").options()[2].refused.is_some());

    let presets: Vec<_> = bench
        .setting("preset")
        .options()
        .iter()
        .map(|option| option.label.clone())
        .collect();

    assert_eq!(presets, ["Automatic", "Least work", "Most care"]);

    bench.press(&encoders.choosing(2).unwrap()).unwrap();

    assert_eq!(bench.setting("encoder").chosen(), Some(2));
}

#[test]
fn the_sizes_are_those_of_the_camera_and_bound_the_pictures_a_second() {
    let mut bench = Bench::new()
        .with("nozzle", &usb())
        .open()
        .setting_up("nozzle");

    let sizes = bench.setting("size");
    let labels: Vec<_> = sizes
        .options()
        .iter()
        .map(|option| option.label.as_str())
        .collect();

    assert_eq!(labels, ["Automatic", "1280 × 720", "1920 × 1080"]);

    bench.press(&sizes.choosing(1).unwrap()).unwrap();

    let CameraKnob::Number { scale, .. } = bench.setting("frame_rate").knob else {
        panic!("no number");
    };

    assert!((scale.highest - 30.0).abs() < f64::EPSILON);
}

#[test]
fn a_control_that_was_moved_has_the_others_read_again_a_moment_later() {
    let mut bench = Bench::new()
        .with("nozzle", &usb())
        .open()
        .setting_up("nozzle");

    let manual = bench.setting("control auto_exposure").choosing(0).unwrap();

    bench.press(&manual).unwrap();
    bench.options["controls"][0]["is_inactive"] = json!(false);

    let tried = settings(&bench.asked_for(TRY)[0]);

    assert_eq!(tried.controls.get("auto_exposure"), Some(&1));
    assert_eq!(bench.asked_for(OPTIONS), NOTHING_ASKED);

    let due = bench.session.next_tick().unwrap();

    bench.session.tick(NOW + Duration::from_millis(800));

    assert!(due <= NOW + Duration::from_millis(800));
    assert_eq!(bench.asked_for(OPTIONS).len(), 1);
    assert_eq!(bench.setting("control focus_absolute").refused, None);
}

#[test]
fn a_setting_of_no_open_camera_is_not_sent() {
    let mut bench = Bench::new().with("nozzle", &test_picture()).open();
    let change: Action = CameraDeed::Change(CameraChange::MirrorAcross(true)).into();

    assert_eq!(bench.reason(&change), Some(CameraReason::NotOpen.into()));
    assert!(bench.press(&change).is_err());
    assert_eq!(bench.asked_for(TRY), NOTHING_ASKED);
}

#[test]
fn a_camera_on_the_network_is_typed_with_its_problems_at_the_field() {
    let mut bench = Bench::new().open();

    let mut form = NetworkCameraForm::new(&bench.session);

    form.type_address("camera".to_owned());

    assert_eq!(form.address_problem(), None);
    assert_eq!(form.enter(&bench.session), None);
    assert!(form.address_problem().is_some());

    form.type_address("rtsp://192.168.1.30/live".to_owned());
    form.type_name("Door".to_owned());
    form.type_user("guest".to_owned());
    form.type_password("word".to_owned());

    let action = form.enter(&bench.session).unwrap();

    bench.press(&action).unwrap();

    let added = &bench.asked_for(ADD)[0];

    assert_eq!(added["name"], json!("Door"));
    assert!(added["source"]["network"].is_object());
}

#[test]
fn a_problem_with_an_address_never_repeats_what_may_be_a_password() {
    let bench = Bench::new().open();

    let mut form = NetworkCameraForm::new(&bench.session);

    form.type_address("rtsp://guest:s3cret/x@camera".to_owned());

    assert_eq!(form.enter(&bench.session), None);
    assert!(!form.address_problem().unwrap().contains("s3cret"));
    assert_eq!(form.refused(&bench.session), None);
}

#[test]
fn a_snapshot_is_named_after_the_camera_and_the_moment() {
    let mut named = camera("nozzle", &test_picture());

    named["settings"]["name"] = json!("Door/left");

    let mut bench = Bench::new();

    bench.cameras.push(named);
    bench = bench.open();

    let name = bench
        .only()
        .name_of_a_snapshot(Duration::from_hours(499_474), |_| 3600);

    assert_eq!(name, "Door-left 2026-12-24 11.00.00.jpg");
}

#[test]
fn the_dashboard_has_a_card_of_a_camera_only_while_one_is_on() {
    let has_the_card = |bench: &Bench| {
        ShownDashboard::of(&bench.session)
            .first
            .contains(&DashboardCard::Camera)
    };

    let mut bench = Bench::new().with("nozzle", &test_picture()).open();

    assert!(has_the_card(&bench));

    let switch_off = CameraDeed::Switch {
        uid: "nozzle".to_owned(),
        is_on: false,
    };

    bench.press(&switch_off.into()).unwrap();
    bench.converse();

    assert!(!has_the_card(&bench));
    assert_eq!(ShownCamera::first(&bench.session, &onlooker()), None);
    assert!(!has_the_card(&Bench::new().open()));
}

#[test]
fn keeping_then_leaving_and_removing_sends_the_kept_change_before_the_removal() {
    let mut bench = Bench::new()
        .with("nozzle", &test_picture())
        .open()
        .setting_up("nozzle");

    let rename = bench.setting("name").typed("Bed").unwrap();
    let remove = bench.setup().remove;

    let renamed = bench.session.press(NOW, &rename, None).unwrap();
    let kept = bench
        .session
        .press(NOW, &CameraSetup::keep(), None)
        .unwrap();

    bench.session.leave_the_camera_settings();

    let Err(SessionError::NotAgreedTo(question)) = bench.session.press(NOW, &remove, None) else {
        panic!("nothing was asked");
    };
    let removed = bench.session.press(NOW, &remove, Some(&question)).unwrap();

    bench.converse();

    let methods: Vec<_> = bench
        .asked
        .iter()
        .filter(|(method, _)| matches!(method.as_str(), TRY | SAVE | DELETE))
        .map(|(method, _)| method.as_str())
        .collect();

    assert_eq!(methods, [TRY, SAVE, DELETE]);
    assert_eq!(settings(&bench.asked_for(SAVE)[0]).name.as_str(), "Bed");
    assert!(matches!(renamed.outcome(), Some(Ok(_))));
    assert!(matches!(kept.outcome(), Some(Ok(_))));
    assert!(matches!(removed.outcome(), Some(Ok(_))));
    assert_eq!(bench.shown(), []);
}

#[test]
fn switching_right_after_keeping_and_leaving_keeps_the_new_name() {
    let mut bench = Bench::new()
        .with("nozzle", &test_picture())
        .open()
        .setting_up("nozzle");

    let rename = bench.setting("name").typed("Bed").unwrap();
    let switch = CameraDeed::Switch {
        uid: "nozzle".to_owned(),
        is_on: false,
    };

    bench.session.press(NOW, &rename, None).unwrap();

    let kept = bench
        .session
        .press(NOW, &CameraSetup::keep(), None)
        .unwrap();

    bench.session.leave_the_camera_settings();

    let switched = bench.session.press(NOW, &switch.into(), None).unwrap();

    bench.converse();

    let saved: Vec<_> = bench.asked_for(SAVE).iter().map(settings).collect();

    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0].name.as_str(), "Bed");
    assert!(saved[0].enabled);
    assert_eq!(saved[1].name.as_str(), "Bed");
    assert!(!saved[1].enabled);
    assert!(matches!(kept.outcome(), Some(Ok(_))));
    assert!(matches!(switched.outcome(), Some(Ok(_))));
}

#[test]
fn a_keep_waiting_for_a_camera_deleted_elsewhere_is_refused() {
    let mut bench = Bench::new()
        .with("nozzle", &test_picture())
        .open()
        .setting_up("nozzle");

    let rename = bench.setting("name").typed("Bed").unwrap();

    bench.session.press(NOW, &rename, None).unwrap();

    let kept = bench
        .session
        .press(NOW, &CameraSetup::keep(), None)
        .unwrap();

    bench.session.leave_the_camera_settings();
    bench.cameras.clear();
    bench.refusals.insert(TRY, "no camera with id nozzle");
    bench.hear("notify_tiller_cameras_changed", &json!([{"cameras": []}]));
    bench.converse();

    assert!(matches!(
        kept.outcome(),
        Some(Err(CallError::Refused(refusal))) if refusal.message == CameraReason::NotThere.to_string()
    ));
    assert_eq!(bench.asked_for(SAVE), NOTHING_ASKED);
}
