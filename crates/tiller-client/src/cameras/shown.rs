use std::time::Duration;

use tiller_protocol::calls::{
    cameras::{Camera, CameraPhase, CameraSettings, FrameSize, RunningCamera, ShownAs},
    webcams::{Signalling, Webcam},
};

use super::{CameraPlace, CameraStand, CameraTurn, Onlooker, place::needs_the_paths};
use crate::{Session, Tone, calendar::date_and_time, format, readable::readable};

const LONGEST_NAME: usize = 64;
const USUAL_SHAPE: (u32, u32) = (16, 9);
const FASTEST_STILLS: u32 = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CameraFeed {
    Video {
        path: String,
    },
    Pictures {
        stream: CameraPlace,
        still: Option<CameraPlace>,
    },
    Stills {
        still: CameraPlace,
        every: Duration,
    },
    Played {
        address: CameraPlace,
    },
    WebRtc {
        signalling: Signalling,
        address: CameraPlace,
    },
    Unseen {
        words: String,
        link: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownCamera {
    pub uid: String,
    pub name: String,
    pub is_ours: bool,
    pub is_on: bool,
    pub feed: CameraFeed,
    pub shape: (u32, u32),
    pub turn: CameraTurn,
    pub state: String,
    pub tone: Tone,
    pub trouble: Option<String>,
    pub is_without_video: bool,
    pub snapshot: Option<CameraPlace>,
}

impl ShownCamera {
    pub const FULL_SIZE: &str = "Full size";
    pub const SNAPSHOT: &str = "Take a snapshot";
    pub const SETTINGS: &str = "Settings";
    pub const LINK: &str = "Open it at its own address";
    pub const OPEN_THE_PICTURE: &str = "Open its picture";
    pub const SNAPSHOT_NOT_SAVED: &str = "The snapshot was not saved";
    pub const RESTS: &str = "It rests while nobody looks.";
    pub const STILLS_INSTEAD: Duration = Duration::from_secs(1);
    pub const LONGEST_FOR_A_STILL: Duration = Duration::from_secs(12);

    pub fn all(session: &Session, onlooker: &Onlooker) -> Vec<Self> {
        let cameras = session.cameras();
        let webcams = cameras.webcams();

        let listed = webcams
            .iter()
            .filter_map(|webcam| match cameras.ours_called(&webcam.uid) {
                Some(camera) => Some(ours(session, camera, onlooker)),

                None => cameras
                    .of_others()
                    .any(|other| other.uid == webcam.uid)
                    .then(|| of_another(session, webcam, onlooker)),
            });
        let unlisted = cameras
            .ours()
            .iter()
            .filter(|camera| webcams.iter().all(|webcam| webcam.uid != camera.uid))
            .map(|camera| ours(session, camera, onlooker));

        listed.chain(unlisted).collect()
    }

    pub fn first(session: &Session, onlooker: &Onlooker) -> Option<Self> {
        Self::all(session, onlooker)
            .into_iter()
            .find(|camera| camera.is_on)
    }

    pub fn called(session: &Session, uid: &str, onlooker: &Onlooker) -> Option<Self> {
        Self::all(session, onlooker)
            .into_iter()
            .find(|camera| camera.uid == uid)
    }

    pub fn shows_something(&self) -> bool {
        !matches!(self.feed, CameraFeed::Unseen { .. })
    }

    pub fn in_words(&self) -> String {
        format!("What the camera {} sees", self.name)
    }

    pub fn spoken(&self, deed: &str) -> String {
        format!("{deed}, {}", self.name)
    }

    pub fn settings_in_words(&self) -> String {
        format!("Settings of {}", self.name)
    }

    pub fn name_of_a_snapshot(
        &self,
        now: Duration,
        seconds_east: impl Fn(Duration) -> i32,
    ) -> String {
        let name: String = self
            .name
            .chars()
            .map(|sign| {
                if r#"/\:*?"<>|"#.contains(sign) {
                    '-'
                } else {
                    sign
                }
            })
            .collect();

        format!("{name} {}.jpg", date_and_time(now, seconds_east))
    }
}

fn ours(session: &Session, camera: &Camera, onlooker: &Onlooker) -> ShownCamera {
    let settings = session.cameras().settings_as_changed(camera);
    let is_on = settings.enabled;
    let is_old = session.cameras().is_old();
    let standing = &camera.standing;

    let trouble = standing
        .trouble
        .as_deref()
        .filter(|_| is_on && !is_old)
        .map(format::sentence);
    let is_running = matches!(standing.phase, CameraPhase::Starting | CameraPhase::Live);

    let is_without_video = is_running && trouble.is_some();
    let feed = feed_of_ours(camera, &settings, onlooker);
    let gave_up = || {
        onlooker
            .why_the_video_was_given_up(&camera.uid)
            .filter(|_| matches!(feed, CameraFeed::Pictures { .. }))
            .map(|why| format!("Shown as pictures. {why}"))
    };

    let (state, tone) = if is_on && is_old {
        ("Not known without a connection".to_owned(), Tone::Quiet)
    } else if is_on {
        match standing.phase {
            CameraPhase::Off | CameraPhase::Resting => {
                ("Rests until somebody looks".to_owned(), Tone::Quiet)
            }

            CameraPhase::Starting => ("Starting".to_owned(), Tone::Quiet),
            CameraPhase::Live => (live(standing.running.as_ref()), Tone::Good),
            CameraPhase::TryingAgain => ("Trying again".to_owned(), Tone::Warning),
        }
    } else {
        ("Switched off".to_owned(), Tone::Quiet)
    };

    ShownCamera {
        uid: camera.uid.clone(),
        name: settings.name.as_str().to_owned(),
        is_ours: true,
        is_on,
        shape: shape_of(standing.running.as_ref(), &settings),
        turn: turn_of(&settings),
        state,
        tone,
        trouble: trouble.or_else(gave_up),
        is_without_video,
        feed,
        snapshot: is_on.then(|| CameraPlace::AtTheServer(camera.snapshot_url.clone())),
    }
}

fn feed_of_ours(camera: &Camera, settings: &CameraSettings, onlooker: &Onlooker) -> CameraFeed {
    if !settings.enabled {
        return CameraFeed::Unseen {
            words: "It is switched off.".to_owned(),
            link: None,
        };
    }

    let wants_video = match settings.shown_as {
        ShownAs::Automatic => camera.best_shown_as == ShownAs::Video,
        ShownAs::Pictures => false,
        ShownAs::Video => true,
    };

    if wants_video && onlooker.can_see_the_video_of(&camera.uid) {
        CameraFeed::Video {
            path: camera.video_url.clone(),
        }
    } else {
        CameraFeed::Pictures {
            stream: CameraPlace::AtTheServer(camera.stream_url.clone()),
            still: Some(CameraPlace::AtTheServer(camera.snapshot_url.clone())),
        }
    }
}

fn of_another(session: &Session, webcam: &Webcam, onlooker: &Onlooker) -> ShownCamera {
    let place = |written: &str| CameraPlace::of(written, session.cameras().paths(), onlooker);
    let snapshot = place(&webcam.snapshot_url).filter(|place| !place.is_kept_from(onlooker));

    let waits = Way::of(&webcam.service).is_webrtc()
        && needs_the_paths(&webcam.stream_url)
        && session.cameras().waits_for_the_paths();

    let feed = if waits {
        CameraFeed::Unseen {
            words: CameraStand::Coming.words().to_owned(),
            link: None,
        }
    } else {
        feed_of_another(
            webcam,
            place(&webcam.stream_url),
            place(&stream_address(webcam)),
            snapshot.clone(),
            onlooker,
        )
    };
    let is_seen = waits || !matches!(feed, CameraFeed::Unseen { .. });
    let is_instead = is_instead(webcam, &feed);

    ShownCamera {
        uid: webcam.uid.clone(),
        name: readable(&webcam.name, LONGEST_NAME),
        is_ours: false,
        is_on: true,
        shape: shape_written(webcam.aspect_ratio.as_str()),
        turn: CameraTurn {
            rotation: webcam.rotation,
            is_mirrored_across: webcam.flip_horizontal,
            is_mirrored_down: webcam.flip_vertical,
        },
        state: if is_seen {
            "From another streamer".to_owned()
        } else {
            "Not shown here".to_owned()
        },
        tone: Tone::Quiet,
        trouble: is_instead.then(|| {
            onlooker
                .why_the_video_was_given_up(&webcam.uid)
                .map_or_else(
                    || "Shown as single pictures, since its video cannot be shown here.".to_owned(),
                    |why| format!("Shown as single pictures. {why}"),
                )
        }),
        is_without_video: false,
        feed,
        snapshot,
    }
}

fn feed_of_another(
    webcam: &Webcam,
    written: Option<CameraPlace>,
    stream: Option<CameraPlace>,
    still: Option<CameraPlace>,
    onlooker: &Onlooker,
) -> CameraFeed {
    let way = Way::of(&webcam.service);
    let link = written.map(|written| written.address().to_owned());
    let unseen = |words: &str| CameraFeed::Unseen {
        words: words.to_owned(),
        link: link.clone(),
    };

    let is_kept_out = stream
        .as_ref()
        .is_some_and(|stream| stream.is_kept_from(onlooker));

    if is_kept_out && !(way.is_webrtc() && still.is_some()) {
        return unseen(
            "This page is protected by https and the camera is not, so the browser keeps it out. At \
             home, at the printer's own address, it is shown.",
        );
    }

    let stills = |still: CameraPlace, every| CameraFeed::Stills { still, every };
    let at_its_pace = Duration::from_secs(1) / webcam.target_fps.clamp(1, FASTEST_STILLS);

    match (way, stream, still) {
        (Way::Stills, _, Some(still)) => stills(still, at_its_pace),

        (Way::Pictures | Way::Stills, Some(stream), still) => {
            CameraFeed::Pictures { stream, still }
        }

        (Way::Played, Some(address), _) if onlooker.plays_addresses => {
            CameraFeed::Played { address }
        }

        (Way::Playlist, Some(address), _) if onlooker.plays_playlists => {
            CameraFeed::Played { address }
        }

        (Way::WebRtc(Some(signalling)), Some(address), _)
            if !is_kept_out && onlooker.can_see_webrtc_of(&webcam.uid) =>
        {
            CameraFeed::WebRtc {
                signalling,
                address,
            }
        }

        (_, _, Some(still)) => stills(still, ShownCamera::STILLS_INSTEAD),

        (Way::Played, Some(_), None) => unseen(Onlooker::UNKNOWN_VIDEO),

        (Way::Pictures | Way::Stills | Way::Played | Way::WebRtc(Some(_)), None, None) => {
            unseen("It was set up without an address that can be asked.")
        }

        (Way::Playlist, _, None) => unseen("Its kind of video (HLS) cannot be played here."),
        (Way::WebRtc(None), _, None) => unseen("Its kind of WebRTC is not known here."),

        (Way::WebRtc(Some(_)), Some(_), None) => unseen(
            onlooker
                .why_the_video_was_given_up(&webcam.uid)
                .unwrap_or("It speaks WebRTC only, which cannot be shown here."),
        ),

        (Way::Page, _, None) => unseen("It is a page of its own."),
        (Way::Unknown, _, None) => unseen("Its kind of video is not known here."),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Pictures,
    Stills,
    Played,
    Playlist,
    Page,
    WebRtc(Option<Signalling>),
    Unknown,
}

impl Way {
    fn of(service: &str) -> Self {
        match service {
            "mjpegstreamer" | "uv4l-mjpeg" => Self::Pictures,
            "mjpegstreamer-adaptive" => Self::Stills,
            "ipstream" => Self::Played,
            "hlsstream" => Self::Playlist,
            "iframe" => Self::Page,
            service if service.starts_with("webrtc") => Self::WebRtc(Signalling::of(service)),
            _ => Self::Unknown,
        }
    }

    fn is_webrtc(self) -> bool {
        matches!(self, Self::WebRtc(_))
    }
}

fn stream_address(webcam: &Webcam) -> String {
    Signalling::of(&webcam.service).map_or_else(
        || webcam.stream_url.clone(),
        |signalling| signalling.address(&webcam.stream_url),
    )
}

fn is_instead(webcam: &Webcam, feed: &CameraFeed) -> bool {
    Way::of(&webcam.service) != Way::Stills && matches!(feed, CameraFeed::Stills { .. })
}

fn live(running: Option<&RunningCamera>) -> String {
    let Some(running) = running else {
        return "Live".to_owned();
    };
    let size = running
        .size
        .map(|size| format!(", {}", size_in_words(size)));

    format!(
        "Live{}, {:.0} a second",
        size.unwrap_or_default(),
        running.frame_rate
    )
}

pub(super) fn size_in_words(size: FrameSize) -> String {
    format!("{} × {}", size.width(), size.height())
}

fn shape_of(running: Option<&RunningCamera>, settings: &CameraSettings) -> (u32, u32) {
    running
        .and_then(|running| running.size)
        .or(settings.size)
        .map_or(USUAL_SHAPE, |size| (size.width(), size.height()))
}

fn shape_written(ratio: &str) -> (u32, u32) {
    ratio
        .split_once(':')
        .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
        .filter(|(width, height)| (1..=1000).contains(width) && (1..=1000).contains(height))
        .unwrap_or(USUAL_SHAPE)
}

fn turn_of(settings: &CameraSettings) -> CameraTurn {
    CameraTurn {
        rotation: settings.rotation,
        is_mirrored_across: settings.flip_horizontal,
        is_mirrored_down: settings.flip_vertical,
    }
}
