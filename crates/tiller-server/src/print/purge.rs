use std::time::Duration;

use serde_json::{Map, Value, json};
use tiller_files::RelativePath;
use tiller_macros::{Area, MeasuredFile, PURGE_OBJECT, handover};
use tiller_protocol::calls::files::{GcodeMetadata, LayerBounds};
use tokio::time::timeout;

use crate::{ApiError, App, gcodes::record::Record};

pub struct Handover(Option<String>);

impl Handover {
    pub async fn prepare(app: &App, file: &RelativePath) -> Self {
        if variables_of_the_macro(app, |_| ()).is_none() {
            return Self(None);
        }

        let longest = app.limits().find_bounds_for_a_start;

        let measured = found_in_time(longest, file, measured(app, file)).await;

        Self(variables_of_the_macro(app, |variables| {
            handover(&app.config().purge, measured.as_ref(), |name| {
                variables.contains_key(name)
            })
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
    use std::future::{pending, ready};

    use super::*;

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
