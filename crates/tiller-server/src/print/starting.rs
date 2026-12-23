use serde_json::Value;
use tiller_files::{FileVersion, RelativePath};
use tiller_klippy::KlippyError;

use super::purge::Handover;
use crate::{ApiError, App, files::Pace, klipper};

#[derive(Debug)]
pub struct ToPrint {
    pub file: RelativePath,
    pub only_as: Option<FileVersion>,
    pub user: Option<String>,
}

pub async fn start_file(
    app: &App,
    wanted: ToPrint,
    may_still_start: impl FnOnce() -> Result<(), ApiError> + Send,
) -> Result<Value, ApiError> {
    let ToPrint {
        file,
        only_as,
        user,
    } = wanted;
    let command = command_printing(&file)?;

    let start = app.print().start(&file, app.files().all(), user)?;
    let handover = Handover::prepare(app, &file).await;

    if let Some(version) = only_as {
        refuse_another_version(app, file, version).await?;
    }

    may_still_start()?;
    handover.send(app);

    let answer = klipper::run(app, &command).await;

    if matches!(answer, Ok(_) | Err(ApiError::Klippy(KlippyError::HungUp))) {
        start.remember_until_status_shows_it();
    }

    answer
}

pub fn command_printing(file: &RelativePath) -> Result<String, ApiError> {
    let name = file
        .as_path()
        .to_str()
        .filter(|name| !name.is_empty() && !name.contains(char::is_control))
        .ok_or_else(|| ApiError::UnprintableName(file.to_string()))?;

    let quoted = name.replace('\\', "\\\\").replace('"', "\\\"");

    Ok(format!("SDCARD_PRINT_FILE FILENAME=\"{quoted}\""))
}

async fn refuse_another_version(
    app: &App,
    file: RelativePath,
    wanted: FileVersion,
) -> Result<(), ApiError> {
    let found = app
        .files()
        .run(Pace::Quick, move |files| files.gcode_version(&file))
        .await?;

    match found {
        Some(version) if version == wanted => Ok(()),
        Some(_) => Err(ApiError::QueuedFileReplaced),
        None => Err(ApiError::QueuedFileGone),
    }
}
