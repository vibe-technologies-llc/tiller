use tiller_protocol::{
    Call,
    calls::timelapse::{
        GetLastFrame, GetTimelapseSettings, GetTimelapseStatus, LastFrame, PostTimelapseSettings,
        RenderTimelapse, SaveFrames, SavedFrames, TimelapseEvent, TimelapseSettings,
        TimelapseStatus,
    },
};

pub use crate::timelapse::run;
use crate::{
    ApiError, Context, Registry, RegistryError, Route,
    api_error::in_full,
    timelapse::{change_settings, pack, render_as_asked, settings_as_told},
};

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        GetTimelapseSettings::METHOD,
        Some(Route::get("/machine/timelapse/settings")),
        get_settings,
    )?;
    registry.add(
        PostTimelapseSettings::METHOD,
        Some(Route::post("/machine/timelapse/settings")),
        post_settings,
    )?;
    registry.add(
        GetLastFrame::METHOD,
        Some(Route::get("/machine/timelapse/lastframeinfo")),
        last_frame,
    )?;
    registry.add(
        RenderTimelapse::METHOD,
        Some(Route::post("/machine/timelapse/render")),
        render,
    )?;
    registry.add(
        SaveFrames::METHOD,
        Some(Route::post("/machine/timelapse/saveframes")),
        save_frames,
    )?;
    registry.add(
        GetTimelapseStatus::METHOD,
        Some(Route::get("/tiller/timelapse/status")),
        status,
    )
}

async fn get_settings(
    context: Context,
    _asked: GetTimelapseSettings,
) -> Result<TimelapseSettings, ApiError> {
    settings_as_told(&context.app).await
}

async fn post_settings(
    context: Context,
    asked: PostTimelapseSettings,
) -> Result<TimelapseSettings, ApiError> {
    change_settings(&context.app, asked.changed).await
}

async fn last_frame(context: Context, _asked: GetLastFrame) -> Result<LastFrame, ApiError> {
    Ok(context.app.timelapse().last_frame())
}

async fn render(context: Context, _asked: RenderTimelapse) -> Result<TimelapseEvent, ApiError> {
    Ok(TimelapseEvent::Render(render_as_asked(&context.app).await))
}

async fn save_frames(context: Context, _asked: SaveFrames) -> Result<SavedFrames, ApiError> {
    pack(&context.app).await
}

async fn status(context: Context, _asked: GetTimelapseStatus) -> Result<TimelapseStatus, ApiError> {
    let status = context.app.timelapse().status();
    let has_no_ffmpeg = context.app.cameras().engine().programs().ffmpeg().err();

    Ok(TimelapseStatus {
        trouble: status
            .trouble
            .or_else(|| has_no_ffmpeg.map(|error| in_full(&error))),
        ..status
    })
}
