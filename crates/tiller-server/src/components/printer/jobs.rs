use serde::Deserialize;
use serde_json::{Map, Value};
use tiller_files::RelativePath;

use crate::{
    ApiError, Context,
    job_queue::{self, Halt},
    klipper::ask,
    params::NoParams,
    print::{ToPrint, start_file},
};

#[derive(Deserialize)]
pub struct FileToPrint {
    filename: String,
}

pub async fn start(
    context: Context,
    FileToPrint { filename }: FileToPrint,
) -> Result<Value, ApiError> {
    let wanted = ToPrint {
        file: RelativePath::parse(&filename)?,
        only_as: None,
        user: context.username(),
    };

    start_file(&context.app, wanted, || Ok(())).await
}

pub async fn pause(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    context.app.power().somebody_steps_in();
    job_queue::halt_if_loading(&context.app, &Halt::PausePressed);

    ask(&context.app, "pause_resume/pause", &Map::new()).await
}

pub async fn resume(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    ask(&context.app, "pause_resume/resume", &Map::new()).await
}

pub async fn cancel(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    context.app.power().somebody_steps_in();
    job_queue::halt(&context.app, &Halt::CancelPressed);

    ask(&context.app, "pause_resume/cancel", &Map::new()).await
}
