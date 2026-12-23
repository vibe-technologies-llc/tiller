use serde::Deserialize;
use serde_json::{Value, json};
use tiller_protocol::calls::webcams::{AspectRatio, Rotation, Webcam, WebcamSource};

use crate::params;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    name: String,
    location: Option<String>,
    service: Option<String>,
    enabled: Option<bool>,
    icon: Option<String>,
    target_fps: Option<u32>,
    target_fps_idle: Option<u32>,
    url_stream: Option<String>,
    url_snapshot: Option<String>,
    flip_x: Option<bool>,
    flip_y: Option<bool>,
    rotation: Option<Rotation>,
    rotate: Option<Rotation>,
    aspect_ratio: Option<AspectRatio>,
    #[serde(rename = "extra_data", default)]
    extra_data: Value,
}

pub fn read(uid: &str, record: &Value) -> Option<Webcam> {
    let record: Record = params::read(record.as_object()?.clone())
        .inspect_err(|error| tracing::debug!(uid, %error, "a stored camera cannot be read"))
        .ok()?;

    let mut webcam = Webcam::new(
        record.name,
        record.url_stream.unwrap_or_default(),
        WebcamSource::Database,
        uid.to_owned(),
    );

    webcam.location = record.location.unwrap_or(webcam.location);
    webcam.service = record.service.unwrap_or(webcam.service);
    webcam.enabled = record.enabled.unwrap_or(webcam.enabled);
    webcam.icon = record.icon.unwrap_or(webcam.icon);
    webcam.target_fps = record.target_fps.unwrap_or(webcam.target_fps);
    webcam.target_fps_idle = record.target_fps_idle.unwrap_or(webcam.target_fps_idle);
    webcam.snapshot_url = record.url_snapshot.unwrap_or_default();
    webcam.flip_horizontal = record.flip_x.unwrap_or_default();
    webcam.flip_vertical = record.flip_y.unwrap_or_default();
    webcam.rotation = record.rotation.or(record.rotate).unwrap_or_default();
    webcam.aspect_ratio = record.aspect_ratio.unwrap_or_default();

    if let Value::Object(extra_data) = record.extra_data {
        webcam.extra_data = extra_data;
    }

    Some(webcam)
}

pub fn record_of(webcam: &Webcam) -> Value {
    json!({
        "name": webcam.name,
        "location": webcam.location,
        "service": webcam.service,
        "enabled": webcam.enabled,
        "icon": webcam.icon,
        "targetFps": webcam.target_fps,
        "targetFpsIdle": webcam.target_fps_idle,
        "urlStream": webcam.stream_url,
        "urlSnapshot": webcam.snapshot_url,
        "flipX": webcam.flip_horizontal,
        "flipY": webcam.flip_vertical,
        "rotation": webcam.rotation,
        "aspectRatio": webcam.aspect_ratio,
        "extra_data": webcam.extra_data,
    })
}
