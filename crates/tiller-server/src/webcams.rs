pub mod reach;
mod stored;
pub mod written_back;

use std::{collections::HashSet, time::SystemTime};

use hyper::StatusCode;
use serde_json::{Map, Value};
use tiller_config::{Config, WebcamSection};
use tiller_protocol::{
    Notification,
    calls::webcams::{Webcam, WebcamList, WebcamSource},
};
use tiller_store::{BroughtItem, KeyPath, Namespace, Store, StoreError};
use tokio::time::{Instant, timeout};
use uuid::Uuid;

use crate::{
    ApiError, App, Visitor,
    access::CameraSeen,
    cameras::{
        address::{is_ours, path_of, with_hls_token, with_token},
        kept,
        playlist::{self, Resource},
        streamers::PassedOnHere,
    },
    way_out::Answered,
};

pub const NAMESPACE: &str = "webcams";
const SERVICES_SEEN_WITH_ONE_REQUEST: [&str; 4] = [
    "ipstream",
    "mjpegstreamer",
    "mjpegstreamer-adaptive",
    "uv4l-mjpeg",
];

pub async fn all(app: &App) -> Result<Vec<Webcam>, ApiError> {
    let shared = app.clone();

    app.store()
        .read(move |store| Ok(known(shared.config(), store)?))
        .await
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fresh {
    Lately,
    TakenAfter(Instant),
}

pub async fn snapshot(app: &App, largest: usize) -> Option<Vec<u8>> {
    let known = all(app)
        .await
        .inspect_err(|error| tracing::warn!(%error, "the cameras were not read"))
        .ok()?;

    picture_of(app, with_pictures(app, &known, "")?, largest, Fresh::Lately).await
}

pub fn with_pictures<'a>(app: &App, known: &'a [Webcam], wanted: &str) -> Option<&'a Webcam> {
    known
        .iter()
        .filter(|webcam| wanted.is_empty() || webcam.name == wanted || webcam.uid == wanted)
        .find(|webcam| {
            webcam.enabled
                && !webcam.snapshot_url.is_empty()
                && (is_ours(&webcam.snapshot_url)
                    || !reach::leads_back_to_us(&webcam.snapshot_url, app.config()))
        })
}

pub async fn picture_of(
    app: &App,
    camera: &Webcam,
    largest: usize,
    fresh: Fresh,
) -> Option<Vec<u8>> {
    if is_ours(&camera.snapshot_url) {
        return out_of_our_own(app, &camera.uid, fresh)
            .await
            .filter(|picture| picture.len() <= largest);
    }

    let address = reach::resolved(&camera.snapshot_url, &app.config().cameras.paths);
    let (origin, request) = reach::request_for(&address)?;

    let answered = app
        .host()
        .way_out()
        .send(
            &origin,
            request,
            Vec::new(),
            largest,
            app.limits().camera_picture,
        )
        .await
        .inspect_err(|error| tracing::warn!(%error, "a camera gave no picture"))
        .ok()?;

    match answered {
        Answered {
            status: StatusCode::OK,
            body,
            ..
        } => body.ok(),
        Answered { .. } => None,
    }
}

async fn out_of_our_own(app: &App, uid: &str, fresh: Fresh) -> Option<Vec<u8>> {
    let engine = app.cameras().engine();
    let picture = async {
        match fresh {
            Fresh::Lately => engine.snapshot(uid).await,
            Fresh::TakenAfter(moment) => engine.snapshot_after(uid, moment).await,
        }
    };

    let taken = timeout(app.limits().camera_picture, picture)
        .await
        .inspect_err(|_| tracing::warn!("a camera of ours gave no picture in time"))
        .ok()?;

    taken
        .inspect_err(|error| tracing::warn!(%error, "a camera of ours gave no picture"))
        .ok()
        .map(|picture| picture.jpeg.to_vec())
}

pub fn known(config: &Config, store: &Store) -> Result<Vec<Webcam>, StoreError> {
    let mut webcams = config
        .webcam
        .iter()
        .map(|(name, section)| configured(name, section))
        .collect::<Vec<_>>();

    let mut names = webcams
        .iter()
        .map(|webcam| webcam.name.clone())
        .collect::<HashSet<_>>();

    let ours = kept::all(store)?;
    let ours = ours.iter().map(|(uid, kept)| kept.as_webcam(uid));

    let mut added = ours
        .chain(
            records(store)?
                .iter()
                .filter_map(|(uid, record)| stored::read(uid, record)),
        )
        .filter(|webcam| names.insert(webcam.name.clone()))
        .collect::<Vec<_>>();

    added.sort_by_cached_key(|webcam| webcam.name.to_lowercase());
    webcams.append(&mut added);

    Ok(webcams)
}

pub fn announce(app: &App, store: &Store) -> Result<(), StoreError> {
    let webcams = known(app.config(), store)?;

    tell(app, &webcams, |_| true);

    Ok(())
}

pub fn renew_addresses(app: &App, store: &Store) -> Result<(), StoreError> {
    let webcams = known(app.config(), store)?;

    if webcams.iter().any(|webcam| may_carry_a_token(app, webcam)) {
        tell(app, &webcams, |visitor| {
            app.access().needs_camera_tokens(visitor)
        });
    }

    Ok(())
}

fn tell(app: &App, webcams: &[Webcam], concerns: impl Fn(&Visitor) -> bool) {
    let now = SystemTime::now();

    app.notify_each(|visitor| {
        concerns(visitor).then(|| Notification::WebcamsChanged {
            list: WebcamList {
                webcams: webcams
                    .iter()
                    .map(|webcam| seen_by(app, visitor, webcam.clone(), now))
                    .collect(),
            },
        })
    });
}

pub fn seen_by(app: &App, visitor: &Visitor, webcam: Webcam, now: SystemTime) -> Webcam {
    if is_ours(&webcam.stream_url) {
        return one_of_ours_seen_by(app, visitor, webcam, now);
    }

    let told = |address: &str, hls: bool| {
        let site = visitor.came_to()?;
        let here = passed_on_here(app, visitor, address)?;
        let whole = format!("{site}{}", here.path_and_query);

        if hls {
            let address = here.path_and_query.split('#').next()?;
            let (path, query) = address.split_once('?').unwrap_or((address, ""));

            if !playlist::safe_path(path) || !playlist::safe_query(query) {
                return None;
            }

            let seen = CameraSeen::Hls(Resource::Playlist, path, &here.streamer);
            let token = app.access().camera_token(visitor, seen, now)?;

            Some(with_hls_token(&whole, &token))
        } else {
            let seen = CameraSeen::AtAStreamer(&here.streamer);
            let token = app.access().camera_token(visitor, seen, now)?;

            Some(with_token(&whole, &token))
        }
    };

    let stream_url = match webcam.service.as_str() {
        "hlsstream" => told(&webcam.stream_url, true),

        service if SERVICES_SEEN_WITH_ONE_REQUEST.contains(&service) => {
            told(&webcam.stream_url, false)
        }

        _ => None,
    };
    let snapshot_url = told(&webcam.snapshot_url, false);

    Webcam {
        stream_url: stream_url.unwrap_or(webcam.stream_url),
        snapshot_url: snapshot_url.unwrap_or(webcam.snapshot_url),
        ..webcam
    }
}

pub fn passed_on_here(app: &App, visitor: &Visitor, address: &str) -> Option<PassedOnHere> {
    let path = path_of(address);
    let is_whole = path != address;

    if is_whole && address.strip_suffix(path)? != visitor.came_to()? {
        return None;
    }

    PassedOnHere::of(path, &app.config().cameras.paths)
}

fn one_of_ours_seen_by(app: &App, visitor: &Visitor, webcam: Webcam, now: SystemTime) -> Webcam {
    let token = app
        .access()
        .camera_token(visitor, CameraSeen::Ours(&webcam.uid), now);

    let addressed = |address: &str| {
        let whole = format!("{}{address}", visitor.came_to().unwrap_or_default());

        match &token {
            Some(token) => with_token(&whole, token),
            None => whole,
        }
    };

    Webcam {
        stream_url: addressed(&webcam.stream_url),
        snapshot_url: addressed(&webcam.snapshot_url),
        ..webcam
    }
}

fn may_carry_a_token(app: &App, webcam: &Webcam) -> bool {
    let is_passed_on =
        |address| PassedOnHere::of(path_of(address), &app.config().cameras.paths).is_some();

    is_ours(&webcam.stream_url)
        || is_passed_on(&webcam.stream_url)
        || is_passed_on(&webcam.snapshot_url)
}

pub fn save(store: &Store, webcam: &Webcam) -> Result<(), StoreError> {
    store.insert(
        &Namespace::parse(NAMESPACE)?,
        &key_of(&webcam.uid)?,
        &stored::record_of(webcam),
    )
}

pub fn remove(store: &Store, uid: &str) -> Result<(), StoreError> {
    store.remove(&Namespace::parse(NAMESPACE)?, &key_of(uid)?)?;

    Ok(())
}

pub fn as_stored(webcam: &Webcam) -> Result<BroughtItem, StoreError> {
    Ok(BroughtItem {
        namespace: Namespace::parse(NAMESPACE)?,
        key: key_of(&webcam.uid)?,
        value: stored::record_of(webcam),
    })
}

fn key_of(uid: &str) -> Result<KeyPath, StoreError> {
    KeyPath::listed(vec![uid.to_owned()])
}

fn records(store: &Store) -> Result<Map<String, Value>, StoreError> {
    match store.whole(&Namespace::parse(NAMESPACE)?) {
        Err(StoreError::NamespaceMissing(_)) => Ok(Map::new()),
        records => records,
    }
}

fn configured(name: &str, section: &WebcamSection) -> Webcam {
    let uid = Uuid::new_v5(&Uuid::NAMESPACE_OID, format!("webcam.{name}").as_bytes());

    Webcam {
        snapshot_url: section.snapshot_url.clone(),
        location: section.location.clone(),
        service: section.service.clone(),
        enabled: section.enabled,
        icon: section.icon.clone(),
        target_fps: section.target_fps,
        target_fps_idle: section.target_fps_idle,
        flip_horizontal: section.flip_horizontal,
        flip_vertical: section.flip_vertical,
        rotation: section.rotation,
        aspect_ratio: section.aspect_ratio.clone(),
        ..Webcam::new(
            name.to_owned(),
            section.stream_url.clone(),
            WebcamSource::Config,
            uid.to_string(),
        )
    }
}
