use tiller_protocol::{
    Call,
    calls::lights::{
        ApplyScene, DeleteScene, EndPreview, ForgetStrip, GetLights, LightsStatus, PreviewLights,
        ReleaseLights, SaveLooks, SaveScene, SaveStrip, SetLights,
    },
    lights::StageNow,
};
use tokio::time::Instant;

use crate::{
    ApiError, Context, Registry, RegistryError, Route, StripError,
    lights::{Preview, change_settings, refuse_unknown},
    params::NoParams,
};

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        GetLights::METHOD,
        Some(Route::get("/tiller/lights/status")),
        status,
    )?;
    registry.add(
        SaveStrip::METHOD,
        Some(Route::post("/tiller/lights/strip")),
        save_strip,
    )?;
    registry.add(
        ForgetStrip::METHOD,
        Some(Route::delete("/tiller/lights/strip")),
        forget_strip,
    )?;
    registry.add(
        SaveLooks::METHOD,
        Some(Route::post("/tiller/lights/looks")),
        save_looks,
    )?;
    registry.add(
        SaveScene::METHOD,
        Some(Route::post("/tiller/lights/scene")),
        save_scene,
    )?;
    registry.add(
        DeleteScene::METHOD,
        Some(Route::delete("/tiller/lights/scene")),
        delete_scene,
    )?;
    registry.add(
        ApplyScene::METHOD,
        Some(Route::post("/tiller/lights/scene/apply")),
        apply_scene,
    )?;
    registry.add(
        SetLights::METHOD,
        Some(Route::post("/tiller/lights/set")),
        set,
    )?;
    registry.add(
        ReleaseLights::METHOD,
        Some(Route::post("/tiller/lights/release")),
        release,
    )?;
    registry.add(
        PreviewLights::METHOD,
        Some(Route::post("/tiller/lights/preview")),
        preview,
    )?;
    registry.add(
        EndPreview::METHOD,
        Some(Route::post("/tiller/lights/preview/end")),
        end_preview,
    )
}

async fn status(context: Context, _params: NoParams) -> Result<LightsStatus, ApiError> {
    Ok(context.app.lights().told())
}

async fn save_strip(context: Context, asked: SaveStrip) -> Result<LightsStatus, ApiError> {
    let SaveStrip { strip, settings } = asked;

    refuse_unknown(&context.app, &strip)?;
    change_settings(&context.app, move |kept| {
        kept.strips.insert(strip, settings);

        Ok(())
    })
    .await?;

    Ok(context.app.lights().told())
}

async fn forget_strip(context: Context, asked: ForgetStrip) -> Result<LightsStatus, ApiError> {
    change_settings(&context.app, move |kept| {
        kept.strips
            .remove(&asked.strip)
            .map(drop)
            .ok_or(StripError::Unknown(asked.strip))
    })
    .await?;

    Ok(context.app.lights().told())
}

async fn save_looks(context: Context, asked: SaveLooks) -> Result<LightsStatus, ApiError> {
    change_settings(&context.app, move |kept| {
        kept.looks = asked.looks;
        kept.goes_out_after_minutes = asked.goes_out_after_minutes;

        Ok(())
    })
    .await?;

    Ok(context.app.lights().told())
}

async fn save_scene(context: Context, asked: SaveScene) -> Result<LightsStatus, ApiError> {
    let SaveScene { scene, instead_of } = asked;

    change_settings(&context.app, move |kept| {
        let replaced = instead_of.unwrap_or_else(|| scene.name.clone());
        let is_taken =
            replaced != scene.name && kept.scenes.iter().any(|other| other.name == scene.name);

        if is_taken {
            return Err(StripError::SceneNameTaken(scene.name));
        }

        match kept.scenes.iter_mut().find(|other| other.name == replaced) {
            Some(known) => *known = scene,
            None => kept.scenes.push(scene),
        }

        Ok(())
    })
    .await?;

    Ok(context.app.lights().told())
}

async fn delete_scene(context: Context, asked: DeleteScene) -> Result<LightsStatus, ApiError> {
    change_settings(&context.app, move |kept| {
        let before = kept.scenes.len();

        kept.scenes.retain(|scene| scene.name != asked.name);

        if kept.scenes.len() == before {
            Err(StripError::SceneUnknown(asked.name))
        } else {
            Ok(())
        }
    })
    .await?;

    Ok(context.app.lights().told())
}

async fn apply_scene(context: Context, asked: ApplyScene) -> Result<LightsStatus, ApiError> {
    let lights = context.app.lights();

    lights.change(|state| state.apply(&asked.name))?;

    Ok(lights.told())
}

async fn set(context: Context, asked: SetLights) -> Result<LightsStatus, ApiError> {
    let lights = context.app.lights();

    lights.change(|state| state.press(&asked.strip, asked.part.as_deref(), asked.look))?;

    Ok(lights.told())
}

async fn release(context: Context, asked: ReleaseLights) -> Result<LightsStatus, ApiError> {
    let lights = context.app.lights();

    lights.change(|state| state.release(&asked.strip, asked.part.as_deref()))?;

    Ok(lights.told())
}

async fn preview(context: Context, asked: PreviewLights) -> Result<LightsStatus, ApiError> {
    let lights = context.app.lights();

    asked
        .settings
        .refuse_what_is_unfit()
        .map_err(StripError::Unfit)?;

    let preview = Preview {
        settings: asked.settings,
        looks: asked.looks,
        now: StageNow {
            stage: asked.stage,
            progress: asked.progress,
        },
        ends_at: Instant::now() + context.app.limits().lights.preview,
    };

    lights.change(|state| state.preview(&asked.strip, preview))?;

    Ok(lights.told())
}

async fn end_preview(context: Context, asked: EndPreview) -> Result<LightsStatus, ApiError> {
    let lights = context.app.lights();

    lights.change(|state| state.end_preview(&asked.strip))?;

    Ok(lights.told())
}
