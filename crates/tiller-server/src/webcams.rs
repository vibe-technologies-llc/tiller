pub mod reach;
mod stored;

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
    Access, ApiError, App, Visitor,
    cameras::{
        address::{is_ours, with_token},
        kept,
    },
    way_out::Answered,
};

pub const NAMESPACE: &str = "webcams";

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

    if webcams.iter().any(|webcam| is_ours(&webcam.stream_url)) {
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
                    .map(|webcam| seen_by(visitor, webcam.clone(), app.access(), now))
                    .collect(),
            },
        })
    });
}

pub fn seen_by(visitor: &Visitor, webcam: Webcam, access: &Access, now: SystemTime) -> Webcam {
    let token = is_ours(&webcam.stream_url)
        .then(|| access.camera_token(visitor, &webcam.uid, now))
        .flatten();

    let addressed = |address: String| {
        if !is_ours(&address) {
            return address;
        }

        let whole = format!("{}{address}", visitor.came_to().unwrap_or_default());

        match &token {
            Some(token) => with_token(&whole, token),
            None => whole,
        }
    };

    Webcam {
        stream_url: addressed(webcam.stream_url),
        snapshot_url: addressed(webcam.snapshot_url),
        ..webcam
    }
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
