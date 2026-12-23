use std::{collections::HashSet, convert::Infallible, path::Path, sync::Arc};

use futures_util::{StreamExt as _, stream};
use tiller_files::{
    FileVersion, Files, FilesError, GcodeReading, ListedFile, Picture, RelativePath,
    is_packaged_gcode, is_readable_gcode,
};
use tiller_protocol::calls::files::{
    FileAction, FileChange, GcodeDetails, GcodeMetadata, ThumbnailDetails,
};
use tiller_store::{GcodeFile, GcodeStamp, StoreError};
use uuid::Uuid;

use super::{
    announce::announce_root,
    packages::{Packages, unpack},
};
use crate::{
    ApiError, App,
    files::{GCODES, Pace},
    gcodes::{
        owed::Debt,
        record::{
            Keeping, details_of, is_by_this_reader, is_of, last_job_of, metadata_of, owes_pictures,
            pictures_of, stamp_of,
        },
    },
    turns::Urgency,
};

const MOST_READINGS_OF_A_CHANGING_FILE: usize = 3;
const FORGOTTEN_AT_ONCE: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    IfChanged,
    Again,
}

#[derive(Clone, Debug)]
pub struct Gcode {
    path: RelativePath,
    version: FileVersion,
    details: GcodeDetails,
    pub is_newly_kept: bool,
    pub owes_pictures: bool,
}

impl Gcode {
    pub fn into_metadata(self) -> GcodeMetadata {
        metadata_of(&self.path, self.version, self.details)
    }

    pub fn thumbnails(&self) -> Vec<ThumbnailDetails> {
        let folder = self.path.as_path().parent().unwrap_or(Path::new(""));

        self.details
            .thumbnails
            .iter()
            .map(|thumbnail| ThumbnailDetails {
                width: thumbnail.width,
                height: thumbnail.height,
                size: thumbnail.size,
                thumbnail_path: folder.join(&thumbnail.relative_path).display().to_string(),
            })
            .collect()
    }
}

pub async fn kept_in_folder(
    app: &App,
    folder: RelativePath,
    listed: Vec<(String, FileVersion)>,
) -> Vec<Option<Box<GcodeDetails>>> {
    let count = listed.len();

    let kept = app.store().read(move |store| {
        let paths = listed
            .iter()
            .map(|(name, _)| RelativePath::parse(name).map(|name| folder.join(&name)))
            .collect::<Result<Vec<_>, _>>()?;
        let texts = paths.iter().map(ToString::to_string).collect::<Vec<_>>();
        let files = store.gcode_files(texts.iter().map(String::as_str))?;

        Ok(paths
            .iter()
            .zip(&listed)
            .zip(files)
            .map(|((path, (_, version)), file)| {
                let file = file.filter(|file| is_of(&file.stamp, *version))?;

                details_of(path, &file).ok().map(Box::new)
            })
            .collect())
    });

    kept.await.unwrap_or_else(|_| vec![None; count])
}

pub async fn gcode_at(
    app: &App,
    path: &RelativePath,
    reading: Reading,
    urgency: Urgency,
) -> Result<Option<Gcode>, ApiError> {
    if reading == Reading::IfChanged
        && let Some(kept) = kept_at(app, path).await?
    {
        return Ok(Some(kept));
    }

    let Some(_turn) = app.gcodes().turns.take(urgency).await else {
        app.gcodes().look_over();

        return Ok(None);
    };

    if reading == Reading::IfChanged
        && let Some(kept) = kept_at(app, path).await?
    {
        return Ok(Some(kept));
    }

    for _ in 0..MOST_READINGS_OF_A_CHANGING_FILE {
        let wanted = path.clone();
        let read = app
            .files()
            .run(Pace::Quick, move |files| files.read_gcode(&wanted))
            .await?;

        let Some(read) = read else {
            forget(app, vec![path.to_string()]).await;

            return Ok(None);
        };

        if let Some(gcode) = keep(app, path.clone(), read).await? {
            return Ok(Some(gcode));
        }
    }

    tracing::info!(%path, "a file kept changing while it was read");

    Ok(None)
}

async fn kept_at(app: &App, path: &RelativePath) -> Result<Option<Gcode>, ApiError> {
    let wanted = path.clone();
    let version = app
        .files()
        .run(Pace::Quick, move |files| files.gcode_version(&wanted))
        .await?;

    let Some(version) = version else {
        return Ok(None);
    };

    let path = path.clone();
    let kept = app.store().read(move |store| {
        let files = store.gcode_files([path.to_string().as_str()])?;

        files
            .into_iter()
            .flatten()
            .find(|file| is_of(&file.stamp, version))
            .map(|file| {
                Ok(Gcode {
                    details: details_of(&path, &file)?,
                    path,
                    version,
                    is_newly_kept: false,
                    owes_pictures: owes_pictures(&file.stamp),
                })
            })
            .transpose()
    });

    Ok(kept.await.unwrap_or_default())
}

async fn keep(
    app: &App,
    path: RelativePath,
    mut read: GcodeReading,
) -> Result<Option<Gcode>, ApiError> {
    let files = app.files().all().clone();
    let owed = Debt::Reading(path.clone());

    let kept = app
        .store()
        .write(move |store| {
            if files.gcode_version(&path)? != Some(read.version) {
                return Ok(None);
            }

            let name = path.to_string();
            let before = store
                .gcode_files([name.as_str()])
                .ok()
                .and_then(|mut found| found.pop().flatten());

            let pictures = read.keep_pictures();
            let file = GcodeFile {
                stamp: stamp_of(read.version, &read.kept_out),
                uuid: Uuid::new_v4().as_u128(),
                json: serde_json::to_vec(&Keeping {
                    metadata: &read.metadata,
                    pictures: &pictures,
                    kept_out: &read.kept_out,
                    last_job: before
                        .as_ref()
                        .and_then(|before| last_job_of(before, read.version)),
                })
                .map_err(StoreError::from)?,
            };

            files.remove_pictures(
                &path,
                &no_longer_among(&pictures, pictures_of(before.as_ref())),
            );

            let details = details_of(&path, &file)?;
            let refusal = store
                .keep_gcode_files(&[(name, Some(file))])
                .inspect_err(|error| tracing::warn!(%error, %path, "metadata was not kept"))
                .err()
                .map(ApiError::from);

            let gcode = Gcode {
                path,
                version: read.version,
                details,
                is_newly_kept: refusal.is_none(),
                owes_pictures: !read.kept_out.is_empty(),
            };

            Ok(Some((gcode, refusal)))
        })
        .await;

    match kept {
        Ok(Some((gcode, refusal))) => {
            if let Some(refusal) = refusal {
                owe_after(app, &refusal, owed);
            } else if gcode.owes_pictures {
                app.gcodes().owe_pictures();
            }

            Ok(Some(gcode))
        }

        Ok(None) => Ok(None),

        Err(error) => {
            owe_after(app, &error, owed);

            Err(error)
        }
    }
}

fn owe_after(app: &App, error: &ApiError, debt: Debt) {
    if error.is_a_fault_of_the_store() {
        app.gcodes().owe(debt);
    }
}

fn no_longer_among(now: &[Picture], before: Vec<Picture>) -> Vec<Picture> {
    let names = |picture: &Picture| (picture.width, picture.height, picture.format);

    before
        .into_iter()
        .filter(|old| now.iter().all(|new| names(new) != names(old)))
        .collect()
}

pub async fn follow(app: &App, change: &FileChange) {
    let inside_gcodes = |root: &str, path: &str| {
        (root == GCODES)
            .then(|| RelativePath::parse(path).ok())
            .flatten()
    };

    let here = inside_gcodes(&change.item.root, &change.item.path);
    let before = change
        .source_item
        .as_ref()
        .and_then(|source| inside_gcodes(&source.root, &source.path));

    match change.action {
        FileAction::DeleteFile | FileAction::DeleteDir => {
            forget(app, here.iter().map(ToString::to_string).collect()).await;
        }

        FileAction::MoveFile | FileAction::MoveDir => {
            if let Some(before) = before {
                carry(app, before, here.clone(), change.action).await;
            }
        }

        _ => {}
    }

    let Some(here) = here else {
        return;
    };

    match change.action {
        FileAction::CreateFile | FileAction::ModifyFile | FileAction::MoveFile
            if is_packaged_gcode(&here) =>
        {
            app.gcodes().look_over();
        }

        FileAction::CreateFile | FileAction::ModifyFile | FileAction::MoveFile => {
            if let Err(error) =
                gcode_at(app, &here, Reading::IfChanged, Urgency::SomeoneWaits).await
            {
                tracing::warn!(%error, file = %here, "a file's metadata was not read");
            }
        }

        FileAction::CreateDir | FileAction::MoveDir | FileAction::RootUpdate => {
            app.gcodes().look_over();
        }

        FileAction::DeleteFile | FileAction::DeleteDir | FileAction::ZipFiles => {}
    }
}

pub async fn forget(app: &App, paths: Vec<String>) {
    let files = app.files().all().clone();
    let owed = paths.clone();

    let forgotten = app.store().write(move |store| {
        let mut changes = Vec::new();

        for path in paths {
            for (name, file) in store.gcode_files_at_or_below(&path)? {
                let gone = RelativePath::parse(&name)
                    .ok()
                    .filter(|path| matches!(files.gcode_version(path), Ok(None)));

                if let Some(gone) = gone {
                    files.remove_pictures(&gone, &pictures_of(Some(&file)));
                    changes.push((name, None));
                }
            }
        }

        Ok(store.keep_gcode_files(&changes)?)
    });

    if let Err(error) = forgotten.await {
        for path in owed {
            owe_after(app, &error, Debt::Forgetting(path));
        }
    }
}

pub async fn carry(app: &App, from: RelativePath, to: Option<RelativePath>, action: FileAction) {
    let files = app.files().all().clone();
    let owed = Debt::Carrying {
        from: from.clone(),
        to: to.clone(),
        action,
    };

    let carried = app.store().write(move |store| {
        let mut changes = Vec::new();

        for (name, file) in store.gcode_files_at_or_below(&from.to_string())? {
            let Ok(old) = RelativePath::parse(&name) else {
                continue;
            };

            if !matches!(files.gcode_version(&old), Ok(None)) {
                continue;
            }

            let pictures = pictures_of(Some(&file));
            let new = to
                .as_ref()
                .and_then(|to| old.moved_along(&from, to))
                .filter(|new| {
                    matches!(files.gcode_version(new), Ok(Some(version)) if is_of(&file.stamp, version))
                });

            changes.push((name, None));

            let Some(new) = new else {
                files.remove_pictures(&old, &pictures);

                continue;
            };

            if action == FileAction::MoveDir || files.move_pictures(&old, &new, &pictures) {
                let new_name = new.to_string();
                let replaced = store.gcode_files([new_name.as_str()])?;

                files.remove_pictures(
                    &new,
                    &no_longer_among(
                        &pictures,
                        pictures_of(replaced.first().and_then(Option::as_ref)),
                    ),
                );
                changes.push((new_name, Some(file)));
            }
        }

        Ok(store.keep_gcode_files(&changes)?)
    });

    if let Err(error) = carried.await {
        owe_after(app, &error, owed);
    }
}

struct Found {
    gone: Vec<String>,
    new: Vec<RelativePath>,
    packages: Vec<ListedFile>,
}

pub async fn look_over(app: &App) -> Infallible {
    let mut packages = Packages::default();

    loop {
        tokio::select! {
            () = app.gcodes().asked_to_look_over() => {}
            () = packages.may_be_unpacked(app) => {}
        }

        match read_what_is_new(app, &mut packages).await {
            Ok(0) => {}

            Ok(read) => {
                tracing::info!(read, "read the metadata of files found");
                announce_root(app, GCODES).await;
            }

            Err(error) => {
                tracing::warn!(%error, "the g-code files were not looked over");
                owe_after(app, &error, Debt::LookingOver);
            }
        }

        app.gcodes().say_they_were_looked_over();
    }
}

async fn read_what_is_new(app: &App, packages: &mut Packages) -> Result<usize, ApiError> {
    let kept = app.store().read(|store| Ok(store.gcode_stamps()?)).await?;

    if kept.iter().any(|(_, stamp)| owes_pictures(stamp)) {
        app.gcodes().owe_pictures();
    }

    let Found {
        gone,
        mut new,
        packages: packed,
    } = app
        .files()
        .run(Pace::Quick, move |files| compare(files, &kept))
        .await?;

    for some in gone.chunks(FORGOTTEN_AT_ONCE) {
        forget(app, some.to_vec()).await;
    }

    let unpacked = unpack(app, packed, packages).await;

    new.retain(|path| !unpacked.contains(path));
    new.extend(unpacked);

    let read = stream::iter(new)
        .map(|path| async move {
            if app.gcodes().is_in_debt() {
                app.gcodes().owe(Debt::Reading(path));

                return false;
            }

            gcode_at(app, &path, Reading::IfChanged, Urgency::Whenever)
                .await
                .inspect_err(|error| tracing::warn!(%error, %path, "metadata was not read"))
                .ok()
                .flatten()
                .is_some_and(|gcode| gcode.is_newly_kept)
        })
        .buffer_unordered(app.gcodes().at_once)
        .filter(|is_kept| std::future::ready(*is_kept))
        .count()
        .await;

    Ok(read)
}

fn compare(files: &Arc<Files>, kept: &[(String, GcodeStamp)]) -> Result<Found, FilesError> {
    let there = files.list_root(GCODES)?;
    let names = there
        .iter()
        .map(|file| file.path.to_string())
        .collect::<Vec<_>>();
    let known = kept
        .iter()
        .filter(|(_, stamp)| is_by_this_reader(stamp))
        .map(|(name, stamp)| (name.as_str(), stamp.size, stamp.modified.to_bits()))
        .collect::<HashSet<_>>();
    let present = names.iter().map(String::as_str).collect::<HashSet<_>>();

    let gone = kept
        .iter()
        .map(|(name, _)| name)
        .filter(|name| !present.contains(name.as_str()))
        .cloned()
        .collect();
    let new = there
        .iter()
        .zip(&names)
        .filter(|(file, name)| {
            let stamp = (name.as_str(), file.info.size, file.info.modified.to_bits());

            is_readable_gcode(&file.path) && file.info.size > 0 && !known.contains(&stamp)
        })
        .map(|(file, _)| file.path.clone())
        .collect();

    let packages = there
        .into_iter()
        .filter(|file| is_packaged_gcode(&file.path) && file.info.size > 0)
        .collect();

    Ok(Found {
        gone,
        new,
        packages,
    })
}
