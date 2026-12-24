use tiller_machine::{Repository, ToolError};
use tiller_protocol::calls::updates::GitRepository;
use tiller_store::{UnfinishedUpdate, UpdateStage, WayBack};

use super::{
    KLIPPER, UpdateError, changing, keep_unfinished,
    looking::{known_after, look, tell_everyone},
    places::{Place, place, places},
    restarting::{refuse_if_anything_prints, refuse_unfit_services, restart_services},
    settle,
    telling::Telling,
    undoing::take_back,
};
use crate::{ApiError, App, api_error::in_full};

struct Way {
    branch: String,
    from: String,
    to: String,
    is_forward: bool,
}

pub(crate) async fn go_forward(app: &App, name: &str) -> Result<(), ApiError> {
    let place = place(app, name).await?;
    let turn = app
        .updates()
        .take_turn_when_asked(changing(format!("an update of {name}")))
        .await?;

    refuse_if_anything_prints(app).await?;

    let telling = Telling::about(app, name);
    let gone = telling.end(forward(app, &place, &telling).await);

    drop(turn);
    tell_everyone(app).await;

    gone.map(drop)
}

pub(crate) async fn go_forward_with_all(app: &App) -> Result<(), ApiError> {
    let places = places(app).await;
    let turn = app
        .updates()
        .take_turn_when_asked(changing("an update of everything"))
        .await?;

    refuse_if_anything_prints(app).await?;

    let telling = Telling::about(app, "full");
    let (klippers, others) = places
        .into_values()
        .partition::<Vec<_>, _>(|place| place.name == KLIPPER);

    let all = async {
        for place in others.iter().chain(&klippers) {
            match forward(app, place, &telling).await {
                Ok(()) => {}

                Err(ApiError::Update(
                    error @ (UpdateError::Tool(_) | UpdateError::NotUndoneYet(_)),
                )) => telling.say(format!("{} is left out: {}", place.name, in_full(&error))),

                Err(error) => return Err(error),
            }
        }

        telling.say("Packages of the system and tiller itself are not updated from here");

        Ok(())
    };
    let gone = telling.end(all.await);

    drop(turn);
    tell_everyone(app).await;

    gone
}

async fn forward(app: &App, place: &Place, telling: &Telling<'_>) -> Result<(), ApiError> {
    let name = &place.name;

    refuse_what_is_unfinished(app, name)?;

    let repository = app.updates().tools.repository(&place.path).await?;
    let state = repository.state().await?;

    state.may_go_forward()?;

    let listed = app
        .updates()
        .known(name)
        .read::<GitRepository>()
        .filter(|seen| seen.current_hash == state.head)
        .map(|seen| seen.remote_hash);

    let Some(to) = listed else {
        return Err(ToolError::NothingNew.into());
    };

    if to == state.head {
        telling.say(format!("{name} is up to date"));

        return Ok(());
    }

    let way = Way {
        branch: state.branch.unwrap_or_default(),
        from: state.head,
        to,
        is_forward: true,
    };

    carry_out(app, place, &repository, way, telling).await
}

pub(crate) async fn go_back(app: &App, name: &str) -> Result<(), ApiError> {
    let place = place(app, name).await?;
    let turn = app
        .updates()
        .take_turn_when_asked(changing(format!("rolling {name} back")))
        .await?;

    refuse_if_anything_prints(app).await?;

    let telling = Telling::about(app, format!("rollback_{name}"));
    let gone = telling.end(back(app, &place, &telling).await);

    drop(turn);
    tell_everyone(app).await;

    gone
}

async fn back(app: &App, place: &Place, telling: &Telling<'_>) -> Result<(), ApiError> {
    let name = &place.name;

    refuse_what_is_unfinished(app, name)?;

    let way = app
        .updates()
        .known(name)
        .way_back
        .ok_or_else(|| UpdateError::NoWayBack(name.clone()))?;
    let repository = app.updates().tools.repository(&place.path).await?;
    let state = repository.state().await?;

    if state.head != way.left_at || state.branch.as_ref() != Some(&way.branch) {
        return Err(ToolError::MovedSince.into());
    }

    state.refuse_changes()?;

    let way = Way {
        branch: way.branch,
        from: state.head,
        to: way.commit,
        is_forward: false,
    };

    carry_out(app, place, &repository, way, telling).await
}

fn refuse_what_is_unfinished(app: &App, name: &str) -> Result<(), UpdateError> {
    match app.updates().unfinished(name) {
        Some(_) => Err(UpdateError::NotUndoneYet(name.to_owned())),
        None => Ok(()),
    }
}

async fn carry_out(
    app: &App,
    place: &Place,
    repository: &Repository,
    way: Way,
    telling: &Telling<'_>,
) -> Result<(), ApiError> {
    refuse_unfit_services(app, place).await?;

    let requirements = changed_requirements(app, place, repository, &way).await?;
    let version = repository.version(&way.from).await?;
    let next = repository.version(&way.to).await?;

    let mut update = UnfinishedUpdate {
        path: place.path.clone(),
        branch: way.branch.clone(),
        from: way.from.clone(),
        to: way.to.clone(),
        version: version.clone(),
        virtualenv: place.virtualenv.clone(),
        requirements,
        services: place.services.clone(),
        stage: UpdateStage::Moving,
    };

    refuse_if_anything_prints(app).await?;
    keep_unfinished(app, &place.name, update.clone()).await?;
    telling.say(format!(
        "Bringing {} from {version} to {next}...",
        place.name
    ));

    match steps(app, place, repository, &way, &mut update, telling).await {
        Ok(()) => Ok(()),
        Err(why) => Err(take_back(app, &place.name, &update, why, telling).await),
    }
}

async fn changed_requirements(
    app: &App,
    place: &Place,
    repository: &Repository,
    way: &Way,
) -> Result<Option<String>, ApiError> {
    let Some(file) = &place.requirements else {
        return Ok(None);
    };

    let after = repository.file_at(&way.to, file).await?;

    if after.is_none() || after == repository.file_at(&way.from, file).await? {
        return Ok(None);
    }

    let virtualenv = place
        .virtualenv
        .as_ref()
        .ok_or_else(|| UpdateError::PythonUnknown(place.name.clone()))?;

    app.updates().tools.python_of(virtualenv)?;

    Ok(Some(file.clone()))
}

async fn steps(
    app: &App,
    place: &Place,
    repository: &Repository,
    way: &Way,
    update: &mut UnfinishedUpdate,
    telling: &Telling<'_>,
) -> Result<(), ApiError> {
    let name = &place.name;

    if way.is_forward {
        repository.go_forward(&way.to).await?;
    } else {
        repository.go_back(&way.to).await?;
    }

    if let (Some(file), Some(virtualenv)) = (&update.requirements, &update.virtualenv) {
        update.stage = UpdateStage::Packages;
        keep_unfinished(app, name, update.clone()).await?;
        telling.say("Installing Python packages, which can take minutes...");
        app.updates()
            .tools
            .install_python_packages(virtualenv, repository.path(), file)
            .await?;
    }

    if !place.services.is_empty() {
        update.stage = UpdateStage::Restarting;
        keep_unfinished(app, name, update.clone()).await?;
        restart_services(app, &place.services, telling).await?;
    }

    let mut known = known_after(app, place, &look(app, place).await);

    known.trouble = None;
    known.way_back = way.is_forward.then(|| WayBack {
        branch: way.branch.clone(),
        commit: way.from.clone(),
        version: update.version.clone(),
        left_at: way.to.clone(),
    });

    settle(app, name, known).await
}
