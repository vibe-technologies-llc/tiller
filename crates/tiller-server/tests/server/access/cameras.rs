use std::{fs, path::Path, time::Duration};

use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_camera::Priority;
use tiller_config::Config;
use tiller_machine::Machine;
use tiller_server::{Host, Limits, RecentLog};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::TcpStream,
    time::timeout,
};
use tracing_subscriber::{EnvFilter, fmt::layer, layer::SubscriberExt as _, registry};

use crate::{
    access::bench::{Client, KEY, PATIENCE, Printer, Session, nobody_trusted},
    ffmpeg::install_ffmpeg,
};

const LIST: &str = "server.webcams.list";
const CHANGED: &str = "notify_webcams_changed";

pub fn no_computer() -> Host {
    Host::new(Machine::absent()).with_programs_at(Priority::Inherited)
}

async fn with_a_camera() -> (TempDir, Printer, String) {
    with_a_camera_and(nobody_trusted(), Limits::default()).await
}

pub async fn with_a_camera_and(config: Config, limits: Limits) -> (TempDir, Printer, String) {
    with_a_camera_on(no_computer(), config, limits).await
}

pub async fn with_a_camera_on(
    host: Host,
    mut config: Config,
    limits: Limits,
) -> (TempDir, Printer, String) {
    let programs = tempfile::tempdir().unwrap();

    install_ffmpeg(programs.path());
    config.cameras.programs = Some(programs.path().to_owned());

    let printer = Printer::start_on(host, config, limits).await;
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

pub fn logins_forced() -> Config {
    let mut config = Config::default();

    config.access.force_logins = true;
    config
}

pub async fn signed_in(printer: &Printer, session: &Session) -> Client {
    let socket = format!("/websocket?access_token={}", session.token);

    printer.connect_to(&socket, &[]).await.unwrap()
}

pub fn told(webcam: &Value, field: &str) -> String {
    webcam[field].as_str().unwrap().to_owned()
}

pub async fn told_to(client: &mut Client) -> Value {
    client.ask(LIST, json!({})).await.unwrap()["webcams"][0].take()
}

pub fn token_in(address: &str) -> &str {
    address.split_once("camera_token=").unwrap().1
}

pub struct Watching(TcpStream);

impl Watching {
    pub async fn at(address: &str) -> Self {
        let (host, target) = address
            .strip_prefix("http://")
            .and_then(|rest| rest.split_at_checked(rest.find('/')?))
            .unwrap();
        let mut stream = TcpStream::connect(host).await.unwrap();
        let request = format!("GET {target} HTTP/1.1\r\nhost: {host}\r\nconnection: close\r\n\r\n");

        stream.write_all(request.as_bytes()).await.unwrap();

        Self(stream)
    }

    pub async fn sees(&mut self, wanted: &str) -> String {
        let mut read = Vec::new();

        timeout(PATIENCE, async {
            while !String::from_utf8_lossy(&read).contains(wanted) {
                assert_ne!(self.0.read_buf(&mut read).await.unwrap(), 0, "it ended");
            }
        })
        .await
        .unwrap();

        String::from_utf8_lossy(&read).into_owned()
    }

    pub async fn until_cut_off(mut self) {
        let mut rest = Vec::new();

        timeout(PATIENCE, self.0.read_to_end(&mut rest))
            .await
            .unwrap()
            .unwrap();
    }
}

pub async fn head_at(address: &str) -> String {
    Watching::at(address).await.sees("\r\n\r\n").await
}

pub async fn status_at(address: &str) -> u16 {
    head_at(address)
        .await
        .split(' ')
        .nth(1)
        .unwrap()
        .parse()
        .unwrap()
}

#[tokio::test]
async fn whoever_is_signed_in_is_told_an_address_that_gives_pictures_without_a_login() {
    let (_programs, printer, uid) = with_a_camera_and(logins_forced(), Limits::default()).await;
    let ada = printer.create("ada").await;

    let mut client = signed_in(&printer, &ada).await;

    let webcam = told_to(&mut client).await;
    let snapshot = told(&webcam, "snapshot_url");
    let stream = told(&webcam, "stream_url");
    let (_, settings) = printer.with_token("GET /api/settings", &ada.token).await;
    let of_a_key_holder = printer
        .with_key("GET /server/webcams/list", json!({}))
        .await;

    let head = head_at(&snapshot).await;
    let shown = Watching::at(&stream).await.sees("image/jpeg").await;

    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    assert!(head.contains("referrer-policy: no-referrer"), "{head}");
    assert!(shown.starts_with("HTTP/1.1 200"), "{shown}");
    assert!(shown.contains("referrer-policy: no-referrer"), "{shown}");

    for behind in ["", "&bypassCache=1766500000000", "&timestamp=1", "?2", ""] {
        assert_eq!(status_at(&format!("{snapshot}{behind}")).await, 200);
        assert_eq!(status_at(&format!("{stream}{behind}")).await, 200);
    }

    assert_eq!(
        status_at(settings["webcam"]["streamUrl"].as_str().unwrap()).await,
        200
    );
    assert_eq!(
        of_a_key_holder["webcams"][0]["snapshot_url"],
        format!(
            "http://{}/tiller/camera/{uid}?action=snapshot",
            printer.address
        )
    );
}

#[tokio::test]
async fn the_address_of_a_camera_opens_nothing_else() {
    let (_programs, printer, uid) = with_a_camera_and(logins_forced(), Limits::default()).await;
    let ada = printer.create("ada").await;

    let mut client = signed_in(&printer, &ada).await;
    let other = printer
        .with_key(
            "POST /tiller/cameras/add",
            json!({"source": {"network": {"address": "http://camera.lan/live"}}}),
        )
        .await;

    let webcams = client.ask(LIST, json!({})).await.unwrap();
    let ours = webcams["webcams"]
        .as_array()
        .unwrap()
        .iter()
        .find(|webcam| webcam["uid"] == uid)
        .unwrap();
    let snapshot = told(ours, "snapshot_url");
    let token = token_in(&snapshot);
    let another = other["camera"]["uid"].as_str().unwrap();

    assert_eq!(status_at(&snapshot).await, 200);
    assert_eq!(status_at(&snapshot.replace(&uid, another)).await, 401);

    for path in [
        "/webcam/?action=snapshot",
        "/webcam?action=snapshot",
        "/server/info?x=1",
        "/server/webcams/list?x=1",
        "/tiller/cameras/list?x=1",
        "/server/files/gcodes/part.gcode?x=1",
        "/access/oneshot_token?x=1",
        "/access/api_key?x=1",
        "/api/settings?x=1",
    ] {
        for shown_as in ["camera_token", "token", "access_token"] {
            let line = format!("GET {path}&{shown_as}={token}");

            assert_eq!(printer.send(&line, &[], "").await.0, 401, "{line}");
        }
    }

    for shown_as in ["camera_token", "token", "access_token"] {
        let video = format!("/tiller/camera/{uid}/video?{shown_as}={token}");
        let bridge = format!("/klippysocket?{shown_as}={token}");
        let socket = format!("/websocket?{shown_as}={token}");

        let mut stranger = printer.connect_to(&socket, &[]).await.unwrap();

        assert_eq!(printer.connect_to(&video, &[]).await.err(), Some(401));
        assert_eq!(printer.connect_to(&bridge, &[]).await.err(), Some(401));
        assert!(stranger.ask("server.info", json!({})).await.is_err());
    }

    let bearer = format!("Bearer {token}");

    for header in [("authorization", bearer.as_str()), ("x-api-key", token)] {
        assert_eq!(printer.send("GET /server/info", &[header], "").await.0, 401);
    }
}

async fn the_address_told_to_ada_ends_with(line: &str, credential: impl Fn(&Session) -> String) {
    let (_programs, printer, _) = with_a_camera().await;
    let ada = printer.create("ada").await;

    let mut client = signed_in(&printer, &ada).await;

    let webcam = told_to(&mut client).await;
    let stream = told(&webcam, "stream_url");

    drop(client);

    let mut watching = Watching::at(&stream).await;

    watching.sees("image/jpeg").await;

    let (status, answer) = printer
        .send(
            line,
            &[("x-api-key", KEY), ("authorization", &credential(&ada))],
            "",
        )
        .await;

    assert_eq!(status, 200, "{answer}");

    watching.until_cut_off().await;

    assert_eq!(status_at(&stream).await, 401);
    assert_eq!(status_at(&told(&webcam, "snapshot_url")).await, 401);
}

#[tokio::test]
async fn signing_out_ends_the_address_of_a_camera_and_what_is_watched_there() {
    the_address_told_to_ada_ends_with("POST /access/logout", |ada| format!("Bearer {}", ada.token))
        .await;
}

#[tokio::test]
async fn deleting_a_user_ends_the_address_of_a_camera_and_what_is_watched_there() {
    the_address_told_to_ada_ends_with("DELETE /access/user?username=ada", |_| {
        "Basic none".to_owned()
    })
    .await;
}

pub fn is_kept_in(folder: &Path, words: &str) -> bool {
    fs::read_dir(folder).unwrap().any(|entry| {
        let entry = entry.unwrap();

        if entry.file_type().unwrap().is_dir() {
            return is_kept_in(&entry.path(), words);
        }

        entry.file_type().unwrap().is_file()
            && fs::read(entry.path())
                .unwrap()
                .windows(words.len())
                .any(|window| window == words.as_bytes())
    })
}

#[tokio::test]
async fn an_address_written_back_changes_nothing_and_its_token_is_neither_kept_nor_logged() {
    let log = RecentLog::default();

    tracing::subscriber::set_global_default(
        registry()
            .with(EnvFilter::new("info,tiller_server=trace"))
            .with(layer().with_ansi(false).with_writer(log.clone())),
    )
    .unwrap();

    let host = no_computer().with_log(log.clone());
    let (_programs, printer, _) = with_a_camera_on(host, logins_forced(), Limits::default()).await;
    let ada = printer.create("ada").await;

    let mut client = signed_in(&printer, &ada).await;

    let mut webcam = told_to(&mut client).await;

    let stream = told(&webcam, "stream_url");
    let snapshot = told(&webcam, "snapshot_url");
    let (_, signature) = token_in(&stream).rsplit_once('.').unwrap();

    webcam["name"] = json!("Renamed by Mainsail");

    let edited = client
        .ask("server.webcams.post_item", webcam)
        .await
        .unwrap();
    let copied = client
        .ask(
            "server.webcams.post_item",
            json!({"name": "A copy", "stream_url": stream, "snapshot_url": snapshot}),
        )
        .await
        .unwrap();

    assert_eq!(edited["webcam"]["name"], "Renamed by Mainsail");
    assert_eq!(
        status_at(&told(&edited["webcam"], "snapshot_url")).await,
        200
    );
    assert_eq!(
        copied["webcam"]["stream_url"],
        stream.split_once("&camera_token=").unwrap().0
    );

    let written = String::from_utf8(log.text().unwrap()).unwrap();
    let data = printer.at("");

    assert!(is_kept_in(&data, "Renamed by Mainsail"));
    assert!(!is_kept_in(&data, signature));
    assert!(written.contains("a client connected"), "{written}");
    assert!(!written.contains(signature), "{written}");
}

#[tokio::test]
async fn whoever_has_an_address_that_ends_is_told_the_next_one_in_time_and_nobody_else_is() {
    let limits = Limits {
        camera_addresses_last: Duration::from_millis(100),
        look_at_camera_addresses_every: Duration::from_millis(10),
        ..Limits::default()
    };
    let (_programs, printer, _) = with_a_camera_and(nobody_trusted(), limits).await;
    let ada = printer.create("ada").await;

    let mut key_holder = printer
        .connect_to("/websocket", &[("x-api-key", KEY)])
        .await
        .unwrap();

    key_holder.ask("server.info", json!({})).await.unwrap();

    let mut client = signed_in(&printer, &ada).await;

    for _ in 0..2 {
        let mut change = client.hears(CHANGED).await;

        let webcam = change[0]["webcams"][0].take();

        assert_ne!(token_in(&told(&webcam, "stream_url")), "");
    }

    assert!(!key_holder.heard_so_far().await.contains(&json!(CHANGED)));
}

#[tokio::test]
async fn a_user_at_home_is_told_plain_addresses_that_can_be_copied_elsewhere() {
    let (_programs, printer, _) = with_a_camera_and(Config::default(), Limits::default()).await;
    let ada = printer.create("ada").await;

    let mut client = signed_in(&printer, &ada).await;

    let webcam = told_to(&mut client).await;
    let snapshot = told(&webcam, "snapshot_url");

    assert!(snapshot.ends_with("?action=snapshot"), "{snapshot}");
    assert_eq!(status_at(&snapshot).await, 200);
}
