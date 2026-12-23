use tiller_files::{Action, Change};
use tiller_protocol::{
    Notification,
    calls::files::{ChangedItem, FileAction, FileChange, Permissions, SourceItem},
};

use crate::{App, files::Pace};

const THE_ROOT_ITSELF: &str = ".";

pub fn announce(app: &App, change: Change) -> FileChange {
    let change = FileChange {
        action: action(change.action),
        item: ChangedItem {
            root: change.address.root,
            path: change.address.path.to_string(),
            modified: change.info.modified,
            size: change.info.size,
            permissions: permissions(change.info.permissions),
        },
        source_item: change.source.map(|source| SourceItem {
            root: source.root,
            path: source.path.to_string(),
        }),
    };

    app.notify(&Notification::FileListChanged {
        change: change.clone(),
    });

    change
}

pub async fn announce_root(app: &App, name: &str) {
    let root = name.to_owned();

    let info = app
        .files()
        .run(Pace::Quick, move |files| files.look_at_root(&root))
        .await;

    let Ok(info) = info else {
        return;
    };

    app.notify(&Notification::FileListChanged {
        change: FileChange {
            action: FileAction::RootUpdate,
            item: ChangedItem {
                root: name.to_owned(),
                path: THE_ROOT_ITSELF.to_owned(),
                modified: info.modified,
                size: info.size,
                permissions: permissions(info.permissions),
            },
            source_item: None,
        },
    });
}

pub fn permissions(permissions: tiller_files::Permissions) -> Permissions {
    match permissions {
        tiller_files::Permissions::ReadWrite => Permissions::ReadWrite,
        tiller_files::Permissions::Read => Permissions::Read,
        tiller_files::Permissions::Nothing => Permissions::Nothing,
    }
}

fn action(action: Action) -> FileAction {
    match action {
        Action::CreateFile => FileAction::CreateFile,
        Action::CreateFolder => FileAction::CreateDir,
        Action::DeleteFile => FileAction::DeleteFile,
        Action::DeleteFolder => FileAction::DeleteDir,
        Action::MoveFile => FileAction::MoveFile,
        Action::MoveFolder => FileAction::MoveDir,
        Action::ModifyFile => FileAction::ModifyFile,
    }
}
