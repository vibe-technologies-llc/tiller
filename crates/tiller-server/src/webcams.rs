mod stored;

use std::collections::HashSet;

use serde_json::{Map, Value};
use tiller_config::{Config, WebcamSection};
use tiller_protocol::{
    Notification,
    calls::webcams::{Webcam, WebcamList, WebcamSource},
};
use tiller_store::{KeyPath, Namespace, Store, StoreError};
use uuid::Uuid;

use crate::{ApiError, App, Visitor, cameras::kept};

const NAMESPACE: &str = "webcams";
const FOLDER_OF_OURS: &str = "/tiller/camera/";

pub async fn all(app: &App) -> Result<Vec<Webcam>, ApiError> {
    let shared = app.clone();

    app.store()
        .read(move |store| Ok(known(shared.config(), store)?))
        .await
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

    app.notify_each(|visitor| Notification::WebcamsChanged {
        list: WebcamList {
            webcams: webcams
                .iter()
                .map(|webcam| seen_by(visitor, webcam.clone()))
                .collect(),
        },
    });

    Ok(())
}

pub fn seen_by(visitor: &Visitor, webcam: Webcam) -> Webcam {
    let addressed = |address: String| match visitor.came_to() {
        Some(site) if is_ours(&address) => format!("{site}{address}"),
        _ => address,
    };

    Webcam {
        stream_url: addressed(webcam.stream_url),
        snapshot_url: addressed(webcam.snapshot_url),
        ..webcam
    }
}

fn is_ours(address: &str) -> bool {
    address.starts_with(FOLDER_OF_OURS)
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
