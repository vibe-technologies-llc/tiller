mod announce;
mod checks;
mod download;
mod klipper;
mod metadata;
mod owed;
mod pack;
mod packages;
mod pictures;
mod room;
mod upload;
mod watch;

use std::{convert::Infallible, sync::Arc, time::SystemTime};

use axum::{
    Router,
    routing::{get, post},
};
use tiller_files::{
    Address, Change, Entry, FileVersion, Files, FilesError, Listing, RelativePath,
    default_archive_name, is_readable_gcode,
};
use tiller_protocol::{
    Call,
    calls::{
        checks::CheckFile,
        files::{
            CopyFile, CreateDirectory, DeleteDirectory, DeleteFile, Directory, DirectoryEntry,
            DiskUsage, FileAction, FileChange, FileEntry, FileRoot, GcodeDetails, GcodeMetadata,
            GetDirectory, GetMetadata, ListFiles, ListRoots, ListThumbnails, ListedFile, MoveFile,
            PackFiles, RootInfo, ScanMetadata, ThumbnailDetails, ZipFiles, Zipped,
        },
    },
};

pub use self::{
    announce::announce,
    pack::{PACKED, Packs},
};
use self::{
    announce::{announce_root, permissions},
    metadata::{Reading, follow, gcode_at, kept_in_folder},
};
use crate::{
    ApiError, App, Context, Registry, RegistryError, Route,
    files::{GCODES, Pace},
    turns::Urgency,
};

const DEFAULT_ROOT: &str = GCODES;
const ROOT_FOR_ARCHIVES: &str = "config";

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        ListFiles::METHOD,
        Some(Route::get("/server/files/list")),
        list,
    )?;
    registry.add(
        ListRoots::METHOD,
        Some(Route::get("/server/files/roots")),
        roots,
    )?;
    registry.add(
        GetDirectory::METHOD,
        Some(Route::get("/server/files/directory")),
        directory,
    )?;
    registry.add(
        CreateDirectory::METHOD,
        Some(Route::post("/server/files/directory")),
        create_directory,
    )?;
    registry.add(
        DeleteDirectory::METHOD,
        Some(Route::delete("/server/files/directory")),
        delete_directory,
    )?;
    registry.add(
        MoveFile::METHOD,
        Some(Route::post("/server/files/move")),
        move_file,
    )?;
    registry.add(
        CopyFile::METHOD,
        Some(Route::post("/server/files/copy")),
        copy_file,
    )?;
    registry.add(
        ZipFiles::METHOD,
        Some(Route::post("/server/files/zip")),
        zip_files,
    )?;
    registry.add(
        GetMetadata::METHOD,
        Some(Route::get("/server/files/metadata")),
        metadata,
    )?;
    registry.add(
        ScanMetadata::METHOD,
        Some(Route::post("/server/files/metascan")),
        scan_metadata,
    )?;
    registry.add(
        ListThumbnails::METHOD,
        Some(Route::get("/server/files/thumbnails")),
        thumbnails,
    )?;
    registry.add(
        PackFiles::METHOD,
        Some(Route::post("/tiller/files/pack")),
        pack::pack,
    )?;
    registry.add(
        CheckFile::METHOD,
        Some(Route::post("/tiller/files/check")),
        checks::check,
    )?;
    registry.add(DeleteFile::METHOD, None, delete_file)
}

pub async fn run(app: &App) -> Infallible {
    tokio::select! {
        never = checks::run(app) => never,
        never = watch::watch(app) => never,
        never = klipper::follow(app) => never,
        never = metadata::look_over(app) => never,
        never = owed::pay(app) => never,
        never = room::make_use_of_it(app) => never,
    }
}

pub fn transfers() -> Router<App> {
    Router::new()
        .route(
            &format!("{PACKED}{{secret}}"),
            get(pack::download).head(pack::peek),
        )
        .route("/server/files/upload", post(upload::upload))
        .route("/api/files/local", post(upload::upload_as_to_octoprint))
        .route("/server/files/klippy.log", get(download::klippy_log))
        .route("/server/files/moonraker.log", get(download::moonraker_log))
        .route(
            "/server/files/{*path}",
            get(download::download).delete(download::delete),
        )
}

async fn change(
    app: &App,
    pace: Pace,
    work: impl FnOnce(&Arc<Files>) -> Result<Change, FilesError> + Send + 'static,
) -> Result<FileChange, ApiError> {
    let change = change_without_gcodes(app, pace, work).await?;

    follow(app, &change).await;

    Ok(change)
}

async fn change_without_gcodes(
    app: &App,
    pace: Pace,
    work: impl FnOnce(&Arc<Files>) -> Result<Change, FilesError> + Send + 'static,
) -> Result<FileChange, ApiError> {
    let listeners = app.clone();

    app.files()
        .run(pace, move |files| Ok(announce(&listeners, work(files)?)))
        .await
}

async fn list(context: Context, asked: ListFiles) -> Result<Vec<ListedFile>, ApiError> {
    let root = asked.root.unwrap_or_else(|| DEFAULT_ROOT.to_owned());

    context
        .app
        .files()
        .run(Pace::Quick, move |files| {
            Ok(files
                .list_root(&root)?
                .into_iter()
                .map(|file| ListedFile {
                    path: file.path.to_string(),
                    modified: file.info.modified,
                    size: file.info.size,
                    permissions: permissions(file.info.permissions),
                })
                .collect())
        })
        .await
}

async fn roots(context: Context, _asked: ListRoots) -> Result<Vec<FileRoot>, ApiError> {
    Ok(context
        .app
        .files()
        .all()
        .roots()
        .iter()
        .map(|root| FileRoot {
            name: root.name().to_owned(),
            path: root.folder().display().to_string(),
            permissions: permissions(root.access().into()),
        })
        .collect())
}

async fn directory(context: Context, asked: GetDirectory) -> Result<Directory, ApiError> {
    let address = Address::parse(asked.path.as_deref().unwrap_or(DEFAULT_ROOT))?;
    let folder = address.clone();

    let listing = context
        .app
        .files()
        .run(Pace::Quick, move |files| files.list_folder(&address))
        .await?;

    let details = if asked.extended && folder.root == GCODES {
        details_of_listed(&context.app, folder.path, &listing).await
    } else {
        vec![None; listing.files.len()]
    };

    Ok(Directory {
        dirs: listing
            .folders
            .into_iter()
            .map(|Entry { name, info }| DirectoryEntry {
                modified: info.modified,
                size: info.size,
                permissions: permissions(info.permissions),
                dirname: name,
            })
            .collect(),
        files: listing
            .files
            .into_iter()
            .zip(details)
            .map(|(Entry { name, info }, gcode)| FileEntry {
                modified: info.modified,
                size: info.size,
                permissions: permissions(info.permissions),
                filename: name,
                gcode,
            })
            .collect(),
        disk_usage: DiskUsage {
            total: listing.disk.total,
            used: listing.disk.used,
            free: listing.disk.free,
        },
        root_info: RootInfo {
            name: listing.root.name().to_owned(),
            permissions: permissions(listing.root.access().into()),
        },
    })
}

async fn details_of_listed(
    app: &App,
    folder: RelativePath,
    listing: &Listing,
) -> Vec<Option<Box<GcodeDetails>>> {
    let versions = listing.files.iter().map(|Entry { name, info }| {
        let version = FileVersion {
            size: info.size,
            modified: info.modified,
        };

        (name.clone(), version)
    });

    let details = kept_in_folder(app, folder, versions.collect()).await;

    let is_one_unread = listing.files.iter().zip(&details).any(|(file, details)| {
        details.is_none()
            && file.info.size > 0
            && RelativePath::parse(&file.name).is_ok_and(|name| is_readable_gcode(&name))
    });

    if is_one_unread && !app.gcodes().is_in_debt() {
        app.gcodes().look_over();
    }

    details
}

async fn metadata(context: Context, asked: GetMetadata) -> Result<GcodeMetadata, ApiError> {
    let path = RelativePath::parse(&asked.filename)?;

    gcode_at(
        &context.app,
        &path,
        Reading::IfChanged,
        Urgency::SomeoneWaits,
    )
    .await?
    .map(metadata::Gcode::into_metadata)
    .ok_or(ApiError::MetadataMissing(asked.filename))
}

async fn scan_metadata(context: Context, asked: ScanMetadata) -> Result<GcodeMetadata, ApiError> {
    let path = RelativePath::parse(&asked.filename)?;

    if !is_readable_gcode(&path) {
        return Err(ApiError::NotGcode(asked.filename));
    }

    let gcode = gcode_at(&context.app, &path, Reading::Again, Urgency::SomeoneWaits).await?;

    if gcode
        .as_ref()
        .is_some_and(|gcode| gcode.wrote_owed_pictures)
    {
        announce_root(&context.app, GCODES).await;
    }

    gcode
        .map(metadata::Gcode::into_metadata)
        .ok_or(ApiError::MetadataMissing(asked.filename))
}

async fn thumbnails(
    context: Context,
    asked: ListThumbnails,
) -> Result<Vec<ThumbnailDetails>, ApiError> {
    let path = RelativePath::parse(&asked.filename)?;

    let gcode = gcode_at(
        &context.app,
        &path,
        Reading::IfChanged,
        Urgency::SomeoneWaits,
    )
    .await?;

    Ok(gcode.map_or_default(|gcode| gcode.thumbnails()))
}

async fn create_directory(
    context: Context,
    asked: CreateDirectory,
) -> Result<FileChange, ApiError> {
    let address = Address::parse(&asked.path)?;

    change_without_gcodes(&context.app, Pace::Quick, move |files| {
        files.create_folder(&address)
    })
    .await
}

async fn delete_directory(
    context: Context,
    asked: DeleteDirectory,
) -> Result<FileChange, ApiError> {
    let address = Address::parse(&asked.path)?;

    change(&context.app, Pace::Quick, move |files| {
        files.delete_folder(&address, asked.force)
    })
    .await
}

async fn move_file(context: Context, asked: MoveFile) -> Result<FileChange, ApiError> {
    let source = Address::parse(&asked.source)?;
    let destination = Address::parse(&asked.dest)?;

    change(&context.app, Pace::Quick, move |files| {
        files.move_item(&source, &destination)
    })
    .await
}

async fn copy_file(context: Context, asked: CopyFile) -> Result<FileChange, ApiError> {
    let source = Address::parse(&asked.source)?;
    let destination = Address::parse(&asked.dest)?;

    change(&context.app, Pace::Long, move |files| {
        files.copy_item(&source, &destination)
    })
    .await
}

async fn zip_files(context: Context, asked: ZipFiles) -> Result<Zipped, ApiError> {
    let destination = match &asked.dest {
        Some(dest) => Address::parse(dest)?,

        None => Address::new(
            ROOT_FOR_ARCHIVES,
            RelativePath::parse(&default_archive_name(SystemTime::now()))?,
        ),
    };
    let items = asked
        .items
        .iter()
        .map(|item| Address::parse(item))
        .collect::<Result<Vec<_>, _>>()?;

    let created = change(&context.app, Pace::Long, move |files| {
        files.archive(&items, &destination, asked.store_only)
    })
    .await?;

    Ok(Zipped {
        destination: created.item,
        action: FileAction::ZipFiles,
    })
}

async fn delete_file(context: Context, asked: DeleteFile) -> Result<FileChange, ApiError> {
    let address = Address::parse(&asked.path)?;

    change(&context.app, Pace::Quick, move |files| {
        files.delete_file(&address)
    })
    .await
}
