use serde_json::{Map, Value};
use tiller_protocol::calls::{timelapse::TimelapseSettings, webcams::Webcam};
use tiller_store::{KeyPath, Namespace, Store, StoreError};

use crate::{ApiError, params};

pub const NAMESPACE: &str = "timelapse";

pub const KEY: &str = "config";
const NEVER_GIVEN_TO_FFMPEG: [&str; 2] = ["pixelformat", "extraoutputparams"];
const TOLD_BY_THE_CAMERA: [&str; 4] = ["snapshoturl", "rotation", "flip_x", "flip_y"];
const BLOCKED: &str = "blockedsettings";
const LONGEST_TEXT: usize = 256;

pub fn kept_in(store: &Store) -> TimelapseSettings {
    let kept = written_in(store)
        .inspect_err(|error| tracing::warn!(%error, "the time-lapse settings were not read"))
        .unwrap_or_default();

    kept.into_iter()
        .filter(|(setting, _)| can_be_changed(setting))
        .fold(
            TimelapseSettings::default(),
            |settings, (setting, value)| {
                with(&settings, Map::from_iter([(setting.clone(), value)]))
                .inspect_err(|error| {
                    tracing::warn!(%error, setting, "a time-lapse setting is left at its default");
                })
                .unwrap_or(settings)
            },
        )
}

pub fn change(
    store: &Store,
    settings: &TimelapseSettings,
    mut asked: Map<String, Value>,
) -> Result<TimelapseSettings, ApiError> {
    let known = fields_of(settings)?;

    asked.retain(|setting, value| {
        known.contains_key(setting) && can_be_changed(setting) && !value.is_null()
    });

    let names = asked.keys().cloned().collect::<Vec<_>>();

    let changed = with(settings, asked)?;

    let mut now = fields_of(&changed)?;
    let mut written = written_in(store)?;

    for name in names {
        if let Some(value) = now.remove(&name) {
            written.insert(name, value);
        }
    }

    store.insert(&Namespace::parse(NAMESPACE)?, &key()?, &written.into())?;

    Ok(changed)
}

pub fn as_a_setting(setting: &str, written: &str) -> Option<Result<Value, ApiError>> {
    let asked = Map::from_iter([(setting.to_owned(), Value::from(written))]);
    let known = fields_of(&TimelapseSettings::default()).ok()?;

    if !known.contains_key(setting) || !can_be_changed(setting) {
        return None;
    }

    let read = with(&TimelapseSettings::default(), asked)
        .and_then(|settings| Ok(fields_of(&settings)?.remove(setting).unwrap_or_default()));

    Some(read)
}

pub fn as_told(settings: &TimelapseSettings, camera: Option<&Webcam>) -> TimelapseSettings {
    let mut told = settings.clone();

    told.blockedsettings = NEVER_GIVEN_TO_FFMPEG.map(str::to_owned).to_vec();

    if let Some(camera) = camera {
        told.snapshoturl.clone_from(&camera.snapshot_url);
        told.rotation = camera.rotation;
        told.flip_x = camera.flip_horizontal;
        told.flip_y = camera.flip_vertical;
    }

    told
}

fn with(
    settings: &TimelapseSettings,
    asked: Map<String, Value>,
) -> Result<TimelapseSettings, ApiError> {
    let mut fields = fields_of(settings)?;

    fields.extend(asked);

    let changed = params::read::<TimelapseSettings>(fields)?;

    changed.refuse_what_is_out_of_range()?;

    for (setting, text) in [
        ("camera", &changed.camera),
        ("time_format_code", &changed.time_format_code),
    ] {
        if text.len() > LONGEST_TEXT {
            return Err(ApiError::TimelapseTextTooLong(setting));
        }
    }

    Ok(changed)
}

fn can_be_changed(setting: &str) -> bool {
    setting != BLOCKED
        && !NEVER_GIVEN_TO_FFMPEG.contains(&setting)
        && !TOLD_BY_THE_CAMERA.contains(&setting)
}

fn fields_of(settings: &TimelapseSettings) -> Result<Map<String, Value>, StoreError> {
    match serde_json::to_value(settings)? {
        Value::Object(fields) => Ok(fields),
        _ => Ok(Map::new()),
    }
}

fn written_in(store: &Store) -> Result<Map<String, Value>, StoreError> {
    match store.get(&Namespace::parse(NAMESPACE)?, &key()?) {
        Ok(Value::Object(written)) => Ok(written),

        Ok(_) | Err(StoreError::NamespaceMissing(_) | StoreError::KeyMissing { .. }) => {
            Ok(Map::new())
        }

        Err(error) => Err(error),
    }
}

fn key() -> Result<KeyPath, StoreError> {
    KeyPath::listed(vec![KEY.to_owned()])
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tiller_store::Bounds;

    use super::*;

    fn asked(value: Value) -> Map<String, Value> {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn only_what_was_changed_is_written_and_read_again() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path(), Bounds::default()).unwrap();

        let settings = kept_in(&store);

        assert_eq!(settings, TimelapseSettings::default());

        let changed = change(
            &store,
            &settings,
            asked(json!({
                "enabled": "true",
                "output_framerate": "25",
                "park_time": 1,
                "extraoutputparams": "-f lavfi",
                "snapshoturl": "http://elsewhere.lan/",
                "nonsense": 3,
            })),
        )
        .unwrap();

        assert!(changed.enabled);
        assert_eq!(changed.output_framerate, 25);
        assert_eq!(changed.extraoutputparams, "");
        assert_eq!(changed.snapshoturl, "");
        assert_eq!(kept_in(&store), changed);
        assert_eq!(
            Value::from(written_in(&store).unwrap()),
            json!({"enabled": true, "output_framerate": 25, "park_time": 1.0})
        );
    }

    #[test]
    fn one_setting_that_cannot_be_read_costs_no_other() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path(), Bounds::default()).unwrap();
        let written = json!({
            "enabled": true,
            "mode": "sideways",
            "park_time": 9000,
            "output_framerate": 24,
            "of_a_later_version": 1,
        });

        store
            .insert(
                &Namespace::parse(NAMESPACE).unwrap(),
                &key().unwrap(),
                &written,
            )
            .unwrap();

        let settings = kept_in(&store);

        assert_eq!(
            settings,
            TimelapseSettings {
                enabled: true,
                output_framerate: 24,
                ..TimelapseSettings::default()
            }
        );
    }
}
