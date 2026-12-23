use std::{collections::HashSet, convert::Infallible, path::Path};

use tiller_files::{FilesError, RelativePath};
use tiller_store::GcodeStamp;
use tokio::time::sleep;

use super::{
    announce::announce_root,
    metadata::{Reading, gcode_at},
};
use crate::{
    ApiError, App,
    files::{GCODES, Pace},
    gcodes::record::{Record, owes_pictures},
    turns::Urgency,
};

type Owing = (String, GcodeStamp);

pub async fn pay(app: &App) -> Infallible {
    let mut given_up = Vec::new();

    loop {
        app.gcodes().until_pictures_are_owed().await;

        loop {
            sleep(app.limits().save_again_after).await;

            match pay_what_fits(app, &mut given_up).await {
                Ok(0) => break,
                Ok(_still_owed) => {}
                Err(error) => tracing::warn!(%error, "the images still owed were not looked for"),
            }
        }
    }
}

async fn pay_what_fits(app: &App, given_up: &mut Vec<Owing>) -> Result<usize, ApiError> {
    let mut owing = app.store().read(|store| Ok(store.gcode_stamps()?)).await?;

    owing.retain(|(_, stamp)| owes_pictures(stamp));
    given_up.retain(|one| owing.contains(one));
    owing.retain(|one| !given_up.contains(one));

    if app.gcodes().is_in_debt() {
        return Ok(owing.len());
    }

    let mut still_owed = 0;
    let mut written = 0;
    let mut full = HashSet::new();

    for one in owing {
        let name = one.0.as_str();
        let folder = Path::new(name).parent().map(Path::to_owned);

        if full.contains(&folder) {
            still_owed += 1;
            continue;
        }

        match are_written(app, name).await {
            Ok(true) => written += 1,
            Ok(false) => still_owed += 1,

            Err(ApiError::Files(FilesError::NoRoom)) => {
                still_owed += 1;
                full.insert(folder);
            }

            Err(error) if error.is_a_fault_of_the_store() => {
                tracing::warn!(%error, name, "a file's images wait for the store");
                still_owed += 1;
            }

            Err(error) => {
                tracing::warn!(%error, name, "a file's images are given up");
                given_up.push(one);
            }
        }
    }

    if written > 0 {
        tracing::info!(files = written, "wrote the images a full disk kept out");
        announce_root(app, GCODES).await;
    }

    Ok(still_owed)
}

async fn are_written(app: &App, name: &str) -> Result<bool, ApiError> {
    let path = RelativePath::parse(name)?;

    let files = app.files().all().clone();
    let wanted = path.clone();

    let record = app
        .store()
        .read(move |store| Record::find(store, &files, &wanted))
        .await?;

    let Some(record) = record else {
        return Ok(false);
    };

    let wanted = path.clone();
    let pictures = record.pictures_with_those_kept_out();

    app.files()
        .run(Pace::Quick, move |files| {
            files.refuse_unless_pictures_fit(&wanted, &pictures)
        })
        .await?;

    let read = gcode_at(app, &path, Reading::Again, Urgency::Whenever).await?;

    Ok(read.is_some_and(|gcode| gcode.is_newly_kept && !gcode.owes_pictures))
}
