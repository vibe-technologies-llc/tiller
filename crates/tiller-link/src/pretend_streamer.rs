use std::{
    collections::BTreeMap,
    net::{IpAddr, SocketAddr},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use async_channel::{Receiver, Sender, bounded};
use parking_lot::Mutex;
use rusty_h264_common::nal::split_annex_b;
use str0m::{
    Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcConfig,
    change::{SdpAnswer, SdpOffer, SdpPendingOffer},
    format::Codec,
    media::{Direction, MediaKind, MediaTime, Mid},
    net::{Protocol, Receive},
};
use tiller_protocol::calls::webcams::{FromAStreamer, FromAViewer, Signalling, WebRtcSession};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream, UdpSocket},
    runtime::Builder,
    sync::watch,
    time::sleep_until,
};

use crate::webrtc::provider;

const RED: &[u8] = include_bytes!("pretend_streamer/red.h264");
const BLUE: &[u8] = include_bytes!("pretend_streamer/blue.h264");
const BEGINS_A_PICTURE: u8 = 9;
const KIND_OF_A_UNIT: u8 = 0x1f;
const BETWEEN_PICTURES: Duration = Duration::from_millis(40);
const NOWHERE: &str = "192.0.2.1";
const REFUSES: (&str, &str) = ("404 Not Found", "no such camera");
const LARGEST_PACKET: usize = 2048;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Manner {
    #[default]
    Fine,
    Refuses,
    IsSilent,
    Babbles,
    IsOutOfReach,
    SendsNoPicture,
    KnowsAnotherVideoOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leaving {
    WithoutAWord,
    WithAGoodbye,
}

pub struct PretendStreamer {
    address: SocketAddr,
    shared: Arc<Shared>,
    _ends_when_dropped: Sender<()>,
}

struct Shared {
    ip: IpAddr,
    room: Mutex<Room>,
    gone: watch::Sender<Option<Leaving>>,
}

struct Room {
    manner: Manner,
    film: Arc<Vec<Vec<u8>>>,
    heard: Vec<String>,
    offered: BTreeMap<String, Offered>,
    ends: BTreeMap<String, Sender<()>>,
    viewers: usize,
    begun: usize,
    count: usize,
}

struct Offered {
    peer: Peer,
    pending: SdpPendingOffer,
}

struct Peer {
    rtc: Rtc,
    socket: UdpSocket,
    mid: Option<Mid>,
}

struct Viewer(Arc<Shared>);

impl Drop for Viewer {
    fn drop(&mut self) {
        self.0.room.lock().viewers -= 1;
    }
}

impl PretendStreamer {
    pub const CAMERA_STREAMER: &str = "/webrtc";
    pub const GO2RTC: &str = "/api/webrtc?src=bed";
    pub const MEDIAMTX: &str = "/bed";

    pub fn start(ip: IpAddr) -> Self {
        Self::start_at(SocketAddr::new(ip, 0))
    }

    pub fn start_at(place: SocketAddr) -> Self {
        let runtime = Builder::new_current_thread().enable_all().build().unwrap();
        let listener = runtime.block_on(TcpListener::bind(place)).unwrap();
        let address = listener.local_addr().unwrap();
        let shared = Arc::new(Shared {
            ip: place.ip(),
            room: Mutex::new(Room {
                manner: Manner::default(),
                film: pictures_of(RED),
                heard: Vec::new(),
                offered: BTreeMap::new(),
                ends: BTreeMap::new(),
                viewers: 0,
                begun: 0,
                count: 0,
            }),
            gone: watch::channel(None).0,
        });
        let (held, wanted) = bounded::<()>(1);

        let serving = shared.clone();

        thread::spawn(move || {
            runtime.block_on(async {
                tokio::select! {
                    () = serve(listener, serving) => {}
                    _ = wanted.recv() => {}
                }
            });
        });

        Self {
            address,
            shared,
            _ends_when_dropped: held,
        }
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn at(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    pub fn behaves(&self, manner: Manner) {
        self.shared.room.lock().manner = manner;
    }

    pub fn shows(&self, film: &[u8]) {
        self.shared.room.lock().film = pictures_of(film);
    }

    pub fn turns_blue(&self) {
        self.shows(BLUE);
    }

    pub fn goes_away(&self) {
        self.shared.gone.send_replace(Some(Leaving::WithoutAWord));
    }

    pub fn hangs_up(&self) {
        self.shared.gone.send_replace(Some(Leaving::WithAGoodbye));
    }

    pub fn viewers(&self) -> usize {
        self.shared.room.lock().viewers
    }

    pub fn sessions(&self) -> usize {
        self.shared.room.lock().begun
    }

    pub fn heard(&self) -> Vec<String> {
        self.shared.room.lock().heard.clone()
    }

    pub fn lines_heard(&self) -> Vec<String> {
        self.heard()
            .iter()
            .filter_map(|heard| heard.lines().next())
            .map(str::to_owned)
            .collect()
    }
}

async fn serve(listener: TcpListener, shared: Arc<Shared>) {
    while let Ok((stream, _)) = listener.accept().await {
        tokio::spawn(answer(stream, shared.clone()));
    }
}

async fn answer(mut stream: TcpStream, shared: Arc<Shared>) -> Option<()> {
    let mut head = Vec::new();

    while !head.ends_with(b"\r\n\r\n") {
        head.push(stream.read_u8().await.ok()?);
    }

    let head = String::from_utf8(head).ok()?;
    let length = head
        .lines()
        .filter_map(|line| line.split_once(": "))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map_or(0, |(_, length)| length.parse().unwrap());
    let mut body = vec![0; length];

    stream.read_exact(&mut body).await.ok()?;

    let body = String::from_utf8(body).ok()?;
    let mut words = head.split(' ');

    let (verb, target) = (words.next()?, words.next()?);
    let path = target.split('?').next()?;

    shared.room.lock().heard.push(format!("{head}{body}"));

    let manner = shared.room.lock().manner;
    let (status, more, said) = match (verb, manner) {
        ("OPTIONS", _) => ("204 No Content", String::new(), String::new()),

        ("DELETE", _) => {
            let session = path.rsplit('/').next()?;
            let ends = shared.room.lock().ends.remove(session);

            match ends {
                Some(_) => ("200 OK", String::new(), String::new()),
                None => (REFUSES.0, String::new(), REFUSES.1.to_owned()),
            }
        }

        (_, Manner::IsSilent) => {
            let _until_the_viewer_goes = stream.read_u8().await;

            return None;
        }

        ("POST", Manner::Babbles) => ("200 OK", String::new(), "<html></html>".to_owned()),

        ("POST", manner) if manner != Manner::Refuses => {
            let signalling = match path {
                PretendStreamer::CAMERA_STREAMER => Signalling::CameraStreamer,
                "/api/webrtc" => Signalling::Go2Rtc,
                _ => Signalling::Whep,
            };
            let said = FromAViewer::read(signalling, &body).ok()?;

            let (said, session) = shared.hear(signalling, said, manner).await;
            let said = said.written(signalling);

            if signalling == Signalling::Whep {
                let location = format!(
                    "Location: {path}/{}\r\nContent-Type: application/sdp\r\n",
                    session.as_str()
                );

                ("201 Created", location, said)
            } else {
                ("200 OK", String::new(), said)
            }
        }

        _ => (REFUSES.0, String::new(), REFUSES.1.to_owned()),
    };

    let written = format!(
        "HTTP/1.1 {status}\r\n{more}Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Headers: *\r\nAccess-Control-Allow-Methods: *\r\n\
         Access-Control-Expose-Headers: *\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{said}",
        said.len()
    );

    stream.write_all(written.as_bytes()).await.ok()
}

impl Shared {
    async fn hear(
        self: &Arc<Self>,
        signalling: Signalling,
        said: FromAViewer,
        manner: Manner,
    ) -> (FromAStreamer, WebRtcSession) {
        let session = self.new_session();
        let out_of_reach = |sdp: String| {
            if manner == Manner::IsOutOfReach {
                sdp.replace(&format!(" {} ", self.ip), &format!(" {NOWHERE} "))
            } else {
                sdp
            }
        };

        match said {
            FromAViewer::Request => {
                let mut peer = Peer::new(self.ip, manner).await;

                let mut changes = peer.rtc.sdp_api();

                peer.mid = Some(changes.add_media(
                    MediaKind::Video,
                    Direction::SendOnly,
                    None,
                    None,
                    None,
                ));

                let (offer, pending) = changes.apply().unwrap();

                self.room
                    .lock()
                    .offered
                    .insert(session.as_str().to_owned(), Offered { peer, pending });

                let offer = FromAStreamer::Offer {
                    session: session.clone(),
                    sdp: out_of_reach(offer.to_sdp_string()),
                };

                (offer, session)
            }

            FromAViewer::Answer { session, sdp } => {
                let Offered { mut peer, pending } =
                    self.room.lock().offered.remove(session.as_str()).unwrap();

                peer.rtc
                    .sdp_api()
                    .accept_answer(pending, SdpAnswer::from_sdp_string(&sdp).unwrap())
                    .unwrap();
                self.receive(peer, &session, manner);

                (FromAStreamer::Taken, session)
            }

            FromAViewer::Offer { sdp } => {
                let mut peer = Peer::new(self.ip, manner).await;
                let offer = SdpOffer::from_sdp_string(&sdp).unwrap();

                let answer = peer.rtc.sdp_api().accept_offer(offer).unwrap();

                assert_ne!(signalling, Signalling::CameraStreamer);

                self.receive(peer, &session, manner);

                let answer = FromAStreamer::Answer {
                    sdp: out_of_reach(answer.to_sdp_string()),
                };

                (answer, session)
            }
        }
    }

    fn new_session(&self) -> WebRtcSession {
        let mut room = self.room.lock();

        room.count += 1;
        WebRtcSession::named(&format!("session-{}", room.count)).unwrap()
    }

    fn receive(self: &Arc<Self>, peer: Peer, session: &WebRtcSession, manner: Manner) {
        if manner == Manner::IsOutOfReach {
            return;
        }

        let (held, ended) = bounded(1);
        let mut room = self.room.lock();

        room.ends.insert(session.as_str().to_owned(), held);
        room.viewers += 1;
        room.begun += 1;

        tokio::spawn(peer.show(Viewer(self.clone()), ended, manner));
    }
}

impl Peer {
    async fn new(ip: IpAddr, manner: Manner) -> Self {
        let socket = UdpSocket::bind((ip, 0)).await.unwrap();
        let config = RtcConfig::new()
            .set_crypto_provider(Arc::new(provider()))
            .clear_codecs();
        let mut rtc = if manner == Manner::KnowsAnotherVideoOnly {
            config.enable_vp8(true)
        } else {
            config.enable_h264(true)
        }
        .build(Instant::now());

        let own = Candidate::host(socket.local_addr().unwrap(), Protocol::Udp).unwrap();

        rtc.add_local_candidate(own);

        Self {
            rtc,
            socket,
            mid: None,
        }
    }

    async fn show(mut self, viewer: Viewer, ended: Receiver<()>, manner: Manner) {
        let mut gone = viewer.0.gone.subscribe();
        let own = self.socket.local_addr().unwrap();
        let begun = Instant::now();
        let mut next = None;
        let mut index = 0;
        let mut read = vec![0; LARGEST_PACKET];

        while self.rtc.is_alive() {
            let wakes = match self.rtc.poll_output() {
                Ok(Output::Transmit(packet)) => {
                    let _ = self
                        .socket
                        .send_to(&packet.contents, packet.destination)
                        .await;

                    continue;
                }

                Ok(Output::Event(event)) => {
                    match event {
                        Event::Connected if manner != Manner::SendsNoPicture => {
                            next = Some(Instant::now());
                        }

                        Event::MediaAdded(added) => self.mid = Some(added.mid),
                        Event::KeyframeRequest(_) => index = 0,

                        Event::Closed
                        | Event::IceConnectionStateChange(IceConnectionState::Disconnected) => {
                            return;
                        }

                        _ => {}
                    }

                    continue;
                }

                Ok(Output::Timeout(wakes)) => wakes,
                Err(_) => return,
            };
            let now = Instant::now();

            if next.is_some_and(|next| next <= now) {
                let film = viewer.0.room.lock().film.clone();

                self.send(&film[index % film.len()], now, now - begun);
                index += 1;
                next = Some(now + BETWEEN_PICTURES);
                continue;
            }

            let wakes = next.map_or(wakes, |next| next.min(wakes));
            let arrived = tokio::select! {
                arrived = self.socket.recv_from(&mut read) => arrived.ok(),
                () = sleep_until(wakes.into()) => None,
                _ = ended.recv() => return,
                _ = gone.changed() => {
                    if *gone.borrow() == Some(Leaving::WithoutAWord) || self.rtc.close().is_err() {
                        return;
                    }

                    next = None;
                    None
                }
            };
            let now = Instant::now();

            let input = match arrived {
                None => Input::Timeout(now),

                Some((length, from)) => {
                    let Ok(packet) = Receive::new(Protocol::Udp, from, own, &read[..length]) else {
                        continue;
                    };

                    Input::Receive(now, packet)
                }
            };

            if self.rtc.handle_input(input).is_err() {
                return;
            }
        }
    }

    fn send(&mut self, picture: &[u8], now: Instant, since: Duration) {
        let Some(writer) = self.mid.and_then(|mid| self.rtc.writer(mid)) else {
            return;
        };
        let known = writer
            .payload_params()
            .find(|params| {
                params.spec().codec == Codec::H264
                    && params.spec().format.packetization_mode == Some(1)
            })
            .map(str0m::format::PayloadParams::pt);

        if let Some(known) = known {
            writer
                .write(known, now, MediaTime::from(since), picture.to_vec())
                .unwrap();
        }
    }
}

fn pictures_of(film: &[u8]) -> Arc<Vec<Vec<u8>>> {
    let mut pictures = Vec::<Vec<u8>>::new();

    for unit in split_annex_b(film) {
        if unit[0] & KIND_OF_A_UNIT == BEGINS_A_PICTURE {
            pictures.push(Vec::new());
            continue;
        }

        let picture = pictures.last_mut().unwrap();

        picture.extend_from_slice(&[0, 0, 0, 1]);
        picture.extend_from_slice(unit);
    }

    Arc::new(pictures)
}
