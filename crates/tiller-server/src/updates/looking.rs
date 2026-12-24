use std::{collections::BTreeMap, convert::Infallible};

use serde::{Deserialize, Serialize};
use tiller_klippy::Snapshot;
use tiller_protocol::{
    Notification,
    calls::updates::{GitRepository, UpdateStatus},
};
use tiller_store::KnownUpdate;

use super::{
    SYSTEM, TILLER, UpdateError, as_seen, keep_known,
    places::{Place, places},
    reading, reading_unasked, release,
    restarting::refuse_if_anything_prints,
    status::status,
};
use crate::{ApiError, App, api_error::in_full};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(super) struct ListedPackages {
    pub packages: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct SeenRelease {
    pub version: String,
    pub trouble: String,
}

pub(crate) async fn refresh(app: &App, name: Option<&str>) -> Result<UpdateStatus, ApiError> {
    let turn = app
        .updates()
        .take_turn_when_asked(reading("a look for updates"))
        .await?;

    refuse_if_anything_prints(app).await?;

    let places = places(app).await;
    let has_packages = app.config().updates.system_packages;

    let is_known =
        |name: &str| places.contains_key(name) || name == TILLER || name == SYSTEM && has_packages;
    let is_meant = |known: &str| name.is_none_or(|name| name == known);

    if let Some(unknown) = name.filter(|name| !is_known(name)) {
        return Err(UpdateError::NothingToRefresh(unknown.to_owned()).into());
    }

    for place in places.values().filter(|place| is_meant(&place.name)) {
        let trouble = fetch(app, place).await.err();

        look_at(app, place, trouble).await?;
    }

    if has_packages && is_meant(SYSTEM) {
        list_packages(app, name.is_some()).await?;
    }

    if is_meant(TILLER)
        && let Some(address) = &app.config().updates.tiller_release
    {
        let known = KnownUpdate {
            seen: as_seen(&release::newest(app, address).await),
            ..KnownUpdate::default()
        };

        keep_known(app, TILLER, known).await?;
    }

    drop(turn);

    Ok(tell_everyone(app).await)
}

async fn list_packages(app: &App, is_asked_for: bool) -> Result<(), ApiError> {
    match app.updates().tools.waiting_packages().await {
        Ok(packages) => {
            let known = KnownUpdate {
                seen: as_seen(&ListedPackages { packages }),
                ..KnownUpdate::default()
            };

            keep_known(app, SYSTEM, known).await
        }

        Err(error) if is_asked_for => Err(error.into()),

        Err(error) => {
            tracing::warn!(
                error = in_full(&error),
                "the packages of the system were not listed"
            );

            Ok(())
        }
    }
}

async fn fetch(app: &App, place: &Place) -> Result<(), String> {
    let fetched = async {
        app.updates()
            .tools
            .repository(&place.path)
            .await?
            .fetch()
            .await
    };

    fetched.await.map_err(|error| in_full(&error))
}

pub(super) async fn tell_everyone(app: &App) -> UpdateStatus {
    let status = status(app).await;

    app.notify(&Notification::UpdatesRefreshed {
        status: Box::new(status.clone()),
    });

    status
}

pub(super) async fn look(app: &App, place: &Place) -> GitRepository {
    app.updates().tools.look(&place.path).await
}

async fn look_at(app: &App, place: &Place, trouble: Option<String>) -> Result<(), ApiError> {
    let mut seen = look(app, place).await;

    if let Some(trouble) = trouble.filter(|_| seen.repo_detected) {
        seen.warnings
            .push(format!("Nothing new could be looked for: {trouble}"));
    }

    let known = known_after(app, place, &seen);

    keep_known(app, &place.name, known).await
}

pub(super) fn known_after(app: &App, place: &Place, seen: &GitRepository) -> KnownUpdate {
    KnownUpdate {
        seen: as_seen(seen),
        path: Some(place.path.clone()),
        virtualenv: place.virtualenv.clone(),
        ..app.updates().known(&place.name)
    }
}

pub(crate) async fn follow_places(app: &App) -> Infallible {
    let mut snapshots = app.klippy().watch();
    let mut looked_at = BTreeMap::new();

    loop {
        let folder = |snapshot: &Snapshot| {
            snapshot
                .klippers_process()
                .and(snapshot.info.as_ref())
                .map(|info| (info.klipper_path.clone(), info.python_path.clone()))
        };
        let told = folder(&snapshots.borrow_and_update());
        let found = places(app).await;

        if found != looked_at {
            let turn = app
                .updates()
                .wait_for_turn(reading_unasked("a look at the repositories"))
                .await;

            for place in found
                .values()
                .filter(|place| looked_at.get(&place.name) != Some(place))
            {
                if let Err(error) = look_at(app, place, None).await {
                    tracing::warn!(%error, "what was seen of a repository was not saved");
                }
            }

            drop(turn);
            tell_everyone(app).await;

            looked_at = found;
        }

        if snapshots
            .wait_for(|snapshot| {
                let now = folder(snapshot);

                now.is_some() && now != told
            })
            .await
            .is_err()
        {
            std::future::pending::<()>().await;
        }
    }
}
