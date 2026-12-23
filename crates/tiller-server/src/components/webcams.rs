mod reach;

use tiller_protocol::{
    Call, Notification,
    calls::webcams::{
        DeleteWebcam, GetWebcam, ListWebcams, PostWebcam, TestWebcam, Webcam, WebcamItem,
        WebcamList, WebcamSource, WebcamTest,
    },
};
use tiller_store::Store;
use uuid::Uuid;

use crate::{ApiError, App, Context, Registry, RegistryError, Route, params::ParamsError, webcams};

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        ListWebcams::METHOD,
        Some(Route::get("/server/webcams/list")),
        list,
    )?;
    registry.add(
        GetWebcam::METHOD,
        Some(Route::get("/server/webcams/item")),
        get_item,
    )?;
    registry.add(
        PostWebcam::METHOD,
        Some(Route::post("/server/webcams/item")),
        post_item,
    )?;
    registry.add(
        DeleteWebcam::METHOD,
        Some(Route::delete("/server/webcams/item")),
        delete_item,
    )?;
    registry.add(
        TestWebcam::METHOD,
        Some(Route::post("/server/webcams/test")),
        test,
    )
}

fn with_uid<'a>(known: &'a [Webcam], uid: &str) -> Result<&'a Webcam, ApiError> {
    known
        .iter()
        .find(|webcam| webcam.uid == uid)
        .ok_or_else(|| ApiError::WebcamUidUnknown(uid.to_owned()))
}

fn named<'a>(known: &'a [Webcam], name: &str) -> Option<&'a Webcam> {
    known.iter().find(|webcam| webcam.name == name)
}

fn asked_for<'a>(
    known: &'a [Webcam],
    uid: Option<&str>,
    name: Option<&str>,
) -> Result<&'a Webcam, ApiError> {
    if let Some(uid) = uid {
        return with_uid(known, uid);
    }

    let name = name.ok_or(ParamsError::Missing("name"))?;

    named(known, name).ok_or_else(|| ApiError::WebcamUnknown(name.to_owned()))
}

fn replace<T>(field: &mut T, said: Option<T>) {
    if let Some(said) = said {
        *field = said;
    }
}

fn posted(known: &[Webcam], asked: PostWebcam) -> Result<Webcam, ApiError> {
    let existing = match (&asked.uid, &asked.name) {
        (Some(uid), _) => Some(with_uid(known, uid)?),
        (None, Some(name)) => named(known, name),
        (None, None) => return Err(ParamsError::Missing("name").into()),
    };

    let mut webcam = match existing {
        Some(existing) => {
            if existing.source == WebcamSource::Config {
                return Err(ApiError::WebcamNotWritable(existing.name.clone()));
            }

            if let Some(name) = &asked.name
                && *name != existing.name
                && named(known, name).is_some()
            {
                return Err(ApiError::WebcamNameTaken {
                    from: existing.name.clone(),
                    to: name.clone(),
                });
            }

            existing.clone()
        }

        None => Webcam::new(
            asked.name.clone().ok_or(ParamsError::Missing("name"))?,
            asked
                .stream_url
                .clone()
                .ok_or(ParamsError::Missing("stream_url"))?,
            WebcamSource::Database,
            Uuid::new_v4().to_string(),
        ),
    };

    replace(&mut webcam.name, asked.name);
    replace(&mut webcam.location, asked.location);
    replace(&mut webcam.service, asked.service);
    replace(&mut webcam.enabled, asked.enabled);
    replace(&mut webcam.icon, asked.icon);
    replace(&mut webcam.target_fps, asked.target_fps);
    replace(&mut webcam.target_fps_idle, asked.target_fps_idle);
    replace(&mut webcam.stream_url, asked.stream_url);
    replace(&mut webcam.snapshot_url, asked.snapshot_url);
    replace(&mut webcam.flip_horizontal, asked.flip_horizontal);
    replace(&mut webcam.flip_vertical, asked.flip_vertical);
    replace(&mut webcam.rotation, asked.rotation);
    replace(&mut webcam.aspect_ratio, asked.aspect_ratio);
    replace(&mut webcam.extra_data, asked.extra_data);

    Ok(webcam)
}

async fn change<F>(app: &App, work: F) -> Result<WebcamItem, ApiError>
where
    F: FnOnce(&Store, &[Webcam]) -> Result<Webcam, ApiError> + Send + 'static,
{
    let shared = app.clone();

    app.store()
        .write(move |store| {
            let known = webcams::known(shared.config(), store)?;
            let webcam = work(store, &known)?;
            let webcams = webcams::known(shared.config(), store)?;

            shared.notify(&Notification::WebcamsChanged {
                list: WebcamList { webcams },
            });

            Ok(WebcamItem { webcam })
        })
        .await
}

async fn list(context: Context, _asked: ListWebcams) -> Result<WebcamList, ApiError> {
    Ok(WebcamList {
        webcams: webcams::all(&context.app).await?,
    })
}

async fn get_item(context: Context, asked: GetWebcam) -> Result<WebcamItem, ApiError> {
    let known = webcams::all(&context.app).await?;
    let webcam = asked_for(&known, asked.uid.as_deref(), asked.name.as_deref())?;

    Ok(WebcamItem {
        webcam: webcam.clone(),
    })
}

async fn post_item(context: Context, asked: PostWebcam) -> Result<WebcamItem, ApiError> {
    change(&context.app, move |store, known| {
        let webcam = posted(known, asked)?;

        webcams::save(store, &webcam)?;

        Ok(webcam)
    })
    .await
}

async fn delete_item(context: Context, asked: DeleteWebcam) -> Result<WebcamItem, ApiError> {
    change(&context.app, move |store, known| {
        let webcam = asked_for(known, asked.uid.as_deref(), asked.name.as_deref())?;

        if webcam.source == WebcamSource::Config {
            return Err(ApiError::WebcamNotDeletable(webcam.name.clone()));
        }

        webcams::remove(store, &webcam.uid)?;

        Ok(webcam.clone())
    })
    .await
}

async fn test(context: Context, asked: TestWebcam) -> Result<WebcamTest, ApiError> {
    let known = webcams::all(&context.app).await?;
    let webcam = asked_for(&known, asked.uid.as_deref(), asked.name.as_deref())?;
    let snapshot_url = reach::resolved(&webcam.snapshot_url);

    let is_our_own_page =
        reach::leads_back_to(&webcam.snapshot_url, context.app.config().server.port);
    let snapshot_reachable =
        !is_our_own_page && reach::answers(&snapshot_url, context.app.limits().camera_answer).await;

    Ok(WebcamTest {
        name: webcam.name.clone(),
        snapshot_reachable,
        stream_url: reach::resolved(&webcam.stream_url),
        snapshot_url,
    })
}
