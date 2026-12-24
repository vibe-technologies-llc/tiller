use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use tiller_config::{RepositorySection, ServiceName};
use tiller_store::KnownUpdate;
use tokio::task::spawn_blocking;

use super::{KLIPPER, UpdateError};
use crate::{ApiError, App, host::find_klippers_unit};

const KLIPPERS_REQUIREMENTS: &str = "scripts/klippy-requirements.txt";
const KLIPPERS_PROGRAM: &str = "klippy/klippy.py";
const OF_AN_ENVIRONMENT: &str = "pyvenv.cfg";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub name: String,
    pub path: PathBuf,
    pub virtualenv: Option<PathBuf>,
    pub requirements: Option<String>,
    pub services: Vec<String>,
}

struct Told {
    path: PathBuf,
    python: PathBuf,
}

pub(super) async fn places(app: &App) -> BTreeMap<String, Place> {
    let mut places = app
        .config()
        .repository
        .iter()
        .filter(|(name, _)| *name != KLIPPER)
        .filter_map(|(name, section)| {
            let place = Place {
                name: name.clone(),
                path: section.path.clone()?,
                virtualenv: section.virtualenv.clone(),
                requirements: section.requirements.clone(),
                services: named(section.services.as_deref()).unwrap_or_default(),
            };

            Some((name.clone(), place))
        })
        .collect::<BTreeMap<_, _>>();

    if let Some(klipper) = klippers(app).await {
        places.insert(KLIPPER.to_owned(), klipper);
    }

    places
}

pub(super) async fn place(app: &App, name: &str) -> Result<Place, ApiError> {
    places(app)
        .await
        .remove(name)
        .ok_or_else(|| UpdateError::Unknown(name.to_owned()).into())
}

async fn klippers(app: &App) -> Option<Place> {
    let _ = find_klippers_unit(app).await;

    let section = app
        .config()
        .repository
        .get(KLIPPER)
        .cloned()
        .unwrap_or_default();
    let configured = app.config().files.klipper.clone();
    let told = told_by_klipper(app);
    let known = app.updates().known(KLIPPER);
    let unit = app.host().machine().klippers_unit();

    spawn_blocking(move || where_klipper_is(section, configured, told, known, unit))
        .await
        .ok()
        .flatten()
}

fn told_by_klipper(app: &App) -> Option<Told> {
    app.klippy().read(|snapshot| {
        snapshot.klippers_process()?;

        let info = snapshot.info.as_ref()?;

        Some(Told {
            path: info.klipper_path.clone().into(),
            python: info.python_path.clone().into(),
        })
    })
}

fn where_klipper_is(
    section: RepositorySection,
    configured: Option<PathBuf>,
    told: Option<Told>,
    known: KnownUpdate,
    unit: Option<String>,
) -> Option<Place> {
    let services = named(section.services.as_deref())
        .unwrap_or_else(|| vec![unit.unwrap_or_else(|| KLIPPER.to_owned())]);
    let environment = told
        .as_ref()
        .and_then(|told| told.python.parent()?.parent())
        .filter(|folder| folder.is_absolute() && folder.join(OF_AN_ENVIRONMENT).is_file())
        .map(Path::to_owned);

    let path = section
        .path
        .or(configured)
        .or(told.map(|told| told.path))
        .or(known.path)
        .filter(|path| path.is_absolute() && path.join(KLIPPERS_PROGRAM).is_file())?;

    Some(Place {
        name: KLIPPER.to_owned(),
        path,
        virtualenv: section.virtualenv.or(environment).or(known.virtualenv),
        requirements: section
            .requirements
            .or_else(|| Some(KLIPPERS_REQUIREMENTS.to_owned())),
        services,
    })
}

fn named(services: Option<&[ServiceName]>) -> Option<Vec<String>> {
    Some(
        services?
            .iter()
            .map(|service| service.as_str().to_owned())
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    fn home() -> TempDir {
        let home = tempfile::tempdir().unwrap();

        fs::create_dir_all(home.path().join("klipper/klippy")).unwrap();
        fs::create_dir_all(home.path().join("klippy-env/bin")).unwrap();
        fs::write(home.path().join("klipper").join(KLIPPERS_PROGRAM), "").unwrap();
        fs::write(home.path().join("klippy-env").join(OF_AN_ENVIRONMENT), "").unwrap();

        home
    }

    fn told_in(home: &TempDir) -> Told {
        Told {
            path: home.path().join("klipper"),
            python: home.path().join("klippy-env/bin/python"),
        }
    }

    #[test]
    fn klipper_is_where_it_says_with_the_environment_it_runs_in() {
        let home = home();
        let found = where_klipper_is(
            RepositorySection::default(),
            None,
            Some(told_in(&home)),
            KnownUpdate::default(),
            Some("klipper-1".to_owned()),
        )
        .unwrap();

        assert_eq!(found.path, home.path().join("klipper"));
        assert_eq!(found.virtualenv, Some(home.path().join("klippy-env")));
        assert_eq!(found.requirements.as_deref(), Some(KLIPPERS_REQUIREMENTS));
        assert_eq!(found.services, ["klipper-1"]);
    }

    #[test]
    fn a_klipper_that_no_longer_starts_is_where_it_was() {
        let home = home();
        let known = KnownUpdate {
            path: Some(home.path().join("klipper")),
            virtualenv: Some(home.path().join("klippy-env")),
            ..KnownUpdate::default()
        };
        let found =
            where_klipper_is(RepositorySection::default(), None, None, known, None).unwrap();

        assert_eq!(found.path, home.path().join("klipper"));
        assert_eq!(found.virtualenv, Some(home.path().join("klippy-env")));
        assert_eq!(found.services, [KLIPPER]);
    }

    #[test]
    fn a_folder_without_klipper_in_it_is_not_taken_for_one() {
        let home = home();
        let elsewhere = Some(home.path().join("klippy-env"));

        let found = where_klipper_is(
            RepositorySection::default(),
            elsewhere,
            Some(told_in(&home)),
            KnownUpdate::default(),
            None,
        );

        assert_eq!(found, None);
    }
}
