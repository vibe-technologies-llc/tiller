mod announce;
mod download;
mod upload;

use std::{sync::Arc, time::SystemTime};

use axum::{
    Router,
    routing::{get, post},
};
use tiller_files::{Address, Change, Entry, Files, FilesError, RelativePath, default_archive_name};
use tiller_protocol::{
    Call,
    calls::files::{
        CopyFile, CreateDirectory, DeleteDirectory, DeleteFile, Directory, DirectoryEntry,
        DiskUsage, FileAction, FileChange, FileEntry, FileRoot, GetDirectory, ListFiles, ListRoots,
        ListedFile, MoveFile, RootInfo, ZipFiles, Zipped,
    },
};

use self::announce::{announce, permissions};
use crate::{
    ApiError, App, Context, Registry, RegistryError, Route,
    files::{GCODES, Pace},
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
    registry.add(DeleteFile::METHOD, None, delete_file)
}

pub fn transfers() -> Router<App> {
    Router::new()
        .route("/server/files/upload", post(upload::upload))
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

    let listing = context
        .app
        .files()
        .run(Pace::Quick, move |files| files.list_folder(&address))
        .await?;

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
            .map(|Entry { name, info }| FileEntry {
                modified: info.modified,
                size: info.size,
                permissions: permissions(info.permissions),
                filename: name,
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

async fn create_directory(
    context: Context,
    asked: CreateDirectory,
) -> Result<FileChange, ApiError> {
    let address = Address::parse(&asked.path)?;

    change(&context.app, Pace::Quick, move |files| {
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
