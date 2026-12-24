use std::time::Duration;

use serde_json::{Map, Value, json};
use tiller_config::PurgeSection;
use tiller_files::RelativePath;
use tiller_macros::{Area, LoadedConfig, MeasuredFile, PURGE_OBJECT, handover, purge_as_installed};
use tiller_protocol::calls::files::{GcodeMetadata, LayerBounds};
use tokio::time::timeout;

use crate::{ApiError, App, gcodes::record::Record, klippers_config::loaded};

const PURGE_MACRO: &str = "TILLER_PURGE";
const PURGE_SECTION: &str = "purge";

pub struct Handover(Option<String>);

impl Handover {
    pub async fn prepare(app: &App, file: &RelativePath) -> Self {
        if variables_of_the_macro(app, |_| ()).is_none() {
            return Self(None);
        }

        let longest = app.limits().find_bounds_for_a_start;

        let (measured, loaded) = tokio::join!(
            found_in_time(longest, file, measured(app, file)),
            loaded(app, longest)
        );

        Self(variables_of_the_macro(app, |variables| {
            handover(
                &settings(app, loaded.as_ref(), variables),
                measured.as_ref(),
                |name| variables.contains_key(name),
            )
        }))
    }

    pub fn send(self, app: &App) {
        let Some(script) = self.0.filter(|script| !script.is_empty()) else {
            return;
        };

        let params = Map::from_iter([("script".to_owned(), json!(script))]);
        let call = app.klippy().call("gcode/script", &params);

        tokio::spawn(async move {
            if let Err(error) = call.await {
                tracing::warn!(%error, "TILLER_PURGE was not told of the file to print");
            }
        });
    }
}

fn settings(
    app: &App,
    loaded: Option<&LoadedConfig>,
    variables: &Map<String, Value>,
) -> PurgeSection {
    let written = app.config_file().written.get(PURGE_SECTION);

    purge_as_installed(
        &app.config().purge,
        |key| written.is_some_and(|written| written.contains_key(key)),
        |key| in_the_installed_file(loaded, variables, key),
    )
}

fn in_the_installed_file(
    loaded: Option<&LoadedConfig>,
    variables: &Map<String, Value>,
    key: &str,
) -> Option<String> {
    match (loaded, variables.get(key)?) {
        (Some(loaded), _) => loaded.variable(PURGE_MACRO, key),
        (None, Value::String(word)) => Some(word.clone()),
        (None, now) => Some(now.to_string()),
    }
}

fn variables_of_the_macro<T>(app: &App, look: impl FnOnce(&Map<String, Value>) -> T) -> Option<T> {
    app.klippy().read(|snapshot| {
        let variables = snapshot.status.raw(PURGE_OBJECT)?.as_object()?;

        (!variables.is_empty()).then(|| look(variables))
    })
}

async fn found_in_time(
    longest: Duration,
    file: &RelativePath,
    finding: impl Future<Output = Result<Option<MeasuredFile>, ApiError>>,
) -> Option<MeasuredFile> {
    match timeout(longest, finding).await {
        Ok(Ok(measured)) => measured,

        Ok(Err(error)) => {
            tracing::warn!(%error, %file, "the bounds of a file to print were not found");
            None
        }

        Err(_) => {
            tracing::info!(%file, "a print starts before the bounds of its file were found");
            None
        }
    }
}

async fn measured(app: &App, file: &RelativePath) -> Result<Option<MeasuredFile>, ApiError> {
    let files = app.files().all().clone();
    let file = file.clone();

    app.store()
        .read(move |store| {
            let Some(record) = Record::find(store, &files, &file)? else {
                return Ok(None);
            };

            Ok(measured_in(record.metadata()?))
        })
        .await
}

fn measured_in(metadata: GcodeMetadata) -> Option<MeasuredFile> {
    let details = metadata.details;

    Some(MeasuredFile {
        name: metadata.filename,
        size: metadata.size,
        bounds: details.first_layer_bounds.map(area)?,
        bounds_without_tower: details.first_layer_bounds_without_tower.map(area),
    })
}

fn area(bounds: LayerBounds) -> Area {
    Area {
        minimum: bounds.minimum,
        maximum: bounds.maximum,
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        future::{pending, ready},
    };

    use super::*;

    #[test]
    fn a_klipper_that_does_not_tell_its_file_in_time_keeps_the_settings_it_has() {
        let variables = Map::from_iter([
            ("style".to_owned(), json!("blob")),
            ("length_mm".to_owned(), json!(45.0)),
        ]);
        let loaded = LoadedConfig::new(BTreeMap::from([(
            "gcode_macro TILLER_PURGE".to_owned(),
            BTreeMap::from([("variable_length_mm".to_owned(), "50".to_owned())]),
        )]));

        let told = |loaded: Option<&LoadedConfig>, key: &str| {
            in_the_installed_file(loaded, &variables, key)
        };

        assert_eq!(told(None, "style").as_deref(), Some("blob"));
        assert_eq!(told(None, "length_mm").as_deref(), Some("45.0"));
        assert_eq!(told(None, "height_mm"), None);
        assert_eq!(told(Some(&loaded), "length_mm").as_deref(), Some("50"));
    }

    #[tokio::test]
    async fn bounds_that_cannot_be_had_in_time_are_done_without() {
        let file = RelativePath::parse("a.gcode").unwrap();
        let soon = Duration::from_millis(1);

        let never = found_in_time(soon, &file, pending()).await;
        let refused = found_in_time(soon, &file, ready(Err(ApiError::StoreOutOfOrder))).await;

        assert_eq!(never, None);
        assert_eq!(refused, None);
    }
}
