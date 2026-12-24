use std::{collections::BTreeMap, net::SocketAddr, sync::Arc};

use futures_util::{SinkExt as _, StreamExt as _};
use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_protocol::calls::cameras::{CameraRanges, snapshot_path, stream_path, video_path};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _, copy_bidirectional},
    net::TcpStream,
    sync::broadcast,
};
use tokio_tungstenite::{accept_async, tungstenite::Message};

use crate::cameras::test_pictures::{FIVE_RED_THEN_FIVE_BLUE, RED_JPEG, as_tillerd_sends_it};

const BEGINNING: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; \
    boundary=picture\r\n\r\n";
const CANNOT: &[u8] = b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n";
pub const SIGNALS_BELOW: &str = "/streamer";
const LONGEST_HEAD: usize = 2048;
const UNKNOWN_KIND: &[u8] = b"hvcC";
const KNOWN_KIND: &[u8] = b"avcC";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Manner {
    #[default]
    Fine,
    OfAnUnknownKind,
    Mute,
    Broken,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Air {
    Picture(String),
    Over(String),
}

#[derive(Clone)]
pub struct PretendCameras(Arc<Mutex<Studio>>);

struct Studio {
    cameras: Vec<Value>,
    found: Vec<Value>,
    others: Vec<Value>,
    streamer: Option<SocketAddr>,
    manners: BTreeMap<String, Manner>,
    heads: Vec<String>,
    watched: BTreeMap<String, usize>,
    air: broadcast::Sender<Air>,
}

struct Watching {
    cameras: PretendCameras,
    path: String,
}

pub fn camera(uid: &str, shown_as: &str) -> Value {
    json!({
        "uid": uid, "is_saved": true,
        "settings": {"name": uid, "source": "test_picture"},
        "standing": {
            "phase": "resting", "trouble": null, "viewers": 0, "is_on_trial": false, "running": null
        },
        "best_shown_as": shown_as,
        "stream_url": stream_path(uid),
        "snapshot_url": snapshot_path(uid),
        "video_url": video_path(uid)
    })
}

pub fn webcam(uid: &str, stream: &str, snapshot: &str) -> Value {
    json!({
        "name": uid, "location": "printer", "service": "mjpegstreamer", "enabled": true,
        "icon": "mdiWebcam", "target_fps": 15, "target_fps_idle": 5, "stream_url": stream,
        "snapshot_url": snapshot, "flip_horizontal": false, "flip_vertical": false, "rotation": 0,
        "aspect_ratio": "4:3", "extra_data": {}, "source": "database", "uid": uid
    })
}

const ENCODERS: [&str; 6] = ["vaapi", "quick_sync", "nvenc", "v4l2", "x264", "open_h264"];

fn encoder(name: &str) -> Value {
    let works = name == "x264";

    json!({
        "encoder": name, "works": works, "why_not": (!works).then_some("Nothing here has it."),
        "devices": [], "rates": ["automatic"], "presets": [], "profiles": [], "has_threads": true
    })
}

impl PretendCameras {
    pub fn of(cameras: Vec<Value>) -> Self {
        Self(Arc::new(Mutex::new(Studio {
            cameras,
            found: Vec::new(),
            others: Vec::new(),
            streamer: None,
            manners: BTreeMap::new(),
            heads: Vec::new(),
            watched: BTreeMap::new(),
            air: broadcast::channel(16).0,
        })))
    }

    pub fn finds(&self, name: &str) {
        self.0.lock().found.push(json!({
            "source": {"device": format!("/dev/v4l/by-id/usb-{name}-video-index0")},
            "name": name, "used_by": null
        }));
    }

    pub fn beside(&self, webcam: Value) {
        self.0.lock().others.push(webcam);
    }

    pub fn passes_signals_on_to(&self, streamer: SocketAddr) {
        self.0.lock().streamer = Some(streamer);
    }

    pub async fn pass_on(self, mut stream: TcpStream) {
        let streamer = self.0.lock().streamer.unwrap();

        let mut streamer = TcpStream::connect(streamer).await.unwrap();

        let _the_app_may_be_gone = copy_bidirectional(&mut stream, &mut streamer).await;
    }

    pub fn behaves(&self, uid: &str, manner: Manner) {
        self.0.lock().manners.insert(uid.to_owned(), manner);
    }

    pub fn takes_a_picture(&self, uid: &str) {
        self.sends(Air::Picture(uid.to_owned()));
    }

    pub fn breaks_off(&self, uid: &str) {
        self.sends(Air::Over(uid.to_owned()));
    }

    fn sends(&self, air: Air) {
        let _nobody_may_watch = self.0.lock().air.send(air);
    }

    pub fn is_live_with(&self, uid: &str, trouble: Option<&str>) -> Value {
        let mut studio = self.0.lock();

        for camera in studio
            .cameras
            .iter_mut()
            .filter(|camera| camera["uid"] == uid)
        {
            camera["standing"]["phase"] = json!("live");
            camera["standing"]["trouble"] = json!(trouble);
        }

        json!([{"cameras": studio.cameras}])
    }

    pub fn watched(&self) -> Vec<String> {
        self.0
            .lock()
            .watched
            .iter()
            .filter(|(_, viewers)| **viewers > 0)
            .map(|(path, _)| path.clone())
            .collect()
    }

    pub fn heads(&self) -> Vec<String> {
        self.0.lock().heads.clone()
    }

    pub fn settings_of(&self, uid: &str) -> Value {
        self.called(&json!(uid))["settings"].clone()
    }

    pub fn answer(&self, method: &str, params: &Value) -> Option<Value> {
        Some(match method {
            "server.webcams.list" => json!({"webcams": self.0.lock().webcams()}),

            "tiller.cameras.list" => {
                let studio = self.0.lock();

                json!({
                    "cameras": studio.cameras, "found": studio.found, "ffmpeg": "7.1",
                    "trouble": null
                })
            }

            "tiller.cameras.options" => json!({
                "formats": [], "controls": [], "encoders": ENCODERS.map(encoder),
                "automatic_encoder": "x264",
                "ranges": CameraRanges::default(),
                "defaults": {"name": "Camera", "source": "test_picture"},
                "trouble": null
            }),

            "tiller.cameras.add" => {
                let mut added = camera("added", "pictures");

                added["settings"]["source"] = params["source"].clone();
                added["settings"]["name"] = json!("Webcam");
                self.0.lock().cameras.push(added.clone());
                json!({"camera": added})
            }

            "tiller.cameras.try" => {
                let mut tried = self.called(&params["uid"]);

                tried["standing"]["is_on_trial"] = json!(true);
                json!({"camera": tried})
            }

            "tiller.cameras.save" => {
                let mut saved = self.called(&params["uid"]);

                saved["settings"] = params["settings"].clone();
                self.0
                    .lock()
                    .cameras
                    .iter_mut()
                    .filter(|camera| camera["uid"] == params["uid"])
                    .for_each(|camera| *camera = saved.clone());
                json!({"camera": saved})
            }

            "tiller.cameras.delete" => {
                let removed = self.called(&params["uid"]);

                self.0
                    .lock()
                    .cameras
                    .retain(|camera| camera["uid"] != params["uid"]);
                json!({"camera": removed})
            }

            _ => return None,
        })
    }

    fn called(&self, uid: &Value) -> Value {
        self.0
            .lock()
            .cameras
            .iter()
            .find(|camera| camera["uid"] == *uid)
            .unwrap()
            .clone()
    }

    fn manner_of(&self, uid: &str) -> Manner {
        self.0.lock().manners.get(uid).copied().unwrap_or_default()
    }

    fn watch(&self, path: &str) -> Watching {
        *self.0.lock().watched.entry(path.to_owned()).or_default() += 1;

        Watching {
            cameras: self.clone(),
            path: path.to_owned(),
        }
    }

    pub async fn show(self, stream: TcpStream, target: String) {
        let path = target
            .split("&at=")
            .next()
            .and_then(|path| path.split("&token=").next())
            .and_then(|path| path.split("?token=").next())
            .unwrap_or_default()
            .to_owned();
        let uid = path
            .strip_prefix("/tiller/camera/")
            .or_else(|| path.strip_prefix('/'))
            .and_then(|rest| rest.split(['/', '?']).next())
            .unwrap_or_default()
            .to_owned();

        let _the_app_may_be_gone = if path.ends_with("/video") {
            self.send_a_film(stream, &uid, &path).await
        } else {
            self.send_pictures(stream, &uid, &path).await
        };
    }

    async fn send_pictures(
        &self,
        mut stream: TcpStream,
        uid: &str,
        path: &str,
    ) -> std::io::Result<()> {
        let mut air = self.0.lock().air.subscribe();
        let manner = self.manner_of(uid);

        read_the_head(&mut stream, self).await?;

        if manner == Manner::Broken {
            return stream.write_all(CANNOT).await;
        }

        if path.ends_with("snapshot") {
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                RED_JPEG.len()
            );

            stream.write_all(head.as_bytes()).await?;
            return stream.write_all(RED_JPEG).await;
        }

        let _watching = self.watch(path);

        stream.write_all(BEGINNING).await?;

        if manner != Manner::Mute {
            stream.write_all(&one_part()).await?;
        }

        loop {
            let mut rest = [0; 16];

            tokio::select! {
                Ok(news) = air.recv() => match news {
                    Air::Picture(of) if of == uid => stream.write_all(&one_part()).await?,
                    Air::Over(of) if of == uid => return Ok(()),
                    _ => {}
                },

                read = stream.read(&mut rest) => if read? == 0 {
                    return Ok(());
                },
            }
        }
    }

    async fn send_a_film(&self, stream: TcpStream, uid: &str, path: &str) -> std::io::Result<()> {
        let mut air = self.0.lock().air.subscribe();
        let manner = self.manner_of(uid);

        if manner == Manner::Broken {
            return Ok(());
        }

        let Ok(mut socket) = accept_async(stream).await else {
            return Ok(());
        };
        let _watching = self.watch(path);
        let mut pieces = as_tillerd_sends_it(FIVE_RED_THEN_FIVE_BLUE);

        if manner == Manner::OfAnUnknownKind {
            let kind = pieces[0]
                .windows(KNOWN_KIND.len())
                .position(|kind| kind == KNOWN_KIND)
                .unwrap();

            pieces[0][kind..kind + KNOWN_KIND.len()].copy_from_slice(UNKNOWN_KIND);
        }

        if manner != Manner::Mute {
            for piece in pieces {
                if socket.send(Message::binary(piece)).await.is_err() {
                    return Ok(());
                }
            }
        }

        loop {
            tokio::select! {
                Ok(news) = air.recv() => if news == Air::Over(uid.to_owned()) {
                    return Ok(());
                },

                heard = socket.next() => if !matches!(heard, Some(Ok(_))) {
                    return Ok(());
                },
            }
        }
    }
}

impl Studio {
    fn webcams(&self) -> Vec<Value> {
        let ours = self.cameras.iter().map(|camera| {
            let uid = camera["uid"].as_str().unwrap();

            webcam(uid, &stream_path(uid), &snapshot_path(uid))
        });

        ours.chain(self.others.iter().cloned()).collect()
    }
}

impl Drop for Watching {
    fn drop(&mut self) {
        if let Some(viewers) = self.cameras.0.lock().watched.get_mut(&self.path) {
            *viewers -= 1;
        }
    }
}

pub async fn target_of(stream: &TcpStream) -> Option<String> {
    let mut start = [0; LONGEST_HEAD];

    let length = stream.peek(&mut start).await.ok()?;
    let start = String::from_utf8_lossy(&start[..length]);
    let target = start.strip_prefix("GET ")?.split(' ').next()?.to_owned();
    let is_a_cameras = target.starts_with("/tiller/camera/") || target.contains("?action=");

    is_a_cameras.then_some(target)
}

pub async fn target_of_a_signal(stream: &TcpStream) -> Option<String> {
    let mut start = [0; LONGEST_HEAD];

    let length = stream.peek(&mut start).await.ok()?;
    let start = String::from_utf8_lossy(&start[..length]);
    let target = ["POST ", "DELETE "]
        .into_iter()
        .find_map(|verb| start.strip_prefix(verb))?
        .split(' ')
        .next()?;

    target.starts_with(SIGNALS_BELOW).then(|| target.to_owned())
}

async fn read_the_head(stream: &mut TcpStream, cameras: &PretendCameras) -> std::io::Result<()> {
    let mut head = Vec::new();

    while !head.ends_with(b"\r\n\r\n") {
        head.push(stream.read_u8().await?);
    }

    cameras
        .0
        .lock()
        .heads
        .push(String::from_utf8_lossy(&head).into_owned());
    Ok(())
}

fn one_part() -> Vec<u8> {
    let head = format!(
        "--picture\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
        RED_JPEG.len()
    );

    [head.as_bytes(), RED_JPEG, b"\r\n"].concat()
}
