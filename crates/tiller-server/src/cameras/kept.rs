use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tiller_protocol::calls::{
    cameras::{CameraName, CameraSettings, CameraSource, FrameRate, snapshot_path, stream_path},
    webcams::{AspectRatio, Webcam, WebcamSource},
};
use tiller_store::{KeyPath, Namespace, Store, StoreError};

use crate::ApiError;

const NAMESPACE: &str = "cameras";

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct KeptCamera {
    pub settings: CameraSettings,
    #[serde(default)]
    shown: KeptForOthers,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
struct KeptForOthers {
    location: String,
    service: String,
    icon: String,
    aspect_ratio: AspectRatio,
    extra_data: Map<String, Value>,
}

impl Default for KeptForOthers {
    fn default() -> Self {
        Self::in_a(Webcam::new(
            String::new(),
            String::new(),
            WebcamSource::Database,
            String::new(),
        ))
    }
}

impl KeptForOthers {
    fn in_a(webcam: Webcam) -> Self {
        Self {
            location: webcam.location,
            service: webcam.service,
            icon: webcam.icon,
            aspect_ratio: webcam.aspect_ratio,
            extra_data: webcam.extra_data,
        }
    }
}

impl KeptCamera {
    pub fn new(settings: CameraSettings) -> Self {
        Self {
            settings,
            shown: KeptForOthers::default(),
        }
    }

    pub fn with(self, settings: CameraSettings) -> Self {
        Self { settings, ..self }
    }

    pub fn as_webcam(&self, uid: &str) -> Webcam {
        let Self { settings, shown } = self;
        let frame_rate = settings.frame_rate.get();

        Webcam {
            name: settings.name.as_str().to_owned(),
            location: shown.location.clone(),
            service: shown.service.clone(),
            enabled: settings.enabled,
            icon: shown.icon.clone(),
            target_fps: frame_rate,
            target_fps_idle: settings.idle_frame_rate.map_or(frame_rate, FrameRate::get),
            stream_url: stream_path(uid),
            snapshot_url: snapshot_path(uid),
            flip_horizontal: settings.flip_horizontal,
            flip_vertical: settings.flip_vertical,
            rotation: settings.rotation,
            aspect_ratio: shown.aspect_ratio.clone(),
            extra_data: shown.extra_data.clone(),
            source: WebcamSource::Database,
            uid: uid.to_owned(),
        }
    }

    pub fn edited_as(self, webcam: Webcam) -> Result<Self, ApiError> {
        let before = self.as_webcam(&webcam.uid);

        if path_of(&webcam.stream_url) != before.stream_url
            || path_of(&webcam.snapshot_url) != before.snapshot_url
        {
            return Err(ApiError::AddressIsOurs(before.name));
        }

        let idle_frame_rate = if webcam.target_fps_idle == before.target_fps_idle {
            self.settings.idle_frame_rate
        } else {
            Some(FrameRate::nearest(webcam.target_fps_idle))
        };

        Ok(Self {
            settings: CameraSettings {
                name: CameraName::try_from(webcam.name.clone())?,
                enabled: webcam.enabled,
                frame_rate: FrameRate::nearest(webcam.target_fps),
                idle_frame_rate,
                rotation: webcam.rotation,
                flip_horizontal: webcam.flip_horizontal,
                flip_vertical: webcam.flip_vertical,
                ..self.settings
            },
            shown: KeptForOthers::in_a(webcam),
        })
    }

    pub fn is_the_same_camera_as(&self, source: &CameraSource) -> bool {
        self.settings.source.is_the_same_camera_as(source)
    }
}

fn path_of(address: &str) -> &str {
    address
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|start| &rest[start..]))
        .unwrap_or(address)
}

pub fn all(store: &Store) -> Result<BTreeMap<String, KeptCamera>, StoreError> {
    let records = match store.whole(&Namespace::parse(NAMESPACE)?) {
        Err(StoreError::NamespaceMissing(_)) => Map::new(),
        records => records?,
    };

    Ok(records
        .into_iter()
        .filter_map(|(uid, record)| {
            let kept = serde_json::from_value(record)
                .inspect_err(|error| {
                    tracing::warn!(
                        uid,
                        line = error.line(),
                        "a camera kept here is not understood"
                    );
                })
                .ok()?;

            Some((uid, kept))
        })
        .collect())
}

pub fn save(store: &Store, uid: &str, kept: &KeptCamera) -> Result<(), ApiError> {
    let record = serde_json::to_value(kept).map_err(ApiError::UnwritableReply)?;

    store.insert(&Namespace::parse(NAMESPACE)?, &key_of(uid)?, &record)?;

    Ok(())
}

pub fn remove(store: &Store, uid: &str) -> Result<(), StoreError> {
    store.remove(&Namespace::parse(NAMESPACE)?, &key_of(uid)?)?;

    Ok(())
}

fn key_of(uid: &str) -> Result<KeyPath, StoreError> {
    KeyPath::listed(vec![uid.to_owned()])
}
