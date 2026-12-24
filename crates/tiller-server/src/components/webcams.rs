use std::{convert::Infallible, time::SystemTime};

use tiller_protocol::{
    Call,
    calls::webcams::{
        DeleteWebcam, GetWebcam, ListWebcams, PostWebcam, TestWebcam, Webcam, WebcamItem,
        WebcamList, WebcamSource, WebcamTest,
    },
};
use tiller_store::Store;
use tokio::time::sleep;
use uuid::Uuid;

use crate::{
    ApiError, App, Context, Registry, RegistryError, Route,
    cameras::kept,
    params::ParamsError,
    webcams::{self, reach, written_back::Writer},
};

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

pub async fn run(app: &App) -> Infallible {
    let limits = app.limits();
    let mut told = SystemTime::now();

    loop {
        sleep(limits.look_at_camera_addresses_every).await;

        let now = SystemTime::now();
        let is_too_early = now
            .duration_since(told)
            .is_ok_and(|age| age < limits.camera_addresses_last / 2);

        if is_too_early {
            continue;
        }

        let shared = app.clone();
        let renewed = app
            .store()
            .write(move |store| Ok(webcams::renew_addresses(&shared, store)?))
            .await;

        match renewed {
            Ok(()) => told = now,
            Err(error) => tracing::warn!(%error, "the addresses of cameras were not renewed"),
        }
    }
}

fn seen_by_whoever_asked(context: &Context, webcam: Webcam) -> Webcam {
    webcams::seen_by(&context.app, &context.visitor, webcam, SystemTime::now())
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

fn posted(writer: &Writer<'_>, asked: PostWebcam) -> Result<Webcam, ApiError> {
    let known = writer.known;
    let existing = match (&asked.uid, &asked.name) {
        (Some(uid), _) => Some(with_uid(known, uid)?),
        (None, Some(name)) => named(known, name),
        (None, None) => return Err(ParamsError::Missing("name").into()),
    };

    let stream_url = asked
        .stream_url
        .map(|written| writer.meant_by(written, existing.map(|webcam| &*webcam.stream_url)));
    let snapshot_url = asked
        .snapshot_url
        .map(|written| writer.meant_by(written, existing.map(|webcam| &*webcam.snapshot_url)));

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
            stream_url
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
    replace(&mut webcam.stream_url, stream_url);
    replace(&mut webcam.snapshot_url, snapshot_url);
    replace(&mut webcam.flip_horizontal, asked.flip_horizontal);
    replace(&mut webcam.flip_vertical, asked.flip_vertical);
    replace(&mut webcam.rotation, asked.rotation);
    replace(&mut webcam.aspect_ratio, asked.aspect_ratio);
    replace(&mut webcam.extra_data, asked.extra_data);

    Ok(webcam)
}

async fn change<F>(context: &Context, work: F) -> Result<WebcamItem, ApiError>
where
    F: FnOnce(&Store, &[Webcam]) -> Result<Webcam, ApiError> + Send + 'static,
{
    let shared = context.app.clone();

    let webcam = context
        .app
        .store()
        .write(move |store| {
            let known = webcams::known(shared.config(), store)?;
            let webcam = work(store, &known)?;

            shared.cameras().follow(store)?;
            webcams::announce(&shared, store)?;

            Ok(webcam)
        })
        .await?;

    Ok(WebcamItem {
        webcam: seen_by_whoever_asked(context, webcam),
    })
}

async fn list(context: Context, _asked: ListWebcams) -> Result<WebcamList, ApiError> {
    Ok(WebcamList {
        webcams: webcams::all(&context.app)
            .await?
            .into_iter()
            .map(|webcam| seen_by_whoever_asked(&context, webcam))
            .collect(),
    })
}

async fn get_item(context: Context, asked: GetWebcam) -> Result<WebcamItem, ApiError> {
    let known = webcams::all(&context.app).await?;
    let webcam = asked_for(&known, asked.uid.as_deref(), asked.name.as_deref())?;

    Ok(WebcamItem {
        webcam: seen_by_whoever_asked(&context, webcam.clone()),
    })
}

async fn post_item(context: Context, asked: PostWebcam) -> Result<WebcamItem, ApiError> {
    let app = context.app.clone();
    let visitor = context.visitor.clone();

    change(&context, move |store, known| {
        let writer = Writer {
            app: &app,
            visitor: &visitor,
            known,
        };
        let webcam = posted(&writer, asked)?;

        let Some(ours) = kept::all(store)?.remove(&webcam.uid) else {
            webcams::save(store, &webcam)?;

            return Ok(webcam);
        };

        let uid = webcam.uid.clone();
        let edited = ours.edited_as(webcam)?;

        kept::save(store, &uid, &edited)?;

        Ok(edited.as_webcam(&uid))
    })
    .await
}

async fn delete_item(context: Context, asked: DeleteWebcam) -> Result<WebcamItem, ApiError> {
    change(&context, move |store, known| {
        let webcam = asked_for(known, asked.uid.as_deref(), asked.name.as_deref())?;

        if webcam.source == WebcamSource::Config {
            return Err(ApiError::WebcamNotDeletable(webcam.name.clone()));
        }

        if kept::all(store)?.contains_key(&webcam.uid) {
            kept::remove(store, &webcam.uid)?;
        } else {
            webcams::remove(store, &webcam.uid)?;
        }

        Ok(webcam.clone())
    })
    .await
}

async fn test(context: Context, asked: TestWebcam) -> Result<WebcamTest, ApiError> {
    let known = webcams::all(&context.app).await?;
    let webcam = asked_for(&known, asked.uid.as_deref(), asked.name.as_deref())?;

    if context.app.cameras().kept(&webcam.uid).is_some() {
        return Ok(test_of_ours(&context.app, webcam).await);
    }

    let config = context.app.config();
    let snapshot_url = reach::resolved(&webcam.snapshot_url, &config.cameras.paths);

    let snapshot_reachable = !reach::leads_back_to_us(&webcam.snapshot_url, config)
        && reach::answers(
            &snapshot_url,
            context.app.host().way_out(),
            context.app.limits().camera_answer,
        )
        .await;

    Ok(WebcamTest {
        name: webcam.name.clone(),
        snapshot_reachable,
        stream_url: reach::resolved(&webcam.stream_url, &config.cameras.paths),
        snapshot_url,
    })
}

async fn test_of_ours(app: &App, webcam: &Webcam) -> WebcamTest {
    let on_our_port = |path: &str| format!("http://127.0.0.1:{}{path}", app.config().server.port);
    let snapshot = app.cameras().engine().snapshot(&webcam.uid).await;

    WebcamTest {
        name: webcam.name.clone(),
        snapshot_reachable: snapshot.is_ok(),
        snapshot_url: on_our_port(&webcam.snapshot_url),
        stream_url: on_our_port(&webcam.stream_url),
    }
}
