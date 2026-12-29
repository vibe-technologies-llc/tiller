use std::{
    io::{Read as _, Write as _},
    net::{TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_link::PretendStreamer;
use tiller_mobile::{
    PrinterCameraListener, PrinterCameraWatch, ShownCameraPicture, ShownCameraWatch,
};

use crate::bench::{Bench, Ffmpeg, Kind, Phone, the_real_ffmpeg};

const USER: &str = "ann";
const PASSWORD: &str = "a-long-password";
const LARGEST_SIDE: u32 = 640;

#[derive(Clone, Default)]
struct Tellings(Arc<AtomicUsize>);

impl PrinterCameraListener for Tellings {
    fn newer(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

impl Tellings {
    fn count(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

struct Watched {
    watch: Arc<PrinterCameraWatch>,
    tellings: Tellings,
    newest: Mutex<Option<ShownCameraPicture>>,
}

impl Watched {
    fn begin(phone: &Phone, id: &str, largest_side: u32) -> Self {
        let tellings = Tellings::default();
        let watch = phone
            .printer
            .watch_camera(id.to_owned(), Box::new(tellings.clone()));

        watch.start(largest_side).unwrap();

        Self {
            watch,
            tellings,
            newest: Mutex::default(),
        }
    }

    fn next_picture(&self, bench: &Bench, what: &str) -> ShownCameraPicture {
        *self.newest.lock() = None;

        bench.until(what, || {
            let taken = self.watch.picture();
            let has_one = taken.is_some();

            if has_one {
                *self.newest.lock() = taken;
            }

            has_one
        });

        self.newest.lock().take().unwrap()
    }

    fn until_it_says(&self, bench: &Bench, what: &str, holds: impl Fn(&ShownCameraWatch) -> bool) {
        bench.until(what, || holds(&self.watch.state()));
    }
}

fn a_bench(ffmpeg: Ffmpeg, forces_logins: bool) -> Bench {
    Bench::of(Kind {
        has_a_computer: true,
        forces_logins,
        ffmpeg: Some(ffmpeg),
        ..Kind::default()
    })
}

fn a_bench_with_webrtc_streamer(
    ffmpeg: Ffmpeg,
    forces_logins: bool,
    streamer: &PretendStreamer,
) -> Bench {
    Bench::of(Kind {
        has_a_computer: true,
        forces_logins,
        ffmpeg: Some(ffmpeg),
        webrtc_streamer: Some(streamer.address()),
        ..Kind::default()
    })
}

struct Snapshot {
    address: std::net::SocketAddr,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Snapshot {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();

        listener.set_nonblocking(true).unwrap();

        let address = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            while !stopping.load(Ordering::SeqCst) {
                let Ok((mut stream, _)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(10));
                    continue;
                };
                let mut request = [0; 4096];

                let _ = stream.read(&mut request).unwrap();

                let picture =
                    include_bytes!("../../../tiller-desktop/src/cameras/test_pictures/red.jpg");

                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    picture.len()
                )
                .unwrap();
                stream.write_all(picture).unwrap();
                break;
            }
        });

        Self {
            address,
            stop,
            thread: Some(thread),
        }
    }

    fn url(&self) -> String {
        format!("http://{}/snapshot", self.address)
    }
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);

        if let Some(thread) = self.thread.take() {
            thread.join().unwrap();
        }
    }
}

fn is_without_the_real_ffmpeg() -> bool {
    let is_missing = the_real_ffmpeg().is_none();

    if is_missing {
        eprintln!("skipped: there is no ffmpeg here");
    }

    is_missing
}

fn signed_in(bench: &Bench) -> String {
    bench.add_user(USER, PASSWORD);

    let answer = bench.post(
        "/access/login",
        None,
        &json!({"username": USER, "password": PASSWORD}),
    );

    answer["result"]["token"].as_str().unwrap().to_owned()
}

fn add_the_test_picture(
    bench: &Bench,
    token: Option<&str>,
    shown_as: &str,
    encoder: &str,
) -> String {
    let added = bench.post(
        "/tiller/cameras/add",
        token,
        &json!({"source": "test_picture"}),
    );
    let camera = &added["result"]["camera"];
    let uid = camera["uid"].as_str().unwrap().to_owned();
    let mut settings = camera["settings"].clone();

    settings["shown_as"] = json!(shown_as);
    settings["size"] = json!({"width": 640, "height": 480});
    settings["video"]["encoder"] = json!(encoder);

    bench.post(
        "/tiller/cameras/item",
        token,
        &json!({"uid": uid, "settings": settings}),
    );

    uid
}

fn viewers(bench: &Bench, token: Option<&str>) -> u64 {
    let mut stream = TcpStream::connect(bench.address()).unwrap();
    let authorization = token.map_or_else(String::new, |token| {
        format!("Authorization: Bearer {token}\r\n")
    });

    write!(
        stream,
        "GET /tiller/cameras/list HTTP/1.1\r\nHost: {}\r\n{authorization}Connection: close\r\n\r\n",
        bench.address()
    )
    .unwrap();

    let mut answer = String::new();

    stream.read_to_string(&mut answer).unwrap();

    let (_head, body) = answer.split_once("\r\n\r\n").unwrap();
    let listed: Value = serde_json::from_str(body).unwrap();

    listed["result"]["cameras"][0]["standing"]["viewers"]
        .as_u64()
        .unwrap()
}

fn reads_the_cameras(bench: &Bench, phone: &Phone) {
    phone.printer.read_cameras();
    phone.sees_in_time(bench, "the camera", |printer| {
        !printer.cameras().cameras.is_empty()
    });
}

fn pixel(picture: &ShownCameraPicture, across: f64, down: f64) -> [u8; 4] {
    let ShownCameraPicture::Pixels {
        width,
        height,
        rgba,
    } = picture
    else {
        panic!("{picture:?} is no decoded frame");
    };

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let [x, y] = [
        (f64::from(*width) * across) as usize,
        (f64::from(*height) * down) as usize,
    ];

    let at = (y * *width as usize + x) * 4;

    rgba[at..at + 4].try_into().unwrap()
}

fn assert_the_bars_of_the_test_picture(picture: &ShownCameraPicture) {
    let bars = [
        [255, 0, 0],
        [0, 255, 0],
        [255, 255, 0],
        [0, 0, 255],
        [255, 0, 255],
        [0, 255, 255],
    ];

    for (bar, expected) in bars.into_iter().enumerate() {
        #[allow(clippy::cast_precision_loss)]
        let across = (bar as f64 + 0.5) / 6.0;
        let [red, green, blue, alpha] = pixel(picture, across, 0.93);

        assert_eq!(alpha, 255);

        for (seen, wanted) in [red, green, blue].into_iter().zip(expected) {
            assert!(
                u8::abs_diff(seen, wanted) < 48,
                "bar {bar}: {red} {green} {blue}"
            );
        }
    }
}

fn size_of(picture: &ShownCameraPicture) -> (u32, u32) {
    match picture {
        ShownCameraPicture::Pixels { width, height, .. } => (*width, *height),
        ShownCameraPicture::Jpeg { .. } => panic!("a JPEG has no size of ours"),
    }
}

#[test]
fn video_comes_decoded_at_least_as_large_as_asked_and_stopping_ends_the_stream_at_the_server() {
    if is_without_the_real_ffmpeg() {
        return;
    }

    let bench = a_bench(Ffmpeg::Real, false);
    let id = add_the_test_picture(&bench, None, "video", "open_h264");
    let phone = Phone::connected(&bench);

    reads_the_cameras(&bench, &phone);

    let watched = Watched::begin(&phone, &id, LARGEST_SIDE);
    let picture = watched.next_picture(&bench, "a frame of the video");

    assert_eq!(size_of(&picture), (640, 480));

    assert_the_bars_of_the_test_picture(&picture);

    watched.until_it_says(&bench, "that it shows a picture", |state| {
        state.shows_picture
    });

    let state = watched.watch.state();

    assert!(!state.takes_stills);
    assert_eq!(state.words, "");

    watched.watch.start(320).unwrap();
    bench.until("a halved frame still covering what was asked", || {
        watched
            .watch
            .picture()
            .is_some_and(|picture| size_of(&picture) == (320, 240))
    });

    watched.watch.start(400).unwrap();
    bench.until("a full frame once halving would fall short", || {
        watched
            .watch
            .picture()
            .is_some_and(|picture| size_of(&picture) == (640, 480))
    });

    bench.until("one viewer at the server", || viewers(&bench, None) == 1);

    watched.watch.stop();

    assert_eq!(watched.watch.picture(), None);
    assert!(!watched.watch.state().shows_picture);

    bench.until("nobody watching", || viewers(&bench, None) == 0);
}

#[test]
fn a_watch_stopped_and_started_at_once_goes_on_with_new_pictures() {
    let bench = a_bench(Ffmpeg::Pretended, false);
    let id = add_the_test_picture(&bench, None, "pictures", "open_h264");
    let phone = Phone::connected(&bench);

    reads_the_cameras(&bench, &phone);

    let watched = Watched::begin(&phone, &id, LARGEST_SIDE);

    watched.next_picture(&bench, "a picture");

    for _ in 0..20 {
        watched.watch.stop();
        watched.watch.start(LARGEST_SIDE).unwrap();
        watched.next_picture(&bench, "a picture after starting again");
    }
}

#[test]
fn a_picture_nobody_takes_is_replaced_and_told_of_only_once() {
    let bench = a_bench(Ffmpeg::Pretended, false);
    let id = add_the_test_picture(&bench, None, "pictures", "open_h264");
    let phone = Phone::connected(&bench);

    reads_the_cameras(&bench, &phone);

    let watched = Watched::begin(&phone, &id, LARGEST_SIDE);
    let first = watched.next_picture(&bench, "a picture");

    thread::sleep(Duration::from_millis(200));

    let told = watched.tellings.count();

    thread::sleep(Duration::from_millis(200));

    assert_eq!(watched.tellings.count(), told);

    let later = watched.watch.picture().unwrap();

    assert_ne!(first, later);

    let ShownCameraPicture::Jpeg { bytes } = later else {
        panic!("{later:?} is no picture as the camera sent it");
    };

    assert!(bytes.starts_with(&[0xff, 0xd8]));

    bench.until("another telling", || watched.tellings.count() > told);
}

#[test]
fn a_cut_link_ends_the_stream_and_it_begins_anew_by_itself() {
    let mut bench = a_bench(Ffmpeg::Pretended, false);

    let id = add_the_test_picture(&bench, None, "pictures", "open_h264");
    let phone = Phone::connected(&bench);

    reads_the_cameras(&bench, &phone);

    let watched = Watched::begin(&phone, &id, LARGEST_SIDE);

    watched.next_picture(&bench, "a picture");

    bench.server_leaves();
    watched.until_it_says(&bench, "no picture without a link", |state| {
        !state.shows_picture
    });

    assert_eq!(watched.watch.picture(), None);

    bench.server_returns();
    phone.printer.check_now();

    watched.next_picture(&bench, "a picture after the link came back");

    watched.until_it_says(&bench, "that it shows a picture again", |state| {
        state.shows_picture
    });
}

#[test]
fn a_video_that_cannot_be_decoded_gives_way_to_pictures_with_the_reason() {
    let bench = a_bench(Ffmpeg::Pretended, false);
    let id = add_the_test_picture(&bench, None, "video", "x264");
    let phone = Phone::connected(&bench);

    reads_the_cameras(&bench, &phone);

    let watched = Watched::begin(&phone, &id, LARGEST_SIDE);

    watched.until_it_says(&bench, "pictures in place of the video", |state| {
        state.shows_picture
            && state
                .trouble
                .as_deref()
                .is_some_and(|trouble| trouble.starts_with("Shown as pictures."))
    });

    assert!(matches!(
        watched.next_picture(&bench, "a picture"),
        ShownCameraPicture::Jpeg { .. }
    ));
}

#[test]
fn a_webrtc_only_camera_is_watched() {
    let streamer = PretendStreamer::start(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
    let bench = a_bench(Ffmpeg::Pretended, false);

    bench.post(
        "/server/webcams/item",
        None,
        &json!({
            "name": "WebRTC",
            "service": "webrtc-camerastreamer",
            "stream_url": streamer.at(PretendStreamer::CAMERA_STREAMER),
            "snapshot_url": streamer.at("/snapshot"),
        }),
    );

    let phone = Phone::connected(&bench);

    reads_the_cameras(&bench, &phone);

    let id = phone.printer.cameras().cameras.remove(0).id;
    let watched = Watched::begin(&phone, &id, LARGEST_SIDE);

    assert!(matches!(
        watched.next_picture(&bench, "a WebRTC frame"),
        ShownCameraPicture::Pixels { .. }
    ));
    assert!(!watched.watch.state().takes_stills);
    assert_eq!(streamer.viewers(), 1);
}

#[test]
fn a_webrtc_camera_falls_back_to_its_stills_with_the_reason() {
    let snapshot = Snapshot::start();
    let streamer = PretendStreamer::start(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));

    streamer.behaves(tiller_link::StreamerManner::KnowsAnotherVideoOnly);

    let bench = a_bench_with_webrtc_streamer(Ffmpeg::Pretended, false, &streamer);

    bench.post(
        "/server/webcams/item",
        None,
        &json!({
            "name": "WebRTC",
            "service": "webrtc-camerastreamer",
            "stream_url": streamer.at(PretendStreamer::CAMERA_STREAMER),
            "snapshot_url": snapshot.url(),
        }),
    );

    let phone = Phone::connected(&bench);

    reads_the_cameras(&bench, &phone);

    let id = phone.printer.cameras().cameras.remove(0).id;
    let watched = Watched::begin(&phone, &id, LARGEST_SIDE);

    watched.until_it_says(&bench, "the WebRTC reason beside its still", |state| {
        state.takes_stills
            && state.trouble.as_deref().is_some_and(|trouble| {
                trouble == "Shown as single pictures. Its kind of video cannot be played here."
            })
    });
}

#[test]
fn a_protected_webrtc_camera_is_watched_with_one_shot_tokens() {
    let streamer = PretendStreamer::start(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
    let bench = a_bench_with_webrtc_streamer(Ffmpeg::Pretended, true, &streamer);
    let token = signed_in(&bench);

    bench.post(
        "/server/webcams/item",
        Some(&token),
        &json!({
            "name": "WebRTC",
            "service": "webrtc-camerastreamer",
            "stream_url": "/webrtc",
            "snapshot_url": "",
        }),
    );

    let phone = bench.phone();

    phone.printer.connect().unwrap();
    phone
        .printer
        .sign_in(USER.to_owned(), PASSWORD.to_owned(), None)
        .unwrap();
    phone.hears("a printer that is ready", |printer| {
        printer.standing().headline == "Ready"
    });
    reads_the_cameras(&bench, &phone);

    let id = phone.printer.cameras().cameras.remove(0).id;
    let watched = Watched::begin(&phone, &id, LARGEST_SIDE);

    assert!(matches!(
        watched.next_picture(&bench, "a protected WebRTC frame"),
        ShownCameraPicture::Pixels { .. }
    ));
    assert_eq!(streamer.viewers(), 1);
}

#[test]
fn a_protected_printer_is_watched_with_one_shot_tokens() {
    if is_without_the_real_ffmpeg() {
        return;
    }

    let bench = a_bench(Ffmpeg::Real, true);
    let token = signed_in(&bench);

    let id = add_the_test_picture(&bench, Some(&token), "video", "open_h264");
    let phone = bench.phone();

    phone.printer.connect().unwrap();
    phone
        .printer
        .sign_in(USER.to_owned(), PASSWORD.to_owned(), None)
        .unwrap();
    phone.hears("a printer that is ready", |printer| {
        printer.standing().headline == "Ready"
    });
    reads_the_cameras(&bench, &phone);

    let watched = Watched::begin(&phone, &id, LARGEST_SIDE);
    let picture = watched.next_picture(&bench, "a frame of the video");

    assert_the_bars_of_the_test_picture(&picture);

    watched.watch.stop();
    bench.until("nobody watching", || viewers(&bench, Some(&token)) == 0);

    watched.watch.start(LARGEST_SIDE).unwrap();
    watched.next_picture(&bench, "a frame after looking again");
}

#[test]
fn a_streamer_elsewhere_is_shown_neither_key_nor_token() {
    let streamer = TcpListener::bind("127.0.0.1:0").unwrap();
    let there = streamer.local_addr().unwrap();
    let heard = Arc::new(Mutex::new(String::new()));
    let heard_there = Arc::clone(&heard);

    thread::spawn(move || {
        for stream in streamer.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];

            let length = stream.read(&mut request).unwrap();

            heard_there
                .lock()
                .push_str(&String::from_utf8_lossy(&request[..length]));
        }
    });

    let bench = a_bench(Ffmpeg::Pretended, true);
    let token = signed_in(&bench);

    bench.post(
        "/server/webcams/item",
        Some(&token),
        &json!({
            "name": "Door",
            "service": "mjpegstreamer",
            "stream_url": format!("http://{there}/?action=stream"),
            "snapshot_url": format!("http://{there}/?action=snapshot"),
        }),
    );

    let phone = bench.phone();

    phone.printer.connect().unwrap();
    phone
        .printer
        .sign_in(USER.to_owned(), PASSWORD.to_owned(), None)
        .unwrap();
    phone.hears("a printer that is ready", |printer| {
        printer.standing().headline == "Ready"
    });
    reads_the_cameras(&bench, &phone);

    let id = phone.printer.cameras().cameras.remove(0).id;
    let _watched = Watched::begin(&phone, &id, LARGEST_SIDE);

    bench.until("the streamer asked", || heard.lock().contains("\r\n\r\n"));

    let request = heard.lock().to_ascii_lowercase();

    assert!(request.starts_with("get /?action=stream "), "{request}");
    assert!(!request.contains("authorization"), "{request}");
    assert!(!request.contains("token"), "{request}");
}

#[test]
fn a_phone_has_one_stream_of_a_camera_and_disconnecting_ends_it() {
    let bench = a_bench(Ffmpeg::Pretended, false);
    let id = add_the_test_picture(&bench, None, "pictures", "open_h264");
    let phone = Phone::connected(&bench);

    reads_the_cameras(&bench, &phone);

    let first = Watched::begin(&phone, &id, LARGEST_SIDE);

    first.next_picture(&bench, "a picture");

    let second = Watched::begin(&phone, &id, LARGEST_SIDE);

    second.next_picture(&bench, "a picture for the second");
    bench.until("one viewer", || viewers(&bench, None) == 1);

    assert_eq!(first.watch.picture(), None);
    assert!(!first.watch.state().shows_picture);

    phone.printer.disconnect();
    second.until_it_says(&bench, "no picture once disconnected", |state| {
        !state.shows_picture
    });
    bench.until("nobody watching", || viewers(&bench, None) == 0);
}
