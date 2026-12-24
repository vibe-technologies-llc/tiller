use serde::{Deserialize, Serialize};
use thiserror::Error;

const LONGEST_SESSION: usize = 128;
const FOLDER_OF_GO2RTC: &str = "api/";
const DOOR_OF_GO2RTC: &str = "webrtc";
const SOCKET_OF_GO2RTC: &str = "ws";
const DOOR_OF_WHEP: &str = "whep";
const JSON: &str = "application/json";
const SDP: &str = "application/sdp";

#[derive(Debug, Error)]
pub enum SignallingError {
    #[error("it is no message of WebRTC")]
    NotAMessage(#[source] serde_json::Error),
    #[error("\"{0}\" is not said at this point")]
    OutOfTurn(String),
    #[error("the description of the connection is missing")]
    NoDescription,
    #[error("the description of the connection cannot be read")]
    UnfitDescription,
    #[error("only a connection that receives is made")]
    WouldSend,
    #[error("the name of the session is missing or cannot be used")]
    UnfitSession,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Signalling {
    CameraStreamer,
    Go2Rtc,
    Whep,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebRtcSession(String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FromAViewer {
    Request,
    Offer { sdp: String },
    Answer { session: WebRtcSession, sdp: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FromAStreamer {
    Offer { session: WebRtcSession, sdp: String },
    Answer { sdp: String },
    Taken,
}

#[derive(Deserialize, Serialize)]
struct Written {
    #[serde(default, rename = "type", skip_serializing_if = "String::is_empty")]
    kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sdp: Option<String>,
}

impl Signalling {
    pub const LARGEST_MESSAGE: usize = 64 * 1024;

    pub fn of(service: &str) -> Option<Self> {
        match service {
            "webrtc-camerastreamer" => Some(Self::CameraStreamer),
            "webrtc-go2rtc" => Some(Self::Go2Rtc),
            "webrtc-mediamtx" => Some(Self::Whep),
            _ => None,
        }
    }

    pub fn address(self, stream_url: &str) -> String {
        let written = stream_url.trim();
        let written = written.split('#').next().unwrap_or_default();
        let (place, query) = written.split_once('?').unwrap_or((written, ""));

        match self {
            Self::CameraStreamer => written.to_owned(),

            Self::Go2Rtc => {
                let source = query
                    .split('&')
                    .filter(|said| said.starts_with("src="))
                    .collect::<Vec<_>>()
                    .join("&");

                with_query(&door_of_go2rtc(place), &source)
            }

            Self::Whep => {
                let folder = place.trim_end_matches('/');
                let door = if folder.ends_with(&format!("/{DOOR_OF_WHEP}")) {
                    folder.to_owned()
                } else {
                    format!("{folder}/{DOOR_OF_WHEP}")
                };

                with_query(&door, query)
            }
        }
    }

    pub fn address_of(self, address: &str, session: &WebRtcSession) -> String {
        let (place, query) = address.split_once('?').unwrap_or((address, ""));

        with_query(&format!("{place}/{}", session.0), query)
    }

    pub fn starts(self) -> Option<FromAViewer> {
        (self == Self::CameraStreamer).then_some(FromAViewer::Request)
    }

    pub fn is_ended_by_the_viewer(self) -> bool {
        self == Self::Whep
    }

    pub fn kind(self) -> &'static str {
        match self {
            Self::CameraStreamer | Self::Go2Rtc => JSON,
            Self::Whep => SDP,
        }
    }
}

impl WebRtcSession {
    pub fn named(name: &str) -> Result<Self, SignallingError> {
        let is_fit = (1..=LONGEST_SESSION).contains(&name.len())
            && name
                .bytes()
                .all(|sign| sign.is_ascii_alphanumeric() || matches!(sign, b'-' | b'_'));

        if is_fit {
            Ok(Self(name.to_owned()))
        } else {
            Err(SignallingError::UnfitSession)
        }
    }

    pub fn located(location: &str) -> Result<Self, SignallingError> {
        let path = location.split(['?', '#']).next().unwrap_or_default();

        Self::named(path.rsplit('/').next().unwrap_or_default())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromAViewer {
    pub fn read(signalling: Signalling, body: &str) -> Result<Self, SignallingError> {
        if signalling == Signalling::Whep {
            return receiving(body.to_owned()).map(|sdp| Self::Offer { sdp });
        }

        let written = Written::read(body)?;

        match (signalling, written.kind.as_str()) {
            (Signalling::CameraStreamer, "request") => Ok(Self::Request),

            (Signalling::CameraStreamer, "answer") => Ok(Self::Answer {
                session: written.session()?,
                sdp: receiving(written.description()?)?,
            }),

            (Signalling::Go2Rtc, "offer") => Ok(Self::Offer {
                sdp: receiving(written.description()?)?,
            }),

            _ => Err(SignallingError::OutOfTurn(written.kind)),
        }
    }

    pub fn written(&self, signalling: Signalling) -> String {
        match self {
            Self::Offer { sdp } if signalling == Signalling::Whep => sdp.clone(),
            Self::Request => Written::saying("request", None, None),
            Self::Offer { sdp } => Written::saying("offer", None, Some(sdp)),
            Self::Answer { session, sdp } => Written::saying("answer", Some(session), Some(sdp)),
        }
    }
}

impl FromAStreamer {
    pub fn read(
        signalling: Signalling,
        to: &FromAViewer,
        body: &str,
    ) -> Result<Self, SignallingError> {
        match to {
            FromAViewer::Answer { .. } => Ok(Self::Taken),

            FromAViewer::Offer { .. } if signalling == Signalling::Whep => Ok(Self::Answer {
                sdp: readable(body.to_owned())?,
            }),

            FromAViewer::Request => {
                let written = Written::read(body)?.that_says("offer")?;

                Ok(Self::Offer {
                    session: written.session()?,
                    sdp: readable(written.description()?)?,
                })
            }

            FromAViewer::Offer { .. } => {
                let written = Written::read(body)?.that_says("answer")?;

                Ok(Self::Answer {
                    sdp: readable(written.description()?)?,
                })
            }
        }
    }

    pub fn written(&self, signalling: Signalling) -> String {
        match self {
            Self::Answer { sdp } if signalling == Signalling::Whep => sdp.clone(),
            Self::Offer { session, sdp } => Written::saying("offer", Some(session), Some(sdp)),
            Self::Answer { sdp } => Written::saying("answer", None, Some(sdp)),
            Self::Taken => "{}".to_owned(),
        }
    }
}

impl Written {
    fn read(body: &str) -> Result<Self, SignallingError> {
        serde_json::from_str(body).map_err(SignallingError::NotAMessage)
    }

    fn saying(kind: &str, session: Option<&WebRtcSession>, sdp: Option<&str>) -> String {
        serde_json::json!(Self {
            kind: kind.to_owned(),
            id: session.map(|session| session.0.clone()),
            sdp: sdp.map(str::to_owned),
        })
        .to_string()
    }

    fn that_says(self, kind: &str) -> Result<Self, SignallingError> {
        if self.kind == kind {
            Ok(self)
        } else {
            Err(SignallingError::OutOfTurn(self.kind))
        }
    }

    fn session(&self) -> Result<WebRtcSession, SignallingError> {
        WebRtcSession::named(self.id.as_deref().unwrap_or_default())
    }

    fn description(self) -> Result<String, SignallingError> {
        self.sdp.ok_or(SignallingError::NoDescription)
    }
}

fn with_query(place: &str, query: &str) -> String {
    if query.is_empty() {
        place.to_owned()
    } else {
        format!("{place}?{query}")
    }
}

fn door_of_go2rtc(place: &str) -> String {
    let path_starts = place.find("://").map_or(0, |scheme| scheme + 3);
    let (host, path) = match place[path_starts..].find('/') {
        Some(slash) => place.split_at(path_starts + slash),
        None if path_starts > 0 => (place, "/"),
        None => ("", place),
    };

    let folder = &path[..path.rfind('/').map_or(0, |slash| slash + 1)];
    let is_its_own = matches!(&path[folder.len()..], DOOR_OF_GO2RTC | SOCKET_OF_GO2RTC)
        && folder.ends_with(&format!("/{FOLDER_OF_GO2RTC}"));
    let api = if is_its_own { "" } else { FOLDER_OF_GO2RTC };

    format!("{host}{folder}{api}{DOOR_OF_GO2RTC}")
}

fn readable(sdp: String) -> Result<String, SignallingError> {
    let is_a_line = |line: &str| {
        let signs = line.as_bytes();

        signs.len() > 1
            && signs[0].is_ascii_lowercase()
            && signs[1] == b'='
            && !line.contains(char::is_control)
    };
    let is_fit = sdp.len() <= Signalling::LARGEST_MESSAGE
        && lines_of(&sdp).next() == Some("v=0")
        && lines_of(&sdp).all(is_a_line);

    if is_fit {
        Ok(sdp)
    } else {
        Err(SignallingError::UnfitDescription)
    }
}

fn receiving(sdp: String) -> Result<String, SignallingError> {
    let sdp = readable(sdp)?;

    let mut sections = 0_usize;
    let mut told = 0_usize;

    for line in lines_of(&sdp) {
        if let Some(media) = line.strip_prefix("m=") {
            if told < sections || !media.starts_with("video ") && !media.starts_with("audio ") {
                return Err(SignallingError::WouldSend);
            }

            sections += 1;
            continue;
        }

        let attribute = line
            .strip_prefix("a=")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();

        match attribute.as_str() {
            "recvonly" | "inactive" if sections > 0 => told = sections,

            "sendonly" | "sendrecv" if sections > 0 => {
                return Err(SignallingError::WouldSend);
            }

            _ => {}
        }
    }

    if sections > 0 && told == sections {
        Ok(sdp)
    } else {
        Err(SignallingError::WouldSend)
    }
}

fn lines_of(sdp: &str) -> impl Iterator<Item = &str> {
    sdp.strip_suffix('\n')
        .unwrap_or(sdp)
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
}
