use std::convert::Infallible;

use tiller_machine::ToolError;
use tiller_protocol::calls::updates::GitRepository;
use tiller_store::{UnfinishedUpdate, UpdateStage};
use tokio::time::sleep;

use super::{
    UpdateError, as_seen, changing,
    looking::tell_everyone,
    restarting::{refuse_if_anything_prints, restart_services},
    settle,
    telling::Telling,
};
use crate::{
    ApiError, App,
    api_error::in_full,
    print::{until_klipper_is_met, until_nothing_prints},
};

const TRIES: u32 = 5;

pub(super) async fn take_back(
    app: &App,
    name: &str,
    update: &UnfinishedUpdate,
    why: ApiError,
    telling: &Telling<'_>,
) -> ApiError {
    let name = name.to_owned();
    let why = Box::new(why);

    telling.say(format!(
        "It failed, so {name} goes back to {}: {}",
        update.version,
        in_full(&why)
    ));

    let has_restarted = update.stage == UpdateStage::Restarting;

    match undo(app, &name, update, has_restarted, telling).await {
        Ok(()) => UpdateError::AsItWasBefore { name, why },

        Err(trouble) => {
            app.updates().is_owed.notify_one();

            UpdateError::NotAsItWasBefore {
                name,
                why,
                trouble: Box::new(trouble),
            }
        }
    }
    .into()
}

async fn undo(
    app: &App,
    name: &str,
    update: &UnfinishedUpdate,
    restarts: bool,
    telling: &Telling<'_>,
) -> Result<(), ApiError> {
    refuse_if_anything_prints(app).await?;

    let tools = &app.updates().tools;
    let repository = tools.repository(&update.path).await?;

    repository
        .undo(&update.branch, &update.from, &update.to)
        .await?;

    if update.stage >= UpdateStage::Packages
        && let (Some(file), Some(virtualenv)) = (&update.requirements, &update.virtualenv)
        && repository.file_at(&update.from, file).await?.is_some()
    {
        telling.say("Installing the Python packages of before...");
        tools
            .install_python_packages(virtualenv, repository.path(), file)
            .await?;
    }

    if restarts {
        restart_services(app, &update.services, telling).await?;
    }

    settle_as_before(app, name, update, None).await
}

async fn settle_as_before(
    app: &App,
    name: &str,
    update: &UnfinishedUpdate,
    trouble: Option<String>,
) -> Result<(), ApiError> {
    let mut known = app.updates().known(name);

    known.seen = as_seen(&app.updates().tools.look(&update.path).await);
    known.path = Some(update.path.clone());
    known.trouble = trouble;

    settle(app, name, known).await
}

pub(crate) async fn undo_what_is_owed(app: &App) -> Infallible {
    for (name, update) in app.updates().unfinished_ones() {
        let told = format!(
            "tillerd ended in the middle of an update of {name}. It goes back to {} once nothing \
             prints.",
            update.version
        );

        tracing::warn!(name, "an update was cut short");
        app.tell_console(format!("!! {told}"));
    }

    if !app.updates().unfinished_ones().is_empty() {
        until_klipper_is_met(app).await;
    }

    let mut tries = 0;

    loop {
        let Some((name, update)) = app.updates().unfinished_ones().pop_first() else {
            tries = 0;
            app.updates().is_owed.notified().await;

            continue;
        };

        until_nothing_prints(app).await;

        let turn = app
            .updates()
            .wait_for_turn(changing(format!("undoing an update of {name}")))
            .await;

        if app.updates().unfinished(&name).as_ref() != Some(&update) {
            continue;
        }

        let telling = Telling::about(app, format!("undo_{name}"));
        let undone = telling.end(undo(app, &name, &update, true, &telling).await);
        let again = match undone {
            Ok(()) => false,

            Err(error) if is_worth_another_try(&error) && tries < TRIES => true,

            Err(error) => {
                let left = format!(
                    "{} and could not be undone, so look at it yourself or recover it: {}",
                    GitRepository::CUT_SHORT,
                    in_full(&error)
                );

                app.tell_console(format!("!! {name}: {left}"));

                settle_as_before(app, &name, &update, Some(left))
                    .await
                    .inspect_err(|error| tracing::warn!(%error, "an update stays unfinished"))
                    .is_err()
            }
        };

        drop(turn);
        tell_everyone(app).await;

        if again {
            tries += 1;
            sleep(app.limits().updates.undone_again_after).await;
        } else {
            tries = 0;
        }
    }
}

fn is_worth_another_try(error: &ApiError) -> bool {
    !matches!(
        error,
        ApiError::Update(UpdateError::Tool(
            ToolError::ChangedFiles { .. }
                | ToolError::MovedSince
                | ToolError::NoRepository { .. }
                | ToolError::UnsafeSetting { .. }
        ))
    )
}
