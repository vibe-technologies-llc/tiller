use serde::Deserialize;
use serde_json::{Map, Value};
use tiller_files::RelativePath;
use tiller_klippy::KlippyError;

use super::{ask, run};
use crate::{ApiError, Context, params::NoParams};

#[derive(Deserialize)]
pub struct FileToPrint {
    filename: String,
}

pub async fn start(
    context: Context,
    FileToPrint { filename }: FileToPrint,
) -> Result<Value, ApiError> {
    let file = RelativePath::parse(&filename)?;
    let command = command_printing(&file).ok_or(ApiError::UnprintableName(filename))?;
    let user = context.app.access().user_behind(&context.visitor).ok();

    let start = context.app.print().start(
        &file,
        context.app.files().all(),
        user.map(|user| user.username),
    )?;
    let answer = run(&context, &command).await;

    if matches!(answer, Ok(_) | Err(ApiError::Klippy(KlippyError::HungUp))) {
        start.remember_until_status_shows_it();
    }

    answer
}

pub async fn pause(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    ask(&context, "pause_resume/pause", &Map::new()).await
}

pub async fn resume(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    ask(&context, "pause_resume/resume", &Map::new()).await
}

pub async fn cancel(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    ask(&context, "pause_resume/cancel", &Map::new()).await
}

fn command_printing(file: &RelativePath) -> Option<String> {
    let name = file.as_path().to_str()?;

    if name.is_empty() || name.contains(char::is_control) {
        return None;
    }

    let quoted = name.replace('\\', "\\\\").replace('"', "\\\"");

    Some(format!("SDCARD_PRINT_FILE FILENAME=\"{quoted}\""))
}
