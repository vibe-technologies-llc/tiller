use std::time::{SystemTime, UNIX_EPOCH};

use tiller_machine::Repository;
use tiller_protocol::calls::updates::{NewCommit, RecoveryPlan, ThrownAway};

use super::{
    UpdateError, changing,
    looking::{known_after, look, tell_everyone},
    places::{Place, place},
    restarting::{refuse_if_anything_prints, refuse_unfit_services, restart_services},
    settle,
    telling::Telling,
};
use crate::{ApiError, App, api_error::in_full};

pub(crate) async fn plan(app: &App, name: &str) -> Result<RecoveryPlan, ApiError> {
    let place = place(app, name).await?;
    let repository = app.updates().tools.repository(&place.path).await?;
    let plan = repository.plan_a_recovery().await?;

    Ok(RecoveryPlan {
        name: place.name,
        version: repository.version(&plan.to).await?,
        branch: plan.branch,
        thrown_away: ThrownAway {
            files: plan.files,
            commits: plan.commits.iter().map(told).collect(),
        },
    })
}

fn told(commit: &NewCommit) -> String {
    let sign = commit.sha.get(..8).unwrap_or(&commit.sha);

    format!("{sign} {}", commit.subject)
}

pub(crate) async fn recover(app: &App, name: &str, anew: bool) -> Result<(), ApiError> {
    let place = place(app, name).await?;
    let turn = app
        .updates()
        .take_turn_when_asked(changing(format!("recovering {name}")))
        .await?;

    refuse_if_anything_prints(app).await?;
    refuse_unfit_services(app, &place).await?;

    let telling = Telling::about(app, format!("recover_{name}"));
    let recovered = async {
        let before = if anew {
            clone_anew(app, &place, &telling).await?
        } else {
            throw_changes_away(app, &place, &telling).await?
        };

        follow_up(app, &place, before, &telling).await
    };

    let recovered = telling.end(recovered.await);

    drop(turn);
    tell_everyone(app).await;

    recovered
}

async fn throw_changes_away(
    app: &App,
    place: &Place,
    telling: &Telling<'_>,
) -> Result<Option<String>, ApiError> {
    let repository = app.updates().tools.repository(&place.path).await?;
    let before = repository.commit("HEAD").await?;
    let plan = repository.plan_a_recovery().await?;

    for file in &plan.files {
        telling.say(format!("Changes thrown away: {file}"));
    }

    for commit in &plan.commits {
        telling.say(format!("Commit thrown away: {}", told(commit)));
    }

    refuse_if_anything_prints(app).await?;
    repository.recover(&plan).await?;

    Ok(before)
}

async fn clone_anew(
    app: &App,
    place: &Place,
    telling: &Telling<'_>,
) -> Result<Option<String>, ApiError> {
    let tools = &app.updates().tools;
    let before = match tools.repository(&place.path).await {
        Ok(repository) => repository.commit("HEAD").await.ok().flatten(),
        Err(_damaged) => None,
    };
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    telling.say("Cloning it anew. The folder of now is kept beside it, with all that is in it...");

    let kept = tools
        .clone_anew(
            &place.path,
            place.virtualenv.as_deref(),
            &seconds.to_string(),
        )
        .await?;

    telling.say(format!("The folder of before is {} now", kept.display()));

    Ok(before)
}

async fn follow_up(
    app: &App,
    place: &Place,
    before: Option<String>,
    telling: &Telling<'_>,
) -> Result<(), ApiError> {
    let tools = &app.updates().tools;
    let repository = tools.repository(&place.path).await?;

    let followed = async {
        if let (Some(file), Some(virtualenv)) = (&place.requirements, &place.virtualenv)
            && needs_packages(&repository, before.as_deref(), file).await?
        {
            telling.say("Installing Python packages, which can take minutes...");
            tools
                .install_python_packages(virtualenv, repository.path(), file)
                .await?;
        }

        restart_services(app, &place.services, telling).await
    }
    .await;

    let mut known = known_after(app, place, &look(app, place).await);

    known.way_back = None;
    known.trouble = followed.as_ref().err().map(|error| {
        format!(
            "It was recovered, but not all that follows went well: {}",
            in_full(error)
        )
    });
    settle(app, &place.name, known).await?;

    followed.map_err(|why| {
        UpdateError::RecoveredInPart {
            name: place.name.clone(),
            why: Box::new(why),
        }
        .into()
    })
}

async fn needs_packages(
    repository: &Repository,
    before: Option<&str>,
    file: &str,
) -> Result<bool, ApiError> {
    let now = repository.file_at("HEAD", file).await?;
    let before = match before {
        Some(before) => repository.file_at(before, file).await?,
        None => None,
    };

    Ok(now.is_some() && now != before)
}
