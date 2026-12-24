use std::collections::BTreeMap;

use tiller_protocol::calls::updates::{
    GitRepository, ReleasedProgram, SystemPackages, UpdateStatus, Updater,
};
use tiller_store::{KnownUpdate, UnfinishedUpdate};

use super::{
    SYSTEM, TILLER,
    looking::{ListedPackages, SeenRelease},
    places::{Place, places},
};
use crate::App;

const UNKNOWN: &str = "?";
const OUR_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

pub(crate) async fn status(app: &App) -> UpdateStatus {
    let updates = app.updates();
    let mut cut_short = updates.cut_short();

    let repositories = places(app).await.into_values().map(|place| {
        let known = updates.known(&place.name);
        let unfinished = cut_short.remove(&place.name);

        let shown = repository(&place, known, unfinished);

        (place.name, Updater::GitRepo(Box::new(shown)))
    });

    let mut version_info = repositories.collect::<BTreeMap<_, _>>();

    if app.config().updates.system_packages
        && let Some(listed) = updates.known(SYSTEM).read::<ListedPackages>()
    {
        version_info.insert(SYSTEM.to_owned(), Updater::System(system(listed)));
    }

    version_info.insert(TILLER.to_owned(), Updater::Zip(Box::new(tiller(app))));

    UpdateStatus {
        busy: updates.is_busy(),
        version_info,
        ..UpdateStatus::default()
    }
}

pub(crate) fn warnings(app: &App) -> Vec<String> {
    let updates = app.updates();
    let known = updates.known.lock().clone();

    let given_up = known
        .into_iter()
        .filter_map(|(name, known)| Some((name, known.trouble?)));
    let waiting = updates
        .cut_short()
        .into_iter()
        .map(|(name, update)| (name, to_be_undone(&update)));

    given_up
        .chain(waiting)
        .map(|(name, trouble)| format!("{name}: {trouble}"))
        .collect()
}

fn to_be_undone(update: &UnfinishedUpdate) -> String {
    format!(
        "{}. It is undone, back to {}, once nothing prints",
        GitRepository::CUT_SHORT,
        update.version
    )
}

fn repository(
    place: &Place,
    known: KnownUpdate,
    unfinished: Option<UnfinishedUpdate>,
) -> GitRepository {
    let seen = known
        .read::<GitRepository>()
        .filter(|_| known.path.as_ref() == Some(&place.path));
    let way_back = known
        .way_back
        .filter(|way| {
            seen.as_ref()
                .is_some_and(|seen| seen.current_hash == way.left_at)
        })
        .map(|way| way.version);

    let mut shown = seen.unwrap_or_else(|| GitRepository {
        detected_type: "git_repo".to_owned(),
        channel: "dev".to_owned(),
        version: UNKNOWN.to_owned(),
        remote_version: UNKNOWN.to_owned(),
        full_version_string: UNKNOWN.to_owned(),
        current_hash: UNKNOWN.to_owned(),
        remote_hash: UNKNOWN.to_owned(),
        remote_alias: UNKNOWN.to_owned(),
        remote_url: UNKNOWN.to_owned(),
        recovery_url: UNKNOWN.to_owned(),
        owner: UNKNOWN.to_owned(),
        branch: UNKNOWN.to_owned(),
        repo_name: UNKNOWN.to_owned(),
        warnings: vec!["This repository was not looked at yet".to_owned()],
        ..GitRepository::default()
    });

    shown.name.clone_from(&place.name);
    shown.rollback_version = way_back.unwrap_or_else(|| UNKNOWN.to_owned());
    shown.warnings.extend(known.trouble);
    shown
        .warnings
        .extend(unfinished.map(|update| to_be_undone(&update)));

    shown
}

fn system(listed: ListedPackages) -> SystemPackages {
    SystemPackages {
        name: SYSTEM.to_owned(),
        package_count: listed.packages.len(),
        package_list: listed.packages,
    }
}

fn tiller(app: &App) -> ReleasedProgram {
    let seen = app
        .updates()
        .known(TILLER)
        .read::<SeenRelease>()
        .filter(|_| app.config().updates.tiller_release.is_some())
        .unwrap_or_default();

    ReleasedProgram {
        name: TILLER.to_owned(),
        channel: "stable".to_owned(),
        channel_invalid: false,
        debug_enabled: false,
        owner: UNKNOWN.to_owned(),
        repo_name: TILLER.to_owned(),
        last_error: seen.trouble,
        version: OUR_VERSION.to_owned(),
        remote_version: if seen.version.is_empty() {
            UNKNOWN.to_owned()
        } else {
            seen.version
        },
        rollback_version: UNKNOWN.to_owned(),
        is_valid: true,
        anomalies: vec!["tiller is updated with the package it came in, not from here".to_owned()],
        warnings: Vec::new(),
        info_tags: Vec::new(),
    }
}
