use std::{path::Path, time::SystemTime};

use serde_json::Value;
use tiller_gcode::check::Tests;
use tiller_protocol::{
    Call, Notification,
    calls::database::{
        BackUpDatabase, CompactDatabase, DatabaseBackup, DatabaseCompacted, DatabaseItem,
        DatabaseList, DatabaseRestored, DeleteDatabaseBackup, DeleteItem, GetItem, ItemKey,
        ListDatabase, PRICES_NAMESPACE, PostItem, RestoreDatabase, SettingsChanged,
    },
};
use tiller_store::{BackupName, KeyPath, Namespace, Store, StoreError};

use crate::{ApiError, App, Context, Registry, RegistryError, Route, notices, timelapse};

const FORBIDDEN: [&str; 6] = [
    tiller_store::PRINTER_IDENTITY,
    "authorized_users",
    "cameras",
    "database",
    notices::NAMESPACE,
    "simplyprint",
];
const PROTECTED: [&str; 5] = [
    "announcements",
    "gcode_metadata",
    "moonraker",
    "tiller",
    "update_manager",
];
const KEPT_BY_THE_APPS: [&str; 2] = [Tests::NAMESPACE, PRICES_NAMESPACE];

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        ListDatabase::METHOD,
        Some(Route::get("/server/database/list")),
        list,
    )?;
    registry.add(
        GetItem::METHOD,
        Some(Route::get("/server/database/item")),
        get_item,
    )?;
    registry.add(
        PostItem::METHOD,
        Some(Route::post("/server/database/item")),
        post_item,
    )?;
    registry.add(
        DeleteItem::METHOD,
        Some(Route::delete("/server/database/item")),
        delete_item,
    )?;
    registry.add(
        CompactDatabase::METHOD,
        Some(Route::post("/server/database/compact")),
        compact,
    )?;
    registry.add(
        BackUpDatabase::METHOD,
        Some(Route::post("/server/database/backup")),
        back_up,
    )?;
    registry.add(
        DeleteDatabaseBackup::METHOD,
        Some(Route::delete("/server/database/backup")),
        delete_backup,
    )?;
    registry.add(
        RestoreDatabase::METHOD,
        Some(Route::post("/server/database/restore")),
        restore,
    )
}

pub fn is_for_every_client(namespace: &str) -> bool {
    !FORBIDDEN.contains(&namespace) && !PROTECTED.contains(&namespace)
}

fn readable(name: &str) -> Result<Namespace, ApiError> {
    let namespace = Namespace::parse(name)?;

    if FORBIDDEN.contains(&name) {
        return Err(ApiError::NamespaceForbidden(name.to_owned()));
    }

    Ok(namespace)
}

fn writable(name: &str) -> Result<Namespace, ApiError> {
    let namespace = readable(name)?;

    if PROTECTED.contains(&name) {
        return Err(ApiError::NamespaceProtected(name.to_owned()));
    }

    Ok(namespace)
}

fn path_of(key: &ItemKey) -> Result<KeyPath, StoreError> {
    match key {
        ItemKey::Dotted(key) => KeyPath::dotted(key),
        ItemKey::Listed(parts) => KeyPath::listed(parts.clone()),
    }
}

async fn list(context: Context, _asked: ListDatabase) -> Result<DatabaseList, ApiError> {
    context
        .app
        .store()
        .read(|store| {
            let backups = store.backups()?;

            let mut namespaces = store.namespaces()?;

            namespaces.retain(|name| !FORBIDDEN.contains(&name.as_str()));

            Ok(DatabaseList {
                namespaces,
                backups: backups
                    .iter()
                    .map(|name| name.as_str().to_owned())
                    .collect(),
            })
        })
        .await
}

async fn get_item(context: Context, asked: GetItem) -> Result<DatabaseItem, ApiError> {
    let namespace = readable(&asked.namespace)?;
    let key = asked.key.as_ref().map(path_of).transpose()?;

    let value = context
        .app
        .store()
        .read(move |store| {
            Ok(match key {
                Some(key) => store.get(&namespace, &key)?,
                None => Value::Object(store.whole(&namespace)?),
            })
        })
        .await?;

    Ok(DatabaseItem {
        namespace: asked.namespace,
        key: asked.key,
        value,
    })
}

async fn post_item(context: Context, asked: PostItem) -> Result<DatabaseItem, ApiError> {
    let namespace = writable(&asked.namespace)?;
    let key = path_of(&asked.key)?;
    let app = context.app.clone();

    context
        .app
        .store()
        .write(move |store| {
            store.insert(&namespace, &key, &asked.value)?;
            has_changed(&app, store, &asked.namespace);

            Ok(DatabaseItem {
                namespace: asked.namespace,
                key: Some(asked.key),
                value: asked.value,
            })
        })
        .await
}

async fn delete_item(context: Context, asked: DeleteItem) -> Result<DatabaseItem, ApiError> {
    let namespace = writable(&asked.namespace)?;
    let key = path_of(&asked.key)?;
    let app = context.app.clone();
    let name = asked.namespace.clone();

    let value = context
        .app
        .store()
        .write(move |store| {
            let removed = store.remove(&namespace, &key)?;

            has_changed(&app, store, &name);

            Ok(removed)
        })
        .await?;

    Ok(DatabaseItem {
        namespace: asked.namespace,
        key: Some(asked.key),
        value,
    })
}

fn has_changed(app: &App, store: &Store, namespace: &str) {
    if namespace == timelapse::NAMESPACE {
        app.timelapse().follow(store);
    }

    if namespace == Tests::NAMESPACE {
        app.checks().follow(store);
    }

    if KEPT_BY_THE_APPS.contains(&namespace) {
        tell_the_apps(app, namespace);
    }
}

fn tell_the_apps(app: &App, namespace: &str) {
    app.notify(&Notification::SettingsChanged {
        change: SettingsChanged {
            namespace: namespace.to_owned(),
        },
    });
}

async fn compact(context: Context, _asked: CompactDatabase) -> Result<DatabaseCompacted, ApiError> {
    let app = &context.app;

    app.store()
        .write_if(app.print().refuse_if_on(), move |store| {
            let compacted = store.compact()?;

            Ok(DatabaseCompacted {
                previous_size: compacted.bytes_before,
                new_size: compacted.bytes_after,
            })
        })
        .await
}

async fn back_up(context: Context, asked: BackUpDatabase) -> Result<DatabaseBackup, ApiError> {
    let app = &context.app;

    let name = match asked.filename {
        Some(name) => BackupName::parse(&name)?,
        None => BackupName::made_at(SystemTime::now()),
    };

    app.store()
        .write_if(app.print().refuse_if_on(), move |store| {
            Ok(backup_at(&store.back_up(&name)?))
        })
        .await
}

async fn delete_backup(
    context: Context,
    asked: DeleteDatabaseBackup,
) -> Result<DatabaseBackup, ApiError> {
    let name = BackupName::parse(&asked.filename)?;

    context
        .app
        .store()
        .write(move |store| Ok(backup_at(&store.delete_backup(&name)?)))
        .await
}

async fn restore(context: Context, asked: RestoreDatabase) -> Result<DatabaseRestored, ApiError> {
    let app = context.app.clone();
    let name = BackupName::parse(&asked.filename)?;

    let restored = context
        .app
        .store()
        .write_if(context.app.print().refuse_if_on(), move |store| {
            let restored = store.restore(&name)?;

            app.access().follow_a_restore(store)?;
            app.notices().follow_a_restore(store);
            app.timelapse().follow_a_restore(store);
            app.lights().follow_a_restore(store);
            app.checks().follow(store);
            app.gcodes().look_over();
            app.cameras().follow(store)?;

            for namespace in KEPT_BY_THE_APPS {
                tell_the_apps(&app, namespace);
            }

            tracing::info!(backup = name.as_str(), "restored the store");

            Ok(DatabaseRestored {
                restored_tables: restored.tables,
                restored_namespaces: restored.namespaces,
            })
        })
        .await?;

    context.app.connections().have_everybody_connect_again(
        context.connection.map(|connection| connection.id()),
        context.answered,
    );

    Ok(restored)
}

fn backup_at(path: &Path) -> DatabaseBackup {
    DatabaseBackup {
        backup_path: path.display().to_string(),
    }
}
