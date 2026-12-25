mod passing_on;
mod signalling;
mod watching;

use std::{convert::Infallible, sync::Arc};

use axum::Router;
use tiller_camera::{RaspberryPiModule, chosen_among};
use tiller_config::CamerasSection;
use tiller_protocol::{
    Call, Notification,
    calls::cameras::{
        AddCamera, CameraItem, CameraList, CameraName, CameraOptions, CameraRanges, CameraSettings,
        CameraSource, CamerasChanged, DeleteCamera, EndCameraTrial, FoundCamera, GetCameraOptions,
        ListCameras, SaveCamera, TryCamera,
    },
};
use tiller_store::Store;
use tokio::time::{MissedTickBehavior, interval, sleep};
use uuid::Uuid;

pub use self::passing_on::StreamerError;
use crate::{
    ApiError, App, Connection, Context, Registry, RegistryError, Route,
    cameras::{
        kept::{self, KeptCamera},
        outcomes,
    },
    webcams,
};

const ITEM: &str = "/tiller/cameras/item";
const RASPBERRY_PI: &str = "Raspberry Pi camera";
const TEST_PICTURE: &str = "Test picture";
const NETWORK_CAMERA: &str = "Network camera";

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        ListCameras::METHOD,
        Some(Route::get("/tiller/cameras/list")),
        list,
    )?;
    registry.add(
        GetCameraOptions::METHOD,
        Some(Route::post("/tiller/cameras/options")),
        options,
    )?;
    registry.add(
        AddCamera::METHOD,
        Some(Route::post("/tiller/cameras/add")),
        add,
    )?;
    registry.add(SaveCamera::METHOD, Some(Route::post(ITEM)), save)?;
    registry.add(DeleteCamera::METHOD, Some(Route::delete(ITEM)), delete)?;
    registry.add_for_connections(TryCamera::METHOD, try_out)?;
    registry.add_for_connections(EndCameraTrial::METHOD, end_trial)
}

pub fn transfers(section: &CamerasSection) -> Router<App> {
    watching::routes(section).merge(passing_on::routes(section))
}

pub async fn run(app: &App) -> Infallible {
    tokio::select! {
        never = tell_of_changes(app) => never,
        never = follow_the_print(app) => never,
        never = remember_the_encoders(app) => never,
    }
}

async fn tell_of_changes(app: &App) -> Infallible {
    let mut changes = app.cameras().engine().changes();
    let mut told = app.cameras().all();

    loop {
        let _ = changes.changed().await;

        sleep(app.limits().tell_of_cameras_after).await;
        changes.mark_unchanged();

        let now = app.cameras().all();

        if now != told {
            app.notify(&Notification::CamerasChanged {
                change: CamerasChanged {
                    cameras: now.clone(),
                },
            });
            told = now;
        }
    }
}

async fn follow_the_print(app: &App) -> Infallible {
    let mut ticks = interval(app.limits().look_for_a_print_every);

    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        ticks.tick().await;
        app.cameras()
            .engine()
            .a_print_is_on(app.print().current().is_some());
    }
}

async fn remember_the_encoders(app: &App) -> Infallible {
    let trials = app.cameras().engine().trials();
    let mut remembered = trials.outcomes();

    loop {
        sleep(app.limits().save_again_after).await;

        let now = trials.outcomes();

        if now == remembered {
            continue;
        }

        let Some(outcomes) = now.clone() else {
            continue;
        };

        let saved = app
            .store()
            .write(move |store| outcomes::remember(store, &outcomes))
            .await;

        match saved {
            Ok(()) => remembered = now,
            Err(error) => tracing::warn!(%error, "which encoders work was not kept"),
        }
    }
}

async fn list(context: Context, _asked: ListCameras) -> Result<CameraList, ApiError> {
    let cameras = context.app.cameras();
    let version = cameras.engine().programs().version().await;

    let (ffmpeg, trouble) = match version {
        Ok(version) => (Some(version), None),
        Err(error) => (None, Some(error.to_string())),
    };

    Ok(CameraList {
        cameras: cameras.all(),
        found: found(&context.app).await,
        ffmpeg,
        trouble,
    })
}

async fn found(app: &App) -> Vec<FoundCamera> {
    let cameras = app.cameras();

    let devices = cameras.plugged_in().all().await;
    let devices = devices.into_iter().filter_map(|device| {
        let name = device.stablest_name().to_owned().try_into().ok()?;

        Some((CameraSource::Device(name), device.name))
    });

    let modules = cameras.raspberry_pi_modules().await;
    let modules = modules.iter().map(|module| {
        (
            CameraSource::RaspberryPi(module.index),
            format!("{RASPBERRY_PI} ({})", module.sensor),
        )
    });

    devices
        .chain(modules)
        .map(|(source, name)| FoundCamera {
            used_by: cameras.user_of(&source),
            source,
            name,
        })
        .collect()
}

async fn listed(app: &App, source: CameraSource) -> Result<(CameraSource, String), ApiError> {
    Ok(match source {
        CameraSource::Device(name) => {
            let device = app
                .cameras()
                .plugged_in()
                .called(&name)
                .await
                .ok_or_else(|| ApiError::DeviceIsNoCamera(name.as_str().to_owned()))?;

            let stablest = device.stablest_name().to_owned().try_into().unwrap_or(name);

            (CameraSource::Device(stablest), device.name)
        }

        CameraSource::RaspberryPi(index) => {
            let modules = app.cameras().raspberry_pi_modules().await;

            if modules.iter().all(|module| module.index != index) {
                return Err(ApiError::DeviceIsNoCamera(format!(
                    "the Raspberry Pi's connector {index}"
                )));
            }

            (source, RASPBERRY_PI.to_owned())
        }

        CameraSource::TestPicture => (source, TEST_PICTURE.to_owned()),
        CameraSource::Network(_) => (source, NETWORK_CAMERA.to_owned()),
    })
}

async fn checked(
    app: &App,
    uid: Option<&str>,
    settings: CameraSettings,
) -> Result<CameraSettings, ApiError> {
    let cameras = app.cameras();

    let before = uid.and_then(|uid| {
        cameras
            .kept(uid)
            .map(|kept| kept.settings)
            .or_else(|| cameras.settings_on_trial(uid))
    });

    let source = match before {
        Some(before) => settings.source.with_password_kept_from(&before.source),
        None => settings.source.without_a_password_nobody_gave(),
    };

    let is_known = uid.is_some_and(|uid| {
        cameras
            .kept(uid)
            .is_some_and(|kept| kept.settings.source == source)
    });

    let source = if is_known {
        source
    } else {
        listed(app, source).await?.0
    };

    cameras
        .engine()
        .refuse_if_taken(&source, uid.unwrap_or_default())?;

    Ok(CameraSettings { source, ..settings })
}

async fn options(context: Context, asked: GetCameraOptions) -> Result<CameraOptions, ApiError> {
    let app = &context.app;
    let cameras = app.cameras();

    let source = match (asked.source, &asked.uid) {
        (Some(source), _) => source,

        (None, Some(uid)) => {
            cameras
                .camera(uid)
                .ok_or_else(|| ApiError::CameraMissing(uid.clone()))?
                .settings
                .source
        }

        (None, None) => CameraSource::TestPicture,
    };

    let encoders = cameras
        .engine()
        .trials()
        .find_out(asked.try_encoders_again)
        .await;
    let (encoders, trouble) = match encoders {
        Ok(encoders) => (encoders, None),
        Err(error) => (Vec::new(), Some(error.to_string())),
    };

    let (device, not_there) = match &source {
        CameraSource::Device(name) => match cameras.plugged_in().called(name).await {
            Some(device) => (Some(device), None),

            None => (
                None,
                Some(ApiError::DeviceIsNoCamera(name.as_str().to_owned()).to_string()),
            ),
        },
        _ => (None, None),
    };

    let controls = match &device {
        Some(device) => app.host().machine().camera_controls(device).await?,
        None => Vec::new(),
    };

    let name = match (&device, &source) {
        (Some(device), _) => device.name.as_str(),
        (None, CameraSource::RaspberryPi(_)) => RASPBERRY_PI,
        (None, _) => TEST_PICTURE,
    };

    let defaults = CameraSettings::new(CameraName::nearest(name), source.without_password());
    let formats = match &source {
        CameraSource::RaspberryPi(index) => cameras
            .raspberry_pi_modules()
            .await
            .iter()
            .find(|module| module.index == *index)
            .map_or_default(RaspberryPiModule::formats),

        _ => device.map_or_default(|device| device.formats),
    };

    Ok(CameraOptions {
        automatic_encoder: chosen_among(&encoders),
        encoders,
        controls,
        ranges: CameraRanges::default(),
        defaults,
        formats,
        trouble: trouble.or(not_there),
    })
}

async fn change<F>(app: &App, work: F) -> Result<CameraItem, ApiError>
where
    F: FnOnce(&App, &Store) -> Result<String, ApiError> + Send + 'static,
{
    let shared = app.clone();

    app.store()
        .write(move |store| {
            let uid = work(&shared, store)?;

            shared.cameras().follow(store)?;
            webcams::announce(&shared, store)?;

            let camera = shared
                .cameras()
                .camera(&uid)
                .ok_or(ApiError::CameraMissing(uid))?;

            Ok(CameraItem { camera })
        })
        .await
}

fn is_named(app: &App, store: &Store, name: &str, but: &str) -> Result<bool, ApiError> {
    let known = webcams::known(app.config(), store)?;

    Ok(known
        .iter()
        .any(|webcam| webcam.uid != but && webcam.name == name))
}

fn free_name(app: &App, store: &Store, wanted: &CameraName) -> Result<CameraName, ApiError> {
    let mut name = wanted.clone();
    let mut number = 1;

    while is_named(app, store, name.as_str(), "")? {
        number += 1;

        let base = wanted.as_str().chars().take(56).collect::<String>();

        name = CameraName::nearest(&format!("{base} {number}"));
    }

    Ok(name)
}

fn refuse_one_too_many(app: &App, store: &Store) -> Result<(), ApiError> {
    let most = app.limits().kept_cameras;

    if kept::all(store)?.len() >= most {
        Err(ApiError::TooManyCameras(most))
    } else {
        Ok(())
    }
}

async fn add(context: Context, asked: AddCamera) -> Result<CameraItem, ApiError> {
    let app = &context.app;
    let (source, usual_name) = listed(app, asked.source.without_a_password_nobody_gave()).await?;
    let wanted = asked
        .name
        .unwrap_or_else(|| CameraName::nearest(&usual_name));

    change(app, move |app, store| {
        app.cameras().engine().refuse_if_taken(&source, "")?;
        refuse_one_too_many(app, store)?;

        let uid = Uuid::new_v4().to_string();
        let settings = CameraSettings::new(free_name(app, store, &wanted)?, source);

        kept::save(store, &uid, &KeptCamera::new(settings))?;

        Ok(uid)
    })
    .await
}

async fn save(context: Context, asked: SaveCamera) -> Result<CameraItem, ApiError> {
    let app = &context.app;
    let connection = context
        .connection
        .as_ref()
        .map(|connection| connection.id());

    let new_on_trial = connection.and_then(|id| app.cameras().new_uid_on_trial_by(id));

    let (uid, must_exist) = match asked.uid {
        Some(uid) if new_on_trial.as_ref() == Some(&uid) => (Some(uid), false),
        Some(uid) => (Some(uid), true),
        None => (new_on_trial, false),
    };

    if must_exist
        && let Some(uid) = &uid
        && app.cameras().kept(uid).is_none()
    {
        return Err(ApiError::CameraMissing(uid.clone()));
    }

    let settings = checked(app, uid.as_deref(), asked.settings).await?;
    let uid = uid.unwrap_or_else(|| Uuid::new_v4().to_string());

    let saved = change(app, move |app, store| {
        app.cameras()
            .engine()
            .refuse_if_taken(&settings.source, &uid)?;

        if is_named(app, store, settings.name.as_str(), &uid)? {
            return Err(ApiError::CameraNameTaken(settings.name.as_str().to_owned()));
        }

        let camera = if let Some(before) = kept::all(store)?.remove(&uid) {
            before.with(settings)
        } else if must_exist {
            return Err(ApiError::CameraMissing(uid));
        } else {
            refuse_one_too_many(app, store)?;
            KeptCamera::new(settings)
        };

        kept::save(store, &uid, &camera)?;

        Ok(uid)
    })
    .await?;

    if let Some(connection) = connection
        && app.cameras().uid_on_trial_by(connection).as_ref() == Some(&saved.camera.uid)
    {
        app.cameras().end_trial_of(connection);
    }

    let camera = app.cameras().camera(&saved.camera.uid);

    Ok(CameraItem {
        camera: camera.unwrap_or(saved.camera),
    })
}

async fn delete(context: Context, asked: DeleteCamera) -> Result<CameraItem, ApiError> {
    let shared = context.app.clone();

    context
        .app
        .store()
        .write(move |store| {
            let camera = shared
                .cameras()
                .kept(&asked.uid)
                .and_then(|_| shared.cameras().camera(&asked.uid))
                .ok_or(ApiError::CameraMissing(asked.uid))?;

            kept::remove(store, &camera.uid)?;
            shared.cameras().follow(store)?;
            webcams::announce(&shared, store)?;

            Ok(CameraItem { camera })
        })
        .await
}

async fn try_out(
    context: Context,
    connection: Arc<Connection>,
    asked: TryCamera,
) -> Result<CameraItem, ApiError> {
    let app = &context.app;
    let cameras = app.cameras();
    let new_on_trial = cameras.new_uid_on_trial_by(connection.id());

    let (uid, is_new) = match asked.uid {
        Some(uid) if new_on_trial.as_ref() == Some(&uid) => (Some(uid), true),
        Some(uid) => (Some(uid), false),
        None => (new_on_trial, true),
    };

    if !is_new
        && let Some(uid) = &uid
        && cameras.kept(uid).is_none()
    {
        return Err(ApiError::CameraMissing(uid.clone()));
    }

    let settings = checked(app, uid.as_deref(), asked.settings).await?;
    let uid = uid.unwrap_or_else(|| Uuid::new_v4().to_string());

    if !cameras.try_out(connection.id(), &uid, is_new, settings) {
        return Err(ApiError::CameraMissing(uid));
    }

    if app.connections().get(connection.id()).is_none() {
        cameras.end_trial_of(connection.id());
    }

    let camera = cameras.camera(&uid).ok_or(ApiError::CameraMissing(uid))?;

    Ok(CameraItem { camera })
}

async fn end_trial(
    context: Context,
    connection: Arc<Connection>,
    _asked: EndCameraTrial,
) -> Result<&'static str, ApiError> {
    context.app.cameras().end_trial_of(connection.id());

    Ok("ok")
}
